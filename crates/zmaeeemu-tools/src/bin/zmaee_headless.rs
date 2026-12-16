use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::Parser;
use zmaeeemu_core::{AppPackage, BootOptions, ZmaeeMachine};
use zmaeeemu_tools::ScriptArgs;

#[derive(Parser)]
#[command(
    name = "zmaee_headless",
    about = "Boot a ZMAEE applet headlessly and capture frames"
)]
struct Args {
    app: PathBuf,
    /// Screen size override, e.g. 240x320
    #[arg(long)]
    screen: Option<String>,
    /// Frames to advance after boot
    #[arg(long, default_value_t = 30)]
    frames: u32,
    /// Save the final frame as PNG
    #[arg(long)]
    screenshot: Option<PathBuf>,
    #[command(flatten)]
    input: ScriptArgs,
    /// Save data directory for this applet
    #[arg(long)]
    save_dir: Option<PathBuf>,
    /// Print a service-slot trace
    #[arg(long)]
    trace: bool,
}

fn parse_screen(v: &str) -> Option<(u32, u32)> {
    let (w, h) = v.split_once('x')?;
    Some((w.parse().ok()?, h.parse().ok()?))
}

fn main() -> Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let args = Args::parse();
    let app = AppPackage::load(&args.app)?;
    let screen = match &args.screen {
        Some(s) => Some(parse_screen(s).context("screen must be WxH")?),
        None => None,
    };
    let script = args.input.parse_script(args.frames)?;
    let mut m = ZmaeeMachine::new(
        app,
        BootOptions {
            screen,
            save_dir: args.save_dir,
            trace: args.trace,
        },
    );
    match m.boot() {
        Ok(()) => log::info!(
            "boot ok: handler={:#x} screen={}x{}",
            m.handler(),
            m.screen.0,
            m.screen.1
        ),
        Err(e) => {
            log::error!("boot failed: {e}");
            log::error!("unknown slots: {:?}", m.unknown_slots);
            return Err(anyhow::anyhow!(e));
        }
    }
    script.run(&mut m);
    m.gfx.composite(&m.mem);
    let fb = m.framebuffer();
    let nonblack = fb.iter().filter(|&&c| c != 0).count();
    println!(
        "frame {}: {}x{}, {}/{} non-black pixels, guest call failures={}, traps={:?}",
        m.frame,
        m.screen.0,
        m.screen.1,
        nonblack,
        fb.len(),
        m.bad_calls,
        m.last_traps.iter().rev().take(10).collect::<Vec<_>>()
    );
    println!("unknown slots: {:?}", m.unknown_slots);
    if let Some(path) = args.screenshot {
        let mut img = image::RgbaImage::new(m.screen.0, m.screen.1);
        for (i, &c) in fb.iter().enumerate() {
            let (r5, g6, b5) = (
                ((c >> 11) & 0x1F) as u32,
                ((c >> 5) & 0x3F) as u32,
                (c & 0x1F) as u32,
            );
            let x = (i as u32) % m.screen.0;
            let y = (i as u32) / m.screen.0;
            img.put_pixel(
                x,
                y,
                image::Rgba([
                    (r5 * 255 / 31) as u8,
                    (g6 * 255 / 63) as u8,
                    (b5 * 255 / 31) as u8,
                    255,
                ]),
            );
        }
        img.save(&path)?;
        println!("screenshot: {}", path.display());
    }
    Ok(())
}
