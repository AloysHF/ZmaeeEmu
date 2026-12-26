//! ZmaeeEmu Core
//!
//! Platform-independent emulator core for ZMAEE (掌盟互娱) feature-phone
//! `.app` applets. Provides:
//! - `.app` header parsing and payload mapping
//! - ARM/Thumb and partial MIPS16 guest execution with root-table / vtable service traps
//! - Display layers, RGB565 rasterization, text, blits
//! - File services over the applet directory and a save root
//! - Deterministic headless boot and frame stepping for frontends

pub mod cbk;
pub mod consts;
pub mod cpu;
pub mod format;
pub mod fs;
pub mod gfx;
pub mod heap;
pub mod image;
pub mod machine;
pub mod mem;
mod mips16;
pub mod plat;
pub mod virtual_keypad;

pub use cpu::ArmCpu;
pub use format::{AppError, AppPackage};
pub use fs::GuestFs;
pub use gfx::Gfx;
pub use machine::{BootOptions, InputEvent, ZmaeeMachine};
pub use mem::GuestMem;

/// Core identifier used by frontends.
pub const CORE_NAME: &str = "zmaeeemu";
/// Human-readable platform name.
pub const PLATFORM_NAME: &str = "ZMAEE (掌盟互娱)";
/// Emulated screen refresh pacing in milliseconds.
pub const FRAME_MS: u32 = 50;
