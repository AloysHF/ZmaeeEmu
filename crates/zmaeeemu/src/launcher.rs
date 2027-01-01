//! GUI launcher used when `zmaeeemu` is started without command-line arguments.
//!
//! Any argument (including `--help`, `--version`, an applet path, or a headless
//! flag) keeps the existing CLI path untouched. Only the bare executable opens
//! the shared [`emu_shell`] window, which validates the game selection and
//! spawns this same executable with explicit CLI arguments.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use clap::CommandFactory;
use emu_shell::{ArgCategory, ArgSpec, FirmwareState, LaunchRequest, LauncherSpec, SystemDirMode};

/// Open the launcher window.
pub fn run() -> anyhow::Result<()> {
    emu_shell::run(launcher_spec()).map_err(anyhow::Error::msg)
}

fn launcher_spec() -> LauncherSpec {
    LauncherSpec {
        app_id: "zmaeeemu",
        window_title: "ZmaeeEmu 启动器".to_string(),
        heading: "ZmaeeEmu 启动器".to_string(),
        intro: "选择小游戏 (.app) 后启动。命令行用法保持不变：zmaeeemu --help。".to_string(),
        models: Vec::new(),
        default_model: None,
        system_dir_mode: SystemDirMode::Hidden,
        default_system_dir: PathBuf::new(),
        system_dir_label: "系统目录".to_string(),
        firmware_hint: String::new(),
        game_label: "小游戏 (.app)".to_string(),
        game_extensions: vec!["app".to_string()],
        allow_launch_without_game: false,
        game_accepts_directory: false,
        args: cli_arg_specs(),
        firmware_check: firmware_state,
        build_args,
    }
}

struct ArgMeta {
    help: &'static str,
    value_hint: Option<&'static str>,
    category: ArgCategory,
}

fn arg_meta(long: &str) -> Option<ArgMeta> {
    let (help, value_hint, category) = match long {
        "screen" => (
            "覆盖 guest 屏幕尺寸，例如 240x320（默认：applet 声明范围）",
            Some("WxH"),
            ArgCategory::Interactive,
        ),
        "save-dir" => (
            "applet 存档目录（默认：系统临时目录）",
            Some("目录"),
            ArgCategory::Interactive,
        ),
        "scale" => (
            "初始窗口缩放倍数（1、2、4 或 8）",
            Some("1/2/4/8"),
            ArgCategory::Interactive,
        ),
        "trace" => ("记录每次 guest 服务调用", None, ArgCategory::Batch),
        "frames" => ("无界面运行指定帧数后退出", Some("帧数"), ArgCategory::Batch),
        "window" => (
            "即使指定帧数也在窗口中显示画面",
            None,
            ArgCategory::Interactive,
        ),
        "screenshot" => (
            "将最后一帧保存为 PNG 文件",
            Some("PNG 路径"),
            ArgCategory::Batch,
        ),
        "virtual-keypad" => (
            "在游戏画面周围显示可交互的手机键盘（竖屏下方、横屏两侧）",
            None,
            ArgCategory::Interactive,
        ),
        "remap" => (
            "将 guest 按键重映射为宿主按键（GUEST_KEY:KEY，可重复）",
            Some("GUEST_KEY:KEY"),
            ArgCategory::Interactive,
        ),
        _ => return None,
    };
    Some(ArgMeta {
        help,
        value_hint,
        category,
    })
}

/// Build the launcher's option list from the real CLI definition so the
/// picker, autocomplete and validation never drift from `zmaeeemu --help`.
fn cli_arg_specs() -> Vec<ArgSpec> {
    let command = crate::Args::command();
    let mut specs = Vec::new();
    for arg in command.get_arguments() {
        let id = arg.get_id().as_str();
        if arg.is_positional() || arg.is_hide_set() || matches!(id, "help" | "version") {
            continue;
        }
        let Some(long) = arg.get_long() else {
            continue;
        };
        let meta = arg_meta(long);
        let takes_value = arg.get_action().takes_values();
        let category = meta
            .as_ref()
            .map(|meta| meta.category)
            .unwrap_or(ArgCategory::Interactive);
        let value_name = if takes_value {
            Some(
                meta.as_ref()
                    .and_then(|meta| meta.value_hint)
                    .map(str::to_string)
                    .or_else(|| {
                        arg.get_value_names()
                            .and_then(|names| names.first())
                            .map(|name| name.to_string())
                    })
                    .unwrap_or_else(|| id.to_ascii_uppercase()),
            )
        } else {
            None
        };
        let choices = arg
            .get_possible_values()
            .into_iter()
            .filter(|value| !value.is_hide_set())
            .map(|value| value.get_name().to_string())
            .collect();
        let default = arg
            .get_default_values()
            .first()
            .map(|value| value.to_string_lossy().into_owned())
            .filter(|value| !value.is_empty());
        let help = meta
            .as_ref()
            .map(|meta| meta.help.to_string())
            .or_else(|| arg.get_help().map(|help| help.to_string()))
            .unwrap_or_default();
        let multiple = matches!(
            arg.get_action(),
            clap::ArgAction::Append | clap::ArgAction::Count
        );
        specs.push(ArgSpec {
            long: long.to_string(),
            short: arg.get_short(),
            takes_value,
            value_name,
            choices,
            default,
            multiple,
            help,
            category,
        });
    }
    specs
}

