# 构建与发布指南

本文说明如何从源码构建 `OpenWatch_一键启动器.exe`、补齐本地运行所需的第三方组件，以及发布 Release 便携包的规范。

## 1. 环境要求

| 依赖 | 实测版本 | 必需性 | 用途 |
|---|---|---|---|
| Windows | 10 / 11 x64 | 必需 | 运行与构建目标 |
| Rust stable（`x86_64-pc-windows-msvc`） | `1.97.0` | 构建必需 | 编译 `ow_launcher_ui` |
| Visual Studio Build Tools | 2022（含 C++ 桌面开发与 Windows SDK `rc.exe`） | 构建必需 | MSVC 链接器与嵌入 `.ico` 资源 |
| PowerShell | 5.1（系统自带） | 运行必需 | 执行 `OpenWatchAccel.ps1` |
| Node.js | 22+（实测 `v24.12.0`） | 加速必需 | 运行 `accelerator_adapt/tools/*.mjs`（支持便携内置 `runtime/node/node.exe`） |
| Python | 3.10+ | 可选 | 仅雷神 SDK 内存回退兜底用（脚本已内置纯 PowerShell SOCKS5 TCP/UDP 探针） |

## 2. 构建一键启动器

在仓库根目录执行（已配置 `.cargo/config.toml` 静态链接 `+crt-static`，零 `VCRUNTIME140.dll` 依赖）：

```powershell
cargo build --release --locked --manifest-path ow_launcher_ui\Cargo.toml
```

产物位于 `ow_launcher_ui\target\release\openwatch_oneclick.exe`（约 `9.7 MB`，已内嵌多分辨率图标与版本信息）。

### 无界面自检与调试参数

```powershell
# 无界面环境自检（不弹 UAC、不弹窗，结果写入指定文件）
Start-Process -FilePath .\ow_launcher_ui\target\release\openwatch_oneclick.exe -ArgumentList @('--self-check', 'self-check.txt') -Wait
Get-Content .\self-check.txt

# 非管理员预览界面 / 强制重看首次免责声明 / 直达关于页
.\ow_launcher_ui\target\release\openwatch_oneclick.exe --no-elevate
.\ow_launcher_ui\target\release\openwatch_oneclick.exe --no-elevate --show-disclaimer
.\ow_launcher_ui\target\release\openwatch_oneclick.exe --no-elevate --tab about
```

### 本地脚本校验（与 CI 一致）

```powershell
Get-ChildItem accelerator_adapt\tools -Filter *.mjs | ForEach-Object { node --check $_.FullName }
node accelerator_adapt\tools\leigod_cloud_node.mjs --selftest
$tokens = $null; $errors = $null
[void][System.Management.Automation.Language.Parser]::ParseFile(
  (Resolve-Path 'accelerator_adapt\scripts\OpenWatchAccel.ps1').Path, [ref]$tokens, [ref]$errors)
if ($errors.Count) { $errors | ForEach-Object { $_.Message }; exit 1 }
```

## 3. 组装完整运行目录

从源码运行完整加速时，按如下目录组织（加速工具可直接放在游戏目录的独立子目录中，启动器会自动发现同目录及上级目录的官方启动器）：

```text
OpenWatch_加速工具/
├─ OpenWatch_一键启动器.exe          # 由 openwatch_oneclick.exe 改名
├─ accelerator_adapt/
│  ├─ README.md
│  ├─ config/servers.json
│  ├─ scripts/OpenWatchAccel.ps1
│  ├─ tools/*.mjs *.py
│  ├─ bin/
│  │  ├─ README.md
│  │  ├─ uu-cli.exe                  # 第三方（自备，见 bin/README.md）
│  │  ├─ leigod-oss-core.exe         # 第三方（自备，v2.5.5）
│  │  └─ mihomo.exe                  # 第三方（自备，内置 TUN 核心）
│  ├─ runtime/node/node.exe          # 可选；内置绿色 Node.js（免安装）
│  └─ state/                         # 运行时自动生成（不提交、不打包）
└─ docs/QUICKSTART.md                # 玩家上手指南
```

> 仅保留 `OpenWatch_一键启动器.exe`（不带 `accelerator_adapt/`）时，程序会自动切换为**国服免提权轻量模式**，不弹 UAC、专注体检、直连测速与一键防黑屏。

## 4. Release 打包与一键安装包（Inno Setup 6）

1. **构建单文件中文安装程序（推荐给群友/新手分发）**：
   - 安装 Inno Setup 6：`winget install JRSoftware.InnoSetup`
   - 在已补齐运行组件的目录执行：
     ```powershell
     powershell -NoProfile -ExecutionPolicy Bypass -File .\installer\build_installer.ps1 -Version 2.3.1
     ```
   - 自动产出带专属图标、暗黑战术欢迎图、免责声明页、可选桌面快捷方式、开始菜单快捷方式与标准卸载程序的单文件安装包 `OpenWatch_一键加速启动器_安装包_v2.3.1.exe`（LZMA2 固实压缩约 `50 MB`，安装到用户可写的 `%LOCALAPPDATA%\OpenWatchAccel`，免 UAC 安装且支持自定义路径）。
2. **绝不打包**：游戏客户端本体（`Overwatch.exe` / `.7z`）、`accelerator_adapt/state/`、`accelerator_adapt/research/`、`openwatch_launcher_config.json`（保留首次启动免责声明弹窗）、个人账号登录缓存。
3. **UTF-8 文件名便携 ZIP 打包**：使用 7-Zip `-tzip -mcu=on` 打包并执行 `7z t` 校验，随包附带 `SHA256SUMS.txt`。
4. **第三方许可**：若 Release 安装包或便携包附带 Mihomo（GPL-3.0）等组件，请保留对应许可证说明与上游源码链接。

## 5. 常见构建排障

- **国内 `cargo build` 卡在 `Updating crates.io index`**：为终端配置本机代理（`$env:HTTPS_PROXY='http://127.0.0.1:7897'`）或 sparse 镜像源。
- **缺少 `rc.exe` / `link.exe`**：通过 Visual Studio Installer 勾选「使用 C++ 的桌面开发」与最新 Windows 10/11 SDK，并确认 `rustup show` 使用 `x86_64-pc-windows-msvc`。
- **PowerShell 中文解析报错**：`OpenWatchAccel.ps1` 必须保存为 **UTF-8 with BOM**（Windows PowerShell 5.1 要求）。
