//! libretro core API for the ZMAEE applet emulator.
//!
//! The core keeps exactly one machine alive at a time, matching libretro's
//! single-instance contract. Everything the guest needs (the `.app` container,
//! its companion resource files) is resolved at load time from the path the
//! frontend hands us, so `need_fullpath` is true: a ZMAEE applet is not a
//! self-contained blob, it reads sibling resources through the file manager.

use std::ffi::{c_char, c_void, CStr};
use std::path::{Path, PathBuf};
use std::ptr;

use zmaeeemu_core::virtual_keypad::{self, KeypadHold, KeypadOrientation, Layout};
use zmaeeemu_core::{AppPackage, BootOptions, InputEvent, ZmaeeMachine, FRAME_MS};

use super::callbacks;
use super::constants::*;
use super::logger;
use super::options::{self, CoreOptions};
use super::types::*;

/// MTK key codes the applets expect in key events.
#[allow(dead_code)] // K1..K9 are addressed arithmetically from K0
mod key {
    pub const K0: u32 = 0;
    pub const K9: u32 = 9;
    pub const SOFT_LEFT: u32 = 10;
    pub const SOFT_RIGHT: u32 = 11;
    pub const UP: u32 = 13;
    pub const DOWN: u32 = 14;
    pub const LEFT: u32 = 15;
    pub const RIGHT: u32 = 16;
    pub const CALL: u32 = 17;
    pub const STAR: u32 = 20;
    pub const POUND: u32 = 21;
    pub const CENTER: u32 = 25;
}

const LIBRARY_NAME: &CStr = c"ZmaeeEmu";
const LIBRARY_VERSION: &CStr = c"0.1.0";
const VALID_EXTENSIONS: &CStr = c"app";
const SYSTEM_NAME: &CStr = c"ZMAEE (掌盟互娱)";

struct Emulator {
    machine: ZmaeeMachine,
    options: CoreOptions,
    /// Key codes currently held down, so a released key only reports once.
    held: Vec<u32>,
    /// Reused frame buffer handed to the frontend as RGB565.
    frame: Vec<u16>,
    /// Pointer-selected virtual keypad button, if any.
    keypad: KeypadHold,
    /// Last geometry reported to the frontend.
    presented_size: (u32, u32),
}

impl Emulator {
    fn screen(&self) -> (u32, u32) {
        self.machine.screen
    }
}

static mut EMULATOR: Option<Emulator> = None;

/// Runs `body` with the live emulator, translating a panic into `fallback`
/// instead of unwinding across the FFI boundary (which is UB).
fn guard<T>(fallback: T, body: impl FnOnce(&mut Emulator) -> T) -> T {
    let emulator = unsafe {
        match (*ptr::addr_of_mut!(EMULATOR)).as_mut() {
            Some(e) => e,
            None => return fallback,
        }
    };
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| body(emulator))).unwrap_or(fallback)
}

fn fail(message: &str) -> bool {
    log::error!("{message}");
    callbacks::show_message(message, 180);
    false
}

fn save_directory(applet_id: u32) -> Option<PathBuf> {
    let mut dir: *const c_char = ptr::null();
    if !callbacks::environment(
        RETRO_ENVIRONMENT_GET_SAVE_DIRECTORY,
        ptr::addr_of_mut!(dir).cast(),
    ) || dir.is_null()
    {
        return None;
    }
    // The frontend owns the returned C string. Copy it before the next callback.
    let path = unsafe { CStr::from_ptr(dir) }.to_str().ok()?;
    if path.is_empty() {
        return None;
    }
    Some(
        PathBuf::from(path)
            .join("zmaeeemu")
            .join(format!("{applet_id:08x}")),
    )
}

fn load_machine(path: &Path) -> anyhow::Result<ZmaeeMachine> {
    let app = AppPackage::load(path)
        .map_err(|e| anyhow::anyhow!("cannot load {}: {e}", path.display()))?;
    log::info!("{}: loading {app}", SYSTEM_NAME.to_string_lossy());
    let options = options::read_core_options(options::get_core_option);
    let save_dir = save_directory(app.applet_id);
    let mut machine = ZmaeeMachine::new(
        app,
        BootOptions {
            screen: None,
            save_dir,
            trace: options.debug_logging,
        },
    );
    machine.boot().map_err(|e| anyhow::anyhow!("{e}"))?;
    Ok(machine)
}

const ANALOG_DEADZONE: i16 = 0x4000;

