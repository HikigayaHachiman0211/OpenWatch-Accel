# OpenWatch Accel

> [!IMPORTANT]
> **本项目为开源免费项目，仅供学习、技术研究与交流使用。**
>
> 请仅将本项目用于个人学习、网络技术研究等合法用途，勿用于商业盈利、破坏网络秩序或违反你所在地法律法规及服务条款的场景。本项目按“现状”提供，不附带任何明示或暗示的担保；下载、使用或分发本项目及其衍生内容所产生的一切风险与后果均由使用者自行承担。继续阅读或使用即表示你已理解并接受以上说明。

**OW1 1.74 社区服桌面加速桥与一键启动器** —— 将本机已登录的 **雷神加速器 / 网易 UU 加速器** 线路桥接到 **内置 Mihomo TUN（`OWAccel`）**，通过纯 Rust 原生桌面控制台完成选服、加速、自动换服、防黑屏修复与环境自检。

- **仓库地址**：https://github.com/HikigayaHachiman0211/OpenWatch-Accel
- **作者主页**：https://github.com/HikigayaHachiman0211
- **适用平台**：Windows 10 / 11 x64（静态链接零 VC++ 运行库依赖）
- **当前版本**：`v2.3.1`（实测 OpenWatch Launcher `v1.0.25`）· 更新日期：2027-01-02

> 本项目为社区爱好者维护的第三方开源工具，与 Blizzard、网易 UU、雷神加速器、OpenWatch Launcher 官方均无隶属关系。仓库仅包含自有源码与文档；OW1 游戏客户端可通过下文的磁力链接或百度网盘获取，个人账号与节点凭据不入库。

---

## 核心特性

> [!WARNING]
> **加速器选择必看：强烈推荐优先使用「雷神加速器」（UU 丢包技术阻碍说明）**
>
> OpenWatch 登录与大厅走 TCP（`13726`），但**真正决定对局手感、子弹命中与不丢包的核心战斗流量全走 UDP `13730`**。
> - **雷神加速器（首选推荐 · 唯一完整 TCP + UDP）**：通过 `leigod-oss-core` 提供标准 SOCKS5 TCP + UDP 通道，内置 Mihomo TUN 可将整个社区服 `/32` 全流量送入专线，实测稳定 **0% 丢包**，并支持国服免费 BGP 线路与退游 60 秒自动暂停计时。
> - **网易 UU 加速器（存在底层技术阻碍 · 对局易丢包）**：UU 客户端进程模式开放的本机 `local_proxy`（`127.0.0.1:1111`）**仅开放 TCP 转发接口**，且 UU 闭源驱动（WFP/LSP）的 UDP 规则白名单**仅放行暴雪官方服务器 IP**。在不破解或篡改 UU 闭源驱动的前提下无法代理第三方社区服的 UDP `13730`——开启 UU 后，**只有大厅登录走了 UU，真正对局的 UDP 流量全程在裸连公网**（UU 界面显示的 `0%` 丢包仅为暴雪官服探针，并非社区服！），因此跨海或晚高峰极易出现丢包、瞬移、吞技能。UU 仅保留作登录备选，**实际对局请优先使用雷神加速器**（或国内宽带直连国服上海/济南）。

| 加速模式 | 上游通道 | 传输层 | 流量接管 | 说明 |
|---|---|---|---|---|
| **雷神加速**（**强烈推荐**） | 读取本机已登录雷神会话，向官方云端申请短时新鲜节点 | **TCP + UDP** | 内置 Mihomo TUN（`OWAccel`） | **唯一完整加速大厅 TCP + 对局 UDP 13730（防丢包核心）**；支持国服上海/济南免费 BGP 与新加坡/日/韩/港台/北美/欧洲/大洋洲；停止或退游 60s 自动暂停云端计时 |
| **UU 加速**（受限备选） | 调用本机网易 UU 官方条目（国服/国际服全区服自动切换） | **仅 TCP（无 UDP）** | 内置 Mihomo TUN（`OWAccel`） | 受 UU 闭源驱动白名单限制，**无法加速对局 UDP 13730（对局实际直连公网易丢包）**；仅作登录备选，绝不强拉游戏 |
| **直连启动** | 无代理 | — | — | 国服上海（~27 ms）/ 济南（~43 ms）直连或排障时首选 |

