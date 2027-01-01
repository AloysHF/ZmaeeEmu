//! ZmaeeEmu standalone: a desktop window for ZMAEE applets.
//!
//! The window is a thin shell around the same core the libretro build uses: it
//! forwards key presses into the guest, advances one frame at a time and blits
//! the composited RGB565 surface. Nothing emulator-specific lives here, so the
//! standalone cannot drift away from the core.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use clap::Parser;
use minifb::{Key, MouseButton, MouseMode, Scale, Window, WindowOptions};
use zmaeeemu_core::virtual_keypad::{self, KeypadHold, Layout};
use zmaeeemu_core::{AppPackage, BootOptions, InputEvent, ZmaeeMachine, FRAME_MS};

mod gamepad;
mod input;
mod launcher;
use input::{KeyboardMapper, RemapSpec};

/// MTK key codes the applets receive in key events.
mod mtk {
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

#[derive(Parser)]
#[command(name = "zmaeeemu", about = "ZMAEE (掌盟互娱) .app applet emulator")]
struct Args {
    /// Path to the .app applet
    app: PathBuf,
    /// Screen size override, e.g. 240x320 (default: the applet's declared range)
    #[arg(long)]
    screen: Option<String>,
    /// Directory for applet saves (default: the platform temp directory)
    #[arg(long)]
    save_dir: Option<PathBuf>,
    /// Initial window scale factor: 1, 2, 4 or 8
    #[arg(long, default_value_t = 2)]
    scale: usize,
    /// Log every guest service call
    #[arg(long)]
    trace: bool,
    /// Run headless for N frames, then exit (used by the regression harness)
    #[arg(long)]
    frames: Option<u32>,
    /// Present frames in a window even when a frame limit is supplied
    #[arg(long)]
    window: bool,
    /// Save the last frame as a PNG
    #[arg(long)]
    screenshot: Option<PathBuf>,
    /// Show an interactive phone keypad below the game screen
    #[arg(long)]
    virtual_keypad: bool,
    /// Remap a guest key in GUEST_KEY:KEY format
    #[arg(long = "remap", value_name = "GUEST_KEY:KEY")]
    remappings: Vec<RemapSpec>,
}

fn parse_screen(spec: &str) -> Result<(u32, u32)> {
    let (w, h) = spec
        .split_once(['x', 'X'])
        .context("screen must be WxH, e.g. 240x320")?;
    Ok((
        w.trim().parse().context("invalid screen width")?,
        h.trim().parse().context("invalid screen height")?,
    ))
}

fn scale_from(factor: usize) -> Scale {
    match factor {
        1 => Scale::X1,
        4 => Scale::X4,
        8 => Scale::X8,
        _ => Scale::X2,
    }
}

/// Expand an RGB565 pixel to the 0RGB u32 layout minifb expects.
fn rgb565_to_0rgb(pixel: u16) -> u32 {
    let r = ((pixel >> 11) & 0x1F) as u32;
    let g = ((pixel >> 5) & 0x3F) as u32;
    let b = (pixel & 0x1F) as u32;
    0xFF00_0000 | ((r << 3) | (r >> 2)) << 16 | ((g << 2) | (g >> 4)) << 8 | ((b << 3) | (b >> 2))
}

/// Compose the presented canvas: guest pixels hosted inside the keypad layout
/// (dock below in portrait, side rails in landscape) when enabled. Returns
/// the canvas width and height.
fn compose_frame(
    canvas: &mut Vec<u16>,
    machine: &ZmaeeMachine,
    keypad: bool,
    held: Option<u32>,
) -> (usize, usize) {
    let (width, height) = (machine.screen.0 as usize, machine.screen.1 as usize);
    canvas.clear();
    if !keypad {
        canvas.extend_from_slice(machine.framebuffer());
        return (width, height);
    }
    let layout = Layout::new(width as u32, height as u32);
    let canvas_width = layout.width() as usize;
    let canvas_height = layout.height() as usize;
    let guest_x = layout.guest_x() as usize;
    canvas.resize(canvas_width * canvas_height, 0);
    for row in 0..height {
        let src = &machine.framebuffer()[row * width..(row + 1) * width];
        let dst = row * canvas_width + guest_x;
        canvas[dst..dst + width].copy_from_slice(src);
    }
    virtual_keypad::draw(
        canvas,
        canvas_width as u32,
        canvas_height as u32,
        width as u32,
        height as u32,
        held,
    );
    (canvas_width, canvas_height)
}

/// Feeds this frame's merged keyboard, gamepad and keypad state into the
/// guest, one event per transition.
fn pump_keys(
    keyboard_keys: &[u32],
    pad_keys: &[u32],
    keypad_key: Option<u32>,
    machine: &mut ZmaeeMachine,
    held: &mut Vec<u32>,
) {
    let mut wanted = keyboard_keys.to_vec();
    for &code in pad_keys {
        if !wanted.contains(&code) {
            wanted.push(code);
        }
    }
    if let Some(code) = keypad_key {
        if !wanted.contains(&code) {
            wanted.push(code);
        }
    }
    for &code in held.iter() {
        if !wanted.contains(&code) {
            machine.queue_input(InputEvent::KeyUp(code));
        }
    }
    for &code in &wanted {
        if !held.contains(&code) {
            machine.queue_input(InputEvent::KeyDown(code));
        }
    }
    *held = wanted;
}

fn write_png(machine: &ZmaeeMachine, path: &Path) -> Result<()> {
    let (width, height) = machine.screen;
    let mut image = image::RgbaImage::new(width, height);
    for (index, &pixel) in machine.framebuffer().iter().enumerate() {
        let r = ((pixel >> 11) & 0x1F) as u32;
        let g = ((pixel >> 5) & 0x3F) as u32;
        let b = (pixel & 0x1F) as u32;
        image.put_pixel(
            index as u32 % width,
            index as u32 / width,
            image::Rgba([
                (r * 255 / 31) as u8,
                (g * 255 / 63) as u8,
                (b * 255 / 31) as u8,
                255,
            ]),
        );
    }
    image.save(path)?;
    Ok(())
}

fn main() -> Result<()> {
    // Bare executable (for example a Windows double-click) opens the shared
    // launcher instead of printing a CLI error into a console that vanishes.
    // Any argument keeps the existing command-line behaviour unchanged.
    if std::env::args_os().len() == 1 {
        return launcher::run();
    }
    run_cli()
}

fn run_cli() -> Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let args = Args::parse();

