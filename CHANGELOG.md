# 更新日志

本项目按 **语义化版本号（`vX.Y.Z`）** 统一管理加速适配层（`accelerator_adapt`）与 Rust 桌面启动器（`ow_launcher_ui`）。

## v2.3.2 — 2027-01-02

### 新增国服电信 BGP 社区服全链路加速适配（`202.189.21.244:13726`）
- **雷神 / UU 与内置 TUN 路由覆盖**：
  - 将国内新服 `202.189.21.244`（山东/北京电信 BGP，实测 ~33 ms / 0% 丢包）写入 `accelerator_adapt/config/servers.json` 与 `OpenWatchAccel.ps1` 国内路由表。
  - `cn` 与 `sh` 两个国内区服现统一覆盖 `202.189.21.244/32`、`150.158.106.142/32` 与 `43.249.194.61/32`，三服探针自动回退（任一在线即可通过验证，且在三座国服间切服无需重建 TUN）；雷神走免费国服 BGP（`2662/4525`），UU 优先匹配山东/北京/华北华东 BGP。
- **自动换服、8 服测速与指南同步**：
  - `OpenWatchAccel.ps1` 与 `ow_launcher_ui/src/backend.rs` 自动将 `202.189.21.244:13726` 映射至 `cn` 区服（支持自动跟随启动器换服与单元测试覆盖）。
  - 「新手与区服」目录及「诊断与测速」并发雷达扩展至 **8 服**，新增 `CN-CT 国服电信 BGP (山东/北京)`；关于页版本号改用 `CARGO_PKG_VERSION` 自动同步。

---

## v2.3.1 — 2027-01-02

### 新增单文件中文安装包（`installer/`）
- 新增基于 Inno Setup 6 的 Windows 安装流水线：`OpenWatchAccel.iss`、`build_installer.ps1`、简体中文语言包、暗黑战术向导配图与安装前免责声明。
- Release 新增 `OpenWatch_一键加速启动器_安装包_v2.3.1.exe`（约 50 MiB，LZMA2 固实压缩），内置启动器、加速桥、便携 Node.js、Mihomo 核心与 7z 解压工具。
- 默认安装到当前用户的 `%LOCALAPPDATA%\OpenWatchAccel`，免 UAC、可自定义目录，创建开始菜单与可选桌面快捷方式，附带标准卸载程序；安装包不含游戏本体、个人配置、日志或节点凭据。

### 游戏本体下载区改版（`ow_launcher_ui/src/main.rs`）
- 「下载与安装」页的游戏本体区域改为直接提供两种下载方式：**磁力链接**（完整 URI 分四行展示，一键复制完整磁力）与 **百度网盘**（分享文件夹 `Overwatch1`，提取码 `wk49`；支持一键复制链接与提取码、单独复制提取码、直接打开百度网盘）。
- 更新页面说明为「选择磁力或网盘下载 → 选入本地压缩包 → 后缀修复、校验、7z 解压 → 自动写入启动器路径与 `--tank_Region=US`」，并移除旧的下载限制说明。
- 同步更新 `README.md`、`docs/QUICKSTART.md` 以及便携包内 `国服开玩指南（先看我）.md`、`小白极速开玩指南.md`、`README_给朋友先看.txt`，写入两种下载方式、提取码与下载后的校验提示。
- 新增 `game_download_links_are_complete` 单元测试，校验页面展示的磁力分段可还原为完整 URI，并校验网盘链接与提取码一致。
- 本版本同时包含尚未发布的 `v2.2.2`（雷神大厅延迟修正、可选启动器更新加速）与 `v2.3.0`（下载与一键安装中心）全部更新。

---

## v2.3.0 — 2027-01-02

