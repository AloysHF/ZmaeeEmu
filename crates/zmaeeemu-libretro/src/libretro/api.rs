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
    frame: Vec<u8>,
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

/// Translates the frontend's input state into guest key events.
///
/// The phone has no analogue of most RetroPad buttons, so the mapping keeps
/// the physical meaning: the D-pad is the D-pad, B/Y are the two soft keys,
/// A confirms, START calls, SELECT is BACK, and the keyboard drives the numeric
/// pad (0-9, `*`, `#`) which is what the applet's own key handling expects.
fn desired_keys(pressed: impl Fn(u32, u32) -> bool, keyboard: impl Fn(u32) -> bool) -> Vec<u32> {
    let pad = |id: u32| pressed(0, id);
    let mut keys = Vec::new();
    if pad(RETRO_DEVICE_ID_JOYPAD_UP) {
        keys.push(key::UP);
    }
    if pad(RETRO_DEVICE_ID_JOYPAD_DOWN) {
        keys.push(key::DOWN);
    }
    if pad(RETRO_DEVICE_ID_JOYPAD_LEFT) {
        keys.push(key::LEFT);
    }
    if pad(RETRO_DEVICE_ID_JOYPAD_RIGHT) {
        keys.push(key::RIGHT);
    }
    if pad(RETRO_DEVICE_ID_JOYPAD_A) {
        keys.push(key::CENTER);
    }
    if pad(RETRO_DEVICE_ID_JOYPAD_B) {
        keys.push(key::SOFT_RIGHT);
    }
    if pad(RETRO_DEVICE_ID_JOYPAD_Y) {
        keys.push(key::SOFT_LEFT);
    }
    if pad(RETRO_DEVICE_ID_JOYPAD_L) {
        keys.push(key::SOFT_LEFT);
    }
    if pad(RETRO_DEVICE_ID_JOYPAD_R) {
        keys.push(key::SOFT_RIGHT);
    }
    if pad(RETRO_DEVICE_ID_JOYPAD_START) {
        keys.push(key::CALL);
    }
    if pad(RETRO_DEVICE_ID_JOYPAD_SELECT) {
        keys.push(key::SOFT_RIGHT);
    }
    for digit in 0..=9u32 {
        if keyboard(RETROK_0 + digit) {
            keys.push(key::K0 + digit);
        }
    }
    if keyboard(RETROK_ASTERISK) {
        keys.push(key::STAR);
    }
    if keyboard(RETROK_HASH) {
        keys.push(key::POUND);
    }
    if keyboard(RETROK_RETURN) || keyboard(RETROK_KP_ENTER) {
        keys.push(key::CENTER);
    }
    if keyboard(RETROK_BACKSPACE) || keyboard(RETROK_ESCAPE) {
        keys.push(key::SOFT_RIGHT);
    }
    keys
}

fn pointer_axis(value: i16, extent: u32) -> u32 {
    let scaled = (i32::from(value) + 32767).max(0) as u32;
    (scaled * extent / 65534).min(extent.saturating_sub(1))
}

fn update_input(emulator: &mut Emulator) {
    callbacks::input_poll();
    let pressed =
        |port: u32, id: u32| callbacks::input_state(port, RETRO_DEVICE_JOYPAD, 0, id) != 0;
    let keyboard = |id: u32| callbacks::input_state(0, RETRO_DEVICE_KEYBOARD, 0, id) != 0;
    let wanted = desired_keys(pressed, keyboard);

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
    let pointer = |id| callbacks::input_state(0, RETRO_DEVICE_POINTER, 0, id);
    let (width, height) = emulator.screen();
    let point = (pointer(RETRO_DEVICE_ID_POINTER_PRESSED) != 0).then(|| {
        (
            pointer_axis(pointer(RETRO_DEVICE_ID_POINTER_X), width),
            pointer_axis(pointer(RETRO_DEVICE_ID_POINTER_Y), height),
        )
    });
    emulator.machine.update_pointer(point);
}

fn input_descriptors() -> [retro_input_descriptor; 12] {
    let d = |id: u32, description: &'static CStr| retro_input_descriptor {
        port: 0,
        device: RETRO_DEVICE_JOYPAD,
        index: 0,
        id,
        description: description.as_ptr(),
    };
    [
        d(RETRO_DEVICE_ID_JOYPAD_UP, c"Up"),
        d(RETRO_DEVICE_ID_JOYPAD_DOWN, c"Down"),
        d(RETRO_DEVICE_ID_JOYPAD_LEFT, c"Left"),
        d(RETRO_DEVICE_ID_JOYPAD_RIGHT, c"Right"),
        d(RETRO_DEVICE_ID_JOYPAD_A, c"Centre key (OK)"),
        d(RETRO_DEVICE_ID_JOYPAD_B, c"Right soft key (Back)"),
        d(RETRO_DEVICE_ID_JOYPAD_Y, c"Left soft key (Menu)"),
        d(RETRO_DEVICE_ID_JOYPAD_L, c"Left soft key (Menu)"),
        d(RETRO_DEVICE_ID_JOYPAD_R, c"Right soft key (Back)"),
        d(RETRO_DEVICE_ID_JOYPAD_START, c"Call key"),
        d(RETRO_DEVICE_ID_JOYPAD_SELECT, c"Right soft key (Back)"),
        d(RETRO_DEVICE_ID_JOYPAD_L2, c"Digits via keyboard"),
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
    unsafe {
        *info = retro_system_av_info {
            geometry: retro_game_geometry {
                base_width: width,
                base_height: height,
                max_width: 1024,
                max_height: 1024,
                aspect_ratio: width as f32 / height as f32,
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
            emulator.options = options::read_core_options(options::get_core_option);
            logger::set_debug_logging(emulator.options.debug_logging);
        }
        update_input(emulator);
        emulator.machine.run_frame(FRAME_MS);

        let (width, height) = emulator.screen();
        emulator.frame.clear();
        emulator
            .frame
            .extend_from_slice(&emulator.machine.gfx.rgb565_bytes());
        callbacks::video_refresh(
            emulator.frame.as_ptr() as *const c_void,
            width,
            height,
            width as usize * 2,
        );
    });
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

    #[test]
    fn dpad_and_softkeys_map_to_mtk_codes() {
        let keys = desired_keys(
            |_, id| matches!(id, RETRO_DEVICE_ID_JOYPAD_UP | RETRO_DEVICE_ID_JOYPAD_A),
            |_| false,
        );
        assert!(keys.contains(&key::UP));
        assert!(keys.contains(&key::CENTER));
        assert!(!keys.contains(&key::DOWN));
    }

    #[test]
    fn keyboard_digits_map_to_phone_digits() {
        let keys = desired_keys(|_, _| false, |id| id == RETROK_0 || id == RETROK_9);
        assert!(keys.contains(&key::K0));
        assert!(keys.contains(&key::K9));
    }

    #[test]
    fn empty_input_yields_no_keys() {
        assert!(desired_keys(|_, _| false, |_| false).is_empty());
    }

    #[test]
    fn pointer_axes_map_to_screen_edges_and_center() {
        assert_eq!(pointer_axis(-32768, 240), 0);
        assert_eq!(pointer_axis(0, 240), 120);
        assert_eq!(pointer_axis(32767, 320), 319);
    }
}
