use std::path::PathBuf;

use anyhow::Result;
use clap::Parser;

#[derive(Parser)]
#[command(name = "zmaee_info", about = "Inspect a ZMAEE .app package")]
struct Args {
    /// Path to the .app file
    app: PathBuf,
    /// Print the payload size and companion directory
    #[arg(long)]
    dir: bool,
}

fn main() -> Result<()> {
    let args = Args::parse();
    let app = zmaeeemu_core::AppPackage::load(&args.app)?;
    println!("path        : {}", args.app.display());
    println!("name        : {}", app.name);
    println!("applet id   : {:#010x} ({})", app.applet_id, app.applet_id);
    println!("version     : {:#x}", app.version);
    println!("flags       : {:#010x}", app.flags);
    println!("payload     : {} bytes", app.payload_size);
    println!("icon        : {}", app.icon_name);
    println!(
        "uid         : {}",
        app.uid
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    );
    println!(
        "activation  : {} key={}",
        app.activation_type,
        app.activation_key
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    );
    println!(
        "screen      : {}x{} .. {}x{}",
        app.min_w, app.min_h, app.max_w, app.max_h
    );
    let (w, h) = app.screen_size(None);
    println!("chosen      : {w}x{h}");
    println!("unknown 184 : {:#010x}", app.unknown_0x184);
    if args.dir {
        println!("dir         : {}", app.app_dir().display());
        if let Ok(rd) = std::fs::read_dir(app.app_dir()) {
            for e in rd.flatten() {
                println!("  {}", e.file_name().to_string_lossy());
            }
        }
    }
    Ok(())
}