### 新增核心功能：下载与一键安装中心（`ow_launcher_ui/src/installer.rs`）
- **全新侧边栏页签「下载与安装」**（支持实时进度角标与可随时中止的后台流式任务），内置 **下载加速通道选择器**（`自动优选（代理 / 雷神 / 国内镜像）` / `仅走本机代理` / `仅走雷神专线 17894` / `直连 / 国内镜像`）。
- **最新版 OpenWatch 启动器一键加速下载 / 更新**：
  - 自动拉取并 Base64 解码官方 `latest.json` 清单，经选定加速通道流式下载带实时百分比进度条；
  - 内置零依赖纯 Rust FIPS 180-4 **SHA-256 强制完整性校验**，校验通过后自动解压至 `OpenWatchLauncher-<version>\` 并置顶选中。
- **缺失运行组件一键补齐**：
  - 实时检测 `Mihomo TUN`、便携 `Node.js`、绿色 `7-Zip`、`leigod-oss-core.exe` 与 `uu-cli.exe` 就绪状态；
  - 支持单点或一键自动补齐 `Mihomo`（`MetaCubeX/mihomo` `windows-amd64-compatible`，无代理时自动尝试国内镜像回退）、便携 `Node.js`（直连阿里官方镜像 `npmmirror.com/mirrors/node` 免代理满速）和官方 600 KB `7zr.exe`。
- **本地 OW1 1.74 游戏包一键安装向导**：
  - 玩家选择本地压缩包后自动核对精确大小（`27,710,552,582` 字节）、一键修复百度网盘 `.baiduyun.p.downloading` 后缀、检测目标目录是否疑似 OW2 防误覆盖、调用 Win32 `GetDiskFreeSpaceExW` 检查至少 `29 GiB` 剩余磁盘空间；
  - 支持纯 Rust 流式 RFC 1321 **MD5 校验**（带进度条）与 `7z -bsp1` 实时进度解压，解压完毕自动定位 `Overwatch\_retail_\Overwatch.exe` 并自动把 `game` 与 `--tank_Region=US` 写入 `%LOCALAPPDATA%\OpenWatch\PlayerClient\settings.json`。
- 补充 4 项纯 Rust 单元测试（SHA-256 / MD5 标准向量、Base64 与进度解析、OW2 路径拦截，全仓共 9/9 通过）。

---

## v2.2.2 — 2027-01-02

### 核心优化与新增功能
- **修正雷神加速下 OpenWatch 启动器延迟虚高（`accelerator_adapt/tools/leigod_lobby_warm.mjs`）**：
  - 定位根因：`OpenWatchLauncher.exe` 的 `jamhandshake.lobbyRoundTrip` 在 `DialContext` 返回后才调用 `time.Now()` 计时，而通用 TUN 会先在 `0.2 ms` 内本地回假 `SYN-ACK`，把雷神 TCP 建连握手（`~65~80 ms`）叠加进了大厅测速窗口，导致游戏内稳 `40+ ms` 但启动器显示 `110~120 ms`。
  - 新增仅作用于 TCP `13724/13726` 的事件驱动预建连桥接（`127.0.0.1:17896 -> 17894`），启动器探测 `13726` 时并发预建 `13724` 隧道并按启动器自身 5 秒刷新节拍提前 `~0.9s` 备连（2.4s 未使用自动销毁停表，零空闲连接；全部对局 UDP `13730` 与语音流量仍直连 `17894` 零额外跳转）；内置 `--selftest` 实测消除 ~85 ms 握手虚高。
  - 同步升级本工具「诊断与测速」7 服雷达（`ow_launcher_ui/src/diag.rs`）：当 `OWAccel` TUN 开启时对当前加速区服直走上游 SOCKS5 实测并标 `加速实测`，避免被 TUN 假 `SYN-ACK` 误报 `1 ms`。
- **新增可选开关「加速启动器更新」（`-WithLauncherUpdate` / `with_launcher_update`）**：
  - 主控台切换为清晰 2×2 开关网格，新增默认关闭、持久化保存的 **「加速启动器更新」** 开关。
  - 自动覆盖官方更新源 `172.234.43.81`（`http://172.234.43.81/openwatch`）及 `%LOCALAPPDATA%\OpenWatch\PlayerClient\synced-servers.json` 动态解析的 `origin` 主机。
  - **多模式智能路由**：外服加速下直接将更新源 TCP `80/443` 纳入雷神/加速专线（免 Clash 也可提速）；国服 BGP 加速下若本机检测到代理端口（如 Clash `7897`）优先走本机代理；直连模式下启动 `OpenWatchLauncher.exe` 自动注入 `HTTP_PROXY`/`HTTPS_PROXY` 环境变量（Go `selfupdate` 走代理下载，游戏连接不受影响）。

