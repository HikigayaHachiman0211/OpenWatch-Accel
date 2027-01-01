# OpenWatch 社区服 × Netch 加速适配器

> [!IMPORTANT]
> **本适配器仅供学习、技术研究与交流使用。** 请勿用于商业盈利、破坏网络秩序或违反你所在地法律法规及服务条款的场景；使用所产生的一切风险与后果由使用者自行承担。

让 **网易 UU 加速器** 和 **雷神加速器** 都能驱动现有的 Netch 前端或内置 Mihomo TUN 前端，为 OpenWatch 守望先锋社区服（`35.213.172.108`）建立专用加速路径。

默认流程是：**在 OpenWatch 启动器里点 Play → Netch 的进程模式接管 Overwatch/Launcher → 游戏流量经专用 Netch 场景发往所选加速器的上游节点**。两个加速器各自对应一个独立 Netch 场景，已安装的 UU/雷神程序与你原有的 Netch 订阅、节点和其他场景都保持原样。

## 当前状态（2027-01-01 实测）

| 路径 | 状态 |
| --- | --- |
| UU → Netch | **已接通**：官方“守望先锋国际服 / 亚服 / 新加坡”进入 `boosting`，本地桥接通过 TLS 1.3 节点探测，Netch 成功切入 `OpenWatch Netch - UU (TCP)`，停止可正常回收。 |
| 雷神 → Netch | **已接通**：通过当前雷神登录会话向官方接口申请新鲜节点（默认新加坡模式三），真实 TCP + UDP 代理探针均通过；Netch 切入 `OpenWatch Netch - Leigod (TCP+UDP)`，其内置 NAT 测试返回 `Success / EndpointIndependent`，停止会断开场景并暂停该次官方加速会话。 |
| 账号进服 / 对局 | 未代替账号操作验证整局体验。脚本只负责加速链路；实际进服仍需在 OpenWatch 启动器完成登录，延迟与丢包以游戏内和 Netch 实时显示为准。 |

- **雷神提供 TCP + UDP**：适配器使用未修改的 `leigod-oss-core v2.5.5`，同时开放 SOCKS5 的 TCP CONNECT 与 UDP ASSOCIATE。
- **UU 这条路径只接管 TCP**：公开研究和本机实测都表明 UU `local_proxy` 的授权通道为 TCP；Netch 的 UU 模式关闭 UDP 拦截。游戏的必要 UDP（例如 13730）是否需要额外通路，以实际进服/对局检验为准，不把它算作 UU 已验证能力。

## 用法

### 前提

- Windows 10/11 x64，PowerShell 5.1+。
- **以管理员身份运行 PowerShell**。Netch 的进程模式（netfilter2）、启动 UU 官方条目及部分系统操作需要提升；`doctor` 和 `status` 普通权限也可查看。
- Node.js 22+、Python 3.10+（脚本会自动寻找，也可用 `OPENWATCH_NODE`、`LEIGOD_PYTHON` 指定）。
- 两个加速器均已安装、登录且服务在运行；默认使用 `-Frontend netch` 时，Netch 位于 `<工具根目录>\Netch`（可用 `-NetchRoot` 指向其他目录）。
- OpenWatch 客户端沿用原有安装，游戏账号会话由用户自己管理。

### 自检

```powershell
$acc = (Resolve-Path '.\accelerator_adapt\scripts\OpenWatchAccel.ps1').Path
powershell -NoProfile -ExecutionPolicy Bypass -File $acc -Action doctor
```

会检查 UU/雷神进程与目录、Python/Node、雷神云端协议自测、旧内存提取器自测、Mihomo 配置，以及 Netch 前端是否已安装自己的两个节点/场景/模式。

### 启动 UU 路径（Netch 前端）

在管理员 PowerShell 中：

```powershell
& $acc -Action start -Provider uu
```

依次执行：

1. 调用 UU 官方控制端选择“守望先锋国际服 → 亚服 → 新加坡”的官方条目；
2. 若没有 `Overwatch.exe`，先启动一个游戏进程用于 UU 的进程授权；
3. 在 `127.0.0.1:17895` 启动本地 SOCKS5 反代桥接，把连接转换为 UU `local_proxy` 的 22 字节授权头格式，并用 TLS 1.3 探测节点；
4. 首次使用时在 Netch 中添加两个专用 SOCKS 节点、两个场景和对应模式；
5. 通过 Netch 全局热键 `Ctrl+Alt+Shift+F9` 切入 `OpenWatch Netch - UU (TCP)` 场景（进程模式，仅 TCP）。

之后从 **OpenWatch 启动器** 选择 `35.213.172.108:13726` 并点 Play，按提示登录。停止 UU 加速或退出 UU 登录前先执行停止命令，否则桥接会失去授权。

### 启动雷神路径（Netch 前端）

只需保持雷神已安装、已登录且服务在运行，无需事先手动点“开始加速”。在管理员 PowerShell 中：

```powershell
& $acc -Action start -Provider leigod
```

依次执行：