    let app = AppPackage::load(&args.app)
        .with_context(|| format!("cannot load {}", args.app.display()))?;
    log::info!("{app}");

    let screen = match &args.screen {
        Some(spec) => Some(parse_screen(spec)?),
        None => None,
    };
    let mut machine = ZmaeeMachine::new(
        app,
        BootOptions {
            screen,
            save_dir: args.save_dir.clone(),
            trace: args.trace,
        },
    );
    machine
        .boot()
        .map_err(|e| anyhow::anyhow!("applet failed to boot: {e}"))?;
    let (width, height) = machine.screen;
    log::info!(
        "boot ok: handler={:#x} screen={width}x{height}",
        machine.handler()
    );
    let layout = Layout::new(width, height);
    let (canvas_width, canvas_height) = if args.virtual_keypad {
        (layout.width() as u32, layout.height() as u32)
    } else {
        (width, height)
    };

    let interactive = args.window || args.frames.is_none();
    let mut window = if interactive {
        let mut window = Window::new(
            "ZmaeeEmu",
            canvas_width as usize,
            canvas_height as usize,
            WindowOptions {
                resize: true,
                scale: scale_from(args.scale),
                ..WindowOptions::default()
            },
        )
        .context("cannot open a window")?;
        window.set_target_fps(1000 / FRAME_MS as usize);
        Some(window)
    } else {
        None
    };

