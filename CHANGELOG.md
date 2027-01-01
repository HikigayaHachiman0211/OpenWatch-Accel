# 更新日志

本项目按“加速适配层版本（`accelerator_adapt` 工具包 vX.Y.Z）+ 一键启动器版本（2.x）”一起分发。日期为本地实测/整理日期。

## v1.0.19 · 启动器 2.0.0 — 2027-01-01

首个公开整理版本，包含经过多轮迭代的社区服加速适配层与全新一键启动器。

### 加速适配层（`accelerator_adapt` v1.0.19）

- **雷神路径（TCP + UDP）**：读取本机已登录的雷神会话，向官方云端申请短时节点，交由 `leigod-oss-core` v2.5.5 在本地提供 SOCKS5；通过 TCP + UDP 双向探针后才切入 Netch 场景，停止时断开场景并暂停该次官方计时。
- **UU 路径（仅 TCP）**：通过 UU 官方控制端选择“守望先锋国际服 → 亚服 → 新加坡”条目，本地 `127.0.0.1:17895` SOCKS5 桥接到 UU `local_proxy` 授权通道，TLS 1.3 探测后切入 Netch 场景；UU 安装与登录保持原样。
- **Netch 前端**：只追加两个专用节点/场景/模式（`OpenWatch Netch - UU (TCP)`、`OpenWatch Netch - Leigod (TCP+UDP)`），用 Netch 热键切换（`Ctrl+Alt+Shift+F9/F10`）与断开（`Ctrl+Alt+0`），不影响原有订阅和其他场景。
- **内置 Mihomo TUN 前端**：`-Frontend mihomo` 创建仅包含社区服 IP 与端口的 `OWAccel` 虚拟网卡，可选同时分流 OOPZ 代理端口；与 Netch 互斥。
- **脚本接口**：`OpenWatchAccel.ps1 -Action start/stop/status/doctor`，支持 `-Provider uu|leigod|all`、`-Region`、`-WithOopz`、`-NetchRoot`、`-NodeExe`、`-GameExe`、`-OpenGame` 等参数；状态与敏感缓存集中在 `state/`，停止时清理。

### 一键启动器（`ow_launcher_ui` 2.0.0）

- 基于 `iced 0.14` 的深色桌面控制台，内嵌应用图标，单文件 exe（约 10 MB）。
- “启动台 / 服务器指南 / 设置 / 日志”四页；启动时自动扫描 OpenWatch Launcher、读取其当前区服并映射到加速区。
- 支持雷神加速、UU 加速、直连启动三种模式；自动发现 UU / 雷神安装位置与运行状态，显示 Netch / Mihomo TUN / 游戏进程状态。
- 一键“加速并打开启动器”“仅开启加速”“停止并暂停计时”；后台 PowerShell 任务实时回显日志，忙时防重复点击。
- 启动前检查：管理员权限、OpenWatch 启动器是否存在、Node.js、Netch / Mihomo；战网占用确认、Clash TUN 冲突确认、UU 正被其他游戏占用保护。
- “自动跟随启动器换服”可在检测到启动器切区后自动重启对应加速；可切换“免 Netch · 内置 Mihomo TUN”与 OOPZ 分流。
- “一键补全防黑屏”向 OpenWatch 本地设置补全 `--tank_Region=US`；指南页可一键复制各社区服地址与邀请码。
- 支持 `--self-check <输出文件>` 无界面环境自检与 `--no-elevate` 跳过自提权；外置配置 `openwatch_launcher_config.json` 保存在 exe 同目录。

### 已知边界

- UU 路径的 `local_proxy` 授权通道仅接管 TCP，必要 UDP（如 13730）是否需要额外通路以实际进服/对局为准；需要 UDP 时使用雷神路径。
- 脚本只负责加速链路与启动流程，不代替账号登录，也未验证整局对局体验；延迟与丢包以游戏内显示为准。
- 完整便携包包含第三方组件（Netch、Mihomo、uu-cli、Node.js 等），需遵循各自许可；本仓库不分发这些二进制与游戏本体。

## 更早版本

开发期的内部迭代（v1.0.8 启动器升级、Mihomo TUN 接入、自动换服与防黑屏修复等）未单独归档；其可用成果已并入以上整理版本。