1. 读取当前雷神登录会话参数，向雷神官方云端申请新加坡线路的新鲜连接节点；**不修改雷神安装文件，不伪造或重复登录**；
2. 在内存/受控状态中把短时节点凭据交给 `leigod-oss-core.exe`（不放在命令行里）；
3. 通过 OSS 的本地 SOCKS5 `127.0.0.1:17894` 做真实 TCP 与 UDP 双向探针，只接受两者均通过的节点；
4. 通过 Netch 热键 `Ctrl+Alt+Shift+F10` 切入 `OpenWatch Netch - Leigod (TCP+UDP)` 场景，由 Netch 接管 OpenWatch/Overwatch 的 TCP、UDP、DNS 和 ICMP 流量。

随后从 OpenWatch 启动器进游戏。需要切换回 UU 时直接运行 UU 的启动命令，脚本会先停掉雷神这条适配路径。

### 停止与状态

```powershell
& $acc -Action status
& $acc -Action stop -Provider uu       # 断开 Netch 的 UU 场景，停桥接，停止 UU 官方该条目
& $acc -Action stop -Provider leigod    # 断开 Netch 的雷神场景，停 OSS，暂停本次云端会话
& $acc -Action stop -Provider all       # 仅当 Netch 当前是这两个专用场景之一才断开，再清理两条适配路径
```

脚本不主动关闭 `Netch.App.exe`、`OpenWatchLauncher.exe` 或你的其他 Netch 会话。雷神的短时节点缓存、运行日志会在停止时清除；不会停止或退出雷神登录，它的安装保持原样。`stop -Provider leigod` 暂停的是适配器向官方申请的这次加速会话，避免停止后仍计时。

### 可选：不经过 Netch 的独立 TUN

`-Frontend mihomo` 使用内置 Mihomo 核心临时启动仅含 OpenWatch 的 `OWAccel` TUN 做端口/IP 分流；桌面启动器里的“免 Netch · 内置 Mihomo TUN”开关对应的就是这条路径。默认路径是 `-Frontend netch`；两者不要同时启用。

## 组件

```text
accelerator_adapt/
├─ bin/                       第三方二进制不入库，见 bin/README.md
│  ├─ README.md               放置位置、来源与 SHA-256 说明
│  ├─ uu-cli.exe              从本机 UU 官方组件取得的命令行控制端（自备）
│  ├─ leigod-oss-core.exe     雷神协议桥接核心 v2.5.5（未修改，自备）
│  └─ mihomo.exe              仅 -Frontend mihomo 使用（自备）
├─ runtime/node/node.exe      可选：Node.js 运行时（自备；也可用系统 node）
├─ config/servers.json         社区服 IP 与 TCP/UDP 端口
├─ scripts/OpenWatchAccel.ps1  启停、状态、自检、Netch 配置与场景切换
├─ tools/
│  ├─ uu_socks_bridge.mjs      SOCKS5 → UU local_proxy 授权通道
│  ├─ uu_tunnel_probe.mjs      UU 路径 TLS 探针
│  ├─ leigod_cloud_node.mjs    使用当前雷神官方会话申请/暂停节点
│  ├─ leigod_extract_node.py   旧的 SDK 内存提取器（仅作回退）
│  ├─ probe_socks.py           SOCKS5 TCP 探针（可带用户名密码认证）
│  ├─ probe_udp.py             SOCKS5 UDP 探针
│  └─ netch_config.mjs         Netch 节点/场景/模式安装与状态检查
└─ state/                      运行日志、PID、临时节点缓存；停止后敏感缓存会清除
```

## 实现要点与排障

- **Netch 前端**：脚本只向 Netch 的配置中添加 `OpenWatch Netch - UU (TCP)` 与 `OpenWatch Netch - Leigod (TCP+UDP)` 两个节点/场景；用 Netch 自己注册的 `Ctrl+Alt+Shift+F9/F10` 切换场景，用 `Ctrl+Alt+0` 断开。若热键被其他程序占用，切换会失败并报错。切换另一个加速器时，脚本先断开当前专用场景，再切到目标场景。
- **UU 授权边界**：UU 的 `127.0.0.1:1111` 按连接来源的进程 PID 的映像名做授权；脚本会确保存在 `Overwatch.exe` 并把其 PID 交给桥接。Netch 只负责 Netch 自己的拦截与上游选择，不更改 UU 的安装或登录。
- **雷神节点有效期**：节点凭据为短时轮换凭据，只保存在 `state\leigod-node.json` 供当前进程使用；给 OSS 时走环境变量。遇到节点探针失败时先看 `state\leigod-oss.stderr.log`（停止后该日志会被清除，重新启动会重建）。
- **不要泄露**：`state` 中可能含临时节点信息或运行日志，不要上传、提交或发给他人。
- 如 OpenWatch 显示“游戏通道被拒/打不开”，先 `stop -Provider all`，确认 Netch 已断连，再重新启动对应加速器路径并只保留一个出口重试，避免在多个代理/加速路径间反复登录。

## 来源

- UU `local_proxy` 授权协议参考本地留存的 `uu-linux-hybrid` 研究记录；本目录的桥接器为独立实现。
- 雷神节点桥接使用开源 `leigod-oss-core v2.5.5`，保留其许可证。
- 适配器不收集账号密码，也不会把游戏账号发送到上述控制逻辑之外；所有登录都在 UU、雷神与 OpenWatch 官方客户端内完成。