    let mut held = Vec::new();
    let mut buffer = vec![0u32; (canvas_width * canvas_height) as usize];
    let mut canvas = Vec::new();
    let mut keypad_hold = KeypadHold::new();
    let mut frames = 0u32;
    let limit = args.frames.unwrap_or(u32::MAX);
    let mut last = Instant::now();
    let keyboard = KeyboardMapper::new(&args.remappings);
    let mut gamepad = gamepad::GamepadMapper::new();

    while frames < limit {
        if let Some(window) = window.as_mut() {
            if !window.is_open() || window.is_key_down(Key::Escape) {
                break;
            }
            let keyboard_keys = keyboard.pressed_keys(|key| window.is_key_down(key));
            let pad_keys = gamepad.pressed_keys();
            let mouse = if window.get_mouse_down(MouseButton::Left) && window.is_active() {
                let (w, h) = window.get_size();
                window
                    .get_unscaled_mouse_pos(MouseMode::Clamp)
                    .map(|(x, y)| {
                        (
                            (x * canvas_width as f32 / w.max(1) as f32) as i32,
                            (y * canvas_height as f32 / h.max(1) as f32) as i32,
                        )
                    })
            } else {
                None
            };
            let mut point = None;
            match (args.virtual_keypad, mouse) {
                (true, Some((x, y))) if layout.in_keypad_area(x, y) => {
                    keypad_hold.set(layout.button_at(x, y).map(|button| button.key));
                }
                (true, Some((x, y))) => {
                    keypad_hold.clear();
                    point = Some((
                        (x - layout.guest_x()).max(0) as u32,
                        (y - layout.guest_y()).max(0) as u32,
                    ));
                }
                (true, None) => keypad_hold.clear(),
                (false, Some((x, y))) => {
                    point = Some((x.max(0) as u32, y.max(0) as u32));
                }
                (false, None) => {}
            }
            machine.update_pointer(point);
            pump_keys(
                &keyboard_keys,
                &pad_keys,
                keypad_hold.held(),
                &mut machine,
                &mut held,
            );
        }

        machine.run_frame(FRAME_MS);
        frames += 1;

        if let Some(window) = window.as_mut() {
            let (canvas_w, canvas_h) = compose_frame(
                &mut canvas,
                &machine,
                args.virtual_keypad,
                keypad_hold.held(),
            );
            for (dst, &src) in buffer.iter_mut().zip(&canvas) {
                *dst = rgb565_to_0rgb(src);
            }
            window
                .update_with_buffer(&buffer, canvas_w, canvas_h)
                .context("cannot present a frame")?;
            // Keep the guest clock close to real time without busy-waiting.
            if let Some(rest) = Duration::from_millis(FRAME_MS as u64).checked_sub(last.elapsed()) {
                std::thread::sleep(rest);
            }
            last = Instant::now();
        }
    }

    machine.gfx.composite(&machine.mem);
    if let Some(path) = &args.screenshot {
        write_png(&machine, path)?;
        log::info!("screenshot written to {}", path.display());
    }

    let drawn = machine.framebuffer().iter().filter(|&&c| c != 0).count();
    log::info!(
        "ran {frames} frames, {drawn}/{} non-black pixels",
        machine.framebuffer().len()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_virtual_keypad_flag() {
        let args = Args::try_parse_from(["zmaeeemu", "game.app", "--virtual-keypad"]).unwrap();
        assert!(args.virtual_keypad);
    }

    #[test]
    fn parses_key_remappings() {
        let args = Args::try_parse_from([
            "zmaeeemu",
            "game.app",
            "--remap",
            "enter:space",
            "--remap",
            "up:w",
        ])
        .unwrap();

        assert_eq!(args.remappings.len(), 2);
        assert_eq!(args.remappings[0].to_string(), "enter:space");
    }

    #[test]
    fn rejects_invalid_key_remappings() {
        assert!(Args::try_parse_from(["zmaeeemu", "game.app", "--remap", "enter:escape"]).is_err());
    }
}