/// Translates the frontend's input state into guest key events.
///
/// The RetroPad layout matches the standalone gamepad mapper: D-pad and
/// sticks move, Start confirms, A/B/X/Y send the soft keys and `*`/`#`, L
/// calls, and holding L3 turns the pad into a numeric keypad (directions
/// 1-4, A/B/X/Y 5-8, Start 9, L 0) while suppressing the normal keys. R,
/// Select, L2 and R2 are unused.
///
/// The keyboard layout matches the standalone keyboard table and RetroArch's
/// default keyboard-to-RetroPad bindings through `RETRO_DEVICE_KEYBOARD`:
/// arrows, Enter centre, X left soft, Z right soft, S `*`, A `#`, Q call and
/// digits 0-9. There are no aliases.
fn desired_keys(
    pad: impl Fn(u32) -> bool,
    analog: impl Fn(u32, u32) -> i16,
    keyboard: impl Fn(u32) -> bool,
) -> Vec<u32> {
    let stick_up = analog(RETRO_DEVICE_INDEX_ANALOG_LEFT, RETRO_DEVICE_ID_ANALOG_Y)
        < -ANALOG_DEADZONE
        || analog(RETRO_DEVICE_INDEX_ANALOG_RIGHT, RETRO_DEVICE_ID_ANALOG_Y) < -ANALOG_DEADZONE;
    let stick_down = analog(RETRO_DEVICE_INDEX_ANALOG_LEFT, RETRO_DEVICE_ID_ANALOG_Y)
        > ANALOG_DEADZONE
        || analog(RETRO_DEVICE_INDEX_ANALOG_RIGHT, RETRO_DEVICE_ID_ANALOG_Y) > ANALOG_DEADZONE;
    let stick_left = analog(RETRO_DEVICE_INDEX_ANALOG_LEFT, RETRO_DEVICE_ID_ANALOG_X)
        < -ANALOG_DEADZONE
        || analog(RETRO_DEVICE_INDEX_ANALOG_RIGHT, RETRO_DEVICE_ID_ANALOG_X) < -ANALOG_DEADZONE;
    let stick_right = analog(RETRO_DEVICE_INDEX_ANALOG_LEFT, RETRO_DEVICE_ID_ANALOG_X)
        > ANALOG_DEADZONE
        || analog(RETRO_DEVICE_INDEX_ANALOG_RIGHT, RETRO_DEVICE_ID_ANALOG_X) > ANALOG_DEADZONE;

    let up = pad(RETRO_DEVICE_ID_JOYPAD_UP) || stick_up;
    let down = pad(RETRO_DEVICE_ID_JOYPAD_DOWN) || stick_down;
    let left = pad(RETRO_DEVICE_ID_JOYPAD_LEFT) || stick_left;
    let right = pad(RETRO_DEVICE_ID_JOYPAD_RIGHT) || stick_right;

    let mut keys = Vec::new();
    if pad(RETRO_DEVICE_ID_JOYPAD_L3) {
        if up {
            keys.push(key::K0 + 1);
        }
        if down {
            keys.push(key::K0 + 2);
        }
        if left {
            keys.push(key::K0 + 3);
        }
        if right {
            keys.push(key::K0 + 4);
        }
        if pad(RETRO_DEVICE_ID_JOYPAD_A) {
            keys.push(key::K0 + 5);
        }
        if pad(RETRO_DEVICE_ID_JOYPAD_B) {
            keys.push(key::K0 + 6);
        }
        if pad(RETRO_DEVICE_ID_JOYPAD_X) {
            keys.push(key::K0 + 7);
        }
        if pad(RETRO_DEVICE_ID_JOYPAD_Y) {
            keys.push(key::K0 + 8);
        }
        if pad(RETRO_DEVICE_ID_JOYPAD_START) {
            keys.push(key::K0 + 9);
        }
        if pad(RETRO_DEVICE_ID_JOYPAD_L) {
            keys.push(key::K0);
        }
    } else {
        if up {
            keys.push(key::UP);
        }
        if down {
            keys.push(key::DOWN);
        }
        if left {
            keys.push(key::LEFT);
        }
        if right {
            keys.push(key::RIGHT);
        }
        if pad(RETRO_DEVICE_ID_JOYPAD_START) {
            keys.push(key::CENTER);
        }
        if pad(RETRO_DEVICE_ID_JOYPAD_A) {
            keys.push(key::SOFT_LEFT);
        }
        if pad(RETRO_DEVICE_ID_JOYPAD_B) {
            keys.push(key::SOFT_RIGHT);
        }
        if pad(RETRO_DEVICE_ID_JOYPAD_X) {
            keys.push(key::STAR);
        }
        if pad(RETRO_DEVICE_ID_JOYPAD_Y) {
            keys.push(key::POUND);
        }
        if pad(RETRO_DEVICE_ID_JOYPAD_L) {
            keys.push(key::CALL);
        }
    }
    for digit in 0..=9u32 {
        if keyboard(RETROK_0 + digit) {
            keys.push(key::K0 + digit);
        }
    }
    if keyboard(RETROK_UP) {
        keys.push(key::UP);
    }
    if keyboard(RETROK_DOWN) {
        keys.push(key::DOWN);
    }
    if keyboard(RETROK_LEFT) {
        keys.push(key::LEFT);
    }
    if keyboard(RETROK_RIGHT) {
        keys.push(key::RIGHT);
    }
    if keyboard(RETROK_RETURN) {
        keys.push(key::CENTER);
    }
    if keyboard(RETROK_x) {
        keys.push(key::SOFT_LEFT);
    }
    if keyboard(RETROK_z) {
        keys.push(key::SOFT_RIGHT);
    }
    if keyboard(RETROK_s) {
        keys.push(key::STAR);
    }
    if keyboard(RETROK_a) {
        keys.push(key::POUND);
    }
    if keyboard(RETROK_q) {
        keys.push(key::CALL);
    }
    keys.sort_unstable();
    keys.dedup();
    keys
}

fn pointer_axis(value: i16, extent: u32) -> u32 {
    let scaled = (i32::from(value) + 32767).max(0) as u32;
    (scaled * extent / 65534).min(extent.saturating_sub(1))
}

