# ZmaeeEmu

ZmaeeEmu 是掌盟互娱（ZMAEE）功能机 `.app` 应用的 Rust 模拟器。独立桌面程序和 RetroArch 核心共用 ARM/Thumb 解释器、平台服务与 RGB565 帧缓冲。已验证《雷霆战机》的飞行与触摸拖动。部分应用仍有加载、图像和文字问题，详见[应用兼容性](docs/Game-Compatibility.md)。

## 从源码运行

需要稳定版 Rust。Linux 桌面构建还需要 X11、Wayland 与 XKB 开发库。请解包应用，并保留其伴随资源及目录结构。

```sh
cargo run --release -p zmaeeemu -- path/to/game.app
cargo run --release -p zmaeeemu -- path/to/game.app --frames 30 --screenshot frame.png
cargo run --release -p zmaeeemu -- path/to/game.app --window --frames 60
cargo run --release -p zmaeeemu-tools --bin zmaee_regress -- path/to/applets --frames 30 --strict-calls --save-dir saves
```

独立程序使用方向键、数字键、`Z` / `X` 左右软键和 `Enter` 确认。按住鼠标左键可以点击或拖动。用 `--screen 240x320` 设置首选尺寸，`--scale 1|2|4|8` 设置窗口缩放，`--save-dir` 自定义存档目录。未指定时，独立程序将存档放在系统临时目录下，长期保存建议显式设置。指定 `--frames` 时默认无窗口运行，加上 `--window` 可显示限定帧数的窗口。

| 雷霆战机 | 古墓寻秦 | 三国情仇 |
|---|---|---|
| ![雷霆战机](docs/images/00000409.png) | ![古墓寻秦](docs/images/000003e8.png) | ![三国情仇](docs/images/00001b62.png) |

批量测试和单应用无窗口工具均支持 `--keys` 与 `--touch`。使用 `--strict-calls` 可让批量测试在启动失败或来宾调用异常时返回非零退出码。复测时请使用新的存档目录。[按键与拖动测试](docs/Game-Compatibility.md)附有完整命令。

## RetroArch

使用 `cargo build --release -p zmaeeemu-libretro` 构建核心。将核心和 `.info` 安装到 RetroArch 后，选择 ZmaeeEmu 并加载解包后的 `.app`。支持手柄、数字键盘、指针触摸和核心重置。当前没有声音和即时存档。各平台文件命名、安装方式和输入见 [RetroArch 核心](docs/RetroArch-Core.md)。

## 跨平台构建

CI 检查 Windows、Linux、macOS。夜间构建和版本标签共用打包流程，另有 Android、iOS、ARM Linux、webOS、Switch 和 EmulatorJS 核心任务。实际验证范围见[核心说明](docs/RetroArch-Core.md)。

## 开发

- [架构](docs/architecture.md)
- [应用格式](docs/Game-File-Formats.md)
- [贡献与验证](docs/CONTRIBUTING.md)

源码采用 [BSD 3-Clause](LICENSE) 许可。
