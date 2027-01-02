# OpenWatch Accel

> [!IMPORTANT]
> **本项目为开源免费项目，仅供学习、技术研究与交流使用。**
>
> 请仅将本项目用于个人学习、网络技术研究等合法用途，勿用于商业盈利、破坏网络秩序或违反你所在地法律法规及服务条款的场景。本项目按“现状”提供，不附带任何明示或暗示的担保；下载、使用或分发本项目及其衍生内容所产生的一切风险与后果均由使用者自行承担。继续阅读或使用即表示你已理解并接受以上说明。

**《守望先锋 1》（OW1 `1.74`）OpenWatch 社区怀旧服一键加速启动器与安装助手**（Windows 10 / 11 x64，零运行库依赖）—— 内置专用 Mihomo TUN（`OWAccel`），直接复用本机已登录的 **雷神加速器** 专线，一站式完成游戏包安装、防黑屏配置、低延迟加速、自动跟随换服与中文报错诊断。

- **立即下载最新版本**：[**前往 Releases 下载页**](https://github.com/HikigayaHachiman0211/OpenWatch-Accel/releases/latest)（当前 **`v2.3.2`**，内置 OpenWatch Launcher `v1.0.25`）
- **新手图文全教程**：[`docs/QUICKSTART.md`](docs/QUICKSTART.md)（含全部 8 个社区服地址与邀请码）
- **项目仓库 / 作者**：[OpenWatch-Accel](https://github.com/HikigayaHachiman0211/OpenWatch-Accel) · [@HikigayaHachiman0211](https://github.com/HikigayaHachiman0211)

---

## 3 分钟极速上手（新手直接照做）

### 第 1 步：下载并安装本工具

前往 [**最新 Release 页面**](https://github.com/HikigayaHachiman0211/OpenWatch-Accel/releases/latest)，按需二选一（**均已包含全部加速核心、便携 Node.js、Mihomo、7z 解压工具与最新 OpenWatch 启动器，无需安装任何额外运行库**）：

| 下载文件 | 推荐人群 | 用法 |
| --- | --- | --- |
| [**`OpenWatch-Accel-v2.3.2-setup.exe`**](https://github.com/HikigayaHachiman0211/OpenWatch-Accel/releases/download/v2.3.2/OpenWatch-Accel-v2.3.2-setup.exe)（约 50 MB） | **绝大多数玩家（强烈推荐）** | 双击按中文向导一路「下一步」安装（默认 `%LOCALAPPDATA%\OpenWatchAccel`，免管理员安装、自动建桌面快捷方式、支持干净卸载） |
| [**`OpenWatch-Accel-v2.3.2-win-x64-portable.zip`**](https://github.com/HikigayaHachiman0211/OpenWatch-Accel/releases/download/v2.3.2/OpenWatch-Accel-v2.3.2-win-x64-portable.zip)（约 68 MB） | 免安装绿色版玩家 | 解压到独立目录（**不要在压缩包预览中直接双击**），运行 `OpenWatch_一键启动器.exe` |

> 安装包未购买商业代码签名，若 Windows Defender SmartScreen 提示“未知发布者”，可点击「更多信息 → 仍要运行」，并在运行前对照 `SHA256SUMS.txt` 校验文件哈希。

### 第 2 步：准备 OW1 `1.74` 游戏本体（约 25.8 GB，与 OW2 分开放）

任选以下任一方式下载（打开工具左侧 **「下载与安装」** 页也可一键复制链接或打开网盘）：

- **方式一 · 百度网盘**（分享文件夹 `Overwatch1`，提取码 **`wk49`**）：  
  <https://pan.baidu.com/s/1ju2f4l9CzIViwl-ExUzAgA?pwd=wk49>
- **方式二 · 磁力链接**（可用迅雷、qBittorrent 或百度网盘「离线下载」）：
  ```text
  magnet:?xt=urn:btih:439c904fc7283b4f0e8cde3ad76dbbcb648798b9&dn=overwatch.-multi.-1.74.0.0.104319-dev-hackers.-7z&xl=27732738048&tr=http%3A%2F%2Fbt1.archive.org%3A6969%2Fannounce&tr=http%3A%2F%2Fbt2.archive.org%3A6969%2Fannounce&ws=
  ```

下载完成后（哪怕网盘后缀还带着 `.baiduyun.p.downloading`），直接打开本工具左侧 **「下载与安装」** → 选入本地压缩包和独立解压目录（切勿覆盖守望先锋 2）→ 点 **「一键 7z 解压并自动配置启动器」**，自动完成后缀修复、空间检查、带进度解压，并自动写入 `Overwatch\_retail_\Overwatch.exe` 与防黑屏参数 `--tank_Region=US`。

### 第 3 步：一键加速开玩

1. **彻底退出暴雪战网**（检查电脑右下角系统托盘）；若开启了 Clash Verge 等代理软件的 **TUN 模式**，请先关闭。
2. 打开桌面的 **「OpenWatch 一键加速启动器」**（首次运行确认免责声明）。
3. **选择加速模式与区服**：
   - **玩国服（电信 BGP `202.189.21.244` / 上海 `150.158.106.142` / 济南 `43.249.194.61`）**：日常可选 **直连启动**；跨网晚高峰抖动时选 **雷神加速**（免费国服 BGP，三服共用国内路由无感切换）。
   - **玩新加坡 / 美服 / 欧服 / 澳服**：**强烈推荐选「雷神加速（TCP + UDP）」**，点 **「加速并打开启动器」** → 在 OpenWatch 中用**全新独立密码**（勿填战网密码）注册登录并点 `Play` 开玩！
4. **防忘停雷神**：默认开启 **「退游 60s 自动停雷神」**，退出游戏后自动倒计时停止加速并暂停雷神计时；也可手动点击 **「停止并暂停计时」**。

---

## 加速器选择必看（为什么强烈推荐雷神？）

> [!WARNING]
> **网易 UU 存在底层技术阻碍，对局极易丢包 —— 强烈推荐优先使用「雷神加速器」**
>
> OpenWatch 登录与大厅走 TCP（`13726`），但**真正决定对局手感、子弹命中与丢包率的核心战斗流量全走 UDP `13730`**。
> - **雷神加速器（首选推荐 · 唯一完整 TCP + UDP）**：通过 `leigod-oss-core` 提供完整 SOCKS5 TCP + UDP 隧道，内置 Mihomo TUN 可将整个社区服 `/32` 全流量送入专线，实测 **0% 丢包**，支持国服免费 BGP 与退游 60s 自动暂停计时。
> - **网易 UU 加速器（受限备选 · 仅 TCP）**：UU 本机代理（`127.0.0.1:1111`）仅开放 TCP，且闭源驱动白名单只放行暴雪官方服 IP，在不破解驱动的前提下无法代理社区服对局 UDP `13730`——开启 UU 后**只有大厅走了 UU，对局 UDP 全程仍在裸连公网**（UU 界面显示的 `0%` 丢包仅为暴雪官服探针，并非社区服）。因此 UU 仅保留作登录备选。

| 模式 | 传输层 | 适用场景 | 说明 |
| --- | --- | --- | --- |
| **雷神加速**（**强烈推荐**） | **TCP + UDP** | 全外服 + 国服晚高峰防丢包 | 复用本机已登录雷神会话，唯一完整加速对局 UDP `13730`；内置大厅 `13724` 预建连优化消除启动器延迟虚高；退游 60s 自动暂停计时 |
| **直连启动** | 无代理 | 国服上海（~27 ms）/ 济南（~43 ms） | 零代理延迟、适合国内宽带直连或排障对照 |
| **UU 加速**（受限备选） | **仅 TCP（无 UDP）** | 临时登录备选 | 对局 UDP `13730` 无法代理易丢包；绝不强拉游戏，点 `Play` 后 1.5s 内自动追踪接管 |

---

## 核心功能亮点

- **全内置零依赖（Rust + `iced 0.14` 原生桌面控制台）**：彻底移除 Netch 等第三方代理前端，静态链接零 VC++ 运行库依赖；内嵌专属图标与七标签导航（**加速与启动 / 诊断与测速 / 下载与安装 / 新手与区服 / 路径与环境 / 运行日志 / 关于项目**）。
- **下载与一键安装中心**：内置 OW1 `1.74` 磁力/百度网盘获取入口、本地游戏压缩包一键修复 `.baiduyun.p.downloading` 后缀 + 校验 + 7z 进度解压 + 自动写防黑屏参数、最新版 OpenWatch 启动器多通道加速下载（含纯 Rust SHA-256 强制校验）与缺失运行组件一键补齐。
- **智能中文报错诊断 & 8 服并发测速雷达**：自动联动读取 OpenWatch 启动器报告、对局 8 路 UDP 探针日志与加速桥日志，覆盖 16+ 条常见故障中文解析与一键修复，支持一键复制自动脱敏的求助报告；内置 8 区服并发测速（TUN 开启时直走上游 SOCKS5 实测，避免假握手 `1 ms` 误报）。
- **大厅延迟修正 & 自动换服 & 更新加速**：内置事件驱动 `13724/13726` 预建连桥接（`leigod_lobby_warm.mjs`），解决通用 TUN 假 `SYN-ACK` 导致启动器延迟虚高的问题；每 4 秒同步 OpenWatch 选服自动切换节点（对局中防断线保护）；可选 **「加速启动器更新」** 开关加速拉取 `http://172.234.43.81/openwatch`。

---

## 开发者与进阶使用

<details>
<summary><b>展开查看：目录结构、从源码构建、生成单文件安装包与命令行调用</b></summary>

### 目录结构

```text
OpenWatch-Accel/
├─ ow_launcher_ui/                 # 一键启动器源码（Rust / iced 0.14）
│  ├─ src/main.rs                  # 主界面、免责弹窗、诊断/测速/安装/关于页、退游守卫与 --self-check
│  ├─ src/diag.rs                  # 中文报错诊断引擎、8 路对局遥测、7 服并发测速与脱敏求助报告
│  ├─ src/installer.rs             # 下载与一键安装中心（纯 Rust SHA-256/MD5、多通道下载、7z 向导）
│  ├─ src/backend.rs               # 配置持久化、同级/上级启动器发现、区服映射、脚本调用
│  ├─ src/icons.rs  src/theme.rs   # 内嵌 SVG 图标与暗色战术主题
│  ├─ assets/                      # 应用图标（app_icon.ico / app_icon_256.png）
│  └─ .cargo/config.toml           # MSVC 静态 CRT 链接（零 VC++ 运行库依赖）
├─ accelerator_adapt/              # 加速适配层（PowerShell + Node.js + Python 探针）
│  ├─ scripts/OpenWatchAccel.ps1   # 启停、自检、动态 IP 发现、大厅测速桥与内置 Mihomo TUN 管理
│  ├─ tools/                       # 雷神选线、13724 预建连桥、UU 桥接与 SOCKS5/UDP 探针
│  ├─ config/servers.json          # 社区服 IP 与端口基准清单
│  ├─ bin/README.md                # 第三方二进制来源与校验说明（不入库）
│  └─ README.md                    # 适配层技术说明
├─ installer/                      # Inno Setup 6 单文件中文安装程序脚本、语言包与向导配图
├─ docs/
│  ├─ QUICKSTART.md                # 玩家 3 分钟上手指南（全区服邀请码 & 排障）
│  └─ BUILD.md                     # 从源码构建、组装便携包与编译单文件安装包说明
├─ CHANGELOG.md                    # 版本变更日志
└─ .github/workflows/build-windows.yml
```

### 从源码构建与编译安装包

需要 Windows x64、Rust stable（MSVC）与 Visual Studio Build Tools（C++ 桌面开发）；完整步骤见 [`docs/BUILD.md`](docs/BUILD.md)：

```powershell
# 1. 运行单元测试并编译静态单文件启动器
cargo test --locked --manifest-path ow_launcher_ui\Cargo.toml
cargo build --release --locked --manifest-path ow_launcher_ui\Cargo.toml
.\ow_launcher_ui\target\release\openwatch_oneclick.exe --self-check self-check.txt

# 2. （可选）使用 Inno Setup 6 编译单文件中文安装程序
winget install JRSoftware.InnoSetup
powershell -NoProfile -ExecutionPolicy Bypass -File .\installer\build_installer.ps1 -Version 2.3.2
```

### 命令行单独调用加速脚本

在工具目录以**管理员**身份打开 PowerShell（`doctor` / `status` 支持普通权限只读运行）：

```powershell
$acc = (Resolve-Path '.\accelerator_adapt\scripts\OpenWatchAccel.ps1').Path

powershell -NoProfile -ExecutionPolicy Bypass -File $acc -Action doctor -Region sh
& $acc -Action start -Provider leigod -Region sg      # 雷神加速（TCP + UDP）
& $acc -Action start -Provider leigod -Region sh      # 国服上海（免费国服 BGP）
& $acc -Action start -Provider uu -Region sh          # UU 加速（仅 TCP）
& $acc -Action status
& $acc -Action stop -Provider all                     # 停止加速并暂停雷神计时
```

### 提交前本地校验

1. `cargo test --locked --manifest-path ow_launcher_ui\Cargo.toml` 与 `cargo build --release --locked --manifest-path ow_launcher_ui\Cargo.toml`
2. `node --check accelerator_adapt\tools\*.mjs`、`node accelerator_adapt\tools\leigod_cloud_node.mjs --selftest`、`node accelerator_adapt\tools\leigod_lobby_warm.mjs --selftest`
3. `OpenWatchAccel.ps1` 保持 **UTF-8 with BOM** 且 PowerShell AST 零语法错误，绝不提交 `state/`、`target/`、`bin/*.exe` 或个人配置。

</details>

---

## 隐私边界与第三方许可

- **隐私隔离**：本机配置 `openwatch_launcher_config.json` 与运行态 `accelerator_adapt\state\*` 均已加入 `.gitignore`，停止加速时自动清理短时凭据与日志；**请勿向他人分享 `state/` 目录、个人账号密码或 `saved-login.json`**。
- **许可说明**：本仓库自有源码与文档采用 **MIT** 许可（见 [`LICENSE`](LICENSE)）。与 Blizzard、网易 UU、雷神加速器、OpenWatch Launcher 官方均无隶属关系；安装包与便携包附带的第三方组件（[Mihomo](https://github.com/MetaCubeX/mihomo) GPL-3.0、[Node.js](https://nodejs.org/) MIT、7-Zip、`leigod-oss-core`、`uu-cli`、OpenWatchLauncher）各自遵循其上游许可。
