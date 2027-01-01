# OpenWatch Accel

> [!IMPORTANT]
> **本项目仅供学习、技术研究与交流使用。**
>
> 请仅将本项目用于个人学习、网络技术研究等合法用途，勿用于商业盈利、破坏网络秩序或违反你所在地法律法规及服务条款的场景。本项目按“现状”提供，不附带任何明示或暗示的担保；下载、使用或分发本项目及其衍生内容所产生的一切风险与后果均由使用者自行承担。继续阅读或使用即表示你已理解并接受以上说明。

**OW1 1.74 社区服完整加速桥工具** —— 把网易 UU / 雷神加速器的线路接到 OpenWatch 社区服，并用一个桌面控制台完成加速、加速前后的自检、选服与启动。

适用平台：Windows 10 / 11 x64 · 实测启动器：OpenWatch Launcher v1.0.19 · 启动器版本：2.0.0 · 整理日期：2027-01-01

> 本项目是社区爱好者维护的第三方工具，与 Blizzard、网易 UU、雷神加速器、OpenWatch Launcher 官方均无隶属关系。仓库只包含自有源码与脚本，不包含游戏本体、第三方闭源二进制、账号或任何节点凭据。

## 它能做什么

| 模式 | 上游线路 | 传输层 | 前端 | 说明 |
|---|---|---|---|---|
| **雷神加速**（推荐） | 保持雷神已登录，由适配器向官方接口申请新鲜短时节点（默认新加坡） | **TCP + UDP** | Netch 或内置 Mihomo TUN | 支持国服上海/济南 BGP 与全外服；停止时断开场景并暂停本次官方加速计时 |
| **UU 加速** | 调用本机网易 UU 官方条目“守望先锋国际服 → 亚服 → 新加坡” | **仅 TCP** | Netch 或内置 Mihomo TUN | UU 安装保持原样，不伪造或重复登录；由 UU `local_proxy` 按进程授权 |
| **直连启动** | 无代理 | — | — | 国服直连（上海/济南）或排查网络问题时使用，不发起任何加速 |

两种加速前端（二选一，不要同时开启）：

- **Netch 进程模式（默认，推荐）**：只接管 `Overwatch.exe` / 启动器进程的流量，由 Netch 内置规则和 NAT 处理 TCP / UDP / DNS / ICMP。适配器只向 Netch 追加自己的两个节点、场景与模式，不碰你原有的订阅和节点。
- **内置 Mihomo TUN**：免装 Netch，临时创建只包含 OpenWatch 社区服 IP 与端口的 `OWAccel` 虚拟网卡做端口/IP 分流；可顺带分流 OOPZ 代理端口。控制台里的“免 Netch · 内置 Mihomo TUN”开关对应的就是它。

## 功能亮点

- **一键桌面控制台（Rust + iced 0.14）**：自动发现 OpenWatch 启动器、游戏路径与加速器状态；选择模式与目标区服后一键完成“加速并打开启动器”，实时查看 PowerShell 工作日志，停止时自动暂停雷神计时。
- **自动跟随换服**：读取 OpenWatch 当前选中的社区服，自动切到对应加速区（新加坡/美西/欧洲/大洋洲/韩/日/台/国服等），避免“在加速 A 区却连 B 服”。
- **防呆与自检**：内置环境自检（`doctor`）；启动前检查 OpenWatch 启动器文件、Node.js、Netch/Mihomo、管理员权限；检测战网是否占用、Clash TUN 是否冲突、UU 是否正被其他游戏占用，并给出明确提示。
- **减轻黑屏的小工具**：可读取 OpenWatch 本地设置并补全 `--tank_Region=US` 启动参数，并可从指南页复制各社区服地址与邀请码。
- **脚本可独立使用**：不启动 GUI 也能用 `OpenWatchAccel.ps1 -Action start/stop/status/doctor` 完成全部加速流程，方便排障或集成到自己的快捷方式。

更细的协议、探测与排障说明见 [`accelerator_adapt/README.md`](accelerator_adapt/README.md)。

## 目录结构

