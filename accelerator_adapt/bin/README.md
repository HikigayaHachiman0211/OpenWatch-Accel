# bin/ 与 runtime/：第三方二进制放置说明

本目录（以及 `accelerator_adapt/runtime/`）里的第三方二进制**不入库、不随源码仓库分发**。  
从 Releases 下载的“完整便携包”已内置这些文件，解压即用；从源码搭建时按如下清单补齐。

## 需要的文件

| 放置路径 | 用途 | 来源 | 本机实测版本 / 大小 | SHA-256（实测样本） |
|---|---|---|---|---|
| `accelerator_adapt/bin/uu-cli.exe` | 调用本机已登录网易 UU 加速器，自动切换国服/国际服对应区服并开启 `local_proxy` | 网易 UU 加速器官方组件（闭源，用户自备） | 951,800 字节 | `58a62076f5226a0de7d394c99d7a2fdc55a2ef92aafc826ee2cdf3f08aade509` |
| `accelerator_adapt/bin/leigod-oss-core.exe` | 雷神节点本地 SOCKS5（TCP + UDP）桥接核心 | 雷神 OSS 开源核心发布页（用户自备） | v2.5.5，6,283,776 字节 | `9966df25c70261afdd69b8a1d314286d3fa51ba5ab6652e0a823729afb48ec50` |
| `accelerator_adapt/bin/mihomo.exe` | 内置 Mihomo TUN 核心（创建仅路由社区服的 `OWAccel` 虚拟网卡） | [Mihomo](https://github.com/MetaCubeX/mihomo) 上游发布页（用户自备） | 67,561,984 字节 | `2f36ba5c4168001334f949a3017a6baed7a31dafe106a0d5ac3f492eb1cebcad` |
| `accelerator_adapt/runtime/node/node.exe`（可选） | 内置绿色 Node.js 运行时，驱动 `tools/*.mjs` | [Node.js](https://nodejs.org/) 官方 Windows x64 发行版（用户自备） | 实测 Node.js v24.12.0 | — |

说明：

- 上表哈希仅对应本地实测样本；从上游重新下载不同版本时哈希会变化，请务必自行核验上游官方来源。
- 没有放置 `runtime/node/node.exe` 时，脚本自动回退读取 `OPENWATCH_NODE` 环境变量或系统 `PATH` 中的 `node.exe`（需要 Node.js 22+）。
- Python 为**完全可选**依赖（仅雷神 SDK 内存回退场景使用；常规云端取节点与内置 PowerShell SOCKS5 TCP/UDP 探针均零 Python 依赖）。
- 第三方组件遵循其各自许可证：Mihomo 为 GPL-3.0，Node.js 为 MIT，`uu-cli.exe` 为网易 UU 组件；本仓库的 MIT 许可仅覆盖自有源码与文档。
- **严禁提交或外传 `accelerator_adapt/state/` 下的任何临时凭据与日志。**