/// Ask the frontend which way its display is oriented.
///
/// Frontends without this private extension return false, leaving the keypad
/// layout on the guest screen aspect ratio.
fn host_keypad_orientation() -> KeypadOrientation {
    let mut landscape: u32 = 0;
    if !callbacks::environment(
        RETRO_ENVIRONMENT_GET_HOST_ORIENTATION,
        ptr::addr_of_mut!(landscape).cast(),
    ) {
        return KeypadOrientation::Auto;
    }
    if landscape != 0 {
        KeypadOrientation::Landscape
    } else {
        KeypadOrientation::Portrait
    }
}

/// Presented canvas size: the guest screen, or the guest plus the keypad dock
/// (portrait) / side rails (landscape) when the keypad is enabled.
fn presented_size(
    virtual_keypad: bool,
    width: u32,
    height: u32,
    orientation: KeypadOrientation,
) -> (u32, u32) {
    if virtual_keypad {
        Layout::with_orientation(width, height, orientation).canvas_size()
    } else {
        (width, height)
    }
}

fn notify_display_geometry(emulator: &mut Emulator, orientation: KeypadOrientation) {
    let (width, height) = emulator.screen();
    let (presented_width, presented_height) =
        presented_size(emulator.options.virtual_keypad, width, height, orientation);
    if emulator.presented_size == (presented_width, presented_height) {
        return;
    }
    let geometry = retro_game_geometry {
        base_width: presented_width,
        base_height: presented_height,
        max_width: presented_width,
        max_height: presented_height,
        aspect_ratio: presented_width as f32 / presented_height as f32,
    };
    callbacks::environment(
        RETRO_ENVIRONMENT_SET_GEOMETRY,
        &geometry as *const _ as *mut c_void,
    );
    emulator.presented_size = (presented_width, presented_height);
}

fn update_input(emulator: &mut Emulator, orientation: KeypadOrientation) {
    callbacks::input_poll();
    let pad = |id: u32| callbacks::input_state(0, RETRO_DEVICE_JOYPAD, 0, id) != 0;
    let analog = |index: u32, id: u32| callbacks::input_state(0, RETRO_DEVICE_ANALOG, index, id);
    let keyboard = |id: u32| callbacks::input_state(0, RETRO_DEVICE_KEYBOARD, 0, id) != 0;
    let mut wanted = desired_keys(pad, analog, keyboard);

    let pointer = |id| callbacks::input_state(0, RETRO_DEVICE_POINTER, 0, id);
    let (width, height) = emulator.screen();
    let (canvas_width, canvas_height) =
        presented_size(emulator.options.virtual_keypad, width, height, orientation);
    let point = if pointer(RETRO_DEVICE_ID_POINTER_PRESSED) != 0 {
        let x = pointer_axis(pointer(RETRO_DEVICE_ID_POINTER_X), canvas_width);
        let y = pointer_axis(pointer(RETRO_DEVICE_ID_POINTER_Y), canvas_height);
        let layout = Layout::with_orientation(width, height, orientation);
        if emulator.options.virtual_keypad && layout.in_keypad_area(x as i32, y as i32) {
            emulator.keypad.set(
                layout
                    .button_at(x as i32, y as i32)
                    .map(|button| button.key),
            );
            None
        } else {
            emulator.keypad.clear();
            let px = x
                .saturating_sub(layout.guest_x() as u32)
                .min(width.saturating_sub(1));
            let py = y
                .saturating_sub(layout.guest_y() as u32)
                .min(height.saturating_sub(1));
            Some((px, py))
        }
    } else {
        emulator.keypad.clear();
        None
    };
    if let Some(key) = emulator.keypad.held() {
        if !wanted.contains(&key) {
            wanted.push(key);
        }
        wanted.sort_unstable();
        wanted.dedup();
    }

    for &held in emulator.held.clone().iter() {
        if !wanted.contains(&held) {
            emulator.machine.queue_input(InputEvent::KeyUp(held));
        }
    }
    for &want in &wanted {
        if !emulator.held.contains(&want) {
            emulator.machine.queue_input(InputEvent::KeyDown(want));
        }
    }
    emulator.held = wanted;
    emulator.machine.update_pointer(point);
}

fn input_descriptors() -> [retro_input_descriptor; 13] {
    let d = |id: u32, description: &'static CStr| retro_input_descriptor {
        port: 0,
        device: RETRO_DEVICE_JOYPAD,
        index: 0,
        id,
        description: description.as_ptr(),
    };
    [
        d(RETRO_DEVICE_ID_JOYPAD_UP, c"D-Pad Up"),
        d(RETRO_DEVICE_ID_JOYPAD_DOWN, c"D-Pad Down"),
        d(RETRO_DEVICE_ID_JOYPAD_LEFT, c"D-Pad Left"),
        d(RETRO_DEVICE_ID_JOYPAD_RIGHT, c"D-Pad Right"),
        d(RETRO_DEVICE_ID_JOYPAD_START, c"OK / Confirm"),
        d(RETRO_DEVICE_ID_JOYPAD_A, c"Left soft key"),
        d(RETRO_DEVICE_ID_JOYPAD_B, c"Right soft key"),
        d(RETRO_DEVICE_ID_JOYPAD_X, c"Star (*) key"),
        d(RETRO_DEVICE_ID_JOYPAD_Y, c"Hash (#) key"),
        d(RETRO_DEVICE_ID_JOYPAD_L, c"Call key"),
        d(RETRO_DEVICE_ID_JOYPAD_L3, c"Number layer (hold)"),
        retro_input_descriptor {
            port: 0,
            device: RETRO_DEVICE_POINTER,
            index: 0,
            id: RETRO_DEVICE_ID_POINTER_PRESSED,
            description: c"Touch / Virtual Keypad".as_ptr(),
        },
        retro_input_descriptor {
            port: 0,
            device: RETRO_DEVICE_NONE,
            index: 0,
            id: 0,
            description: ptr::null(),
        },
    ]
}