### 亮点一览

- **纯内置 Mihomo TUN（零第三方代理前端）**：自 `v2.1.0` 起彻底移除 Netch 依赖，启动时自动创建仅路由社区服 `/32` IP 的独立虚拟网卡 `OWAccel`，不影响其他软件流量，按需支持顺带分流 OOPZ 代理端口（默认关闭）。
- **现代战术风桌面控制台（Rust + `iced 0.14`）**：
  - 左侧七标签导航：**加速与启动 / 诊断与测速 / 下载与安装 / 新手与区服 / 路径与环境 / 运行日志 / 关于项目**，内置专属应用图标与 Windows 11 原生文件/目录选择框（`rfd`）。
  - **首次启动免责声明弹窗** + **全界面顶部常驻开源免费横幅**，关于页内置 GitHub 主页与项目仓库直达入口。
- **下载与一键安装中心（`v2.3.0` 新增）**：
  - **OW1 1.74 游戏本体双通道下载（`v2.3.1` 新增）**：「下载与安装」页直接提供 **磁力链接** 与 **百度网盘（提取码 `wk49`）** 两种获取方式，支持一键复制完整磁力链接、复制网盘分享链接与提取码、单独复制提取码，以及直接打开百度网盘。
  - **最新版 OpenWatch 启动器一键加速下载/更新**：自动解析官方 `latest.json`（`http://172.234.43.81/openwatch/latest.json`），支持在 **自动优选 / 本机代理 / 雷神专线（`17894`） / 直连或国内镜像** 间自由切换，实时进度条 + 内置纯 Rust **SHA-256 强制校验** + 自动解压就位。
  - **缺失运行组件一键补齐**：针对从 GitHub Releases 仅下载单文件 EXE 的玩家，内置一键拉取官方 `Mihomo TUN`（支持代理/雷神/国内镜像回退）、阿里官方镜像 `npmmirror` 便携 `Node.js` 与官方 600 KB 绿色 `7zr.exe`。
  - **本地 OW1 1.74 游戏包一键安装向导**：通过磁力链接或百度网盘下载 `.7z`（支持未改名 `.baiduyun.p.downloading`）后选中本地压缩包，自动核对大小、一键修复网盘后缀、防误覆盖 OW2 校验、检查 29 GiB 剩余空间、可选流式 MD5 校验，并调用 7z 带进度条解压后自动将 `Overwatch\_retail_\Overwatch.exe` 与 `--tank_Region=US` 写入 OpenWatch 启动器。
- **智能中文报错诊断中心（`v2.2.0` 新增）**：
  - 自动联动解析 `%LOCALAPPDATA%\OpenWatch\PlayerClient\last-login-report.txt`、最新 `openwatch-join.log` 与本工具运行日志，并支持手动粘贴任意英文报错原文。
  - 内置 16+ 条真实社区服/加速器中文诊断规则（`casc:`、`--tank_Region` 缺失/错写、`signon` 通道被拒、`gameroute` UDP 无响应、非零退出码、完整性校验失败、`LEIGOD_*`、`UU_NOT_RUNNING` 等），附带 **一键修复按钮**（一键补全防黑屏参数、强制清理残留 `Overwatch.exe`、一键停加速等）与 **一键复制脱敏求助报告**（自动抹去 Windows 用户名、路径与登录账号）。
- **实时网络雷达 & 7 服并发测速（`v2.2.0` 新增）**：
  - 主控台直接展示最近对局 8 路 UDP 探针的最佳延迟与最大丢包胶囊；「诊断与测速」页内置 **7 区服原生并发 TCP 测速**，带信号强度进度条、最快推荐徽标与一键切换目标区服。
