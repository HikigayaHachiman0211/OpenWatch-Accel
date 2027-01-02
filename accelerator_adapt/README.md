# OpenWatch 社区服 · 内置 Mihomo TUN 加速适配器

> [!IMPORTANT]
> **本项目为开源免费项目，仅供学习、技术研究与交流使用。** 请勿用于商业盈利、破坏网络秩序或违反你所在地法律法规及服务条款的场景；下载、使用或分发所产生的一切风险与后果均由使用者自行承担。

将本机已登录的 **雷神加速器** 或 **网易 UU 加速器** 线路直接桥接到内置 **Mihomo TUN（`OWAccel`）**，仅接管 OpenWatch 社区服目标 `/32` IP（及可选的 OOPZ 语音分流），无需 Netch 等任何第三方代理前端，不修改任何已安装加速器客户端、服务或订阅。

## 支持路径与区服

> [!WARNING]
> **UU 路径 UDP 技术阻碍说明（强烈推荐优先使用雷神）**：OpenWatch 战斗对局流量走 **UDP `13730`**。网易 UU 本机进程代理（`127.0.0.1:1111`）仅开放 TCP 22 字节 PID 授权头通道，未暴露 UDP 转发接口；同时 UU 闭源驱动（WFP/LSP）仅按暴雪官方服 IP 白名单拦截 UDP，不会接管第三方社区服 IP。在不逆向破解/篡改 UU 闭源驱动的前提下，UU 模式无法承载对局 UDP `13730`（对局 UDP 会落入 `MATCH,OW-DIRECT` 直连公网，极易丢包；UU 客户端面板显示的 0% 丢包仅为官服探针）。**如需稳定低延迟 0% 丢包，请优先使用雷神路径（完整 TCP + UDP）。**

| 路径 | 传输层 | 核心机制 |
| --- | --- | --- |
| **雷神加速（首选推荐）** | **TCP + UDP** | 读取当前登录会话向雷神官方云端申请短时节点 → 经环境变量交由未修改的 `leigod-oss-core v2.5.5` 在 `127.0.0.1:17894` 提供 SOCKS5（TCP CONNECT + UDP ASSOCIATE）→ TCP + UDP 真实双向探针通过后启动内置 Mihomo TUN；停止时自动清理凭据并暂停云端计时。 |
| **UU 加速（受限备选）** | **仅 TCP（无 UDP）** | 调用 `uu-cli.exe` 自动切换国服（`57283d26a26c75115d1b0a9c`）或国际服（`57440eeaa26c7518afd7b881`）对应区服 → 本地 `127.0.0.1:17895` 桥接动态追踪 `Overwatch.exe` PID → 内置 Mihomo TUN 仅转发社区服 TCP 端口；**对局 UDP 13730 直连公网易丢包**。 |

支持 `-Region` 参数：

| Region | 说明 | 雷神线路策略 |
| --- | --- | --- |
| `sh` | 国服上海（腾讯云 `150.158.106.142`） | 免费国服条目（`2662/4525`），按省份就近 BGP + 腾讯云亲和，同路由覆盖电信 BGP `202.189.21.244` 与济南 `43.249.194.61` |
| `cn` | 国服电信 BGP（`202.189.21.244`）与国服济南（`43.249.194.61`） | 免费国服条目（`2662/4525`），按省份就近 BGP，三服探针自动回退且同路由覆盖上海 `150.158.106.142` |
| `sg` | 新加坡（`35.213.172.108`） | 国际服新加坡延迟优先（同延迟优先 `399` BGP） |
| `jp` / `kr` / `tw` | 日服 / 韩服 / 港台服（预置 + 自动读取 `settings.json` 自定义服） | 对应国际服大区延迟优先 |
| `na` | 美西洛杉矶（`172.233.155.136`）+ 美东 Glorp（含分离 UDP 对局 IP `159.195.232.123` 及日志自动发现） | 北美延迟优先 |
| `eu` | 欧服法兰克福 1/2（`35.207.93.2`、`104.111.32.148`） | 欧服延迟优先 |
| `oce` | 大洋洲（`203.84.232.104`） | 澳服延迟优先 |

## 命令行用法

在管理员 PowerShell 中运行（`doctor` 与 `status` 在普通权限下也可只读运行）：

