# 更新日志

本项目按 **语义化版本号（`vX.Y.Z`）** 统一管理加速适配层（`accelerator_adapt`）与 Rust 桌面启动器（`ow_launcher_ui`）。

## v2.1.0 — 2027-01-02

### 破坏性变更（精简架构）
- **彻底移除 Netch 前端支持**：删除 `accelerator_adapt/tools/netch_config.mjs`、`-Frontend` / `-NetchRoot` 脚本参数、UI 内的「免 Netch」开关与 Netch 路径设置项；所有加速路径统一使用内置 **Mihomo TUN（`OWAccel`）**，脚本净精简约 370 行。

### 新增功能
- **国服上海（腾讯云 `150.158.106.142`）深度适配**：
  - 雷神（`game_id=2662 / area_id=4525` 免费国服 BGP）新增 `sh` 区服，按玩家所在省份自动映射华南/华东/华北最近 BGP 接入点，并优先命中同云 **腾讯云 BGP**（广东 → `800 广州-BGP-腾讯云`，华东/上海/默认 → `22 上海-BGP-华为云`，华北 → `21 北京-BGP-华为云`）。
  - UU 国服（`57283d26a26c75115d1b0a9c`）新增上海/华东/BGP 区域优先匹配。
  - `sh` 与 `cn` 均同时接管 `150.158.106.142/32` 与 `43.249.194.61/32`，且升级雷神/UU 国内 TCP 探针为多目标自动回退，避免单一国服离线维护时误判失败。
- **首次启动免责声明弹窗与开源声明**：
  - 首次运行强制弹出深色高亮免责声明窗口，点「不同意并退出」直接结束程序，点同意后写入 `openwatch_launcher_config.json`（`disclaimer_accepted: true`），后续不再重复打扰且分享包绝不携带该配置。
  - 软件主视区顶部全局常驻显眼横幅：`本项目为开源免费项目，仅供学习、技术研究与交流使用`。
- **全新「关于项目」页面**：侧边栏新增 `关于项目`，展示专属图标、开源声明、作者 GitHub 主页（`HikigayaHachiman0211`）与项目仓库（`OpenWatch-Accel`）一键打开/复制按钮，以及随时重开免责声明弹窗入口。
- **独立目录友好（上级目录自动发现）**：启动器与加速脚本自动扫描同目录及上级目录的 `OpenWatchLauncher*` 与 `OverwatchClient`，支持将加速工具放进独立子文件夹而无需手动配置路径。

### 文档与工程化
- 全面更新 `README.md`、`docs/BUILD.md`、`accelerator_adapt/README.md`、`accelerator_adapt/bin/README.md`，移除全部过时 Netch 说明。
- 新增 [`docs/QUICKSTART.md`](docs/QUICKSTART.md) 玩家 3 分钟上手指南（涵盖国服上海/济南与全外服）。

---

## v2.0.0（加速桥 v1.0.19）— 2027-01-01

首个公开整理版本：
- 使用 Rust + `iced 0.14` + `rfd 0.18` + `winresource` 重构全新暗色战术桌面启动器，内嵌自定义多分辨率 `.ico` / `.png` 图标，MSVC 静态链接零 VC++ 运行库依赖。
- 实现雷神云端短时节点申请（TCP + UDP）与 UU 全区服自动切区 + 动态追踪 `Overwatch.exe`（绝不自动强拉游戏防黑屏）。
- 实现「自动跟随启动器换服」（带对局中防中断保护）、一键补全 `--tank_Region=US` 防黑屏参数、内置新手区服目录与无界面 `--self-check` 自检模式。
