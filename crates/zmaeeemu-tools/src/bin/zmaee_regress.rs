//! Batch compatibility harness.
//!
//! Boots every `.app` under a directory, runs a fixed number of frames without
//! a display, and prints one row per applet: whether the init handshake
//! completed, how many guest calls crashed or overran, how many non-black
//! pixels are present, unknown service slots it asked for, and peak heap
//! use. This is the number the compatibility matrix in
//! `docs/Game-Compatibility.md` is built from — run it before claiming a fix.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use clap::Parser;
use zmaeeemu_core::{AppPackage, BootOptions, ZmaeeMachine};
use zmaeeemu_tools::{InputScript, ScriptArgs};

#[derive(Parser)]
#[command(
    name = "zmaee_regress",
    about = "Batch-boot ZMAEE applets and report per-applet status"
)]
struct Args {
    /// Directory of applet folders (each holding one or more .app files), or a
    /// single .app path
    root: PathBuf,
    /// Frames to run after boot
    #[arg(long, default_value_t = 30)]
    frames: u32,
    #[command(flatten)]
    input: ScriptArgs,
    /// Save data root, with one subdirectory per result row
    #[arg(long)]
    save_dir: Option<PathBuf>,
    /// Fail if an applet fails to boot or any guest call fails
    #[arg(long)]
    strict_calls: bool,
    /// Screen size override applied to every applet
    #[arg(long)]
    screen: Option<String>,
    /// Fail (non-zero exit) when any applet does not boot
    #[arg(long)]
    strict: bool,
    /// Directory to write one PNG per applet into
    #[arg(long)]
    shots: Option<PathBuf>,
    /// Print the busiest service slots per applet (triage for "boots but paints
    /// nothing")
    #[arg(long)]
    slots: bool,
    /// Log every guest PC (very verbose; use with a single applet)
    #[arg(long)]
    trace: bool,
}

fn parse_screen(spec: &str) -> Result<(u32, u32)> {
    let (w, h) = spec
        .split_once(['x', 'X'])
        .context("screen must be WxH, e.g. 240x320")?;
    Ok((w.trim().parse()?, h.trim().parse()?))
}

/// Collects every `.app` under `root`, keyed by its folder name.
fn collect(root: &Path) -> Result<BTreeMap<String, PathBuf>> {
    let mut found = BTreeMap::new();
    if root.is_file() {
        found.insert(
            root.parent()
                .and_then(|p| p.file_name())
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| root.display().to_string()),
            root.to_path_buf(),
        );
        return Ok(found);
    }
    for entry in std::fs::read_dir(root).with_context(|| format!("read {}", root.display()))? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            let name = path
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            if let Some(app) = first_app(&path)? {
                found.insert(name, app);
            }
        } else if path.extension().is_some_and(|e| e == "app") {
            let name = path
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            found.insert(name, path);
        }
    }
    Ok(found)
}

fn first_app(dir: &Path) -> Result<Option<PathBuf>> {
    let mut apps: Vec<PathBuf> = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.extension().is_some_and(|e| e == "app") {
            apps.push(path);
        }
    }
    apps.sort();
    Ok(apps.into_iter().next())
}

struct Row {
    booted: bool,
    note: String,
    nonblack: usize,
    varied: bool,
    total: usize,
    bad_calls: u64,
    unknown: Vec<(u32, u32)>,
    heap_peak: u64,
    slots: Vec<(u32, u64)>,
}