fn register_input_descriptors() {
    // libretro keeps the pointer for the core's lifetime and never frees it, so
    // the table has to outlive this call.
    let descriptors: &'static mut [retro_input_descriptor] =
        Box::leak(Box::new(input_descriptors()));
    callbacks::environment(
        RETRO_ENVIRONMENT_SET_INPUT_DESCRIPTORS,
        descriptors.as_mut_ptr() as *mut c_void,
    );
}

#[no_mangle]
pub extern "C" fn retro_set_environment(cb: retro_environment_t) {
    callbacks::set_environment(cb);
    options::set_core_options();
}

#[no_mangle]
pub extern "C" fn retro_set_video_refresh(cb: retro_video_refresh_t) {
    callbacks::set_video_refresh(cb);
}

#[no_mangle]
pub extern "C" fn retro_set_audio_sample(cb: retro_audio_sample_t) {
    callbacks::set_audio_sample(cb);
}

#[no_mangle]
pub extern "C" fn retro_set_audio_sample_batch(cb: retro_audio_sample_batch_t) {
    callbacks::set_audio_sample_batch(cb);
}

#[no_mangle]
pub extern "C" fn retro_set_input_poll(cb: retro_input_poll_t) {
    callbacks::set_input_poll(cb);
}

#[no_mangle]
pub extern "C" fn retro_set_input_state(cb: retro_input_state_t) {
    callbacks::set_input_state(cb);
}

#[no_mangle]
pub extern "C" fn retro_set_controller_port_device(_port: u32, _device: u32) {}

#[no_mangle]
pub extern "C" fn retro_api_version() -> u32 {
    RETRO_API_VERSION
}

#[no_mangle]
pub extern "C" fn retro_init() {
    logger::init();
    let options = options::read_core_options(options::get_core_option);
    logger::set_debug_logging(options.debug_logging);
}

#[no_mangle]
pub extern "C" fn retro_deinit() {
    unsafe {
        *ptr::addr_of_mut!(EMULATOR) = None;
    }
}

#[no_mangle]
/// # Safety
/// `info` must be null or point to writable frontend storage.
pub unsafe extern "C" fn retro_get_system_info(info: *mut retro_system_info) {
    if info.is_null() {
        return;
    }
    unsafe {
        *info = retro_system_info {
            library_name: LIBRARY_NAME.as_ptr(),
            library_version: LIBRARY_VERSION.as_ptr(),
            valid_extensions: VALID_EXTENSIONS.as_ptr(),
            // An applet reads sibling files through the file manager, so the
            // frontend must hand us a real path rather than a memory blob.
            need_fullpath: true,
            block_extract: false,
        };
    }
}

#[no_mangle]
/// # Safety
/// `info` must be null or point to writable frontend storage.
pub unsafe extern "C" fn retro_get_system_av_info(info: *mut retro_system_av_info) {
    if info.is_null() {
        return;
    }
    let (width, height) = match unsafe { (*ptr::addr_of!(EMULATOR)).as_ref() } {
        Some(e) => e.screen(),
        None => (
            zmaeeemu_core::consts::DEFAULT_SCREEN_W,
            zmaeeemu_core::consts::DEFAULT_SCREEN_H,
        ),
    };
    let virtual_keypad = unsafe {
        (*ptr::addr_of!(EMULATOR))
            .as_ref()
            .is_some_and(|e| e.options.virtual_keypad)
    };
    let (presented_width, presented_height) =
        presented_size(virtual_keypad, width, height, host_keypad_orientation());
    unsafe {
        *info = retro_system_av_info {
            geometry: retro_game_geometry {
                base_width: presented_width,
                base_height: presented_height,
                max_width: presented_width,
                max_height: presented_height,
                aspect_ratio: presented_width as f32 / presented_height as f32,
            },
            timing: retro_system_timing {
                fps: 1000.0 / FRAME_MS as f64,
                sample_rate: 0.0,
            },
        };
    }
}

#[no_mangle]
/// # Safety
/// `info` must be null or point to a valid game record whose path, if present,
/// is a valid NUL-terminated string for the duration of this call.
pub unsafe extern "C" fn retro_load_game(info: *const retro_game_info) -> bool {
    if info.is_null() {
        return fail("ZmaeeEmu: no game information provided");
    }
    let path = unsafe { (*info).path };
    if path.is_null() {
        return fail("ZmaeeEmu requires a file path (need_fullpath)");
    }
    let path = match unsafe { CStr::from_ptr(path) }.to_str() {
        Ok(p) => PathBuf::from(p),
        Err(_) => return fail("ZmaeeEmu: game path is not valid UTF-8"),
    };

    let options = options::read_core_options(options::get_core_option);
    logger::set_debug_logging(options.debug_logging);

    let machine = match load_machine(&path) {
        Ok(machine) => machine,
        Err(e) => return fail(&format!("ZmaeeEmu: {e}")),
    };

    let mut pixel_format = retro_pixel_format::RETRO_PIXEL_FORMAT_RGB565;
    if !callbacks::environment(
        RETRO_ENVIRONMENT_SET_PIXEL_FORMAT,
        &mut pixel_format as *mut _ as *mut c_void,
    ) {
        return fail("ZmaeeEmu requires RGB565 video");
    }
    register_input_descriptors();

    unsafe {
        *ptr::addr_of_mut!(EMULATOR) = Some(Emulator {
            machine,
            options,
            held: Vec::new(),
            frame: Vec::new(),
            keypad: KeypadHold::new(),
            presented_size: (0, 0),
        });
    }
    true
}

