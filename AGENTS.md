# AGENTS.md

给在本仓库工作的 AI 代理的规则与经验；面向人的说明在 `README.md`，不在这里重复。

## 项目

winsnap 是 Windows 窗口管理器：托盘版 `winsnap.exe`（轻量单文件，Alt+鼠标/键盘）+ GUI 版
`winsnap-gui.exe`（GPUI，窗口总览 / 布局 / 设置）。两者共用 `crates/winsnap-core`，GUI 只做界面。

## 分层规则

- `crates/winsnap-core` 不依赖托盘/UI：`win32`（Win32 封装）、`windows`（枚举与查找）、
  `geometry`（纯几何）、`settings`、`layouts`、`ops`（用例）、`topmost`、`json`。
- 纯计算（矩形换算、区域映射）放 `geometry` / `layouts` 并配 `#[cfg(test)]` 单测；
  需要 HWND 的放 `win32` / `windows` / `ops`。
- 托盘壳（`src/tray.rs`、`main.rs`、`snap.rs` 等）只做交互：钩子、动画、菜单、看门狗。
- 单文件超过 400 行先想拆分，不要继续堆。`src/tray.rs` 已接近上限。

## CLI 输出是外部契约

`--cmd` 的 JSON 字段（`hwnd`、`pid`、`title`、`rect`、`ok`、`count` 等）已被 AI / 脚本消费。
改字段名或语义 → 同步 README 的命令表，并在 commit 里写明不兼容。
新增能力优先扩展 `--cmd`，不要改动既有字段。

## 配置

- `settings.json` 只存与默认值不同的项：新增字段必须 `#[serde(default)]` + `skip_serializing_if`。
- 读取端对缺失/损坏一律回落到默认值（旧版本写下的文件必须还能用）。
- `layouts.json` 只存用户布局；内置预设写在代码里（`layouts::builtin()`）。
- 默认目录 `%APPDATA%\winsnap\`；自定义数据目录记在固定位置的 `paths.json`
  （`winsnap-core::paths`），不要把路径写进注册表。

## 快捷键

- 定义在 `winsnap-core::shortcuts`：设置里存可读字符串（`Alt+T`、`Ctrl+Alt+W`、`` ` ``），
  `Hotkey::parse` 统一归一，`vk_code` 给 GUI 的 RegisterHotKey，托盘用 `rdev_name` 映射 rdev::Key。
- 托盘版在启动时读一次（`src/hotkey_cfg.rs`）；GUI 的显示/隐藏热键也在启动时注册一次。
  改完提示用户「重启对应进程生效」，不要假装热更新。
- 方向键/九宫格/滚轮只做开关键，不做任意重绑；新增可改键时同步 README 与设置页。

## UI 数值来源（硬规则）

- 字号、间距、控件尺寸、颜色、圆角、动效，一律先查 `docs/argus-ui-reference.md`；
  不许凭截图目测或自创 px。该文档来自对 Argus 源码的只读审计，每条带 `文件:行号`。
- 与 Argus 不符时，先改参考文档（写明依据），再改代码；不要在代码里留「看起来差不多」的数值。
- 基准：正文 13、最小常驻 11；强调 500 字重；行高 1.4；标题栏 48；窗口按钮 46×32；
  表格行 30；卡片圆角 8；强调色 #4cc2ff；动效 167/250 ms。

## 不要随手动的行为

- 吸附手感（`SNAP_THRESHOLD = 7` / `SNAP_ESCAPE = 30`）、`windows::find` 的窗口挑选规则、
  单例接管、托盘看门狗：改动会直接改变用户体感，先说明再改。
- Alt 是唯一修饰键；新增快捷键要确认不与常见应用冲突。

## 开发

- 构建：`cargo build` / `cargo build --release`；测试：`cargo test -p winsnap-core`。
- 手工冒烟 `--cmd`：`screen` → `list` → `layout apply`。程序是 Windows GUI 子系统，
  从脚本调用要用重定向拿 stdout（PowerShell：`Start-Process -RedirectStandardOutput`）。
- 发布前同步版本号：根 `Cargo.toml` 与 `crates/winsnap-core/Cargo.toml`；文件属性里的版本资源
  由 `build.rs` 从 `CARGO_PKG_VERSION` 生成，不要手改 `.rc` 或窗口版本号。
- 对外产物命名：`winsnap-v<版本>-tray.exe`（托盘版）、`winsnap-gui-v<版本>.exe`（GUI 版），
  文件名要能一眼看出形态，避免和系统里已安装的版本混淆。

## GUI 版（src-gpui）

- 只依赖 `winsnap-core` 的 `ops` / `settings` / `layouts` / `windows` / `icons`：窗口操作走 `ops::*_hwnd`，
  禁止在 GUI 里直接调 Win32；纯计算继续放 core。
- GUI 自己装全局热键（winsnap-core::hotkeys，rdev）与 Alt+拖拽（winsnap-core::drag，低层鼠标钩子）：Alt+方向键贴边 / Alt+数字定位 / Alt+滚轮缩放 / Alt+T 置顶 / 暂停键 / Alt+拖拽移动并贴边；
  托盘版在跑时 GUI 不再重复装，两者不叠加响应。**不要用「拉起托盘版」来补功能**——GUI 必须能独立工作。
- 设置写回同一份 `settings.json`，不另建配置；布局用 `layouts.json`；数据目录由
  `paths.json` 引导（`winsnap-core::paths`），改目录时复制现有文件、不删旧文件。
- 标题栏的图钉与设置里的「启动时置顶」是同一个开关（`settings.gui_on_top`），
  改完要立刻对 winsnap 自己的窗口生效（`windows::own()` + `ops::set_topmost_hwnd`）。
- 布局画布用相对坐标（`relative(0..1)`），不要写死像素，窗口缩放时区域要跟着变。
- 窗口图标走 `winsnap-core::icons`（core 的 `icons` feature，只有 GUI 打开，托盘版不链接 image）；
  图标按应用名缓存，取不到再回退首字母色块。
- 冒烟：`winsnap-gui.exe --page windows|layouts|settings`；改动 UI 后逐页截图核对。

## 提交

Conventional Commits，首行 ≤72 字符，正文含 `[why]:` 行（本项目惯例）。
