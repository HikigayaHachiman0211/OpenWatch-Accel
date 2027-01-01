# bin/ 与 runtime/：第三方二进制放置说明

本目录（以及 `accelerator_adapt/runtime/`）里的第三方二进制**不入库、不随源码仓库分发**。  
从 Releases 下载的“完整便携包”已经把这些文件放好，直接运行即可；从源码搭建时按下面的表补齐。

## 需要的文件

| 放置路径 | 用途 | 来源 | 本机实测版本 / 大小 | SHA-256（实测样本） |
|---|---|---|---|---|
| `accelerator_adapt/bin/uu-cli.exe` | 调用本机已登录的 UU 加速器，申请“守望先锋国际服 → 亚服 → 新加坡”线路并开启 local_proxy 授权 | 网易 UU 加速器官方组件（闭源，用户自备） | 951,800 字节 | `58a62076f5226a0de7d394c99d7a2fdc55a2ef92aafc826ee2cdf3f08aade509` |
| `accelerator_adapt/bin/leigod-oss-core.exe` | 雷神节点桥接核心，提供本地 SOCKS5（TCP + UDP） | 雷神 OSS 开源核心发布页（用户自备） | v2.5.5，6,283,776 字节 | `9966df25c70261afdd69b8a1d314286d3fa51ba5ab6652e0a823729afb48ec50` |
| `accelerator_adapt/bin/mihomo.exe` | 内置 Mihomo TUN 前端（替代 Netch，创建 `OWAccel` 虚拟网卡） | Mihomo（Clash.Meta）上游发布页（用户自备） | 67,561,984 字节 | `2f36ba5c4168001334f949a3017a6baed7a31dafe106a0d5ac3f492eb1cebcad` |
| `accelerator_adapt/runtime/node/node.exe`（可选） | PowerShell 脚本调用的 Node.js，运行 `tools/*.mjs` | Node.js 官方 Windows x64 发行版（用户自备） | 实测 Node.js v24.12.0 | — |

说明：

- 上表哈希只对应整理该版本时实际测试过的文件。从上游重新下载的版本可能不同，先自行确认来源可信、版本兼容（脚本注释里写明的接口以 v2.5.5 / 现有 UU 客户端为准）。
- 没有 `runtime/node/node.exe` 时脚本会退回 `OPENWATCH_NODE` 环境变量或系统 PATH 中的 `node`（需要 Node.js 22+）。
- 雷神相关工具（`probe_socks.py`、`probe_udp.py`、`leigod_extract_node.py`）需要系统可用的 Python 3.10+（3.10.11 实测）。
- 节点、账号令牌、雷神请求日志都只从你本机已登录的客户端读取，**不要**把 `accelerator_adapt/state/` 或任何抓到的日志提交到仓库或发给别人。
- 第三方组件遵循各自许可证：Mihomo、Netch 为 GPL-3.0（Netch 副本的许可证见其 `licenses/` 目录），Node.js 为 MIT，uu-cli 为网易 UU 客户端组件。本仓库的 MIT 许可只覆盖仓库内自有代码。