#[no_mangle]
pub extern "C" fn retro_load_game_special(
    _game_type: u32,
    _info: *const retro_game_info,
    _num_info: usize,
) -> bool {
    false
}

#[no_mangle]
pub extern "C" fn retro_unload_game() {
    unsafe {
        *ptr::addr_of_mut!(EMULATOR) = None;
    }
}

#[no_mangle]
pub extern "C" fn retro_run() {
    guard((), |emulator| {
        if options::core_options_changed() {
            let previous_keypad = emulator.options.virtual_keypad;
            emulator.options = options::read_core_options(options::get_core_option);
            logger::set_debug_logging(emulator.options.debug_logging);
            if emulator.options.virtual_keypad != previous_keypad {
                emulator.keypad.clear();
            }
        }
        let orientation = host_keypad_orientation();
        update_input(emulator, orientation);
        emulator.machine.run_frame(FRAME_MS);
        notify_display_geometry(emulator, orientation);

        let (width, height) = emulator.screen();
        let pixels = emulator.machine.framebuffer();
        let (canvas_width, canvas_height) = compose_frame(
            &mut emulator.frame,
            pixels,
            width,
            height,
            emulator.options.virtual_keypad,
            orientation,
            emulator.keypad.held(),
        );
        callbacks::video_refresh(
            emulator.frame.as_ptr() as *const c_void,
            canvas_width,
            canvas_height,
            canvas_width as usize * 2,
        );
    });
}

/// Build the presented frame: the guest pixels placed at the layout's guest
/// origin, plus the keypad when it is enabled. Returns the canvas size.
fn compose_frame(
    frame: &mut Vec<u16>,
    pixels: &[u16],
    width: u32,
    height: u32,
    virtual_keypad: bool,
    orientation: KeypadOrientation,
    held: Option<u32>,
) -> (u32, u32) {
    frame.clear();
    if !virtual_keypad {
        frame.extend_from_slice(pixels);
        return (width, height);
    }
    let layout = Layout::with_orientation(width, height, orientation);
    let (canvas_width, canvas_height) = layout.canvas_size();
    let guest_x = layout.guest_x() as usize;
    let guest_y = layout.guest_y() as usize;
    let canvas_width_usize = canvas_width as usize;
    frame.resize(canvas_width_usize * canvas_height as usize, 0);
    for row in 0..height as usize {
        let src = &pixels[row * width as usize..(row + 1) * width as usize];
        let dst = (row + guest_y) * canvas_width_usize + guest_x;
        frame[dst..dst + width as usize].copy_from_slice(src);
    }
    virtual_keypad::draw_with_orientation(
        frame,
        canvas_width,
        canvas_height,
        width,
        height,
        orientation,
        held,
    );
    (canvas_width, canvas_height)
}

#[no_mangle]
pub extern "C" fn retro_reset() {
    guard((), |emulator| {
        emulator.machine.flush_saves();
        let mut next = ZmaeeMachine::new(
            emulator.machine.app.clone(),
            BootOptions {
                screen: Some(emulator.machine.screen),
                save_dir: Some(emulator.machine.fs.save_dir.clone()),
                trace: emulator.options.debug_logging,
            },
        );
        match next.boot() {
            Ok(()) => {
                emulator.machine = next;
                emulator.held.clear();
                emulator.frame.clear();
                emulator.keypad.clear();
                emulator.presented_size = (0, 0);
            }
            Err(e) => {
                fail(&format!("ZmaeeEmu reset failed: {e}"));
            }
        }
    });
}

#[no_mangle]
pub extern "C" fn retro_get_region() -> u32 {
    0
}

#[no_mangle]
pub extern "C" fn retro_serialize_size() -> usize {
    // Serialization requires a complete machine snapshot.
    0
}

#[no_mangle]
pub extern "C" fn retro_serialize(_data: *mut c_void, _size: usize) -> bool {
    false
}

#[no_mangle]
pub extern "C" fn retro_unserialize(_data: *const c_void, _size: usize) -> bool {
    false
}

#[no_mangle]
pub extern "C" fn retro_cheat_reset() {}

#[no_mangle]
pub extern "C" fn retro_cheat_set(_index: u32, _enabled: bool, _code: *const c_char) {}

#[no_mangle]
pub extern "C" fn retro_get_memory_data(_id: u32) -> *mut c_void {
    ptr::null_mut()
}