```text
OpenWatch-Accel/
├─ ow_launcher_ui/                 # 一键启动器源码（Rust / iced GUI）
│  ├─ src/main.rs                  # 界面、状态轮询、后台任务与 --self-check
│  ├─ src/backend.rs               # 配置、启动器发现、区服映射、脚本调用
│  ├─ src/icons.rs  src/theme.rs   # 内嵌 SVG 图标与配色
│  ├─ assets/                      # 应用图标（PNG / ICO）
│  ├─ Cargo.toml  Cargo.lock  build.rs
│  └─ .cargo/config.toml
├─ accelerator_adapt/              # 加速适配层（PowerShell + Node + Python 工具）
│  ├─ scripts/OpenWatchAccel.ps1   # 启停、状态、自检、Netch 配置、Mihomo 配置
│  ├─ tools/                       # UU 桥接、雷神云端节点、SOCKS5/UDP 探针等
│  ├─ config/servers.json          # 社区服地址与端口
│  ├─ bin/README.md                # 第三方二进制放置、来源与校验说明
│  └─ README.md
├─ docs/BUILD.md                   # 构建、组装完整便携包与发布说明
├─ CHANGELOG.md
├─ .github/workflows/build-windows.yml
├─ LICENSE  .gitignore  README.md
```

`accelerator_adapt/bin/` 与 `accelerator_adapt/runtime/` 中的第三方可执行文件不在仓库里，运行完整加速时按 [`accelerator_adapt/bin/README.md`](accelerator_adapt/bin/README.md) 补齐，或直接使用带完整组件的 Release 便携包。

## 快速开始

### 玩家：使用完整便携包（推荐）

1. 从本仓库 **Releases** 下载完整便携包（内含桌面启动器、`accelerator_adapt` 加速桥与运行所需的第三方组件）并解压到独立目录，不要在压缩包预览窗口里直接运行。
2. 托盘退出战网客户端；如果开着 Clash Verge 等工具的 **TUN 模式**，先关闭它。任意时刻只保留一种加速出口。
3. 双击 `OpenWatch_一键启动器.exe`。完整包会自动请求管理员权限（Netch 进程模式需要），在系统弹窗里选择“是”。
4. 在“启动台”选择加速模式（雷神加速 / UU 加速 / 直连启动）与“目标加速区服”；OpenWatch 启动器通常会自动发现，未发现时点“浏览”选择。需要免 Netch 时打开“免 Netch · 内置 Mihomo TUN”。
5. 点 **“加速并打开启动器”**（或只加速不启动），等日志显示加速已就绪后，在 OpenWatch 启动器里登录并点 Play。结束时点 **“停止并暂停计时”**。

本工具以完整加速桥为核心：上游支持雷神（TCP + UDP）与 UU（仅 TCP），前端支持 Netch 进程模式或内置 Mihomo TUN，按需选择一种上游与一种前端即可。

### 从源码构建启动器

需要 Windows x64、Rust stable（MSVC 工具链）与 Visual Studio Build Tools（C++ 桌面开发）。在仓库根目录：

```powershell
cargo build --release --locked --manifest-path ow_launcher_ui\Cargo.toml
.\ow_launcher_ui\target\release\openwatch_oneclick.exe --self-check self-check.txt
```

产物 `ow_launcher_ui\target\release\openwatch_oneclick.exe` 改名为 `OpenWatch_一键启动器.exe` 即可与 `accelerator_adapt/` 放在同一目录使用。完整运行时布局、便携包组装与 CI 说明见 [`docs/BUILD.md`](docs/BUILD.md)。

### 只用脚本

在仓库根目录（或把命令里的路径换成你的便携包目录）打开**管理员** PowerShell：

```powershell
$acc = (Resolve-Path '.\accelerator_adapt\scripts\OpenWatchAccel.ps1').Path

# 环境自检
powershell -NoProfile -ExecutionPolicy Bypass -File $acc -Action doctor

# 雷神（TCP + UDP）
& $acc -Action start -Provider leigod

# UU（仅 TCP）配内置 Mihomo 前端
& $acc -Action start -Provider uu -Frontend mihomo

# 查看状态 / 停止并清理
& $acc -Action status
& $acc -Action stop -Provider all
```

脚本默认使用 Netch 前端（`-Frontend netch`）；`-Action doctor` 与 `-Action status` 在普通权限下也能只读查看。

## 配置与本地状态