- **退游防忘停雷神守卫（`v2.2.0` 新增）**：
  - 监测到 `Overwatch.exe` 从运行转为退出且加速 TUN 仍开启时，默认启动 **60 秒安全倒计时横幅**（重启游戏自动取消，也可随时点「取消」或「立即停止」），归零后自动停止加速并暂停雷神云端计时，防止后台漏扣时长。
- **启动器大厅测速修正 & 可选更新加速（`v2.2.2` 新增）**：
  - 新增事件驱动 `13724/13726` 大厅预建连桥接（`leigod_lobby_warm.mjs`），消除通用 TUN 提前本地回假 `SYN-ACK` 导致雷神握手被叠加进启动器 `lobbyRoundTrip` 计时的 2~2.5 倍延迟虚高（实测约降 80~95 ms，让启动器大厅延迟与游戏内 `~45 ms` 保持一致；全部对局 UDP `13730` 零额外跳转、空闲自动停表零冗余连接）；本工具 7 服测速雷达同步支持 TUN 激活时直走上游 SOCKS5 实测（避免被假 `SYN-ACK` 误报 `1 ms`）。
  - 主控台新增可选开关 **「加速启动器更新」**（默认关闭，持久化保存）：开启后自动加速官方更新源 `http://172.234.43.81/openwatch`（及 `synced-servers.json` 动态更新源），海外加速模式直走雷神专线、国服 BGP 或直连模式下自动智能借用本机代理端口（仅加速更新下载，不干扰游戏路由）。
- **全区服覆盖与自动跟随换服**：
  - 支持 **国服上海（腾讯云 `150.158.106.142`）**、**国服济南（`43.249.194.61`）**、新加坡、日服、韩服、港台、美西洛杉矶、美东 Glorp、欧服法兰克福 1/2、大洋洲。
  - 每 4 秒读取 OpenWatch 启动器当前选中区服并自动同步切换加速节点（游戏运行中触发换服保护，绝不中途断线）。
  - 支持自动扫描**同目录与上级目录**的官方启动器及游戏本体，加速工具可独立放子目录不与游戏文件混放。
- **防黑屏与智能自检**：一键补全 `--tank_Region=US`、内置多目标国内/海外探针自动回退、启动前自动排查战网占用、Clash TUN 冲突与 UU 他游占用。

---

## 目录结构

```text
OpenWatch-Accel/
├─ ow_launcher_ui/                 # 一键启动器源码（Rust / iced 0.14）
│  ├─ src/main.rs                  # 主界面、首次免责弹窗、诊断/测速/关于页、退游守卫与 --self-check
│  ├─ src/diag.rs                  # 智能中文报错诊断引擎、8 路对局遥测、7 服并发测速与脱敏求助报告
│  ├─ src/installer.rs             # 下载与一键安装中心（纯 Rust SHA-256/MD5、多通道加速下载、7z 安装向导）
│  ├─ src/backend.rs               # 配置持久化、同级/上级启动器发现、区服映射、脚本调用
│  ├─ src/icons.rs  src/theme.rs   # 内嵌 Lucide 风格 SVG 图标与暗色战术主题
│  ├─ assets/                      # 专属应用图标（app_icon.ico / app_icon_256.png）
│  ├─ Cargo.toml  Cargo.lock  build.rs
│  └─ .cargo/config.toml           # MSVC 静态 CRT 链接（零 VC++ 运行库依赖）
├─ accelerator_adapt/              # 加速适配层（PowerShell + Node.js + Python 探针）
│  ├─ scripts/OpenWatchAccel.ps1   # 启停、状态、自检、动态发现与内置 Mihomo TUN 管理
│  ├─ tools/                       # UU 桥接、雷神云端选线、SOCKS5/UDP 探针等
│  ├─ config/servers.json          # 社区服 IP 与端口清单
│  ├─ bin/README.md                # 第三方二进制放置、来源与校验说明
│  └─ README.md                    # 适配层技术说明与排障手册
├─ installer/                      # Inno Setup 6 单文件中文安装程序脚本、语言包与向导配图
├─ docs/
│  ├─ QUICKSTART.md                # 玩家 3 分钟上手指南（国服 & 外服通用）
│  └─ BUILD.md                     # 从源码构建、便携包组装与 CI 发布说明
├─ CHANGELOG.md                    # 版本变更日志
├─ .github/workflows/build-windows.yml
├─ LICENSE  .gitignore  README.md
```