#[no_mangle]
pub extern "C" fn retro_get_memory_size(_id: u32) -> usize {
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL_GUEST_KEYS: [u32; 20] = [
        key::K0,
        key::K0 + 1,
        key::K0 + 2,
        key::K0 + 3,
        key::K0 + 4,
        key::K0 + 5,
        key::K0 + 6,
        key::K0 + 7,
        key::K0 + 8,
        key::K0 + 9,
        key::SOFT_LEFT,
        key::SOFT_RIGHT,
        key::UP,
        key::DOWN,
        key::LEFT,
        key::RIGHT,
        key::CALL,
        key::STAR,
        key::POUND,
        key::CENTER,
    ];

    const ALL_JOYPAD_BUTTONS: [u32; 15] = [
        RETRO_DEVICE_ID_JOYPAD_B,
        RETRO_DEVICE_ID_JOYPAD_Y,
        RETRO_DEVICE_ID_JOYPAD_SELECT,
        RETRO_DEVICE_ID_JOYPAD_START,
        RETRO_DEVICE_ID_JOYPAD_UP,
        RETRO_DEVICE_ID_JOYPAD_DOWN,
        RETRO_DEVICE_ID_JOYPAD_LEFT,
        RETRO_DEVICE_ID_JOYPAD_RIGHT,
        RETRO_DEVICE_ID_JOYPAD_A,
        RETRO_DEVICE_ID_JOYPAD_X,
        RETRO_DEVICE_ID_JOYPAD_L,
        RETRO_DEVICE_ID_JOYPAD_R,
        RETRO_DEVICE_ID_JOYPAD_L2,
        RETRO_DEVICE_ID_JOYPAD_R2,
        RETRO_DEVICE_ID_JOYPAD_L3,
    ];

    fn pad_only(pad: impl Fn(u32) -> bool) -> Vec<u32> {
        desired_keys(pad, |_, _| 0, |_| false)
    }

    fn keyboard_only(keysym: u32) -> Vec<u32> {
        desired_keys(|_| false, |_, _| 0, |id| id == keysym)
    }

    #[test]
    fn keyboard_mapping_matches_the_unified_layout() {
        for (keysym, guest) in [
            (RETROK_UP, key::UP),
            (RETROK_DOWN, key::DOWN),
            (RETROK_LEFT, key::LEFT),
            (RETROK_RIGHT, key::RIGHT),
            (RETROK_RETURN, key::CENTER),
            (RETROK_x, key::SOFT_LEFT),
            (RETROK_z, key::SOFT_RIGHT),
            (RETROK_s, key::STAR),
            (RETROK_a, key::POUND),
            (RETROK_q, key::CALL),
        ] {
            assert_eq!(
                keyboard_only(keysym),
                [guest],
                "keysym {keysym} should map to {guest}"
            );
        }
        for digit in 0..=9u32 {
            assert_eq!(keyboard_only(RETROK_0 + digit), [key::K0 + digit]);
        }
    }

    #[test]
    fn keyboard_has_no_aliases() {
        let mut unused = vec![
            RETROK_SPACE,
            RETROK_TAB,
            RETROK_BACKSPACE,
            RETROK_ESCAPE,
            RETROK_ASTERISK,
            RETROK_HASH,
            RETROK_KP_ENTER,
            RETROK_d,
            RETROK_w,
            RETROK_RSHIFT,
        ];
        unused.extend(RETROK_KP_0..=RETROK_KP_9);
        for keysym in unused {
            assert!(
                keyboard_only(keysym).is_empty(),
                "keysym {keysym} should be unused"
            );
        }
    }

    #[test]
    fn keyboard_covers_every_guest_key_exactly_once() {
        let mut keysyms = vec![
            RETROK_UP,
            RETROK_DOWN,
            RETROK_LEFT,
            RETROK_RIGHT,
            RETROK_RETURN,
            RETROK_x,
            RETROK_z,
            RETROK_s,
            RETROK_a,
            RETROK_q,
        ];
        keysyms.extend((0..=9u32).map(|digit| RETROK_0 + digit));
        let mut entries = ALL_GUEST_KEYS.map(|guest| (guest, 0usize));
        for keysym in keysyms {
            for guest in keyboard_only(keysym) {
                let entry = entries
                    .iter_mut()
                    .find(|(candidate, _)| *candidate == guest)
                    .unwrap_or_else(|| panic!("unexpected guest key {guest}"));
                entry.1 += 1;
            }
        }
        for (guest, count) in entries {
            assert_eq!(count, 1, "guest key {guest} has {count} keyboard entries");
        }
    }

    #[test]
    fn retropad_matches_retroarch_default_keyboard_bindings() {
        for (keysym, button) in [
            (RETROK_x, RETRO_DEVICE_ID_JOYPAD_A),
            (RETROK_z, RETRO_DEVICE_ID_JOYPAD_B),
            (RETROK_s, RETRO_DEVICE_ID_JOYPAD_X),
            (RETROK_a, RETRO_DEVICE_ID_JOYPAD_Y),
            (RETROK_q, RETRO_DEVICE_ID_JOYPAD_L),
            (RETROK_RETURN, RETRO_DEVICE_ID_JOYPAD_START),
            (RETROK_UP, RETRO_DEVICE_ID_JOYPAD_UP),
            (RETROK_DOWN, RETRO_DEVICE_ID_JOYPAD_DOWN),
            (RETROK_LEFT, RETRO_DEVICE_ID_JOYPAD_LEFT),
            (RETROK_RIGHT, RETRO_DEVICE_ID_JOYPAD_RIGHT),
        ] {
            let from_keyboard = keyboard_only(keysym);
            let from_pad = pad_only(|id| id == button);
            assert!(!from_keyboard.is_empty());
            assert_eq!(
                from_keyboard, from_pad,
                "RetroArch default binding {keysym} -> button {button} must agree with the keyboard table"
            );
        }
    }

    #[test]
    fn empty_input_yields_no_keys() {
        assert!(pad_only(|_| false).is_empty());
    }

    #[test]
    fn joypad_uses_unified_retropad_layout() {
        for (id, guest) in [
            (RETRO_DEVICE_ID_JOYPAD_UP, key::UP),
            (RETRO_DEVICE_ID_JOYPAD_DOWN, key::DOWN),
            (RETRO_DEVICE_ID_JOYPAD_LEFT, key::LEFT),
            (RETRO_DEVICE_ID_JOYPAD_RIGHT, key::RIGHT),
            (RETRO_DEVICE_ID_JOYPAD_START, key::CENTER),
            (RETRO_DEVICE_ID_JOYPAD_A, key::SOFT_LEFT),
            (RETRO_DEVICE_ID_JOYPAD_B, key::SOFT_RIGHT),
            (RETRO_DEVICE_ID_JOYPAD_X, key::STAR),
            (RETRO_DEVICE_ID_JOYPAD_Y, key::POUND),
            (RETRO_DEVICE_ID_JOYPAD_L, key::CALL),
        ] {
            assert_eq!(
                pad_only(|pressed_id| pressed_id == id),
                [guest],
                "button {id} should map to {guest}"
            );
        }
    }

    #[test]
    fn joypad_unused_buttons_do_not_map() {
        for button in [
            RETRO_DEVICE_ID_JOYPAD_R,
            RETRO_DEVICE_ID_JOYPAD_SELECT,
            RETRO_DEVICE_ID_JOYPAD_L2,
            RETRO_DEVICE_ID_JOYPAD_R2,
        ] {
            assert!(
                pad_only(|id| id == button).is_empty(),
                "button {button} should be unused"
            );
            assert!(
                pad_only(|id| id == RETRO_DEVICE_ID_JOYPAD_L3 || id == button).is_empty(),
                "L3 + button {button} should be unused"
            );
        }
        assert!(pad_only(|id| id == RETRO_DEVICE_ID_JOYPAD_L3).is_empty());
    }

    #[test]
    fn joypad_analog_sticks_move_and_use_libretro_y_axis() {
        let keys = desired_keys(
            |_| false,
            |index, id| {
                if index == RETRO_DEVICE_INDEX_ANALOG_LEFT && id == RETRO_DEVICE_ID_ANALOG_Y {
                    -0x5000
                } else if index == RETRO_DEVICE_INDEX_ANALOG_RIGHT && id == RETRO_DEVICE_ID_ANALOG_X
                {
                    0x5000
                } else {
                    0
                }
            },
            |_| false,
        );
        assert_eq!(keys, [key::UP, key::RIGHT]);
    }

    #[test]
    fn joypad_number_layer_uses_l3_and_suppresses_normal_keys() {
        let layer = |id: u32| id == RETRO_DEVICE_ID_JOYPAD_L3;
        for (id, digit) in [
            (RETRO_DEVICE_ID_JOYPAD_UP, 1),
            (RETRO_DEVICE_ID_JOYPAD_DOWN, 2),
            (RETRO_DEVICE_ID_JOYPAD_LEFT, 3),
            (RETRO_DEVICE_ID_JOYPAD_RIGHT, 4),
            (RETRO_DEVICE_ID_JOYPAD_A, 5),
            (RETRO_DEVICE_ID_JOYPAD_B, 6),
            (RETRO_DEVICE_ID_JOYPAD_X, 7),
            (RETRO_DEVICE_ID_JOYPAD_Y, 8),
            (RETRO_DEVICE_ID_JOYPAD_START, 9),
            (RETRO_DEVICE_ID_JOYPAD_L, 0),
        ] {
            assert_eq!(
                pad_only(|pressed_id| layer(pressed_id) || pressed_id == id),
                [key::K0 + digit],
                "L3 + button {id} should map to digit {digit}"
            );
        }
        assert!(pad_only(layer).is_empty());
        assert_eq!(
            pad_only(|id| layer(id) || id == RETRO_DEVICE_ID_JOYPAD_X),
            [key::K0 + 7]
        );
        let keys = desired_keys(
            layer,
            |index, id| {
                if index == RETRO_DEVICE_INDEX_ANALOG_RIGHT && id == RETRO_DEVICE_ID_ANALOG_X {
                    0x5000
                } else {
                    0
                }
            },
            |_| false,
        );
        assert_eq!(keys, [key::K0 + 4]);
    }

    #[test]
    fn joypad_covers_every_guest_key_exactly_once() {
        let mut entries = ALL_GUEST_KEYS.map(|guest| (guest, 0usize));
        for button in ALL_JOYPAD_BUTTONS {
            for keys in [
                pad_only(|id| id == button),
                pad_only(|id| id == RETRO_DEVICE_ID_JOYPAD_L3 || id == button),
            ] {
                for guest in keys {
                    let entry = entries
                        .iter_mut()
                        .find(|(candidate, _)| *candidate == guest)
                        .unwrap_or_else(|| panic!("unexpected guest key {guest}"));
                    entry.1 += 1;
                }
            }
        }
        for (guest, count) in entries {
            assert_eq!(count, 1, "guest key {guest} has {count} RetroPad entries");
        }
    }

    #[test]
    fn input_descriptors_are_terminated_and_cover_unified_layout() {
        let descriptors = input_descriptors();
        assert_eq!(descriptors.len(), 13);
        let terminator = descriptors.last().unwrap();
        assert!(terminator.description.is_null());
        assert_eq!(terminator.device, RETRO_DEVICE_NONE);
        let mut ids: Vec<u32> = descriptors
            .iter()
            .filter(|descriptor| {
                !descriptor.description.is_null() && descriptor.device == RETRO_DEVICE_JOYPAD
            })
            .map(|descriptor| descriptor.id)
            .collect();
        ids.sort_unstable();
        let mut expected = vec![
            RETRO_DEVICE_ID_JOYPAD_UP,
            RETRO_DEVICE_ID_JOYPAD_DOWN,
            RETRO_DEVICE_ID_JOYPAD_LEFT,
            RETRO_DEVICE_ID_JOYPAD_RIGHT,
            RETRO_DEVICE_ID_JOYPAD_START,
            RETRO_DEVICE_ID_JOYPAD_A,
            RETRO_DEVICE_ID_JOYPAD_B,
            RETRO_DEVICE_ID_JOYPAD_X,
            RETRO_DEVICE_ID_JOYPAD_Y,
            RETRO_DEVICE_ID_JOYPAD_L,
            RETRO_DEVICE_ID_JOYPAD_L3,
        ];
        expected.sort_unstable();
        assert_eq!(ids, expected);
        let pointer = descriptors
            .iter()
            .find(|descriptor| descriptor.device == RETRO_DEVICE_POINTER)
            .expect("pointer descriptor");
        assert_eq!(pointer.id, RETRO_DEVICE_ID_POINTER_PRESSED);
        assert_eq!(
            // SAFETY: the pointer descriptor points at a literal.
            unsafe { CStr::from_ptr(pointer.description) }
                .to_str()
                .unwrap(),
            "Touch / Virtual Keypad"
        );
    }

    #[test]
    fn keypad_dock_adds_height_and_hits_its_buttons() {
        let (width, height) = (240, 320);
        let (canvas_width, canvas_height) =
            presented_size(true, width, height, KeypadOrientation::Auto);
        assert_eq!(canvas_width, width);
        assert_eq!(canvas_height, Layout::canvas_height(width, height));
        assert_eq!(
            presented_size(false, width, height, KeypadOrientation::Auto),
            (width, height)
        );

        let layout = Layout::new(width, height);
        let ok_rect = layout.button_rect(1, 1).unwrap();
        let x = ok_rect.x + ok_rect.width / 2;
        let y = ok_rect.y + ok_rect.height / 2;
        assert_eq!(
            layout.button_at(x, y).map(|button| button.key),
            Some(zmaeeemu_core::virtual_keypad::KEY_CENTER)
        );
        assert!(y >= height as i32);
        assert_eq!(layout.button_at(0, 400), None);
    }

    #[test]
    fn landscape_override_uses_side_rails_for_portrait_guests() {
        let (canvas_width, canvas_height) =
            presented_size(true, 240, 320, KeypadOrientation::Landscape);
        assert!(canvas_width > canvas_height);
        assert_eq!(canvas_height, 320);
        let layout = Layout::with_orientation(240, 320, KeypadOrientation::Landscape);
        assert_eq!(layout.canvas_size(), (canvas_width, canvas_height));
        assert_eq!(layout.guest_x(), (canvas_width - 240) as i32 / 2);
    }

    #[test]
    fn compose_frame_keeps_the_full_portrait_canvas() {
        // Regression: a portrait canvas is taller than the guest, and the
        // composed frame must keep the dock area so the keypad is drawn and
        // the presented size matches the buffer.
        let (width, height) = (240u32, 320u32);
        let pixels: Vec<u16> = (0..width * height).map(|i| (i % 0x7FFF) as u16).collect();
        let mut frame = Vec::new();
        let (canvas_width, canvas_height) = compose_frame(
            &mut frame,
            &pixels,
            width,
            height,
            true,
            KeypadOrientation::Portrait,
            None,
        );
        assert_eq!(canvas_width, width);
        assert!(canvas_height > height);
        assert_eq!(frame.len(), canvas_width as usize * canvas_height as usize);
        assert_eq!(
            &frame[..width as usize * height as usize],
            &pixels[..],
            "guest pixels must be preserved"
        );
        let layout = Layout::with_orientation(width, height, KeypadOrientation::Portrait);
        let ok = layout.button_rect(1, 1).unwrap();
        let px = ok.x + ok.width / 2;
        let py = ok.y + ok.height / 2;
        assert_eq!(
            layout.button_at(px, py).map(|button| button.key),
            Some(zmaeeemu_core::virtual_keypad::KEY_CENTER)
        );
        assert_ne!(
            frame[py as usize * canvas_width as usize + px as usize],
            0,
            "the keypad dock was not painted"
        );
    }

    #[test]
    fn pointer_axes_map_to_screen_edges_and_center() {
        assert_eq!(pointer_axis(-32768, 240), 0);
        assert_eq!(pointer_axis(0, 240), 120);
        assert_eq!(pointer_axis(32767, 320), 319);
    }
}