| 路径 | 内容 | 是否入库 |
|---|---|---|
| `<工具根目录>\openwatch_launcher_config.json` | 启动器在“设置”页保存的本机路径（启动器、游戏、UU/雷神目录等） | 否，已忽略 |
| `accelerator_adapt\state\active-accel.json`、`leigod-node.json`、`uu-region.txt` | 当前加速状态、短时节点缓存、所选区服；停止时敏感缓存会清除 | 否，已忽略 |
| `accelerator_adapt\state\*.log` | 加速运行日志、雷神 OSS 日志、GUI 读取的工作日志 | 否，已忽略 |
| `accelerator_adapt\bin\`、`accelerator_adapt\runtime\` | 第三方二进制与 Node 运行时 | 否，已忽略 |

`state` 里可能出现临时节点凭据或运行日志，**不要上传、提交或发给别人**；反馈问题时只贴脱敏后的日志片段。

## 常见问题

- **提示“游戏通道被拒”或一直连不上**：先 `stop -Provider all`，确认 Netch 已断开、Clash TUN 已关，再只选一种加速方式重新开始；不要在多个代理/加速路径之间反复登录。
- **UU 模式下进入对局异常**：UU `local_proxy` 这条授权路径只接管 TCP，必要 UDP（如 13730）是否需要额外通路以实测为准；对 UDP 有要求时用雷神模式。
- **提示找不到 Node.js**：安装 Node.js 22+，或设置环境变量 `OPENWATCH_NODE` 指向 `node.exe`，或把便携版 Node 放到 `accelerator_adapt\runtime\node\node.exe`。
- **提示找不到 Netch**：装 Netch 到 `<工具根目录>\Netch`，或用 `-NetchRoot` 指向现有安装；也可以改用“免 Netch · 内置 Mihomo TUN”（需 `bin\mihomo.exe`）。
- **缺少 `accelerator_adapt` 目录或 `bin` 组件**：完整加速桥依赖它们；请确认便携包解压完整、启动器与 `accelerator_adapt` 位于同一级目录，并按 [`accelerator_adapt/bin/README.md`](accelerator_adapt/bin/README.md) 补齐对应二进制。
- **社区服地址或邀请码过期**：以 OpenWatch 官方最新信息为准，欢迎提 PR 更新 `config/servers.json` 与 `backend.rs` 中的内置列表。

## 第三方组件与许可

本仓库自有代码（`ow_launcher_ui/`、`accelerator_adapt/scripts/`、`accelerator_adapt/tools/`、文档）采用 **MIT** 许可，见 [`LICENSE`](LICENSE)。

第三方组件（从源码运行时需按 [`accelerator_adapt/bin/README.md`](accelerator_adapt/bin/README.md) 自行提供；Release 完整便携包已内置）：

| 组件 | 用途 | 许可 / 说明 |
|---|---|---|
| 网易 UU 加速器及其 `uu-cli.exe` | UU 路径的官方加速控制端 | 闭源，取自用户本机已安装的 UU 客户端，本仓库不分发 |
| 雷神加速器 + `leigod-oss-core.exe` v2.5.5 | 雷神路径的本地 SOCKS5（TCP + UDP）桥接 | 开源核心，本项目原样使用、未修改；请遵循其上游许可 |
| [Mihomo](https://github.com/MetaCubeX/mihomo) | 内置 TUN 前端（`-Frontend mihomo`） | GPL-3.0 |
| [Netch](https://github.com/netchx/netch) | 默认进程模式前端 | GPL-3.0（副本自带 `licenses/`） |
| Node.js 22+ | 运行 `accelerator_adapt/tools/*.mjs` | MIT |
| Python 3.10+ | 运行雷神探测脚本 | PSF License |
| Rust crates（iced、rfd、winresource 等） | 构建 GUI | 见 `ow_launcher_ui/Cargo.lock` 对应 crate 的许可 |
| OpenWatch Launcher / 游戏客户端 | 登录、选服与进入游戏 | 单独获取，遵循其各自许可；本仓库不分发游戏本体 |

如果你在 Release 附件里附带包含 Netch、Mihomo 的完整便携包，请随包保留相应许可证文本与上游源码获取方式。

## 参与贡献

- 欢迎提交 Issue / PR：区服与邀请码更新、新的可靠 UU 区服条目、脚本兼容性修复、文档改进。
- 提交前请不要带上 `state/`、`target/`、任何 `bin/*.exe`、个人路径配置或日志原文；附日志时先脱敏。
- 改动 Rust 代码后请确保 `cargo build --release --locked --manifest-path ow_launcher_ui\Cargo.toml` 通过；改动脚本后跑一遍 `node --check` 与 PowerShell 语法检查（CI 也会执行）。