> `accelerator_adapt/bin/` 与 `accelerator_adapt/runtime/` 内的第三方二进制不入库，从源码运行时请按 [`accelerator_adapt/bin/README.md`](accelerator_adapt/bin/README.md) 补齐，或直接下载 Releases 中的单文件安装包 / 完整便携包。

---

## 快速开始

### 游戏本体下载（OW1 1.74，约 25.8 GB）

任选以下一种方式获取 `1.74.0.0.104319` 客户端（工具左侧 **「下载与安装」** 页也提供相同入口，可一键复制或打开）：

**方式一：磁力链接**

```text
magnet:?xt=urn:btih:439c904fc7283b4f0e8cde3ad76dbbcb648798b9&dn=overwatch.-multi.-1.74.0.0.104319-dev-hackers.-7z&xl=27732738048&tr=http%3A%2F%2Fbt1.archive.org%3A6969%2Fannounce&tr=http%3A%2F%2Fbt2.archive.org%3A6969%2Fannounce&ws=
```

复制完整磁力后，可使用迅雷、qBittorrent 等 BT 客户端下载，或粘贴到支持磁力离线下载的网盘。

**方式二：百度网盘**（分享文件夹 `Overwatch1`）

- 链接：<https://pan.baidu.com/s/1ju2f4l9CzIViwl-ExUzAgA?pwd=wk49>
- 提取码：`wk49`

下载完成后解压到独立目录（例如 `D:\Overwatch1\OverwatchClient\`），确认存在 `OverwatchClient\Overwatch\_retail_\Overwatch.exe`。详细步骤与校验参考见 [`docs/QUICKSTART.md`](docs/QUICKSTART.md)。

### 玩家使用（推荐）

完整图文与排障步骤见 [`docs/QUICKSTART.md`](docs/QUICKSTART.md)，极速流程如下：

1. 从 **Releases** 选择分发方式：
   - **推荐新手：单文件安装包** `OpenWatch_一键加速启动器_安装包_v2.3.1.exe`，双击按向导安装（默认 `%LOCALAPPDATA%\OpenWatchAccel`，免 UAC、支持自定义目录、可选桌面快捷方式，可从开始菜单卸载）。
   - **免安装便携版：** 下载完整便携包并解压到独立目录，不要在压缩包预览中直接运行。
2. 托盘彻底退出暴雪战网；若开启了 Clash Verge 等代理软件的 **TUN 模式**，请先关闭。
3. 从桌面 / 开始菜单快捷方式或解压目录双击 `OpenWatch_一键启动器.exe`（完整版自动请求管理员权限以创建 `OWAccel` 虚拟网卡；仅保留单文件 exe 时以用户态运行），首次打开确认免责声明。
4. 选择加速路径（雷神 / UU / 直连）和区服，点击 **「加速并打开启动器」**，在 OpenWatch 启动器内登录并点击 `Play`。
5. 结束游戏后点击 **「停止并暂停计时」**，自动清理虚拟网卡并暂停雷神计时。

### 从源码构建

需要 Windows x64、Rust stable（MSVC）与 Visual Studio Build Tools（C++ 桌面开发）：

```powershell
cargo build --release --locked --manifest-path ow_launcher_ui\Cargo.toml
.\ow_launcher_ui\target\release\openwatch_oneclick.exe --self-check self-check.txt
```

将产物 `openwatch_oneclick.exe` 改名为 `OpenWatch_一键启动器.exe` 与 `accelerator_adapt/` 放于同目录即可。详见 [`docs/BUILD.md`](docs/BUILD.md)。

### 命令行单独调用脚本

在工具目录以**管理员**身份打开 PowerShell：

```powershell
$acc = (Resolve-Path '.\accelerator_adapt\scripts\OpenWatchAccel.ps1').Path

