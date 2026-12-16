use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::Parser;

#[derive(Parser)]
#[command(
    name = "zmaee_disasm",
    about = "Disassemble the payload of a ZMAEE .app"
)]
struct Args {
    app: PathBuf,
    /// First guest address (file offset) to disassemble
    #[arg(long, default_value = "0x188")]
    start: String,
    /// Number of instructions
    #[arg(long, default_value_t = 64)]
    count: usize,
}

fn main() -> Result<()> {
    let args = Args::parse();
    let app = zmaeeemu_core::AppPackage::load(&args.app)?;
    let start = u32::from_str_radix(args.start.trim_start_matches("0x"), 16)
        .context("start must be hex")?;
    let off = start.saturating_sub(zmaeeemu_core::consts::APPLET_ENTRY_OFF) as usize;
    let payload = &app.payload;
    let mut pc = start;
    let mut pos = off;
    for _ in 0..args.count {
        if pos + 4 > payload.len() {
            break;
        }
        let insn = u32::from_le_bytes([
            payload[pos],
            payload[pos + 1],
            payload[pos + 2],
            payload[pos + 3],
        ]);
        let parsed = unarm::parse_arm(insn, pc, &unarm::Options::default());
        println!("{pc:08x}: {insn:08x}  {parsed:?}");
        pc += 4;
        pos += 4;
    }
    Ok(())
}
