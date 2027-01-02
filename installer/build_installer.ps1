#requires -Version 5.1
<#
Builds a self-contained Chinese Windows installer (.exe) for OpenWatch Accel using Inno Setup 6.
Usage:
  powershell -NoProfile -ExecutionPolicy Bypass -File .\installer\build_installer.ps1 [-Version 2.3.0]
#>
[CmdletBinding()]
param(
    [string]$Version = '2.3.0',
    [string]$StageDir = '',
    [string]$OutputDir = ''
)

$ErrorActionPreference = 'Stop'
$ScriptDir = $PSScriptRoot
$ToolRoot = Split-Path -Parent $ScriptDir
if ([string]::IsNullOrWhiteSpace($StageDir)) {
    $StageDir = Join-Path $env:TEMP "openwatch_installer_stage_$Version"
}
if ([string]::IsNullOrWhiteSpace($OutputDir)) {
    $OutputDir = $ToolRoot
}

# Locate Inno Setup compiler (ISCC.exe)
$iscc = @(
    (Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe'),
    'C:\Program Files (x86)\Inno Setup 6\ISCC.exe',
    'C:\Program Files\Inno Setup 6\ISCC.exe'
) | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
if (-not $iscc) {
    $cmd = Get-Command iscc.exe -ErrorAction SilentlyContinue
    if ($cmd) { $iscc = $cmd.Source }
}
if (-not $iscc) {
    throw '未找到 Inno Setup 6 (ISCC.exe)。请先执行: winget install JRSoftware.InnoSetup'
}

Write-Host "[1/4] 准备干净的打包暂存目录: $StageDir"
if (Test-Path -LiteralPath $StageDir) {
    Remove-Item -LiteralPath $StageDir -Recurse -Force
}
New-Item -ItemType Directory -Path $StageDir -Force | Out-Null

# Main EXE + Guides
foreach ($fn in @('OpenWatch_一键启动器.exe', '小白极速开玩指南.md', '国服开玩指南（先看我）.md')) {
    $src = Join-Path $ToolRoot $fn
    if (-not (Test-Path -LiteralPath $src)) { throw "缺少必需文件: $src" }
    Copy-Item -LiteralPath $src -Destination (Join-Path $StageDir $fn) -Force
}

# accelerator_adapt clean runtime (NO state/, NO personal configs)
$accSrc = Join-Path $ToolRoot 'accelerator_adapt'
$accDst = Join-Path $StageDir 'accelerator_adapt'
$copySpec = @{
    'bin'     = @('leigod-oss-core.exe', 'mihomo.exe', 'uu-cli.exe')
    'config'  = @('servers.json')
    'scripts' = @('OpenWatchAccel.ps1')
    'tools'   = @(
        'leigod_cloud_node.mjs',
        'leigod_lobby_warm.mjs',
        'uu_socks_bridge.mjs',
        'uu_tunnel_probe.mjs',
        'leigod_extract_node.py',
        'probe_socks.py',
        'probe_udp.py'
    )
}
foreach ($sub in $copySpec.Keys) {
    $d = Join-Path $accDst $sub
    New-Item -ItemType Directory -Path $d -Force | Out-Null
    foreach ($f in $copySpec[$sub]) {
        $sf = Join-Path (Join-Path $accSrc $sub) $f
        if (-not (Test-Path -LiteralPath $sf)) { throw "缺少加速组件: $sf" }
        Copy-Item -LiteralPath $sf -Destination (Join-Path $d $f) -Force
    }
}

# Portable Node.js + 7z解压工具 (take from local folder if present, otherwise extract from portable ZIP)
$nodeDst = Join-Path $accDst 'runtime\node\node.exe'
$localNode = Join-Path $accSrc 'runtime\node\node.exe'
$zipFallback = Join-Path $ToolRoot 'OpenWatch_便携工具包_v1.0.19.zip'

if (Test-Path -LiteralPath $localNode) {
    New-Item -ItemType Directory -Path (Split-Path $nodeDst) -Force | Out-Null
    Copy-Item -LiteralPath $localNode -Destination $nodeDst -Force
}

$sevenDst = Join-Path $StageDir '7z解压工具'
$localSeven = Join-Path $ToolRoot '7z解压工具'
if (Test-Path -LiteralPath $localSeven) {
    Copy-Item -LiteralPath $localSeven -Destination $sevenDst -Recurse -Force
}

if ((-not (Test-Path -LiteralPath $nodeDst)) -or (-not (Test-Path -LiteralPath (Join-Path $sevenDst '7z.exe')))) {
    if (-not (Test-Path -LiteralPath $zipFallback)) {
        throw '缺少便携 node.exe 或 7z解压工具，且未找到备用便携压缩包'
    }
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $z = [System.IO.Compression.ZipFile]::OpenRead($zipFallback)
    try {
        foreach ($entry in $z.Entries) {
            if ([string]::IsNullOrEmpty($entry.Name)) { continue }
            $fn = $entry.FullName
            if (($fn -like '*/accelerator_adapt/runtime/node/*') -or ($fn -like '*/7z解压工具/*')) {
                $rel = ($fn -split '/', 2)[1]
                $target = Join-Path $StageDir ($rel -replace '/', '\')
                New-Item -ItemType Directory -Path (Split-Path $target) -Force | Out-Null
                [System.IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $target, $true)
            }
        }
    } finally {
        $z.Dispose()
    }
}

# Latest OpenWatchLauncher (prefer v1.0.25 local updated exe if present, else fallback to ZIP)
$parentRoot = Split-Path -Parent $ToolRoot
$launcherCands = @(
    (Join-Path $ToolRoot 'OpenWatchLauncher-v1.0.25\windows-gui\OpenWatchLauncher.exe'),
    (Join-Path $parentRoot 'OpenWatchLauncher-v1.0.8\windows-gui\OpenWatchLauncher.exe')
)
$chosenLauncher = $launcherCands | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
if ($chosenLauncher) {
    $lDir = Join-Path $StageDir 'OpenWatchLauncher-v1.0.25\windows-gui'
    New-Item -ItemType Directory -Path $lDir -Force | Out-Null
    Copy-Item -LiteralPath $chosenLauncher -Destination (Join-Path $lDir 'OpenWatchLauncher.exe') -Force
    Write-Host "  已打包 OpenWatchLauncher: $chosenLauncher"
}

Write-Host '[2/4] 执行隐私与零残留审计...'
$badTokens = @('netch_config.mjs')
$hits = @()
Get-ChildItem -LiteralPath $StageDir -Recurse -File | ForEach-Object {
    $f = $_
    if ($f.Name -match 'netch' -or $f.Name -in @('openwatch_launcher_config.json', 'saved-login.json', 'leigod-node.json', 'mihomo.openwatch.yaml', 'active-accel.json')) {
        $hits += "BAD_FILE:$($f.FullName)"
    } elseif ($f.Extension.ToLowerInvariant() -in @('.md', '.txt', '.json', '.ps1', '.mjs', '.py')) {
        $txt = [IO.File]::ReadAllText($f.FullName, [Text.Encoding]::UTF8)
        foreach ($tok in $badTokens) {
            if ($txt.Contains($tok)) { $hits += "BAD_TOKEN($tok):$($f.FullName)" }
        }
    }
}
if ($hits.Count -gt 0) {
    throw ("隐私审计未通过:`n" + ($hits -join "`n"))
}
Write-Host '  AUDIT_HITS=0'

Write-Host "[3/4] 调用 Inno Setup 6 编译单文件中文安装程序 (v$Version)..."
$iss = Join-Path $ScriptDir 'OpenWatchAccel.iss'
$ErrorActionPreference = 'Continue'
& $iscc "/DAppVersion=$Version" "/DStageDir=$StageDir" "/DOutputDir=$OutputDir" $iss
$rc = $LASTEXITCODE
$ErrorActionPreference = 'Stop'
if ($rc -ne 0) {
    throw "ISCC 编译失败 (退出码 $rc)"
}

Write-Host '[4/4] 清理暂存目录并计算安装包哈希...'
Remove-Item -LiteralPath $StageDir -Recurse -Force -ErrorAction SilentlyContinue
$outExe = Join-Path $OutputDir "OpenWatch_一键加速启动器_安装包_v$Version.exe"
$fi = Get-Item -LiteralPath $outExe
$sha = (Get-FileHash -LiteralPath $outExe -Algorithm SHA256).Hash.ToLowerInvariant()
Write-Host ("INSTALLER_EXE=$outExe")
Write-Host ("INSTALLER_SIZE_MB={0:N2}" -f ($fi.Length / 1MB))
Write-Host ("INSTALLER_SHA256=$sha")
