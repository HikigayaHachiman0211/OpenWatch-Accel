# 构建与发布

本文说明如何从本仓库源码构建一键启动器、如何补齐运行时第三方组件，以及发布 Release 时建议包含的内容。

## 1. 环境要求

| 依赖 | 版本（实测） | 用途 |
|---|---|---|
| Windows | 10 / 11 x64 | 运行与构建目标 |
| Rust stable（MSVC 工具链） | rustc / cargo 1.97.0 | 构建 `ow_launcher_ui` |
| Visual Studio Build Tools | 2022，勾选“使用 C++ 的桌面开发” | MSVC 链接器与 Windows SDK |
| PowerShell | 5.1（系统自带） | `OpenWatchAccel.ps1` 运行时 |
| Node.js | 22+（实测 v24.12.0） | 运行 `accelerator_adapt/tools/*.mjs` 桥接脚本 |
| Python | 3.10+（实测 3.10.11） | 雷神 SOCKS5 / UDP 探测工具 |
| Git | 任意较新版本 | 克隆仓库 |

启动器界面用到的 `iced`、`rfd` 等依赖由 Cargo 按 `Cargo.lock` 拉取，无需手动安装。

## 2. 构建一键启动器

在仓库根目录执行：

```powershell
cargo build --release --locked --manifest-path ow_launcher_ui\Cargo.toml
```

产物：`ow_launcher_ui\target\release\openwatch_oneclick.exe`（约 10 MB，release 配置已开 LTO / strip / panic abort）。

无界面自检与跳过自提权：

```powershell
.\ow_launcher_ui\target\release\openwatch_oneclick.exe --self-check self-check.txt
.\ow_launcher_ui\target\release\openwatch_oneclick.exe --no-elevate
```

`--self-check <输出文件>` 只做一次环境探测并把 `SELF_CHECK_OK` 报告写到你指定的文件（不带输出路径时报告不落盘），不会启动加速或弹 UAC，也不会把报告打印到控制台。

脚本语法检查（可选，CI 也会跑）：

```powershell
Get-ChildItem accelerator_adapt\tools -Filter *.mjs | ForEach-Object { node --check $_.FullName }
$tokens = $null; $errors = $null
[void][System.Management.Automation.Language.Parser]::ParseFile(
  (Resolve-Path 'accelerator_adapt\scripts\OpenWatchAccel.ps1').Path, [ref]$tokens, [ref]$errors)
if ($errors.Count) { $errors | ForEach-Object { $_.Message }; exit 1 }
```

## 3. 组装完整运行时目录

从源码跑**完整加速**时，把仓库内容与第三方组件按如下结构放到同一个目录（`<工具根目录>`）：

```text
OpenWatch_一键启动器.exe        # 由 openwatch_oneclick.exe 改名，或直接放 openwatch_oneclick.exe
accelerator_adapt/
  README.md
  config/servers.json            # 社区服地址、默认端口、节点/线路配置
  scripts/OpenWatchAccel.ps1
  tools/*.mjs *.py
  bin/README.md
  bin/uu-cli.exe                 # 第三方，用户自备（见 bin/README.md）
  bin/leigod-oss-core.exe        # 第三方，用户自备
  bin/mihomo.exe                 # 第三方，用户自备（仅内置 Mihomo TUN 需要）
  runtime/node/node.exe          # 可选；Node.js Windows x64 运行时
  state/                         # 运行时自动生成：状态、PID、日志、临时节点凭据 —— 不提交
OpenWatchLauncher.exe            # OpenWatch 启动器（单独获取；GUI 会自动扫描常见位置）
Netch/Netch.App.exe              # 可选；使用 Netch 前端时才需要（-NetchRoot 可指向别处）
```

不要为了“从源码跑”去携带游戏本体：启动器只负责调起已安装的 OpenWatch Launcher，游戏目录与存档由用户自己的启动器管理。

## 4. 发布包与 Release

建议的发布物拆分：

1. **Git 仓库**：只包含本仓库自有源码、文档与 CI（即当前目录内容）。`.gitignore` 已排除 `target/`、第三方二进制、`state/`、本地配置与压缩包。
2. **GitHub Release 资产**：把组装好的完整便携包（桌面启动器 + `accelerator_adapt` 加速桥 + 所需第三方组件）作为附件上传。发布前本地解压到干净目录跑一遍，并生成 `SHA256SUMS.txt` 一并附上。
3. **CI 产物**：每次 push 自动上传未改名的 `openwatch_oneclick.exe` 构建产物（Actions → 对应运行 → Artifacts）。

生成校验和示例：

```powershell
Get-FileHash <发布包>.zip -Algorithm SHA256
```

如果 Release 附件里带 Netch、Mihomo 等 GPL-3.0 组件，记得同时附上其许可证文本，并保留上游源码获取方式（Netch 自带 `licenses/` 目录）。

## 5. 常见构建问题

- **`link.exe not found` / `mt.exe` 相关报错**：Build Tools 里缺少 MSVC C++ 工作负载或 Windows SDK，用 Visual Studio Installer 补装后重开终端。
- **`error: linker 'link.exe' not found` 但 VS 已装**：确认安装的是 `stable-x86_64-pc-windows-msvc` 而不是 GNU 工具链：`rustup show`。
- **CI 里 `--self-check` 看起来没有输出**：它只写文件、不打印到控制台。用 `Start-Process -Wait -PassThru` 等 GUI 子系统进程退出，再读取 `--self-check` 后面那个输出文件（例如 `self-check.txt`）。
- **脚本报“找不到 Node.js”**：安装 Node.js 22+，或设置环境变量 `OPENWATCH_NODE` 指向 `node.exe`，或在便携包里放 `accelerator_adapt/runtime/node/node.exe`。
- **运行脚本时中文乱码或解析出错**：`accelerator_adapt/scripts/OpenWatchAccel.ps1` 以 UTF-8 with BOM 保存（Windows PowerShell 5.1 读取中文需要 BOM），编辑时保持该编码，不要另存成 ANSI 或去掉 BOM。