---

## v2.2.1 — 2027-01-02

### 体验与透明度改进（UU 底层 UDP 限制显眼提示 & 优先推荐雷神）
- **主控台显眼警示**：将「雷神加速」徽标升级为 **`首选推荐 · TCP+UDP`**，将「UU 加速」标注为红警示 **`仅 TCP · 对局易丢包`**；选中 UU 模式时在主控台立即弹出红色技术阻碍横幅，说明 UU 本机代理仅开放 TCP 且闭源驱动只放行暴雪官服 IP、无法代理对局核心 UDP `13730`，并附带 **「改用雷神（推荐）」** 一键切换按钮。
- **智能诊断规则扩展（`UU_NO_UDP_LIMIT`）**：当处于 UU 加速模式或用户粘贴 UU 丢包报错时，自动给出中文根因解析（解释为何 UU 面板显示 `0%` 丢包但游戏内依然丢包）与一键切换雷神动作，并补齐单元测试。
- **全文档透明同步**：在软件内「新手与区服」页顶部、`README.md`、`docs/QUICKSTART.md`、`accelerator_adapt/README.md` 及便携包指南醒目位置写明 UU 底层技术阻碍并推荐优先使用雷神。

---

## v2.2.0 — 2027-01-02

### 新增特色功能
- **智能中文报错诊断中心（`ow_launcher_ui/src/diag.rs`）**：
  - 侧边栏新增独立 **「诊断与测速」** 页签（带实时异常角标），同时主控台在检测到异常时自动浮现条件诊断横幅，可一键直达修复或忽略。
  - 自动联动解析 `%LOCALAPPDATA%\OpenWatch\PlayerClient\last-login-report.txt`、最新 `installs\*\logs\openwatch-join.log` 与加速桥日志，并支持在输入框手动粘贴任意启动器/加速器报错原文实时分析。
  - 内置 16+ 条常见故障中文规则（`casc:` 路径/残留冲突、`--tank_Region=US` 缺失或误加空格、`signon` 通道被拒、`gameroute` UDP 13730 无响应、非零退出码、完整性校验失败、登录态失效、15s 未建通道、`LEIGOD_*`、`UU_NOT_RUNNING`、战网/Clash TUN 冲突等），附带 **一键修复按钮**（补全参数 / 强清残留 `Overwatch.exe` / 停加速 / 跳转设置 / 并发测速）。
  - 新增 **「复制脱敏报告」**，一键打包环境状态、最近对局遥测、诊断结论与最近日志，并自动脱敏抹去 `%USERPROFILE%`、`%USERNAME%` 与 `Saved login for ...` 账号名。
- **实时网络雷达 & 全区服一键测速**：
  - 主控台自动解析并展示最近一次对局的 8 路 UDP 探针最佳延迟与最大丢包胶囊；「诊断与测速」页展示完整 `R1..R8` 探针遥测。
  - 内置 7 区服（国服上海/国服济南/新加坡/美西/美东/欧服/大洋洲）原生 Rust 多线程并发 TCP 测速，配备信号强度条、最快推荐标记与一键选用区服按钮。
- **退游防忘停雷神守卫**：
  - 主控台新增 **`退游 60s 自动停雷神`** 持久化开关（默认开启，保存到 `openwatch_launcher_config.json`）。
  - 监测到 `Overwatch.exe` 退出且内置加速 TUN 仍在运行时，自动触发 60 秒安全倒计时横幅（重新进游戏自动取消，或随时点「取消（还要打）」/「立即停止」），倒计时归零自动执行停止加速并暂停雷神云端计时。

### 测试与打包质量
- 为 `src/diag.rs` 补充 Rust 单元测试，覆盖常见报错规则识别与脱敏报告隐私清洗。
- 修复便携包打包脚本确保完整包含 `accelerator_adapt/tools/*.mjs` 并启用 `7z -mcu=on` UTF-8 路径编码。

---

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