```powershell
$acc = (Resolve-Path '.\accelerator_adapt\scripts\OpenWatchAccel.ps1').Path

# 1. 环境自检（含 Mihomo 语法校验、UU 专用 TCP-only 校验与选线单测）
powershell -NoProfile -ExecutionPolicy Bypass -File $acc -Action doctor -Region sh

# 2. 启动雷神加速（TCP + UDP）
& $acc -Action start -Provider leigod -Region sh
& $acc -Action start -Provider leigod -Region sg
& $acc -Action start -Provider leigod -Region na -WithOopz

# 3. 启动 UU 加速（仅 TCP，绝不自动启动游戏）
& $acc -Action start -Provider uu -Region sh

# 4. 查看运行状态 / 停止并暂停雷神计时
& $acc -Action status
& $acc -Action stop -Provider all
```

常用可选参数：`-LeigodDir`、`-UuDir`、`-NodeExe`、`-GameExe`、`-WithLauncherUpdate`、`-WithOopz`、`-OopzProxyPort`、`-LeigodLineId`、`-TunStack mixed|system|gvisor`。

## 目录组件

```text
accelerator_adapt/
├─ bin/                       第三方二进制（不入库，见 bin/README.md）
│  ├─ README.md
│  ├─ uu-cli.exe              UU 官方命令行控制端
│  ├─ leigod-oss-core.exe     雷神协议桥接核心 v2.5.5（原样未修改）
│  └─ mihomo.exe              内置 Mihomo TUN 核心（创建 OWAccel 虚拟网卡）
├─ runtime/node/node.exe      可选：内置绿色 Node.js（免系统安装）
├─ config/servers.json         社区服基准 IP 与 TCP/UDP 端口清单
├─ scripts/OpenWatchAccel.ps1  主控制器（必须保持 UTF-8 with BOM）
├─ tools/
│  ├─ leigod_cloud_node.mjs    雷神云端选线、节点申请、暂停与 --selftest
│  ├─ leigod_lobby_warm.mjs    事件驱动 TCP 13724/13726 预建连桥（消除启动器延迟虚高）与 --selftest
│  ├─ leigod_extract_node.py   旧版 SDK 内存兜底提取器（可选）
│  ├─ uu_socks_bridge.mjs      SOCKS5 → UU local_proxy 动态进程追踪桥
│  ├─ uu_tunnel_probe.mjs      UU 隧道 TCP/TLS 真实转发探针
│  ├─ probe_socks.py           可选 Python SOCKS5 TCP 探针（脚本已内置纯 PS 回退）
│  └─ probe_udp.py             可选 Python SOCKS5 UDP 探针（脚本已内置纯 PS 回退）
└─ state/                      运行 PID、临时配置与日志（停止时自动清理敏感文件，不入库）
```

## 关键实现与安全边界

- **动态 IP 自动发现**：自动解码 `%LOCALAPPDATA%\OpenWatch\PlayerClient\synced-servers.json`、读取 `settings.json` 当前选服并扫描 `openwatch-join.log` 中的 `[route]` / `[voice]` / `[lobby-filter]` 记录，兼容多 IP 分离（如美东 Glorp 对局 UDP IP）和新增自定义社区服。
- **启动器延迟虚高修正（`leigod_lobby_warm.mjs`）**：Mihomo 仅把目标服 TCP `13724/13726` 导向本地 `127.0.0.1:17896 -> 17894` 消除 TUN 提前本地回假 `SYN-ACK` 导致的雷神握手计时叠加；全部对局 UDP `13730`、语音及 `5222/13729` 仍直走 `17894` 零额外跳转。
- **可选启动器更新加速（`-WithLauncherUpdate`）**：自动纳入 `172.234.43.81` 及 `synced-servers.json` 中 `origin` 的 TCP `80/443`（外服走加速专线，国服 BGP 下优先借用本机代理端口）。
- **多目标探针自动回退**：国内 `sh` / `cn` 探针依次检测 `150.158.106.142` 与 `43.249.194.61`，任一在线即可通过验证，不因某一社区服临时维护而阻断启动。
- **防回环保护**：UU TCP-only 模式下自动绑定物理网卡作为 `OW-DIRECT` 出接口并放行 `PROCESS-NAME,node.exe`，防止启动器直连透传回环进 `OWAccel`。
- **隐私与凭据**：节点短时凭据通过环境变量传递给 `leigod-oss-core.exe`（不进命令行），停止时立即删除 `state\leigod-node.json` 与桥接日志；所有账号登录均在官方客户端内完成。