# 环境自检（普通权限也可运行）
powershell -NoProfile -ExecutionPolicy Bypass -File $acc -Action doctor -Region sh

# 雷神加速（TCP + UDP）—— 示例：国服上海 / 新加坡 / 北美
& $acc -Action start -Provider leigod -Region sh
& $acc -Action start -Provider leigod -Region sg
& $acc -Action start -Provider leigod -Region na

# UU 加速（仅 TCP，自动追踪 Overwatch.exe）
& $acc -Action start -Provider uu -Region sh

# 查看状态 / 停止并暂停计时
& $acc -Action status
& $acc -Action stop -Provider all
```

---

## 本地配置与隐私边界

| 路径 | 用途 | 是否入库 |
|---|---|---|
| `<工具根目录>\openwatch_launcher_config.json` | 路径设置、首次免责声明确认标记与退游自动停雷神开关 | 否（`.gitignore` 已忽略） |
| `accelerator_adapt\state\*` | 运行 PID、短时节点缓存、`mihomo.openwatch.yaml` 与日志；停止时自动清理敏感文件 | 否（`.gitignore` 已忽略） |
| `accelerator_adapt\bin\`、`runtime\` | 第三方二进制与便携 Node.js | 否（`.gitignore` 已忽略） |

**请勿提交或向他人分享 `state/` 目录、个人日志、账号密码或 `saved-login.json`。**

---

## 第三方组件与许可

本仓库自有代码（`ow_launcher_ui/`、`accelerator_adapt/scripts/`、`accelerator_adapt/tools/`、`docs/`）采用 **MIT** 许可，见 [`LICENSE`](LICENSE)。

| 组件 | 用途 | 许可 / 说明 |
|---|---|---|
| 网易 UU 加速器及 `uu-cli.exe` | UU 官方加速控制端 | 闭源，取自用户本机已安装的 UU 客户端，本仓库不分发 |
| 雷神加速器 + `leigod-oss-core.exe` v2.5.5 | 雷神本地 SOCKS5（TCP + UDP）桥接核心 | 原样使用、未修改；遵循其上游开源许可 |
| [Mihomo](https://github.com/MetaCubeX/mihomo) | 内置专用 TUN 核心（`OWAccel`） | GPL-3.0 |
| Node.js 22+ | 运行 `accelerator_adapt/tools/*.mjs` | MIT |
| Python 3.10+（可选） | 仅 SDK 内存兜底与可选探针（脚本已内置纯 PowerShell 探针） | PSF License |
| Rust crates（`iced 0.14`、`rfd 0.18`、`winresource` 等） | 构建静态单文件桌面 GUI | 见 `ow_launcher_ui/Cargo.lock` |
| OpenWatch Launcher / OW1 客户端 | 登录与运行游戏 | 遵循其各自许可；游戏本体可通过上文磁力链接或百度网盘获取 |

---

## 参与贡献

- 欢迎提 Issue / PR 更新新社区服节点、优化选线或修复兼容性问题。
- 提交前请确保未夹带 `state/`、`target/`、`bin/*.exe` 或个人配置，并通过以下本地校验：
  1. `cargo test --locked --manifest-path ow_launcher_ui\Cargo.toml` 与 `cargo build --release --locked --manifest-path ow_launcher_ui\Cargo.toml`
  2. `node --check accelerator_adapt\tools\*.mjs` 与 `node accelerator_adapt\tools\leigod_cloud_node.mjs --selftest`
  3. `OpenWatchAccel.ps1` 保持 **UTF-8 with BOM** 且 PowerShell AST 零语法错误。