fn firmware_state(_model_id: &str, _system_dir: &Path) -> FirmwareState {
    FirmwareState::NotRequired
}

fn build_args(request: &LaunchRequest) -> Vec<OsString> {
    let mut args = Vec::new();
    if let Some(game) = &request.game_file {
        args.push(game.as_os_str().to_os_string());
    }
    args
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_args_maps_request_to_existing_cli() {
        let request = LaunchRequest {
            model: None,
            system_dir: PathBuf::new(),
            game_file: Some(PathBuf::from("D:/games/demo.app")),
            firmware_only: false,
        };
        assert_eq!(
            build_args(&request),
            vec![OsString::from("D:/games/demo.app")]
        );
    }

    #[test]
    fn hidden_system_dir_needs_no_firmware() {
        assert_eq!(
            firmware_state("", Path::new("missing-system")),
            FirmwareState::NotRequired
        );
    }

    #[test]
    fn launcher_spec_is_hidden_single_platform() {
        let spec = launcher_spec();
        assert_eq!(spec.app_id, "zmaeeemu");
        assert_eq!(spec.system_dir_mode, SystemDirMode::Hidden);
        assert!(spec.models.is_empty());
        assert_eq!(spec.default_model, None);
        assert!(spec.default_system_dir.as_os_str().is_empty());
        assert!(spec.firmware_hint.is_empty());
        assert!(!spec.allow_launch_without_game);
        assert!(!spec.game_accepts_directory);
        assert_eq!(spec.game_extensions, vec!["app".to_string()]);
    }

    #[test]
    fn arg_specs_cover_every_cli_option() {
        let specs = cli_arg_specs();
        let mut cli_longs: Vec<String> = crate::Args::command()
            .get_arguments()
            .filter(|arg| !arg.is_positional() && !arg.is_hide_set())
            .filter_map(|arg| arg.get_long().map(str::to_string))
            .filter(|long| long != "help" && long != "version")
            .collect();
        cli_longs.sort();
        let mut spec_longs: Vec<String> = specs.iter().map(|spec| spec.long.clone()).collect();
        spec_longs.sort();
        assert_eq!(spec_longs, cli_longs);

        let screen = specs
            .iter()
            .find(|spec| spec.long == "screen")
            .expect("--screen missing");
        assert_eq!(screen.category, ArgCategory::Interactive);
        assert_eq!(screen.short, None);
        assert!(screen.takes_value);
        assert_eq!(screen.value_name.as_deref(), Some("WxH"));
        assert!(screen.help.contains("屏幕"), "{}", screen.help);

        let save_dir = specs
            .iter()
            .find(|spec| spec.long == "save-dir")
            .expect("--save-dir missing");
        assert_eq!(save_dir.category, ArgCategory::Interactive);
        assert!(save_dir.takes_value);
        assert!(save_dir.help.contains("存档"), "{}", save_dir.help);

        let scale = specs
            .iter()
            .find(|spec| spec.long == "scale")
            .expect("--scale missing");
        assert_eq!(scale.category, ArgCategory::Interactive);
        assert_eq!(scale.short, None);
        assert!(scale.takes_value);
        assert_eq!(scale.value_name.as_deref(), Some("1/2/4/8"));
        assert_eq!(scale.default.as_deref(), Some("2"));

        let trace = specs
            .iter()
            .find(|spec| spec.long == "trace")
            .expect("--trace missing");
        assert_eq!(trace.category, ArgCategory::Batch);
        assert!(!trace.takes_value);
        assert!(trace.help.contains("服务调用"), "{}", trace.help);

        let frames = specs
            .iter()
            .find(|spec| spec.long == "frames")
            .expect("--frames missing");
        assert_eq!(frames.category, ArgCategory::Batch);
        assert_eq!(frames.value_name.as_deref(), Some("帧数"));

        let window = specs
            .iter()
            .find(|spec| spec.long == "window")
            .expect("--window missing");
        assert_eq!(window.category, ArgCategory::Interactive);
        assert!(!window.takes_value);

        let screenshot = specs
            .iter()
            .find(|spec| spec.long == "screenshot")
            .expect("--screenshot missing");
        assert_eq!(screenshot.category, ArgCategory::Batch);
        assert_eq!(screenshot.value_name.as_deref(), Some("PNG 路径"));

        let keypad = specs
            .iter()
            .find(|spec| spec.long == "virtual-keypad")
            .expect("--virtual-keypad missing");
        assert_eq!(keypad.category, ArgCategory::Interactive);
        assert!(!keypad.takes_value);
        assert!(keypad.help.contains("键盘"), "{}", keypad.help);

        let remap = specs
            .iter()
            .find(|spec| spec.long == "remap")
            .expect("--remap missing");
        assert_eq!(remap.category, ArgCategory::Interactive);
        assert!(remap.multiple);
        assert_eq!(remap.value_name.as_deref(), Some("GUEST_KEY:KEY"));
    }
}
