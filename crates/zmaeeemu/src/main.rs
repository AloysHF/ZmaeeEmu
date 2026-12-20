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
use minifb::{MouseButton, MouseMode, Scale, Window, WindowOptions};
use zmaeeemu_core::{AppPackage, BootOptions, InputEvent, ZmaeeMachine, FRAME_MS};

mod gamepad;
mod input;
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

/// Feeds this frame's merged keyboard and gamepad state into the guest, one
/// event per transition.
fn pump_keys(
    keyboard_keys: &[u32],
    pad_keys: &[u32],
    machine: &mut ZmaeeMachine,
    held: &mut Vec<u32>,
) {
    let mut wanted = keyboard_keys.to_vec();
    for &code in pad_keys {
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

    let interactive = args.window || args.frames.is_none();
    let mut window = if interactive {
        let mut window = Window::new(
            "ZmaeeEmu",
            width as usize,
            height as usize,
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
    let mut buffer = vec![0u32; (width * height) as usize];
    let mut frames = 0u32;
    let limit = args.frames.unwrap_or(u32::MAX);
    let mut last = Instant::now();
    let keyboard = KeyboardMapper::new(&args.remappings);
    let mut gamepad = gamepad::GamepadMapper::new();

    while frames < limit {
        if let Some(window) = window.as_mut() {
            if !window.is_open() {
                break;
            }
            let keyboard_keys = keyboard.pressed_keys(|key| window.is_key_down(key));
            let pad_keys = gamepad.pressed_keys();
            pump_keys(&keyboard_keys, &pad_keys, &mut machine, &mut held);
            let point = if window.get_mouse_down(MouseButton::Left) && window.is_active() {
                let (w, h) = window.get_size();
                window
                    .get_unscaled_mouse_pos(MouseMode::Clamp)
                    .map(|(x, y)| {
                        (
                            (x * width as f32 / w.max(1) as f32) as u32,
                            (y * height as f32 / h.max(1) as f32) as u32,
                        )
                    })
            } else {
                None
            };
            machine.update_pointer(point);
        }

        machine.run_frame(FRAME_MS);
        frames += 1;

        if let Some(window) = window.as_mut() {
            for (dst, src) in buffer.iter_mut().zip(machine.gfx.argb_pixels()) {
                *dst = src;
            }
            window
                .update_with_buffer(&buffer, width as usize, height as usize)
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