fn run_one(
    path: &Path,
    args: &Args,
    script: &InputScript,
    save_dir: Option<PathBuf>,
    screen: Option<(u32, u32)>,
    shot: Option<&Path>,
) -> Result<Row> {
    let package = match AppPackage::load(path) {
        Ok(package) => package,
        Err(e) => {
            return Ok(Row {
                booted: false,
                note: format!("load: {e}"),
                nonblack: 0,
                total: 0,
                varied: false,
                bad_calls: 0,
                unknown: Vec::new(),
                heap_peak: 0,
                slots: Vec::new(),
            });
        }
    };
    let mut machine = ZmaeeMachine::new(
        package,
        BootOptions {
            screen,
            save_dir,
            trace: args.trace,
        },
    );
    if let Err(note) = machine.boot() {
        return Ok(Row {
            booted: false,
            note,
            nonblack: 0,
            total: 0,
            varied: false,
            bad_calls: machine.bad_calls,
            unknown: machine.unknown_slots.clone(),
            heap_peak: machine.heap_peak(),
            slots: Vec::new(),
        });
    }
    script.run(&mut machine);
    machine.gfx.composite(&machine.mem);
    if let Some(shot) = shot {
        save_png(&machine, shot)?;
    }
    let nonblack = machine.framebuffer().iter().filter(|&&c| c != 0).count();
    let mut slots: Vec<(u32, u64)> = machine.slot_counts.iter().map(|(k, v)| (*k, *v)).collect();
    slots.sort_by_key(|&(slot, hits)| (std::cmp::Reverse(hits), slot));
    Ok(Row {
        booted: true,
        note: String::new(),
        nonblack,
        varied: machine
            .framebuffer()
            .windows(2)
            .any(|pair| pair[0] != pair[1]),
        total: machine.framebuffer().len(),
        bad_calls: machine.bad_calls,
        unknown: machine.unknown_slots.clone(),
        heap_peak: machine.heap_peak(),
        slots,
    })
}

fn main() -> Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    let args = Args::parse();
    let screen = match &args.screen {
        Some(spec) => Some(parse_screen(spec)?),
        None => None,
    };
    let script = args.input.parse_script(args.frames)?;
    let applets = collect(&args.root)?;
    if applets.is_empty() {
        anyhow::bail!("no .app files under {}", args.root.display());
    }

    if let Some(dir) = &args.shots {
        std::fs::create_dir_all(dir)?;
    }

    println!(
        "{:<10} {:>6} {:>9} {:>7} {:>7} {:>8}  note",
        "applet", "boot", "nonblack", "crashes", "heapKB", "unknown"
    );
    let mut booted = 0usize;
    let mut varied = 0usize;
    let mut clean = 0usize;
    for (folder, path) in &applets {
        let shot = args
            .shots
            .as_ref()
            .map(|dir| dir.join(format!("{folder}.png")));
        let save_dir = args.save_dir.as_ref().map(|dir| dir.join(folder));
        let row = run_one(path, &args, &script, save_dir, screen, shot.as_deref())?;
        if row.booted {
            booted += 1;
        }
        varied += usize::from(row.varied);
        clean += usize::from(row.booted && row.bad_calls == 0);
        let unknown: Vec<String> = row
            .unknown
            .iter()
            .take(4)
            .map(|(slot, hits)| format!("{slot:#x}x{hits}"))
            .collect();
        println!(
            "{:<10} {:>6} {:>9} {:>7} {:>7} {:>8}  {}",
            folder,
            if row.booted { "ok" } else { "FAIL" },
            format!("{}/{}", row.nonblack, row.total),
            row.bad_calls,
            row.heap_peak / 1024,
            unknown.join(","),
            row.note
        );

        if args.slots && row.booted {
            let top: Vec<String> = row
                .slots
                .iter()
                .take(8)
                .map(|(slot, hits)| format!("{}x{hits}", zmaeeemu_core::plat::slot_name(*slot)))
                .collect();
            println!("           slots: {}", top.join("  "));
        }
    }

    println!(
        "\n{booted}/{} applets booted, {clean} without guest call failures, {varied} non-uniform frames",
        applets.len()
    );
    if args.strict_calls && clean != applets.len() {
        anyhow::bail!(
            "{} applet(s) failed to boot or had guest call failures",
            applets.len() - clean
        );
    }
    if args.strict && booted != applets.len() {
        anyhow::bail!("{} applet(s) failed to boot", applets.len() - booted);
    }
    Ok(())
}

fn save_png(machine: &ZmaeeMachine, path: &Path) -> Result<()> {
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
