#requires -Version 5.1
<#
OpenWatch Accelerator Adapter

  UU:     official UU CLI -> international Overwatch -> Asia -> Singapore ->
          authorized game PID -> localhost SOCKS5 bridge over UU local_proxy ->
          Netch ProcessMode scene (default) or dedicated Mihomo TUN, TCP only
  Leigod: use the signed-in desktop session to request fresh credentials from
          Leigod's official control API -> official OSS node core -> Netch
          ProcessMode scene (default) or dedicated Mihomo TUN -> only OpenWatch
          /32 and game ports

  The two paths work independently. Nothing here edits the installed clients,
  their services, their subscriptions, or the existing Netch subscriptions.
#>
[CmdletBinding()]
param(
    [ValidateSet('start', 'stop', 'status', 'doctor')]
    [string]$Action = 'status',

    [ValidateSet('uu', 'leigod', 'all')]
    [string]$Provider = 'uu',

    [ValidateSet('mihomo', 'netch')]
    [string]$Frontend = 'netch',

    [string]$NetchRoot = '',

    [string]$LeigodDir = '',

    [string]$UuDir = '',

    [string]$NodeExe = '',

    [string]$GameExe = '',

    [switch]$OpenGame,

    [ValidateSet('sh', 'cn', 'sg', 'na', 'eu', 'oce', 'kr', 'jp', 'tw')]
    [string]$Region = 'sg',

    [switch]$WithOopz,

    [int]$OopzProxyPort = 0,

    [ValidateSet('mixed', 'system', 'gvisor')]
    [string]$TunStack = 'mixed',

    [int]$LeigodLineId = 0,

    [int]$LeigodLineType = 13,

    [int]$TimeoutSeconds = 15
)

$ErrorActionPreference = 'Stop'
$Root = Split-Path -Parent $PSScriptRoot
$Bin = Join-Path $Root 'bin'
$State = Join-Path $Root 'state'
$ConfigDir = Join-Path $Root 'config'
$Tools = Join-Path $Root 'tools'
$WorkspaceRoot = Split-Path -Parent $Root
if ([string]::IsNullOrWhiteSpace($NetchRoot)) {
    $NetchRoot = Join-Path $WorkspaceRoot 'Netch'
} elseif ($NetchRoot -match '\.exe$' -and (Test-Path -LiteralPath $NetchRoot)) {
    $NetchRoot = Split-Path -Parent $NetchRoot
}
$NetchRoot = [IO.Path]::GetFullPath($NetchRoot)

$UuCli = Join-Path $Bin 'uu-cli.exe'
$UuBridge = Join-Path $Tools 'uu_socks_bridge.mjs'
$UuProbe = Join-Path $Tools 'uu_tunnel_probe.mjs'
$NetchConfigTool = Join-Path $Tools 'netch_config.mjs'
$NetchExe = Join-Path $NetchRoot 'Netch.App.exe'
$NetchLog = Join-Path $NetchRoot 'logging\application.log'
$NetchTrack = Join-Path $State 'netch-frontend.json'
$OssExe = Join-Path $Bin 'leigod-oss-core.exe'
$MihomoExe = Join-Path $Bin 'mihomo.exe'
$Extractor = Join-Path $Tools 'leigod_extract_node.py'
$CloudNode = Join-Path $Tools 'leigod_cloud_node.mjs'
$Probe = Join-Path $Tools 'probe_socks.py'
$UdpProbe = Join-Path $Tools 'probe_udp.py'
$ServersFile = Join-Path $ConfigDir 'servers.json'
$MihomoConfig = Join-Path $State 'mihomo.openwatch.yaml'
$NodeState = Join-Path $State 'leigod-node.json'
$MihomoPid = Join-Path $State 'mihomo.pid'
$OssPid = Join-Path $State 'leigod-oss.pid'
$UuBridgePid = Join-Path $State 'uu-bridge.pid'
$UuGamePid = Join-Path $State 'uu-game.pid'
$UuRegionFile = Join-Path $State 'uu-region.txt'
$ActiveAccelFile = Join-Path $State 'active-accel.json'
$TunName = 'OWAccel'
$SocksPort = 17894
$UuSocksPort = 17895
$ApiPort = 19093

# Verified official entries from uu-cli.exe --json games --search 守望先锋
$UuGameId = '57440eeaa26c7518afd7b881'
$UuCnGameId = '57283d26a26c75115d1b0a9c'
$UuOwnedGameIds = @($UuGameId, $UuCnGameId)
$UuRegionMap = @{
    sh  = @{ GameId = $UuCnGameId; ZoneId = ''; ServerId = ''; Label = '国服 / 上海'; NodeMatch = '国服|上海|华东|电信|联通|移动|BGP|杭州|南京|广州|北京'; PreferZone = '上海|华东|BGP|多线|电信|智能|全区' }
    cn  = @{ GameId = $UuCnGameId; ZoneId = ''; ServerId = ''; Label = '国服';        NodeMatch = '国服|电信|联通|移动|北京|上海|广州|杭州|济南|华东|华南|华北|BGP'; PreferZone = '山东|济南|华东|华北|BGP|多线|电信|智能|全区' }
    sg  = @{ GameId = $UuGameId; ZoneId = '5e742ff204c215b746863958'; ServerId = '5b164531e3a8b2f7fd49cd7d'; Label = '亚服 / 新加坡';   NodeMatch = '新加坡' }
    na  = @{ GameId = $UuGameId; ZoneId = '5e742f6f04c215b7ca863958'; ServerId = '5e742f6f04c215b7ca86395a'; Label = '美服 / 所有服务器'; NodeMatch = '美|北美|洛杉矶|硅谷|圣何塞|西雅图|达拉斯|纽约|华盛顿|芝加哥|弗吉尼亚' }
    eu  = @{ GameId = $UuGameId; ZoneId = '5e74292f04c215b7a28639c0'; ServerId = '5e74292f04c215b7a28639c2'; Label = '欧服 / 所有服务器'; NodeMatch = '欧|法兰克福|德国|伦敦|英国|荷兰|巴黎|法国' }
    oce = @{ GameId = $UuGameId; ZoneId = '5f0c2ca204c2151ae77dba88'; ServerId = '5f0c2ca204c2151ae77dba8a'; Label = '澳服 / 所有服务器'; NodeMatch = '澳|悉尼|墨尔本|大洋洲' }
    kr  = @{ GameId = $UuGameId; ZoneId = '5e742ff204c215b746863958'; ServerId = '5b16443fe3a8b2f86c49ccac'; Label = '亚服 / 韩国';     NodeMatch = '韩|首尔' }
    jp  = @{ GameId = $UuGameId; ZoneId = '5e742ff204c215b746863958'; ServerId = '5b164584e3a8b2f82149dbfd'; Label = '亚服 / 日本';     NodeMatch = '日|东京|大阪' }
    tw  = @{ GameId = $UuGameId; ZoneId = '5e742ff204c215b746863958'; ServerId = '5efd78c704c2151f35e6136f'; Label = '亚服 / 中国台湾'; NodeMatch = '台|台北' }
}

function Get-UuRegionDefinition([string]$Reg) {
    if ($UuRegionMap.ContainsKey($Reg)) { return $UuRegionMap[$Reg] }
    return $UuRegionMap['sg']
}

function Resolve-UuZoneServer($Target) {
    if ($Target.ZoneId -and $Target.ServerId) { return @($Target.ZoneId, $Target.ServerId) }
    try {
        $g = Invoke-UuCli @('--json', 'games', '--id', $Target.GameId)
        $gdata = if ($null -ne $g.data) { $g.data } else { $g }
        $firstGame = @($gdata.games) | Select-Object -First 1
        if ($firstGame -and $firstGame.zones) {
            $zones = @($firstGame.zones)
            $prefer = [string]$Target.PreferZone
            if ($prefer) {
                foreach ($z in $zones) {
                    $zName = [string]($z.name + ' ' + $z.zone_name)
                    foreach ($s in @($z.servers)) {
                        $sName = [string]($s.name + ' ' + $s.server_name)
                        if (("$zName $sName" -match $prefer) -and $z.zone_id -and $s.server_id) {
                            return @([string]$z.zone_id, [string]$s.server_id)
                        }
                    }
                }
            }
            $firstZone = $zones | Select-Object -First 1
            if ($firstZone -and $firstZone.servers) {
                $firstSrv = @($firstZone.servers) | Select-Object -First 1
                if ($firstZone.zone_id -and $firstSrv.server_id) {
                    return @([string]$firstZone.zone_id, [string]$firstSrv.server_id)
                }
            }
        }
    } catch { }
    return @('', '')
}

function Get-DefaultPhysicalAdapter {
    try {
        $route = Get-NetRoute -AddressFamily IPv4 -DestinationPrefix '0.0.0.0/0' -ErrorAction SilentlyContinue |
            Where-Object { $_.InterfaceAlias -and $_.InterfaceAlias -notmatch 'OWAccel|Meta|Netch|Wintun|Clash|Tailscale|ZeroTier|Loopback' } |
            Sort-Object RouteMetric, InterfaceMetric |
            Select-Object -First 1
        if ($route -and $route.InterfaceAlias) { return [string]$route.InterfaceAlias }
    } catch { }
    return $null
}

if (-not (Test-Path -LiteralPath $State)) {
    New-Item -ItemType Directory -Path $State -Force | Out-Null
}

function Write-Info([string]$Text) { Write-Host "[OpenWatch] $Text" }
function Write-Good([string]$Text) { Write-Host "[  OK  ] $Text" -ForegroundColor Green }
function Write-WarnLine([string]$Text) { Write-Host "[ WARN ] $Text" -ForegroundColor Yellow }

function Test-IsAdmin {
    $identity = [Security.Principal.WindowsIdentity]::GetCurrent()
    $principal = New-Object Security.Principal.WindowsPrincipal($identity)
    return $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
}

function Set-ActiveAccelState([string]$ActiveProvider, [string]$ActiveRegion, [string]$ActiveFrontend) {
    $obj = [ordered]@{
        provider   = $ActiveProvider
        region     = $ActiveRegion
        frontend   = $ActiveFrontend
        updated_at = (Get-Date).ToString('o')
    }
    Write-Utf8NoBom $ActiveAccelFile ($obj | ConvertTo-Json -Compress)
}

function Clear-ActiveAccelState([string]$OnlyProvider = '') {
    if (-not (Test-Path -LiteralPath $ActiveAccelFile)) { return }
    if ([string]::IsNullOrWhiteSpace($OnlyProvider)) {
        Remove-Item -LiteralPath $ActiveAccelFile -Force -ErrorAction SilentlyContinue
        return
    }
    try {
        $cur = [IO.File]::ReadAllText($ActiveAccelFile) | ConvertFrom-Json
        if ([string]$cur.provider -eq $OnlyProvider) {
            Remove-Item -LiteralPath $ActiveAccelFile -Force -ErrorAction SilentlyContinue
        }
    } catch {
        Remove-Item -LiteralPath $ActiveAccelFile -Force -ErrorAction SilentlyContinue
    }
}

function Write-Utf8NoBom([string]$Path, [string]$Text) {
    [IO.File]::WriteAllText($Path, $Text, (New-Object Text.UTF8Encoding($false)))
}

function Test-LocalPort {
    param([int]$Port, [int]$TimeoutMs = 350)
    $client = New-Object Net.Sockets.TcpClient
    try {
        $ar = $client.BeginConnect('127.0.0.1', $Port, $null, $null)
        if (-not $ar.AsyncWaitHandle.WaitOne($TimeoutMs)) { return $false }
        $client.EndConnect($ar)
        return $true
    }
    catch { return $false }
    finally { $client.Close() }
}

function Get-PythonExe {
    if ($env:LEIGOD_PYTHON -and (Test-Path -LiteralPath $env:LEIGOD_PYTHON)) {
        return $env:LEIGOD_PYTHON
    }
    $candidates = New-Object System.Collections.Generic.List[string]
    $candidates.Add((Join-Path $Root 'runtime\python\python.exe'))
    if ($env:LOCALAPPDATA) {
        $pyRoot = Join-Path $env:LOCALAPPDATA 'Programs\Python'
        if (Test-Path -LiteralPath $pyRoot) {
            Get-ChildItem -LiteralPath $pyRoot -Directory -Filter 'Python*' -ErrorAction SilentlyContinue |
                Sort-Object Name -Descending |
                ForEach-Object { $candidates.Add((Join-Path $_.FullName 'python.exe')) }
        }
    }
    foreach ($candidate in $candidates) {
        if ($candidate -and (Test-Path -LiteralPath $candidate)) { return $candidate }
    }
    $cmds = @(Get-Command python.exe -All -ErrorAction SilentlyContinue)
    foreach ($cmd in $cmds) {
        # Skip the empty Microsoft Store execution alias stub.
        if ($cmd.Source -and $cmd.Source -notmatch '\\WindowsApps\\') { return $cmd.Source }
    }
    return $null
}

function Quote-WinArg([string]$Arg) {
    if ($null -eq $Arg -or $Arg.Length -eq 0) { return '""' }
    if ($Arg -notmatch '[\s"]') { return $Arg }
    # Escape backslashes before quotes and trailing backslashes (Win32 CommandLineToArgvW rules)
    $escaped = $Arg -replace '(\\*)"', '$1$1\"'
    $escaped = $escaped -replace '(\\+)$', '$1$1'
    return '"' + $escaped + '"'
}

function Format-WinArgs([string[]]$ArgsList) {
    if (-not $ArgsList -or $ArgsList.Count -eq 0) { return '' }
    return (($ArgsList | ForEach-Object { Quote-WinArg $_ }) -join ' ')
}

function Get-NodeExe {
    if ($NodeExe -and (Test-Path -LiteralPath $NodeExe)) {
        if ((Get-Item -LiteralPath $NodeExe).PSIsContainer) {
            $p = Join-Path $NodeExe 'node.exe'
            if (Test-Path -LiteralPath $p) { return $p }
        } else {
            return $NodeExe
        }
    }
    if ($env:OPENWATCH_NODE -and (Test-Path -LiteralPath $env:OPENWATCH_NODE)) {
        return $env:OPENWATCH_NODE
    }
    $candidates = New-Object System.Collections.Generic.List[string]
    $candidates.Add((Join-Path $Root 'runtime\node\node.exe'))
    if ($env:ProgramFiles) { $candidates.Add((Join-Path $env:ProgramFiles 'nodejs\node.exe')) }
    if (${env:ProgramFiles(x86)}) { $candidates.Add((Join-Path ${env:ProgramFiles(x86)} 'nodejs\node.exe')) }
    if ($env:LOCALAPPDATA) { $candidates.Add((Join-Path $env:LOCALAPPDATA 'Programs\nodejs\node.exe')) }
    foreach ($candidate in $candidates) {
        if ($candidate -and (Test-Path -LiteralPath $candidate)) { return $candidate }
    }
    $cmd = Get-Command node.exe -ErrorAction SilentlyContinue
    if ($cmd -and $cmd.Source) { return $cmd.Source }
    return $null
}

function Resolve-LeigodLogDirCandidate([string]$InputPath) {
    if ([string]::IsNullOrWhiteSpace($InputPath)) { return $null }
    $p = $InputPath.Trim().Trim('"')
    if (-not (Test-Path -LiteralPath $p)) { return $null }
    $item = Get-Item -LiteralPath $p
    $base = if ($item.PSIsContainer) { $item.FullName } else { $item.DirectoryName }
    if ((Split-Path -Leaf $base) -ieq 'llogs') { return $base }
    $sub1 = Join-Path $base 'resources\llogs'
    if (Test-Path -LiteralPath $sub1) { return $sub1 }
    $parent = Split-Path -Parent $base
    if ($parent) {
        $sub2 = Join-Path $parent 'resources\llogs'
        if (Test-Path -LiteralPath $sub2) { return $sub2 }
    }
    return $null
}

function Get-LeigodLogDir {
    if ($LeigodDir) {
        $resolved = Resolve-LeigodLogDirCandidate $LeigodDir
        if ($resolved) { return $resolved }
    }
    if ($env:LEIGOD_LOG_DIR) {
        $resolved = Resolve-LeigodLogDirCandidate $env:LEIGOD_LOG_DIR
        if ($resolved) { return $resolved }
    }
    $candidates = New-Object System.Collections.Generic.List[string]
    # 1. Running LeiGod process location
    try {
        $procs = Get-Process -Name leigod, leishenSdk -ErrorAction SilentlyContinue
        foreach ($p in $procs) {
            if ($p.Path) {
                $dir = Split-Path -Parent $p.Path
                $candidates.Add((Join-Path $dir 'resources\llogs'))
                $parent = Split-Path -Parent $dir
                if ($parent) { $candidates.Add((Join-Path $parent 'resources\llogs')) }
            }
        }
    } catch { }
    # 2. Uninstall registry keys (works regardless of install drive)
    $regPaths = @(
        'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\*',
        'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*',
        'HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\*'
    )
    foreach ($rp in $regPaths) {
        try {
            Get-ItemProperty -Path $rp -ErrorAction SilentlyContinue |
                Where-Object { $_.DisplayName -match '雷神|LeiGod' } |
                ForEach-Object {
                    if ($_.InstallLocation) {
                        $loc = $_.InstallLocation.Trim('"').Trim()
                        $candidates.Add((Join-Path $loc 'resources\llogs'))
                    }
                    if ($_.DisplayIcon) {
                        $icon = ($_.DisplayIcon -split ',')[0].Trim('"').Trim()
                        if ($icon -and (Test-Path -LiteralPath $icon)) {
                            $candidates.Add((Join-Path (Split-Path -Parent $icon) 'resources\llogs'))
                        }
                    }
                }
        } catch { }
    }
    # 3. Common install paths across drives
    foreach ($drive in @('C:', 'D:', 'E:', 'F:', 'G:')) {
        foreach ($sub in @(
            'Program Files (x86)\LeiGod_Acc\resources\llogs',
            'Program Files\LeiGod_Acc\resources\llogs',
            'LeiGod_Acc\resources\llogs',
            'LeiGod\resources\llogs',
            '雷神加速器\resources\llogs'
        )) {
            $candidates.Add("$drive\$sub")
        }
    }
    foreach ($dir in ($candidates | Select-Object -Unique)) {
        if ($dir -and (Test-Path -LiteralPath $dir)) { return $dir }
    }
    return $null
}

function Get-LocalOopzProxyPort {
    if ($OopzProxyPort -gt 0 -and $OopzProxyPort -le 65535) {
        if (Test-LocalPort $OopzProxyPort 250) { return $OopzProxyPort }
        return 0
    }
    try {
        $inet = Get-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Internet Settings' -ErrorAction SilentlyContinue
        if ($inet -and $inet.ProxyEnable -eq 1 -and $inet.ProxyServer) {
            $ps = [string]$inet.ProxyServer
            $m = [regex]::Match($ps, '(?:127\.0\.0\.1|localhost):(\d{2,5})')
            if ($m.Success) {
                $port = [int]$m.Groups[1].Value
                if ($port -gt 0 -and $port -le 65535 -and (Test-LocalPort $port 250)) {
                    return $port
                }
            }
        }
    } catch { }
    foreach ($candidate in @(7897, 7890, 7891, 10808, 10809, 2080)) {
        if (Test-LocalPort $candidate 180) { return $candidate }
    }
    return 0
}

function Get-OpenWatchGameExe {
    if ($GameExe -and (Test-Path -LiteralPath $GameExe)) {
        if ((Get-Item -LiteralPath $GameExe).PSIsContainer) {
            foreach ($rel in @('Overwatch\_retail_\Overwatch.exe', '_retail_\Overwatch.exe', 'Overwatch.exe')) {
                $p = Join-Path $GameExe $rel
                if (Test-Path -LiteralPath $p) { return $p }
            }
        } else {
            return $GameExe
        }
    }
    try {
        $settingsFile = Join-Path $env:LOCALAPPDATA 'OpenWatch\PlayerClient\settings.json'
        if (Test-Path -LiteralPath $settingsFile) {
            $json = [IO.File]::ReadAllText($settingsFile) | ConvertFrom-Json
            if ($json.game -and (Test-Path -LiteralPath $json.game)) { return [string]$json.game }
        }
    } catch { }
    $searchBases = @($WorkspaceRoot)
    $parentWs = Split-Path -Parent $WorkspaceRoot
    if ($parentWs) { $searchBases += $parentWs }
    foreach ($base in $searchBases) {
        foreach ($rel in @(
            'OverwatchClient\Overwatch\_retail_\Overwatch.exe',
            'Overwatch\_retail_\Overwatch.exe'
        )) {
            $p = Join-Path $base $rel
            if (Test-Path -LiteralPath $p) { return $p }
        }
    }
    return $null
}

function Read-ExactBytes {
    param($Stream, [int]$Count)
    $buf = New-Object byte[] $Count
    $read = 0
    while ($read -lt $Count) {
        $n = $Stream.Read($buf, $read, $Count - $read)
        if ($n -le 0) { throw 'SOCKS5 peer closed connection' }
        $read += $n
    }
    return $buf
}

function Test-Socks5TcpInline {
    param([int]$ProxyPort, [string]$TargetIp, [int]$TargetPort, [int]$TimeoutMs = 8000)
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $client = New-Object Net.Sockets.TcpClient
    try {
        $ar = $client.BeginConnect('127.0.0.1', $ProxyPort, $null, $null)
        if (-not $ar.AsyncWaitHandle.WaitOne($TimeoutMs)) { return $null }
        $client.EndConnect($ar)
        $client.ReceiveTimeout = $TimeoutMs
        $client.SendTimeout = $TimeoutMs
        $stream = $client.GetStream()
        $stream.Write([byte[]]@(5, 1, 0), 0, 3)
        $greet = Read-ExactBytes $stream 2
        if ($greet[0] -ne 5 -or $greet[1] -ne 0) { return $null }
        $ipBytes = ([Net.IPAddress]::Parse($TargetIp)).GetAddressBytes()
        $req = [byte[]]@(5, 1, 0, 1, $ipBytes[0], $ipBytes[1], $ipBytes[2], $ipBytes[3], [byte](($TargetPort -shr 8) -band 0xFF), [byte]($TargetPort -band 0xFF))
        $stream.Write($req, 0, $req.Length)
        $head = Read-ExactBytes $stream 4
        if ($head[0] -ne 5 -or $head[1] -ne 0) { return $null }
        if ($head[3] -eq 1) { $null = Read-ExactBytes $stream 6 }
        elseif ($head[3] -eq 4) { $null = Read-ExactBytes $stream 18 }
        elseif ($head[3] -eq 3) { $l = (Read-ExactBytes $stream 1)[0]; $null = Read-ExactBytes $stream ($l + 2) }
        $sw.Stop()
        return [math]::Round($sw.Elapsed.TotalMilliseconds, 1)
    }
    catch { return $null }
    finally { $client.Close() }
}

function Test-Socks5UdpInline {
    param([int]$ProxyPort, [string]$TargetIp = '1.1.1.1', [int]$TargetPort = 53, [int]$TimeoutMs = 8000)
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $ctl = New-Object Net.Sockets.TcpClient
    $udp = $null
    try {
        $ar = $ctl.BeginConnect('127.0.0.1', $ProxyPort, $null, $null)
        if (-not $ar.AsyncWaitHandle.WaitOne($TimeoutMs)) { return $null }
        $ctl.EndConnect($ar)
        $ctl.ReceiveTimeout = $TimeoutMs
        $ctl.SendTimeout = $TimeoutMs
        $stream = $ctl.GetStream()
        $stream.Write([byte[]]@(5, 1, 0), 0, 3)
        $greet = Read-ExactBytes $stream 2
        if ($greet[0] -ne 5 -or $greet[1] -ne 0) { return $null }
        $assoc = [byte[]]@(5, 3, 0, 1, 0, 0, 0, 0, 0, 0)
        $stream.Write($assoc, 0, $assoc.Length)
        $head = Read-ExactBytes $stream 4
        if ($head[0] -ne 5 -or $head[1] -ne 0 -or $head[3] -ne 1) { return $null }
        $bnd = Read-ExactBytes $stream 6
        $bndIp = "$($bnd[0]).$($bnd[1]).$($bnd[2]).$($bnd[3])"
        if ($bndIp -eq '0.0.0.0') { $bndIp = '127.0.0.1' }
        $bndPort = ([int]$bnd[4] -shl 8) -bor [int]$bnd[5]
        $udp = New-Object Net.Sockets.UdpClient
        $udp.Client.ReceiveTimeout = $TimeoutMs
        $ipBytes = ([Net.IPAddress]::Parse($TargetIp)).GetAddressBytes()
        # DNS A query for example.com
        $dns = [byte[]]@(0xab,0xcd,0x01,0x00,0x00,0x01,0x00,0x00,0x00,0x00,0x00,0x00,0x07,0x65,0x78,0x61,0x6d,0x70,0x6c,0x65,0x03,0x63,0x6f,0x6d,0x00,0x00,0x01,0x00,0x01)
        $pkt = New-Object byte[] (10 + $dns.Length)
        $pkt[3] = 1
        [Array]::Copy($ipBytes, 0, $pkt, 4, 4)
        $pkt[8] = [byte](($TargetPort -shr 8) -band 0xFF)
        $pkt[9] = [byte]($TargetPort -band 0xFF)
        [Array]::Copy($dns, 0, $pkt, 10, $dns.Length)
        $null = $udp.Send($pkt, $pkt.Length, $bndIp, $bndPort)
        $ep = New-Object Net.IPEndPoint([Net.IPAddress]::Any, 0)
        $reply = $udp.Receive([ref]$ep)
        if ($reply.Length -lt 14 -or $reply[0] -ne 0 -or $reply[1] -ne 0 -or $reply[3] -ne 1) { return $null }
        if ($reply[10] -ne 0xab -or $reply[11] -ne 0xcd -or (($reply[13] -band 0x0F) -ne 0)) { return $null }
        $sw.Stop()
        return [math]::Round($sw.Elapsed.TotalMilliseconds, 1)
    }
    catch { return $null }
    finally {
        if ($udp) { $udp.Close() }
        $ctl.Close()
    }
}

function Invoke-Captured {
    param(
        [Parameter(Mandatory = $true)][string]$FilePath,
        [string[]]$Arguments = @(),
        [int]$TimeoutMs = 60000,
        [string]$WorkingDirectory = $Root
    )
    $token = [guid]::NewGuid().ToString('N')
    $outFile = Join-Path $State ("capture-$token.out")
    $errFile = Join-Path $State ("capture-$token.err")
    try {
        $argStr = Format-WinArgs $Arguments
        if ($argStr) {
            $proc = Start-Process -FilePath $FilePath -ArgumentList $argStr `
                -WorkingDirectory $WorkingDirectory -WindowStyle Hidden `
                -RedirectStandardOutput $outFile -RedirectStandardError $errFile -PassThru
        } else {
            $proc = Start-Process -FilePath $FilePath `
                -WorkingDirectory $WorkingDirectory -WindowStyle Hidden `
                -RedirectStandardOutput $outFile -RedirectStandardError $errFile -PassThru
        }
        # Windows PowerShell 5.1 otherwise leaves ExitCode null for a process
        # that was not started with -Wait. Caching Handle populates it.
        $null = $proc.Handle
        if (-not $proc.WaitForExit($TimeoutMs)) {
            try { Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue } catch { }
            throw "Process timed out after $TimeoutMs ms: $FilePath"
        }
        $proc.Refresh()
        $stdout = if (Test-Path -LiteralPath $outFile) { [IO.File]::ReadAllText($outFile) } else { '' }
        $stderr = if (Test-Path -LiteralPath $errFile) { [IO.File]::ReadAllText($errFile) } else { '' }
        return [pscustomobject]@{ ExitCode = $proc.ExitCode; StdOut = $stdout; StdErr = $stderr }
    }
    finally {
        Remove-Item -LiteralPath $outFile, $errFile -Force -ErrorAction SilentlyContinue
    }
}

function Stop-TrackedProcess {
    param([string]$PidFile, [string]$ExpectedNamePattern)
    if (-not (Test-Path -LiteralPath $PidFile)) { return $false }
    $pidText = ([IO.File]::ReadAllText($PidFile)).Trim()
    Remove-Item -LiteralPath $PidFile -Force -ErrorAction SilentlyContinue
    if ($pidText -notmatch '^\d+$') { return $false }
    $tracked = Get-Process -Id ([int]$pidText) -ErrorAction SilentlyContinue
    if ($tracked -and $tracked.ProcessName -like $ExpectedNamePattern) {
        try {
            Stop-Process -Id $tracked.Id -Force -ErrorAction Stop
            try { Wait-Process -Id $tracked.Id -Timeout 5 -ErrorAction SilentlyContinue } catch { }
            return $true
        }
        catch { Write-WarnLine "结束 PID $pidText 时出错: $($_.Exception.Message)" }
    }
    return $false
}

function Get-TrackedPid {
    param([string]$PidFile, [string]$ExpectedNamePattern)
    if (-not (Test-Path -LiteralPath $PidFile)) { return $null }
    $text = ([IO.File]::ReadAllText($PidFile)).Trim()
    if ($text -notmatch '^\d+$') { return $null }
    $proc = Get-Process -Id ([int]$text) -ErrorAction SilentlyContinue
    if ($proc -and $proc.ProcessName -like $ExpectedNamePattern) { return $proc }
    return $null
}

function Read-ServerConfig {
    if (-not (Test-Path -LiteralPath $ServersFile)) { throw "缺少服务器配置: $ServersFile" }
    $cfg = [IO.File]::ReadAllText($ServersFile) | ConvertFrom-Json
    $enabled = @($cfg.servers | Where-Object { $_.enabled })
    if ($enabled.Count -eq 0) { throw 'servers.json 中没有 enabled=true 的服务器' }
    return $cfg
}

# ---------------------------------------------------------------------------
# UU: official game-specific acceleration through UU's own local CLI
# ---------------------------------------------------------------------------

function Invoke-UuCli([string[]]$CliArguments) {
    if (-not (Test-Path -LiteralPath $UuCli)) { throw "缺少 UU CLI: $UuCli" }
    $capture = Invoke-Captured -FilePath $UuCli -Arguments $CliArguments -TimeoutMs 30000
    if ($capture.ExitCode -ne 0) {
        throw "UU CLI 退出码 $($capture.ExitCode): $($capture.StdErr.Trim()) $($capture.StdOut.Trim())"
    }
    try { return ($capture.StdOut | ConvertFrom-Json) }
    catch { throw "UU CLI 未返回有效 JSON: $($capture.StdOut.Trim())" }
}

function Get-UuDoctor { return Invoke-UuCli @('--json', 'doctor') }
function Get-UuStatus { return Invoke-UuCli @('--json', 'status') }

function Show-UuStatus {
    if (-not (Test-Path -LiteralPath $UuCli)) {
        Write-WarnLine "UU CLI 不存在: $UuCli"
        return
    }
    try {
        $doc = Get-UuDoctor
        $data = $doc.data
        if ($null -eq $data) { $data = $doc }
        Write-Info "UU: installed=$($data.installed) running=$($data.running) service=$($data.serviceAvailable) state=$($data.status)"
        $status = Get-UuStatus
        $sdata = $status.data
        if ($null -eq $sdata) { $sdata = $status }
        $boosters = @($sdata.boosters)
        if ($boosters.Count -eq 0) {
            Write-Info 'UU: 当前没有加速中的游戏'
        }
        else {
            foreach ($booster in $boosters) {
                $line = ($booster | ConvertTo-Json -Depth 8 -Compress)
                Write-Info "UU booster: $line"
            }
        }
    }
    catch { Write-WarnLine $_.Exception.Message }
}

function Start-Uu {
    if (-not (Test-IsAdmin)) {
        throw 'UU 适配需要管理员权限（官方控制端、桥接授权及 Netch/进程模式或 TUN）。请从“以管理员身份运行”的终端/PowerShell 执行 start -Provider uu。'
    }
    $uuTarget = Get-UuRegionDefinition $Region
    $alreadyBoosted = $false
    $doc = Get-UuDoctor
    $ddata = if ($null -ne $doc.data) { $doc.data } else { $doc }
    if (-not ($ddata.installed -and $ddata.running -and $ddata.serviceAvailable)) {
        throw 'UU 服务未就绪。先启动并登录网易 UU 加速器，再重试 start。'
    }
    $before = Get-UuStatus
    $bdata = if ($null -ne $before.data) { $before.data } else { $before }
    $existing = @($bdata.boosters)
    $targetGameId = $uuTarget.GameId
    if ($existing.Count -gt 0) {
        $other = $false
        foreach ($b in $existing) {
            if ($b.gameId -and ($UuOwnedGameIds -notcontains $b.gameId)) { $other = $true }
        }
        if ($other) {
            throw 'UU 正在加速另一个游戏。请先在 UU 内停止该游戏，再运行启动命令。'
        }
        $matching = @($existing | Where-Object { $UuOwnedGameIds -contains $_.gameId })
        if ($matching.Count -gt 0) {
            $curGameId = [string]$matching[0].gameId
            $curNode = [string]$matching[0].nodeName
            $savedReg = if (Test-Path -LiteralPath $UuRegionFile) { ([IO.File]::ReadAllText($UuRegionFile)).Trim() } else { '' }
            $sameGame = ($curGameId -eq $targetGameId)
            $sameRegion = $sameGame -and (($curNode -match $uuTarget.NodeMatch) -or ($savedReg -eq $Region))
            if ($sameRegion) {
                Write-Good "UU 已在加速守望先锋 [$($uuTarget.Label)]（节点：$curNode）；下面刷新状态。"
                Show-UuStartResult
                $alreadyBoosted = $true
            }
            else {
                Write-Info "UU 当前在加速其他区服（节点：$curNode），先停止并切换到 [$($uuTarget.Label)]"
                $null = Invoke-UuCli @('--json', 'stop', '--id', $curGameId)
                Start-Sleep -Milliseconds 1200
            }
        }
    }

    if (-not $alreadyBoosted) {
        Write-Info "请求 UU 加速：守望先锋 / $($uuTarget.Label)（官方条目 $targetGameId）"
        $zs = Resolve-UuZoneServer $uuTarget
        $cliArgs = @('--json', 'start', '--id', $targetGameId)
        if ($zs[0] -and $zs[1]) { $cliArgs += @('--zone', $zs[0], '--server', $zs[1]) }
        $start = Invoke-UuCli $cliArgs
        if ($start -and $start.success -eq $false) {
            throw "UU start 返回失败: $($start | ConvertTo-Json -Depth 8 -Compress)"
        }
        for ($i = 0; $i -lt 15; $i++) {
            Start-Sleep -Milliseconds 1200
            $status = Get-UuStatus
            $sdata = if ($null -ne $status.data) { $status.data } else { $status }
            $ready = @($sdata.boosters | Where-Object { $_.gameId -eq $targetGameId -and $_.status -eq 'boosting' })
            if ($ready.Count -gt 0) { break }
        }
        Show-UuStartResult
    }
    Write-Utf8NoBom $UuRegionFile $Region
    if ($Frontend -eq 'netch') {
        if ((Get-TrackedPid $OssPid 'leigod-oss-core*') -or (Test-Path -LiteralPath $NodeState)) {
            Write-Info '检测到雷神适配正在运行，先停止它再切换到 UU'
            Stop-Leigod
        }
        Start-UuUpstream
        try {
            Start-NetchScene -Provider 'uu'
        }
        catch {
            Stop-Uu
            throw
        }
        Write-Good "UU [$($uuTarget.Label)] + Netch 适配已启动（仅 TCP，不自动拉起游戏）。请从 OpenWatch 启动器点 Play。"
        Set-ActiveAccelState -ActiveProvider 'uu' -ActiveRegion $Region -ActiveFrontend 'netch'
    }
    else {
        if ((Get-TrackedPid $OssPid 'leigod-oss-core*') -or (Test-Path -LiteralPath $NodeState)) {
            Write-Info '检测到雷神适配正在运行，先停止它再切换到 UU'
            Stop-Leigod
        }
        Start-UuAdapter
        Set-ActiveAccelState -ActiveProvider 'uu' -ActiveRegion $Region -ActiveFrontend 'mihomo'
        Write-Good "UU [$($uuTarget.Label)] + 内置 Mihomo TUN 适配已启动（不自动拉起游戏）。请从 OpenWatch 启动器点 Play。"
    }
}

function Show-UuStartResult {
    $status = Get-UuStatus
    $sdata = if ($null -ne $status.data) { $status.data } else { $status }
    $boosters = @($sdata.boosters)
    $target = @($boosters | Where-Object { $UuOwnedGameIds -contains $_.gameId })
    if ($target.Count -gt 0) {
        Write-Good "UU booster status=$($target[0].status)"
    }
    else {
        Write-WarnLine 'UU 当前没有目标游戏的 booster'
    }
    foreach ($booster in $boosters) {
        Write-Info ("game={0} node={1} mode={2} ping={3} loss={4} status={5}" -f `
            $booster.gameName, $booster.nodeName, $booster.nodeMode, $booster.ping, $booster.packetLoss, $booster.status)
    }
}

function Stop-UuBridge {
    $a = Stop-TrackedProcess $UuBridgePid 'node'
    if ($a) { Write-Good '已停止 UU 本地反代桥接' }
    return $a
}

function Get-UuGameProcess {
    $game = @(Get-Process -Name Overwatch -ErrorAction SilentlyContinue |
        Sort-Object StartTime -Descending)
    if ($game.Count -eq 0) { return $null }
    return $game[0]
}

function Start-UuBridge {
    $node = Get-NodeExe
    if (-not $node) { throw '找不到 Node.js。安装 Node.js 22+ 或设置 OPENWATCH_NODE。' }
    foreach ($file in @($UuBridge, $UuProbe)) {
        if (-not (Test-Path -LiteralPath $file)) { throw "缺少 UU 桥接组件: $file" }
    }
    $game = Get-UuGameProcess
    if ($game) {
        Write-Utf8NoBom $UuGamePid ([string]$game.Id)
        Write-Info "检测到已运行的 Overwatch.exe（PID=$($game.Id)），UU 桥接将立即接入 UU 通道"
    }
    else {
        Remove-Item -LiteralPath $UuGamePid -Force -ErrorAction SilentlyContinue
        Write-Info '当前未运行 Overwatch.exe（已禁用自动拉起游戏，避免缺少启动器参数导致黑屏）。'
        Write-Info '请从 OpenWatch 启动器点击 Play：启动器会正常加载参数并拉起游戏，UU 桥接在 1.5 秒内自动接管。'
    }

    $outLog = Join-Path $State 'uu-bridge.stdout.log'
    $errLog = Join-Path $State 'uu-bridge.stderr.log'
    $bridgeArgs = @(
        $UuBridge,
        '--listen-port', [string]$UuSocksPort,
        '--auto-detect-process', 'Overwatch.exe',
        '--direct-fallback',
        '--verbose'
    )
    $proc = Start-Process -FilePath $node -ArgumentList (Format-WinArgs $bridgeArgs) -WorkingDirectory $Root `
        -WindowStyle Hidden -RedirectStandardOutput $outLog -RedirectStandardError $errLog -PassThru
    Write-Utf8NoBom $UuBridgePid ([string]$proc.Id)
    $ready = $false
    for ($i = 0; $i -lt 20; $i++) {
        if ($proc.HasExited) { break }
        if (Test-LocalPort $UuSocksPort 200) { $ready = $true; break }
        Start-Sleep -Milliseconds 250
    }
    if (-not $ready) {
        Stop-UuBridge | Out-Null
        throw "UU SOCKS5 桥接未就绪，请查看 state\uu-bridge.stderr.log 和 state\uu-bridge.stdout.log"
    }
    Write-Good "UU 本地反代桥接已就绪: 127.0.0.1:$UuSocksPort -> 127.0.0.1:1111（动态追踪 Overwatch.exe）"
}

function Test-UuBridgeTunnel {
    $node = Get-NodeExe
    if ($Region -in @('sh', 'cn')) {
        $cnTargets = if ($Region -eq 'sh') { @('150.158.106.142', '43.249.194.61') } else { @('43.249.194.61', '150.158.106.142') }
        $lastErr = ''
        foreach ($tip in $cnTargets) {
            $probeArgs = @($UuProbe, '--proxy-port', [string]$UuSocksPort, '--timeout-ms', '8000', '--target-host', $tip, '--target-port', '13726', '--no-tls')
            $cap = Invoke-Captured -FilePath $node -Arguments $probeArgs -TimeoutMs 12000
            if ($cap.ExitCode -eq 0) {
                try {
                    $result = $cap.StdOut | ConvertFrom-Json
                    if ($result.ok) {
                        Write-Good "UU 国服 TCP 通道验证成功: ${tip}:13726，$($result.elapsed_ms) ms"
                        return
                    }
                } catch { }
            }
            $lastErr = "$($cap.StdOut.Trim()) $($cap.StdErr.Trim())".Trim()
        }
        throw "UU 国服隧道探针验证失败（已尝试 $($cnTargets -join ', ')）: $lastErr"
    }
    $probeArgs = @($UuProbe, '--proxy-port', [string]$UuSocksPort, '--timeout-ms', '8000')
    $cap = Invoke-Captured -FilePath $node -Arguments $probeArgs -TimeoutMs 12000
    if ($cap.ExitCode -ne 0) {
        throw "UU 隧道探针验证失败: $($cap.StdOut.Trim()) $($cap.StdErr.Trim())"
    }
    try { $result = $cap.StdOut | ConvertFrom-Json }
    catch { throw "UU 隧道探针返回无效 JSON: $($cap.StdOut.Trim())" }
    if (-not $result.ok) { throw "UU 隧道探针未通过: $($cap.StdOut.Trim())" }
    Write-Good "UU 节点 TCP 通道验证成功: TLS $($result.protocol)，$($result.elapsed_ms) ms，对端 $($result.peer)"
}

function Start-UuUpstream {
    Stop-TrackedProcess $MihomoPid 'mihomo' | Out-Null
    Stop-UuBridge | Out-Null
    Start-Sleep -Milliseconds 500
    Start-UuBridge
    if (Get-UuGameProcess) {
        Test-UuBridgeTunnel
    }
    else {
        Write-Info '等待你在 OpenWatch 启动器中点击 Play 启动游戏；游戏拉起后将自动切入 UU 加速通道。'
    }
}

function Start-UuAdapter {
    try {
        Start-UuUpstream
        Write-Info '启动专用 TUN；只将 OpenWatch 社区服的 TCP 游戏端口交给 UU 节点'
        $mihomoProc = Start-MihomoTun -UpstreamPort $UuSocksPort -EnableUdp $false
        $ready = $false
        for ($i = 0; $i -lt 30; $i++) {
            if ($mihomoProc.HasExited) { break }
            $adapter = Get-NetAdapter -Name $TunName -ErrorAction SilentlyContinue
            if ($adapter -and $adapter.Status -eq 'Up') { $ready = $true; break }
            Start-Sleep -Milliseconds 500
        }
        if (-not $ready) { throw '独立 TUN OWAccel 未就绪，请查看 state\mihomo.stderr.log' }
        Write-Good 'UU 专用 TUN OWAccel 已就绪'
        Show-UuAdapterStatus
    }
    catch {
        Stop-TrackedProcess $MihomoPid 'mihomo' | Out-Null
        Stop-UuBridge | Out-Null
        throw
    }
}

function Show-UuAdapterStatus {
    $bridge = Get-TrackedPid $UuBridgePid 'node'
    $game = Get-UuGameProcess
    Write-Info ("UU adapter: bridge={0} socks={1} local_proxy={2} gamePid={3}" -f `
        $(if ($bridge) { "PID $($bridge.Id)" } else { 'off' }), `
        (Test-LocalPort $UuSocksPort 200), (Test-LocalPort 1111 200), `
        $(if ($game) { $game.Id } else { 'none' }))
}

function Stop-Uu {
    $tunStopped = Stop-TrackedProcess $MihomoPid 'mihomo'
    Stop-UuBridge | Out-Null
    Remove-Item -LiteralPath $UuGamePid, $UuRegionFile -Force -ErrorAction SilentlyContinue
    Clear-ActiveAccelState -OnlyProvider 'uu'
    if ($tunStopped) { Write-Good '已停止 UU 路径的独立 Mihomo TUN' }
    foreach ($log in @('uu-bridge.stdout.log', 'uu-bridge.stderr.log')) {
        Remove-Item -LiteralPath (Join-Path $State $log) -Force -ErrorAction SilentlyContinue
    }
    Start-Sleep -Milliseconds 500
    if (-not (Test-Path -LiteralPath $UuCli)) { return }
    try {
        $status = Get-UuStatus
        $sdata = if ($null -ne $status.data) { $status.data } else { $status }
        $targets = @($sdata.boosters | Where-Object { $UuOwnedGameIds -contains $_.gameId })
        if ($targets.Count -eq 0) {
            Write-Info 'UU: 目标游戏当前未在加速，无需停止'
            return
        }
        foreach ($t in $targets) {
            $stop = Invoke-UuCli @('--json', 'stop', '--id', [string]$t.gameId)
            if ($stop -and $stop.success -eq $false) { throw "UU stop 返回失败: $($stop | ConvertTo-Json -Compress)" }
        }
        Write-Good '已请求 UU 停止加速守望先锋'
    }
    catch { Write-WarnLine $_.Exception.Message }
}

function Start-OpenWatchGame {
    $game = Get-OpenWatchGameExe
    if (-not $game) { throw '找不到 Overwatch.exe。请先在 OpenWatchLauncher 的 Settings 中设置好 OW1 1.74 游戏路径，或将其放到 OverwatchClient\Overwatch\_retail_\Overwatch.exe。' }
    $running = Get-Process -Name Overwatch -ErrorAction SilentlyContinue
    if ($running) {
        Write-Info "游戏进程已经在运行: PID $($running.Id -join ',')"
        return
    }
    Start-Process -FilePath $game -WorkingDirectory (Split-Path -Parent $game)
    Write-Good '已启动守望先锋游戏进程；请继续使用 OpenWatch 进入社区服'
}

# ---------------------------------------------------------------------------
# Leigod: live node credentials -> unmodified OSS core -> dedicated TUN
# ---------------------------------------------------------------------------

function Get-LeigodCandidates {
    $node = Get-NodeExe
    $logDir = Get-LeigodLogDir
    $cloudError = ''
    if ($node -and (Test-Path -LiteralPath $CloudNode)) {
        $cloudArgs = @($CloudNode, '--region', $Region, '--line-type', [string]$LeigodLineType)
        if ($LeigodLineId -gt 0) { $cloudArgs += @('--line-id', [string]$LeigodLineId) }
        if ($logDir) { $cloudArgs += @('--log-dir', $logDir) }
        $oldLogDirEnv = $env:LEIGOD_LOG_DIR
        try {
            if ($logDir) { $env:LEIGOD_LOG_DIR = $logDir }
            $cap = Invoke-Captured -FilePath $node -Arguments $cloudArgs -TimeoutMs 45000
        } finally {
            $env:LEIGOD_LOG_DIR = $oldLogDirEnv
        }
        if ($cap.ExitCode -eq 0) {
            try {
                $parsed = $cap.StdOut.Trim() | ConvertFrom-Json
                $cloudList = @($parsed)
                if ($cloudList.Count -gt 0 -and $cloudList[0].user -and $cloudList[0].token -and $cloudList[0].ip) {
                    foreach ($item in $cloudList) {
                        $item | Add-Member -NotePropertyName origin -NotePropertyValue 'cloud' -Force
                    }
                    Write-Good "已通过当前雷神登录会话向官方云端申请到 [$Region] 新鲜节点凭据（$($cloudList[0].ip):$($cloudList[0].port)，线路 $($cloudList[0].line_id) $($cloudList[0].line_title)）"
                    return $cloudList
                }
                $cloudError = '云端响应缺少节点字段'
            }
            catch { $cloudError = "云端响应解析失败: $($_.Exception.Message)" }
        }
        else {
            $cloudError = "$($cap.StdErr.Trim()) $($cap.StdOut.Trim())".Trim()
        }
        if ($cloudError) { Write-WarnLine "官方云端取节点失败，改查本机 SDK 进程: $cloudError" }
    }

    $python = Get-PythonExe
    if (-not $python) { throw "找不到 Python 3。设置环境变量 LEIGOD_PYTHON 指向 python.exe。$cloudError" }
    if (-not (Test-Path -LiteralPath $Extractor)) { throw "缺少提取器: $Extractor。$cloudError" }
    $cap = Invoke-Captured -FilePath $python -Arguments @('-B', $Extractor, '--json') -TimeoutMs 180000
    if ($cap.ExitCode -ne 0) {
        throw "雷神节点获取失败（云端: $cloudError；SDK内存: $($cap.StdErr.Trim()) $($cap.StdOut.Trim())）"
    }
    $parsed = $cap.StdOut | ConvertFrom-Json
    $list = @($parsed)
    if ($list.Count -eq 0) { throw '提取器没有返回雷神节点候选' }
    foreach ($item in $list) {
        $item | Add-Member -NotePropertyName origin -NotePropertyValue 'sdk-memory' -Force
    }
    return $list
}

function Start-LeigodBridge {
    param($Node)
    if (-not (Test-Path -LiteralPath $OssExe)) { throw "缺少雷神 OSS 核心: $OssExe" }
    $oldUser = $env:LEIGOD_USER
    $oldPass = $env:LEIGOD_PASS
    $oldUpstream = $env:LEIGOD_UPSTREAM
    try {
        # Start-Process inherits this block's environment; credentials are never
        # placed in the child's command line.
        $env:LEIGOD_USER = [string]$Node.user
        $env:LEIGOD_PASS = [string]$Node.token
        $env:LEIGOD_UPSTREAM = "$($Node.ip):$($Node.port)"
        $ossArgs = @(
            '-mode', 'bridge',
            '-routing', 'global',
            '-socks5', "127.0.0.1:$SocksPort",
            '-api', "127.0.0.1:$ApiPort",
            '-upstream', "$($Node.ip):$($Node.port)",
            '-timeout', '10s',
            # Never fall back to the machine's direct/proxy route: a probe
            # must prove that this Leigod node actually carries the traffic.
            '-tcp-fallback=false',
            '-verbose'
        )
        $spares = @($Node.spares)
        if ($spares.Count -gt 0) {
            $ossArgs += @('-spare', ($spares -join ','))
        }
        $outLog = Join-Path $State 'leigod-oss.stdout.log'
        $errLog = Join-Path $State 'leigod-oss.stderr.log'
        $proc = Start-Process -FilePath $OssExe -ArgumentList (Format-WinArgs $ossArgs) -WorkingDirectory $Root `
            -WindowStyle Hidden -RedirectStandardOutput $outLog -RedirectStandardError $errLog -PassThru
    }
    finally {
        $env:LEIGOD_USER = $oldUser
        $env:LEIGOD_PASS = $oldPass
        $env:LEIGOD_UPSTREAM = $oldUpstream
    }
    Write-Utf8NoBom $OssPid ([string]$proc.Id)
    return $proc
}

function Get-JoinLogDiscoveredIps([string]$Reg, [string[]]$SeedIps) {
    $discovered = New-Object System.Collections.Generic.List[string]
    try {
        if (-not $env:LOCALAPPDATA) { return @() }
        $installsDir = Join-Path $env:LOCALAPPDATA 'OpenWatch\PlayerClient\installs'
        if (-not (Test-Path -LiteralPath $installsDir)) { return @() }
        $seedSet = New-Object 'System.Collections.Generic.HashSet[string]'
        foreach ($s in $SeedIps) { [void]$seedSet.Add($s) }
        if ($Reg -eq 'na') { [void]$seedSet.Add('glorpwatch.duckdns.org') }

        $logs = Get-ChildItem -LiteralPath $installsDir -Filter 'openwatch-join.log' -Recurse -ErrorAction SilentlyContinue
        foreach ($lf in $logs) {
            $inTarget = $false
            foreach ($line in [IO.File]::ReadLines($lf.FullName)) {
                if ($line -match 'Launcher account ready for ([^:\s]+):') {
                    $srvHost = $Matches[1].Trim()
                    $inTarget = $seedSet.Contains($srvHost)
                    continue
                }
                if (-not $inTarget) { continue }
                if ($line -match '\[route\] The game goes through .* to (\d{1,3}(?:\.\d{1,3}){3}):\d+') {
                    $ip = $Matches[1]
                    if (-not $discovered.Contains($ip)) { $discovered.Add($ip) }
                }
                elseif ($line -match '\[voice\] The game may reach the built-in voice server at (\d{1,3}(?:\.\d{1,3}){3})') {
                    $ip = $Matches[1]
                    if (-not $discovered.Contains($ip)) { $discovered.Add($ip) }
                }
                elseif ($line -match '\[lobby-filter\] Proxying .* to (\d{1,3}(?:\.\d{1,3}){3}):\d+') {
                    $ip = $Matches[1]
                    if (-not $discovered.Contains($ip)) { $discovered.Add($ip) }
                }
            }
        }
    } catch { }
    return @($discovered)
}

function Get-RegionFromServerLabel([string]$Label, [string]$HostName) {
    $l = ("$Label $HostName").ToLowerInvariant()
    if ($HostName -eq '150.158.106.142' -or $l -match 'shanghai|上海') { return 'sh' }
    if ($HostName -eq '43.249.194.61' -or $l -match '\bchina\b|\bgbs\b|国服|中国|济南') { return 'cn' }
    if ($HostName -eq '35.213.172.108' -or $l -match 'singapore|\bsg\b|新加坡') { return 'sg' }
    if ($l -match 'japan|tokyo|osaka|\bjp\b|日本|日服') { return 'jp' }
    if ($l -match 'korea|seoul|\bkr\b|韩国|韩服') { return 'kr' }
    if ($l -match 'taiwan|taipei|hong\s*kong|\bhk\b|\btw\b|台湾|香港|港服|台服') { return 'tw' }
    if ($HostName -in @('glorpwatch.duckdns.org','132.145.201.135','159.195.232.123','172.234.43.81','172.233.155.136') -or $l -match '\bna\b|glorp|america|\bus\b|北美|美东|美西') { return 'na' }
    if ($HostName -in @('35.207.93.2','104.111.32.148','62.83.128.108','188.186.15.103') -or $l -match '\beu\b|frankfurt|europe|德国|欧服') { return 'eu' }
    if ($HostName -eq '203.84.232.104' -or $l -match '\boce\b|sydney|australia|zealand|澳服|大洋洲') { return 'oce' }
    return ''
}

function Resolve-HostToIpv4List([string]$HostName) {
    $out = New-Object System.Collections.Generic.List[string]
    if ([string]::IsNullOrWhiteSpace($HostName)) { return @() }
    $h = $HostName.Trim()
    if ($h -match '^\d{1,3}(\.\d{1,3}){3}$') {
        $out.Add($h)
        return @($out)
    }
    try {
        $recs = Resolve-DnsName -Name $h -Type A -ErrorAction SilentlyContinue | Where-Object { $_.IPAddress }
        foreach ($r in $recs) {
            if (-not $out.Contains([string]$r.IPAddress)) { $out.Add([string]$r.IPAddress) }
        }
    } catch { }
    return @($out)
}

function Get-SyncedAndActiveRegionIps([string]$Reg) {
    $found = New-Object System.Collections.Generic.List[string]
    if (-not $env:LOCALAPPDATA) { return @() }
    $pcDir = Join-Path $env:LOCALAPPDATA 'OpenWatch\PlayerClient'

    # 1. Decode synced-servers.json (automatically picks up newly launched JP/KR/HK/TW/NA/EU servers)
    try {
        $sf = Join-Path $pcDir 'synced-servers.json'
        if (Test-Path -LiteralPath $sf) {
            $outer = [IO.File]::ReadAllText($sf, [Text.Encoding]::UTF8) | ConvertFrom-Json
            if ($outer.envelope) {
                $envJson = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($outer.envelope)) | ConvertFrom-Json
                if ($envJson.release) {
                    $b64 = [string]$envJson.release
                    $pad = (4 - ($b64.Length % 4)) % 4
                    if ($pad -gt 0) { $b64 += ('=' * $pad) }
                    $rel = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($b64)) | ConvertFrom-Json
                    foreach ($srv in @($rel.servers)) {
                        $addr = [string]$srv.address
                        $hostPart = ($addr -split ':')[0]
                        $srvReg = Get-RegionFromServerLabel ([string]$srv.label) $hostPart
                        if ($srvReg -eq $Reg -or ($Reg -in @('sh', 'cn') -and $srvReg -in @('sh', 'cn'))) {
                            foreach ($ip in @(Resolve-HostToIpv4List $hostPart)) {
                                if (-not $found.Contains($ip)) { $found.Add($ip) }
                            }
                        }
                    }
                }
            }
        }
    } catch { }

    # 2. Check currently selected server in settings.json (supports private/unlisted SH/CN/JP/KR/HK/TW servers!)
    try {
        $st = Join-Path $pcDir 'settings.json'
        if (Test-Path -LiteralPath $st) {
            $sj = [IO.File]::ReadAllText($st, [Text.Encoding]::UTF8) | ConvertFrom-Json
            if ($sj.server) {
                $hostPart = ([string]$sj.server -split ':')[0]
                $detectedReg = Get-RegionFromServerLabel '' $hostPart
                # Include if it matches this region (or domestic sh/cn pair), OR if it's an unknown custom server
                $sameDomestic = ($Reg -in @('sh', 'cn') -and $detectedReg -in @('sh', 'cn'))
                if ($detectedReg -eq $Reg -or $sameDomestic -or ([string]::IsNullOrEmpty($detectedReg) -and $Reg -in @('sh','cn','jp','kr','tw'))) {
                    foreach ($ip in @(Resolve-HostToIpv4List $hostPart)) {
                        if (-not $found.Contains($ip)) { $found.Add($ip) }
                    }
                }
            }
        }
    } catch { }
    return @($found)
}

function Get-RegionTargetIps([string]$Reg) {
    $map = @{
        sh  = @('150.158.106.142', '43.249.194.61')
        cn  = @('43.249.194.61', '150.158.106.142')
        sg  = @('35.213.172.108')
        na  = @('172.233.155.136', '172.234.43.81', '132.145.201.135', '159.195.232.123')
        eu  = @('35.207.93.2', '104.111.32.148')
        oce = @('203.84.232.104')
        kr  = @()
        jp  = @()
        tw  = @()
    }
    $ips = New-Object System.Collections.Generic.List[string]
    if ($map.ContainsKey($Reg)) {
        foreach ($ip in $map[$Reg]) { if (-not $ips.Contains($ip)) { $ips.Add($ip) } }
    } else {
        $cfg = Read-ServerConfig
        foreach ($srv in @($cfg.servers | Where-Object { $_.enabled })) {
            if (-not $ips.Contains([string]$srv.ip)) { $ips.Add([string]$srv.ip) }
        }
    }
    if ($Reg -eq 'na') {
        foreach ($gip in @(Resolve-HostToIpv4List 'glorpwatch.duckdns.org')) {
            if (-not $ips.Contains($gip)) { $ips.Add($gip) }
        }
    }
    foreach ($sip in @(Get-SyncedAndActiveRegionIps -Reg $Reg)) {
        if (-not $ips.Contains($sip)) { $ips.Add($sip) }
    }
    # For jp/kr/tw when no regional server is published or selected yet, keep SG as fallback so Mihomo config stays valid.
    if ($ips.Count -eq 0) { $ips.Add('35.213.172.108') }
    # Auto-discover split match/voice IPs recorded by OpenWatchLauncher (e.g. Glorp UDP route IP)
    $extra = @(Get-JoinLogDiscoveredIps -Reg $Reg -SeedIps @($ips))
    foreach ($eip in $extra) {
        if (-not $ips.Contains($eip)) { $ips.Add($eip) }
    }
    return @($ips)
}

function New-MihomoConfiguration {
    param(
        [int]$UpstreamPort = $SocksPort,
        [bool]$EnableUdp = $true
    )
    $cfg = Read-ServerConfig
    $targetIps = @(Get-RegionTargetIps -Reg $Region)
    $oopzIps = @('43.146.61.38', '43.152.143.98', '43.174.53.135', '43.174.224.87', '43.174.225.87')
    $detectedOopzPort = 0
    if ($WithOopz) {
        $detectedOopzPort = Get-LocalOopzProxyPort
        if ($detectedOopzPort -le 0) {
            Write-WarnLine '未检测到本机代理端口（如 Clash 7897/7890），本次将跳过 OOPZ 分流规则。'
        }
    }
    $useOopz = $WithOopz -and ($detectedOopzPort -gt 0)
    $physAdapter = Get-DefaultPhysicalAdapter
    $sb = New-Object Text.StringBuilder
    [void]$sb.AppendLine('# Generated by OpenWatchAccel.ps1; do not add credentials here.')
    [void]$sb.AppendLine('mode: rule')
    [void]$sb.AppendLine('log-level: info')
    [void]$sb.AppendLine('ipv6: false')
    [void]$sb.AppendLine('allow-lan: false')
    if ($EnableUdp) {
        [void]$sb.AppendLine('find-process-mode: off')
    } else {
        # UU TCP-only mode needs PROCESS-NAME,node.exe bypass so pre-game
        # launcher passthrough never loops back into OWAccel.
        [void]$sb.AppendLine('find-process-mode: strict')
    }
    [void]$sb.AppendLine('profile:')
    [void]$sb.AppendLine('  store-selected: false')
    [void]$sb.AppendLine('  store-fake-ip: false')
    [void]$sb.AppendLine('proxies:')
    [void]$sb.AppendLine('  - name: OW-ACCEL')
    [void]$sb.AppendLine('    type: socks5')
    [void]$sb.AppendLine('    server: 127.0.0.1')
    [void]$sb.AppendLine("    port: $UpstreamPort")
    [void]$sb.AppendLine("    udp: $($EnableUdp.ToString().ToLowerInvariant())")
    if ($useOopz) {
        [void]$sb.AppendLine('  - name: OW-CLASH-OOPZ')
        [void]$sb.AppendLine('    type: socks5')
        [void]$sb.AppendLine('    server: 127.0.0.1')
        [void]$sb.AppendLine("    port: $detectedOopzPort")
        [void]$sb.AppendLine('    udp: true')
    }
    [void]$sb.AppendLine('  - name: OW-DIRECT')
    [void]$sb.AppendLine('    type: direct')
    if ($physAdapter) {
        $escapedIf = $physAdapter.Replace("'", "''")
        [void]$sb.AppendLine("    interface-name: '$escapedIf'")
    }
    [void]$sb.AppendLine('tun:')
    [void]$sb.AppendLine('  enable: true')
    [void]$sb.AppendLine("  stack: $TunStack")
    [void]$sb.AppendLine("  device: $TunName")
    [void]$sb.AppendLine('  mtu: 1500')
    [void]$sb.AppendLine('  auto-route: true')
    [void]$sb.AppendLine('  auto-detect-interface: false')
    [void]$sb.AppendLine('  strict-route: false')
    [void]$sb.AppendLine('  route-address:')
    foreach ($ip in $targetIps) {
        [void]$sb.AppendLine("    - '$ip/32'")
    }
    if ($useOopz) {
        foreach ($oip in $oopzIps) {
            [void]$sb.AppendLine("    - '$oip/32'")
        }
    }
    [void]$sb.AppendLine('rules:')
    if (-not $EnableUdp) {
        [void]$sb.AppendLine('  - PROCESS-NAME,node.exe,OW-DIRECT')
    }
    foreach ($ip in $targetIps) {
        if ($EnableUdp) {
            # Dedicated OpenWatch game/lobby/voice server IPs: route the entire /32
            # (all TCP+UDP ports incl. 13724, 13726, 13729, 5222, 13730, 3850-4873)
            # so non-listed voice/lobby ports never fall into MATCH,DIRECT and loopback-fail.
            [void]$sb.AppendLine("  - IP-CIDR,$ip/32,OW-ACCEL,no-resolve")
        } else {
            foreach ($port in @($cfg.ports.tcp)) {
                [void]$sb.AppendLine("  - AND,((NETWORK,TCP),(DST-PORT,$port),(IP-CIDR,$ip/32,no-resolve)),OW-ACCEL")
            }
            [void]$sb.AppendLine("  - AND,((NETWORK,TCP),(DST-PORT,5222/13729),(IP-CIDR,$ip/32,no-resolve)),OW-ACCEL")
        }
    }
    if ($useOopz) {
        [void]$sb.AppendLine('  - DOMAIN-SUFFIX,oopz.cn,OW-CLASH-OOPZ')
        foreach ($oip in $oopzIps) {
            [void]$sb.AppendLine("  - IP-CIDR,$oip/32,OW-CLASH-OOPZ,no-resolve")
        }
    }
    [void]$sb.AppendLine('  - MATCH,OW-DIRECT')
    return $sb.ToString()
}

function Test-MihomoConfiguration {
    param(
        [int]$UpstreamPort = $SocksPort,
        [bool]$EnableUdp = $true
    )
    $text = New-MihomoConfiguration -UpstreamPort $UpstreamPort -EnableUdp $EnableUdp
    Write-Utf8NoBom $MihomoConfig $text
    $cap = Invoke-Captured -FilePath $MihomoExe -Arguments @('-t', '-d', $State, '-f', $MihomoConfig) -TimeoutMs 30000
    if ($cap.ExitCode -ne 0) {
        throw "Mihomo 配置校验失败: $($cap.StdErr.Trim()) $($cap.StdOut.Trim())"
    }
}

function Start-MihomoTun {
    param(
        [int]$UpstreamPort = $SocksPort,
        [bool]$EnableUdp = $true
    )
    Test-MihomoConfiguration -UpstreamPort $UpstreamPort -EnableUdp $EnableUdp
    $outLog = Join-Path $State 'mihomo.stdout.log'
    $errLog = Join-Path $State 'mihomo.stderr.log'
    $proc = Start-Process -FilePath $MihomoExe -ArgumentList (Format-WinArgs @('-d', $State, '-f', $MihomoConfig)) `
        -WorkingDirectory $Root -WindowStyle Hidden -RedirectStandardOutput $outLog `
        -RedirectStandardError $errLog -PassThru
    Write-Utf8NoBom $MihomoPid ([string]$proc.Id)
    return $proc
}

function Wait-LeigodBridgeReady {
    param($Proc, [int]$Seconds = 10)
    for ($i = 0; $i -lt ($Seconds * 2); $i++) {
        if ($Proc.HasExited) { return $false }
        if ((Test-LocalPort $SocksPort) -and (Test-LocalPort $ApiPort)) { return $true }
        Start-Sleep -Milliseconds 500
    }
    return $false
}

function Test-LeigodBridgePath {
    param([string]$TargetIp, [int]$TargetPort)
    $python = Get-PythonExe
    if ($python -and (Test-Path -LiteralPath $Probe)) {
        $cap = Invoke-Captured -FilePath $python -Arguments @(
            '-B', $Probe, '--proxy', "127.0.0.1:$SocksPort",
            '--target', "${TargetIp}:$TargetPort", '--timeout', '8'
        ) -TimeoutMs 15000
        if ($cap.ExitCode -eq 0) {
            try {
                $result = $cap.StdOut | ConvertFrom-Json
                if ($result.ok -eq $true) {
                    Write-Good "雷神经节点 TCP 探针成功: $TargetIp`:$TargetPort，$($result.tcp_ms) ms"
                    return $true
                }
            }
            catch { }
        }
        return $false
    }
    $ms = Test-Socks5TcpInline -ProxyPort $SocksPort -TargetIp $TargetIp -TargetPort $TargetPort -TimeoutMs 8000
    if ($null -ne $ms) {
        Write-Good "雷神经节点 TCP 探针成功（内置）: $TargetIp`:$TargetPort，$ms ms"
        return $true
    }
    return $false
}

function Test-LeigodBridgeUdp {
    param([string]$TargetIp = '1.1.1.1', [int]$TargetPort = 53)
    $python = Get-PythonExe
    if ($python -and (Test-Path -LiteralPath $UdpProbe)) {
        $cap = Invoke-Captured -FilePath $python -Arguments @(
            '-B', $UdpProbe, '--proxy', "127.0.0.1:$SocksPort",
            '--target', "${TargetIp}:$TargetPort", '--timeout', '8'
        ) -TimeoutMs 15000
        if ($cap.ExitCode -eq 0) {
            try {
                $result = $cap.StdOut | ConvertFrom-Json
                if ($result.ok -eq $true) {
                    Write-Good "雷神节点 UDP 中继探针成功: DNS $TargetIp`:$TargetPort，$($result.udp_ms) ms"
                    return $true
                }
            }
            catch { }
        }
        return $false
    }
    $ms = Test-Socks5UdpInline -ProxyPort $SocksPort -TargetIp $TargetIp -TargetPort $TargetPort -TimeoutMs 8000
    if ($null -ne $ms) {
        Write-Good "雷神节点 UDP 中继探针成功（内置）: DNS $TargetIp`:$TargetPort，$ms ms"
        return $true
    }
    return $false
}

function Stop-LeigodCloudSession {
    $node = Get-NodeExe
    if (-not $node -or -not (Test-Path -LiteralPath $CloudNode)) { return $false }
    $logDir = Get-LeigodLogDir
    $pauseArgs = @($CloudNode, '--pause')
    if ($logDir) { $pauseArgs += @('--log-dir', $logDir) }
    $oldLogDirEnv = $env:LEIGOD_LOG_DIR
    try {
        if ($logDir) { $env:LEIGOD_LOG_DIR = $logDir }
        $cap = Invoke-Captured -FilePath $node -Arguments $pauseArgs -TimeoutMs 20000
    } finally {
        $env:LEIGOD_LOG_DIR = $oldLogDirEnv
    }
    if ($cap.ExitCode -ne 0) {
        Write-WarnLine "雷神云端会话暂停失败: $($cap.StdErr.Trim())"
        return $false
    }
    try {
        $result = $cap.StdOut.Trim() | ConvertFrom-Json
        if ($result.ok -eq $true) {
            Write-Good '已暂停由适配器申请的雷神加速会话，停止期间不继续计时'
            return $true
        }
    }
    catch { }
    Write-WarnLine '雷神云端会话暂停返回异常，请在雷神界面确认状态'
    return $false
}

function Show-LeigodStatus {
    $mproc = Get-TrackedPid $MihomoPid 'mihomo'
    $oproc = Get-TrackedPid $OssPid 'leigod-oss-core*'
    $label = if ($Frontend -eq 'netch') { '雷神上游' } else { 'Shared TUN adapter' }
    Write-Info ("$label`: mihomo={0} leigod_oss={1} leigod_socks={2} leigod_api={3}" -f `
        $(if ($mproc) { "PID $($mproc.Id)" } else { 'off' }), `
        $(if ($oproc) { "PID $($oproc.Id)" } else { 'off' }), `
        (Test-LocalPort $SocksPort), (Test-LocalPort $ApiPort))
    if ($Frontend -ne 'netch') {
        $adapter = Get-NetAdapter -Name $TunName -ErrorAction SilentlyContinue
        if ($adapter) { Write-Good "TUN 网卡 $TunName 已存在 (ifIndex=$($adapter.ifIndex), status=$($adapter.Status))" }
        else { Write-Info "TUN 网卡 $TunName 未创建" }
    }
    if ($Frontend -ne 'netch' -and $mproc) {
        $activeTargets = @(Get-RegionTargetIps -Reg $Region)
        foreach ($tip in $activeTargets) {
            $prefix = "$tip/32"
            $routes = @(Get-NetRoute -AddressFamily IPv4 -DestinationPrefix $prefix -ErrorAction SilentlyContinue)
            if ($routes.Count -gt 0) {
                foreach ($route in $routes) {
                    Write-Info "路由 $prefix -> ifIndex=$($route.ifIndex) nextHop=$($route.NextHop)"
                }
            }
            else { Write-WarnLine "未找到路由 $prefix" }
        }
    }
    if (Test-Path -LiteralPath $NodeState) {
        try {
            $node = [IO.File]::ReadAllText($NodeState) | ConvertFrom-Json
            Write-Info "已缓存节点元数据: $($node.ip):$($node.port)，获得时间 $($node.obtained_at)；凭据不显示"
        }
        catch { }
    }
}

function Start-Leigod {
    if (-not (Test-IsAdmin)) {
        throw '雷神路径需要管理员权限来运行 Netch 进程模式或独立 TUN，并需要读取雷神客户端的登录会话日志。请右键“以管理员身份运行”终端或 PowerShell，再执行 start -Provider leigod。'
    }
    if (-not (Test-Path -LiteralPath $MihomoExe)) { throw "缺少 Mihomo: $MihomoExe" }
    # Starting Leigod replaces any active adapter path without leaving UU's
    # booster or local bridge behind. OpenWatchLauncher/Overwatch themselves
    # are left alone.
    $hasUuState = (Get-TrackedPid $UuBridgePid 'node') -or (Test-Path -LiteralPath $UuGamePid) -or (Test-LocalPort 1111 100)
    if ($hasUuState) {
        Write-Info '检查并清理可能正在运行的 UU 适配'
        Stop-Uu
    } else {
        Stop-TrackedProcess $MihomoPid 'mihomo' | Out-Null
    }
    $cfg = Read-ServerConfig
    $regionTargets = @(Get-RegionTargetIps -Reg $Region)
    $regionProbeMap = @{
        sh  = @('150.158.106.142', '43.249.194.61')
        cn  = @('43.249.194.61', '150.158.106.142')
        sg  = @('35.213.172.108')
        na  = @('172.233.155.136', '132.145.201.135', '172.234.43.81')
        eu  = @('35.207.93.2', '104.111.32.148')
        oce = @('203.84.232.104')
    }
    $probeList = New-Object System.Collections.Generic.List[string]
    if ($regionProbeMap.ContainsKey($Region)) {
        foreach ($pip in $regionProbeMap[$Region]) { if (-not $probeList.Contains($pip)) { $probeList.Add($pip) } }
    }
    foreach ($tip in $regionTargets) {
        if (-not $probeList.Contains([string]$tip)) { $probeList.Add([string]$tip) }
    }
    if ($probeList.Count -eq 0) {
        $probeList.Add([string](@($cfg.servers | Where-Object { $_.enabled })[0]).ip)
    }
    $probePort = [int]@($cfg.ports.tcp)[0]
    Write-Info "从当前雷神登录会话申请 [$Region] 可用节点；短时节点凭据只保存在加速器适配器状态中"
    $candidates = @(Get-LeigodCandidates)
    $fromCloud = [string]$candidates[0].origin -eq 'cloud'
    Write-Info "已获取 $($candidates.Count) 组节点候选，逐一验证到 $($probeList[0]):${probePort}（备用探针 $($probeList.Count) 组）"

    Stop-TrackedProcess $MihomoPid 'mihomo' | Out-Null
    Stop-UuBridge | Out-Null
    Start-Sleep -Milliseconds 500
    Stop-TrackedProcess $OssPid 'leigod-oss-core*' | Out-Null
    Start-Sleep -Milliseconds 500

    $chosen = $null
    $ossProc = $null
    foreach ($candidate in $candidates) {
        Write-Info "尝试节点 $($candidate.ip):$($candidate.port) (user=$($candidate.user.Substring(0, [Math]::Min(4, $candidate.user.Length)))...)"
        $ossProc = Start-LeigodBridge -Node $candidate
        if (-not (Wait-LeigodBridgeReady -Proc $ossProc -Seconds 8)) {
            Write-WarnLine 'OSS 核心没有就绪，检查 state\leigod-oss.stderr.log'
            Stop-TrackedProcess $OssPid 'leigod-oss-core*' | Out-Null
            continue
        }
        $udpTargets = if ($Region -eq 'sh') {
            @('119.29.29.29', '223.5.5.5', '1.1.1.1')
        } elseif ($Region -eq 'cn') {
            @('223.5.5.5', '119.29.29.29', '1.1.1.1')
        } else {
            @('1.1.1.1', '8.8.8.8')
        }
        $udpOk = $false
        foreach ($ud in $udpTargets) {
            if (Test-LeigodBridgeUdp -TargetIp $ud -TargetPort 53) { $udpOk = $true; break }
        }
        $tcpOk = $false
        foreach ($pip in $probeList) {
            if (Test-LeigodBridgePath -TargetIp $pip -TargetPort $probePort) { $tcpOk = $true; break }
        }
        if ($tcpOk -and $udpOk) {
            $chosen = $candidate
            break
        }
        Write-WarnLine '节点 TCP/UDP 真实转发探针未通过，尝试下一组候选'
        Stop-TrackedProcess $OssPid 'leigod-oss-core*' | Out-Null
        Start-Sleep -Milliseconds 500
    }
    if (-not $chosen) {
        if ($fromCloud) { Stop-LeigodCloudSession | Out-Null }
        throw '所有雷神节点候选均未通过真实 TCP/UDP 转发探针，请查看 state\leigod-oss.stderr.log。'
    }
    $origin = if ($fromCloud) { 'cloud' } else { 'sdk-memory' }
    $saved = [ordered]@{
        ip = $chosen.ip
        port = $chosen.port
        user = $chosen.user
        token = $chosen.token
        spares = @($chosen.spares)
        obtained_at = $chosen.obtained_at
        origin = $origin
        region = $Region
        line_id = $chosen.line_id
        line_title = $chosen.line_title
    }
    Write-Utf8NoBom $NodeState ($saved | ConvertTo-Json -Depth 6)
    if ($Frontend -eq 'netch') {
        Write-Good "已选定雷神节点 $($chosen.ip):$($chosen.port)，准备接入 Netch"
        try {
            Start-NetchScene -Provider 'leigod'
        }
        catch {
            Stop-TrackedProcess $OssPid 'leigod-oss-core*' | Out-Null
            throw
        }
        Set-ActiveAccelState -ActiveProvider 'leigod' -ActiveRegion $Region -ActiveFrontend 'netch'
        Write-Good '雷神 + Netch 适配已启动（TCP+UDP）。请从 OpenWatch 启动器登录。'
        if ($OpenGame) { Start-OpenWatchGame }
        return
    }
    Write-Good "已选定雷神节点 $($chosen.ip):$($chosen.port)，启动仅含 OpenWatch 的独立 TUN"
    try {
        $mihomoProc = Start-MihomoTun

        $ready = $false
        for ($i = 0; $i -lt 30; $i++) {
            if ($mihomoProc.HasExited) { break }
            $adapter = Get-NetAdapter -Name $TunName -ErrorAction SilentlyContinue
            if ($adapter -and $adapter.Status -eq 'Up') { $ready = $true; break }
            Start-Sleep -Milliseconds 500
        }
        if (-not $ready) {
            throw "独立 TUN $TunName 未就绪，请查看 state\mihomo.stderr.log 和 state\mihomo.stdout.log"
        }
    }
    catch {
        Stop-TrackedProcess $MihomoPid 'mihomo' | Out-Null
        Stop-TrackedProcess $OssPid 'leigod-oss-core*' | Out-Null
        if ($fromCloud) { Stop-LeigodCloudSession | Out-Null }
        throw
    }
    Set-ActiveAccelState -ActiveProvider 'leigod' -ActiveRegion $Region -ActiveFrontend 'mihomo'
    Start-Sleep -Milliseconds 800
    Show-LeigodStatus
    Write-Good '雷神适配已启动：OpenWatch 目标 IP 的游戏端口走雷神节点，其他流量保持原路由'
    Write-Info '现在可以在雷神界面中正常停止官方“守望先锋”加速；不要退出登录，否则 SDK 凭据可能失效。'
    if ($OpenGame) { Start-OpenWatchGame }
}

function Stop-Leigod {
    $a = Stop-TrackedProcess $MihomoPid 'mihomo'
    Stop-UuBridge | Out-Null
    Start-Sleep -Milliseconds 800
    $b = Stop-TrackedProcess $OssPid 'leigod-oss-core*'
    Start-Sleep -Milliseconds 500
    if ($a) { Write-Good '已停止 OWAccel 的 Mihomo TUN 进程' }
    if ($b) { Write-Good '已停止雷神 OSS 桥接进程' }
    if (-not $a -and -not $b) { Write-Info '雷神适配组件当前没有运行' }
    # Logs may contain relay capabilities; remove them together with the
    # short-lived node credentials after the bridge has been stopped.
    foreach ($log in @('leigod-oss.stdout.log', 'leigod-oss.stderr.log')) {
        Remove-Item -LiteralPath (Join-Path $State $log) -Force -ErrorAction SilentlyContinue
    }
    $adapter = Get-NetAdapter -Name $TunName -ErrorAction SilentlyContinue
    if ($adapter) {
        Start-Sleep -Seconds 2
        $adapter = Get-NetAdapter -Name $TunName -ErrorAction SilentlyContinue
        if ($adapter) { Write-WarnLine "TUN 网卡 $TunName 仍存在，请检查 state 日志或重启系统后再试" }
        else { Write-Good '独立 TUN 网卡已移除' }
    }
    Clear-ActiveAccelState -OnlyProvider 'leigod'
    $pausedCloud = $false
    if (Test-Path -LiteralPath $NodeState) {
        try {
            $savedNode = [IO.File]::ReadAllText($NodeState) | ConvertFrom-Json
            if ([string]$savedNode.origin -eq 'cloud') { $pausedCloud = Stop-LeigodCloudSession }
        }
        catch { }
        Remove-Item -LiteralPath $NodeState -Force -ErrorAction SilentlyContinue
    }
    if (-not $pausedCloud) {
        Write-Info '官方雷神加速器本身保持原状态；如需停止官方加速，请在雷神界面操作。'
    }
}

function Get-NetchDefinition {
    param([Parameter(Mandatory = $true)][ValidateSet('uu', 'leigod')][string]$Provider)
    if ($Provider -eq 'uu') {
        return [pscustomobject]@{
            Provider  = 'uu'
            SceneName = 'OpenWatch Netch - UU (TCP)'
            LogName   = 'OpenWatch 守望先锋1 - UU（Netch 前端，仅 TCP）'
            Hotkey    = 'Ctrl+Alt+Shift+F9'
            Key       = 0x78
        }
    }
    return [pscustomobject]@{
        Provider  = 'leigod'
        SceneName = 'OpenWatch Netch - Leigod (TCP+UDP)'
        LogName   = 'OpenWatch 守望先锋1 - 雷神（Netch 前端，TCP+UDP）'
        Hotkey    = 'Ctrl+Alt+Shift+F10'
        Key       = 0x79
    }
}

function Get-NetchProcess {
    return Get-Process -ErrorAction SilentlyContinue |
        Where-Object { $_.ProcessName -eq 'Netch.App' -or $_.ProcessName -eq 'Netch' } |
        Select-Object -First 1
}

function Read-NetchLogText {
    if (-not (Test-Path -LiteralPath $NetchLog)) { return '' }
    $stream = [IO.File]::Open($NetchLog, [IO.FileMode]::Open, [IO.FileAccess]::Read,
        ([IO.FileShare]::ReadWrite -bor [IO.FileShare]::Delete))
    $reader = New-Object IO.StreamReader($stream, [Text.Encoding]::UTF8, $true)
    try { return $reader.ReadToEnd() }
    finally {
        $reader.Dispose()
        $stream.Dispose()
    }
}

function Get-NetchEvents {
    $text = Read-NetchLogText
    if ([string]::IsNullOrEmpty($text)) { return }
    $pattern = '(?m)^\[(?<ts>[^\]]+)\]\[Information\] (?<kind>Start MainController: (?<type>[^\s]+) \[0\](?<scene>.*)|Stop Main Controller)[ \t]*\r?$'
    foreach ($match in [regex]::Matches($text, $pattern)) {
        $kind = $match.Groups['kind'].Value.Trim()
        [pscustomobject]@{
            Timestamp = $match.Groups['ts'].Value
            Running   = $kind.StartsWith('Start MainController:')
            Type      = $match.Groups['type'].Value
            # Netch logs the mode remarks after [0], not the scene caption.
            LogName   = $match.Groups['scene'].Value.Trim()
            Text      = $kind
        }
    }
}

function Invoke-NetchConfigTool {
    param([Parameter(Mandatory = $true)][ValidateSet('install', 'status')][string]$ToolAction)
    if (-not (Test-Path -LiteralPath $NetchConfigTool)) { throw "缺少 Netch 配置工具: $NetchConfigTool" }
    $node = Get-NodeExe
    if (-not $node) { throw '找不到 Node.js，无法检查 Netch 配置' }
    $cap = Invoke-Captured -FilePath $node -Arguments @(
        $NetchConfigTool, '--action', $ToolAction, '--root', $NetchRoot
    ) -TimeoutMs 30000 -WorkingDirectory $WorkspaceRoot
    $parsed = $null
    if (-not [string]::IsNullOrWhiteSpace($cap.StdOut)) {
        try { $parsed = $cap.StdOut | ConvertFrom-Json } catch { $parsed = $null }
    }
    if ($ToolAction -eq 'status' -and $cap.ExitCode -eq 1 -and $parsed) { return $parsed }
    if ($cap.ExitCode -ne 0 -or -not $parsed) {
        $reason = if ($cap.StdErr.Trim()) { $cap.StdErr.Trim() } else { "exit=$($cap.ExitCode)" }
        throw "Netch 配置工具失败: $reason"
    }
    return $parsed
}

function Send-GlobalHotkey {
    param([byte[]]$Modifiers, [byte]$Key)
    if (-not ('OpenWatchHotkeySender' -as [type])) {
        Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Threading;

public static class OpenWatchHotkeySender
{
    [DllImport("user32.dll")]
    private static extern void keybd_event(byte bVk, byte bScan, uint dwFlags, UIntPtr dwExtraInfo);

    [DllImport("user32.dll")]
    private static extern uint MapVirtualKey(uint uCode, uint uMapType);

    private static void SendKey(byte vk, bool release)
    {
        byte scan = (byte)MapVirtualKey(vk, 0);
        keybd_event(vk, scan, release ? 2u : 0u, UIntPtr.Zero);
    }

    public static void Send(byte[] modifiers, byte key)
    {
        foreach (byte modifier in modifiers) SendKey(modifier, false);
        SendKey(key, false);
        Thread.Sleep(80);
        SendKey(key, true);
        for (int i = modifiers.Length - 1; i >= 0; i--) SendKey(modifiers[i], true);
    }
}
'@
    }
    [OpenWatchHotkeySender]::Send($Modifiers, $Key)
}

function Start-NetchScene {
    param([Parameter(Mandatory = $true)][ValidateSet('uu', 'leigod')][string]$Provider)
    $def = Get-NetchDefinition -Provider $Provider
    $status = Invoke-NetchConfigTool -ToolAction 'status'
    $proc = Get-NetchProcess
    if (-not $status.configured) {
        if ($proc) {
            throw 'Netch 中的 OpenWatch 专用配置未通过校验；请查看 Netch 前端诊断。'
        }
        Write-Info '首次配置：向 Netch 添加两个独立节点、场景和模式，保留现有订阅及场景'
        $installed = Invoke-NetchConfigTool -ToolAction 'install'
        if (-not $installed.configured) { throw 'Netch 配置安装后校验未通过' }
        $status = $installed
        Write-Good 'Netch 专用节点、场景和模式已配置，原始配置已保留备份'
    }

    if (-not $proc) {
        if (-not (Test-Path -LiteralPath $NetchExe)) { throw "找不到 Netch 程序: $NetchExe" }
        $versionPattern = '(?m)^\[[^\]]+\]\[Information\] Netch Version:[^\r\n]*'
        $beforeVersion = [regex]::Match((Read-NetchLogText), $versionPattern).Value
        Write-Info "启动 Netch: $NetchExe"
        $proc = Start-Process -FilePath $NetchExe -WorkingDirectory $NetchRoot -PassThru
        $listed = $false
        $versionDeadline = (Get-Date).AddSeconds($TimeoutSeconds)
        while ((Get-Date) -lt $versionDeadline) {
            Start-Sleep -Milliseconds 300
            $proc.Refresh()
            if ($proc.HasExited) { throw "Netch 进程启动后退出，请查看 $NetchLog" }
            $versionLine = [regex]::Match((Read-NetchLogText), $versionPattern).Value
            # Netch rotates application.log when a new instance starts, so a
            # simple occurrence count would compare the new file against itself.
            if ($versionLine -and $versionLine -ne $beforeVersion) { $listed = $true; break }
        }
        if (-not $listed) { throw "等待 Netch 初始化超时；请查看 $NetchLog" }
        Start-Sleep -Milliseconds 1800
        $proc = Get-NetchProcess
        if (-not $proc) { throw "Netch 进程已退出，请查看 $NetchLog" }
    }

    $events = @(Get-NetchEvents)
    $latest = $events | Select-Object -Last 1
    if ($latest -and $latest.Running -and $latest.LogName -eq $def.LogName) {
        Write-Good "Netch 已在运行目标场景: $($def.SceneName)"
        $already = $true
    }
    else {
        $already = $false
        # Each scene has its own switch hotkey. Netch toggles that scene even
        # when another scene is active, so explicitly disconnect our other
        # adapter first; unrelated user scenes are never touched.
        if ($latest -and $latest.Running) {
            $ownedNames = @((Get-NetchDefinition 'uu').LogName, (Get-NetchDefinition 'leigod').LogName)
            if ($ownedNames -contains $latest.LogName) {
                $beforeDisconnect = @($events).Count
                Write-Info "先断开 Netch 当前场景: $($latest.LogName)"
                Send-GlobalHotkey -Modifiers @(0x11, 0x12) -Key 0x30
                $disconnected = $false
                $disconnectDeadline = (Get-Date).AddSeconds($TimeoutSeconds)
                while ((Get-Date) -lt $disconnectDeadline) {
                    Start-Sleep -Milliseconds 300
                    $nowEvents = @(Get-NetchEvents)
                    if ($nowEvents.Count -gt $beforeDisconnect) {
                        $newEvents = @($nowEvents | Select-Object -Skip $beforeDisconnect)
                        if (@($newEvents | Where-Object { -not $_.Running }).Count -gt 0) { $disconnected = $true; break }
                    }
                }
                if (-not $disconnected) { throw '切换前无法断开 Netch 当前 OpenWatch 场景，请查看 Netch 日志' }
                Start-Sleep -Milliseconds 700
                $events = @(Get-NetchEvents)
            }
        }
        $beforeEvents = $events.Count
        $beforeSuccess = ([regex]::Matches((Read-NetchLogText), '(?m)^\[[^\]]+\]\[Debug\] Tuned process Netch \(')).Count
        Write-Info "通过全局热键切换 Netch 场景: $($def.Hotkey)"
        # Ctrl+Alt+Shift+F9/F10. Netch owns the registered hotkey and performs
        # the authenticated/local SOCKS switch itself.
        Send-GlobalHotkey -Modifiers @(0x11, 0x12, 0x10) -Key ([byte]$def.Key)
        $matched = $false
        $deadline = (Get-Date).AddSeconds($TimeoutSeconds)
        while ((Get-Date) -lt $deadline) {
            Start-Sleep -Milliseconds 400
            $nowEvents = @(Get-NetchEvents)
            $successCount = ([regex]::Matches((Read-NetchLogText), '(?m)^\[[^\]]+\]\[Debug\] Tuned process Netch \(')).Count
            if ($nowEvents.Count -gt $beforeEvents -and $successCount -gt $beforeSuccess) {
                $last = $nowEvents | Select-Object -Last 1
                if ($last.Running -and $last.LogName -eq $def.LogName) { $matched = $true; break }
            }
        }
        if (-not $matched) {
            throw "Netch 未在 $TimeoutSeconds 秒内切到 '$($def.SceneName)'。热键 $($def.Hotkey) 可能被其他程序占用；请查看 $NetchLog"
        }
        Start-Sleep -Milliseconds 600
        $confirmed = @(Get-NetchEvents) | Select-Object -Last 1
        if (-not $confirmed -or -not $confirmed.Running -or $confirmed.LogName -ne $def.LogName) {
            throw "Netch 启动后未保持目标场景，请查看 $NetchLog"
        }
    }
    $proc = Get-NetchProcess
    if (-not $proc) { throw "Netch 进程已退出，无法记录前端状态" }
    $track = [ordered]@{
        pid        = [int]$proc.Id
        provider   = $def.Provider
        sceneName  = $def.SceneName
        hotkey     = $def.Hotkey
        started_at = (Get-Date).ToString('o')
    }
    Write-Utf8NoBom $NetchTrack ($track | ConvertTo-Json)
    if (-not $already) { Write-Good "Netch 已切换到场景: $($def.SceneName)" }
}

function Stop-NetchScene {
    param([Parameter(Mandatory = $true)][ValidateSet('uu', 'leigod', 'all')][string]$Provider)
    $proc = Get-NetchProcess
    if (-not $proc) {
        Remove-Item -LiteralPath $NetchTrack -Force -ErrorAction SilentlyContinue
        Write-Info 'Netch 未运行'
        return
    }
    $events = @(Get-NetchEvents)
    $latest = $events | Select-Object -Last 1
    if (-not $latest -or -not $latest.Running) {
        Remove-Item -LiteralPath $NetchTrack -Force -ErrorAction SilentlyContinue
        Write-Info 'Netch 当前没有运行场景'
        return
    }
    $ownedNames = @((Get-NetchDefinition 'uu').LogName, (Get-NetchDefinition 'leigod').LogName)
    $shouldStop = if ($Provider -eq 'all') {
        $ownedNames -contains $latest.LogName
    }
    else {
        $latest.LogName -eq (Get-NetchDefinition $Provider).LogName
    }
    if (-not $shouldStop) {
        Write-Info "Netch 正在运行其他场景，保持不动: $($latest.LogName)"
        return
    }
    $before = $events.Count
    Write-Info "向 Netch 发送断连热键 Ctrl+Alt+0，停止当前场景: $($latest.LogName)"
    Send-GlobalHotkey -Modifiers @(0x11, 0x12) -Key 0x30
    $stopped = $false
    $deadline = (Get-Date).AddSeconds($TimeoutSeconds)
    while ((Get-Date) -lt $deadline) {
        Start-Sleep -Milliseconds 300
        $now = @(Get-NetchEvents)
        if ($now.Count -gt $before) {
            $newEvents = @($now | Select-Object -Skip $before)
            if (@($newEvents | Where-Object { -not $_.Running }).Count -gt 0) { $stopped = $true; break }
        }
    }
    if (-not $stopped) { throw "Netch 未在 $TimeoutSeconds 秒内确认断连，请查看 $NetchLog" }
    Start-Sleep -Milliseconds 800
    Remove-Item -LiteralPath $NetchTrack -Force -ErrorAction SilentlyContinue
    Write-Good 'Netch 场景已断开'
}

function Show-NetchFrontendStatus {
    try {
        $status = Invoke-NetchConfigTool -ToolAction 'status'
        Write-Info ("Netch 前端: configured={0} nodes={1} scenes={2} modes={3} root={4}" -f `
            $status.configured, $status.nodes, $status.scenes, $status.modes, $status.root)
        foreach ($item in @($status.items)) {
            Write-Info ("  {0}: node={1} scene={2} mode={3} hotkey={4}" -f `
                $item.key, $item.nodeExpected, $item.sceneExpected, $item.modeOk, $item.hotkey)
        }
    }
    catch { Write-WarnLine $_.Exception.Message }
    $proc = Get-NetchProcess
    if ($proc) { Write-Good "Netch 进程: PID $($proc.Id)" }
    else { Write-Info 'Netch 进程: off' }
    $latest = @(Get-NetchEvents) | Select-Object -Last 1
    if ($latest) {
        if ($latest.Running) { Write-Good "Netch 最近会话: running=true scene=$($latest.LogName) type=$($latest.Type) at $($latest.Timestamp)" }
        else { Write-Info "Netch 最近会话: running=false at $($latest.Timestamp)" }
    }
    else { Write-Info 'Netch 最近会话: 无可用记录' }
}

function Show-NetchDoctor {
    Write-Info "Netch 前端: $Frontend"
    if ($Frontend -ne 'netch') { return }
    if (Test-Path -LiteralPath $NetchExe) { Write-Good "存在 $NetchExe" }
    else { Write-WarnLine "缺少 $NetchExe" }
    if (Test-Path -LiteralPath $NetchLog) { Write-Good "存在 $NetchLog" }
    else { Write-WarnLine "缺少 $NetchLog" }
    try { Show-NetchFrontendStatus } catch { Write-WarnLine $_.Exception.Message }
    if (-not (Test-IsAdmin)) { Write-WarnLine 'Netch 与进程模式通常需要管理员权限；当前终端未提升' }
    Write-Info 'Netch 专用热键为 Ctrl+Alt+Shift+F9 / F10；若被占用，场景不会切换'
}

function Show-Doctor {
    Write-Info "Root: $Root"
    Write-Info "Admin: $(Test-IsAdmin)"
    $python = Get-PythonExe
    Write-Info "Python（可选，仅 SDK 内存兜底用）: $(if ($python) { $python } else { '未安装（不影响云端雷神 + 内置 TUN）' })"
    $node = Get-NodeExe
    Write-Info "Node.js（加速桥必需）: $(if ($node) { $node } else { 'MISSING（请安装 Node.js LTS: https://nodejs.org/ ）' })"
    $lgLog = Get-LeigodLogDir
    Write-Info "雷神日志目录: $(if ($lgLog) { $lgLog } else { '未检测到（若用雷神加速，请先安装并打开雷神）' })"
    $oopzPort = Get-LocalOopzProxyPort
    Write-Info "OOPZ 本机代理端口: $(if ($oopzPort -gt 0) { "127.0.0.1:$oopzPort" } else { '未检测到（不影响游戏加速）' })"
    $gameExe = Get-OpenWatchGameExe
    Write-Info "OW1 游戏本体: $(if ($gameExe) { $gameExe } else { '未自动找到（在启动器 Settings 里手动选择）' })"
    foreach ($file in @($UuCli, $UuBridge, $UuProbe, $OssExe, $MihomoExe, $Extractor, $CloudNode, $Probe, $UdpProbe, $ServersFile)) {
        if (Test-Path -LiteralPath $file) { Write-Good "存在 $file" } else { Write-WarnLine "缺少 $file" }
    }
    if ($node -and (Test-Path -LiteralPath $CloudNode)) {
        $cap = Invoke-Captured -FilePath $node -Arguments @($CloudNode, '--selftest') -TimeoutMs 15000
        if ($cap.ExitCode -eq 0) { Write-Good $cap.StdOut.Trim() } else { Write-WarnLine $cap.StdErr.Trim() }
    }
    if ($python -and (Test-Path -LiteralPath $Extractor)) {
        $cap = Invoke-Captured -FilePath $python -Arguments @('-B', $Extractor, '--selftest') -TimeoutMs 15000
        if ($cap.ExitCode -eq 0) { Write-Good $cap.StdOut.Trim() } else { Write-WarnLine $cap.StdErr.Trim() }
    }
    $uuRunning = @(Get-Process -Name uu,uu_service -ErrorAction SilentlyContinue)
    $leigodRunning = @(Get-Process -Name leigod,leishenSdk -ErrorAction SilentlyContinue)
    Write-Info "进程: UU=$($uuRunning.Count) Leigod=$($leigodRunning.Count)"
    try {
        Test-MihomoConfiguration
        Write-Good 'Mihomo 配置语法/内核校验通过（仅生成 state 配置，不启动 TUN）'
    }
    catch { Write-WarnLine $_.Exception.Message }
    try {
        Test-MihomoConfiguration -UpstreamPort $UuSocksPort -EnableUdp $false
        $uuText = ([IO.File]::ReadAllText($MihomoConfig)).Replace("`r`n", "`n")
        if ($uuText -notmatch "(?m)^    port: $UuSocksPort$" -or
            $uuText -notmatch '(?m)^    udp: false$' -or
            $uuText -match 'NETWORK,UDP') {
            throw 'UU 专用配置校验失败：上游端口、udp 开关或 UDP 规则不符合预期'
        }
        Write-Good "UU 专用 Mihomo 配置校验通过：TCP only，上游 127.0.0.1:$UuSocksPort，不生成 UDP 转发规则"
        # 自检结束恢复通用配置；真正启动任一路径时都会按所选路径重新生成。
        Test-MihomoConfiguration | Out-Null
    }
    catch { Write-WarnLine $_.Exception.Message }
    Show-UuStatus
    Show-UuAdapterStatus
    Show-LeigodStatus
    Show-NetchDoctor
}

# ---------------------------------------------------------------------------
# Dispatch
# ---------------------------------------------------------------------------

try {
    switch ($Action) {
        'start' {
            if ($Provider -eq 'all') { throw 'start 需要明确指定 -Provider uu 或 -Provider leigod' }
            if ($Provider -eq 'uu') { Start-Uu }
            else { Start-Leigod }
        }
        'stop' {
            if ($Frontend -eq 'netch') {
                try {
                    Stop-NetchScene -Provider $Provider
                }
                finally {
                    if ($Provider -eq 'all') {
                        Stop-Leigod
                        Stop-Uu
                    }
                    elseif ($Provider -eq 'leigod') { Stop-Leigod }
                    else { Stop-Uu }
                }
            }
            else {
                if ($Provider -eq 'all') {
                    Stop-Leigod
                    Stop-Uu
                }
                elseif ($Provider -eq 'leigod') { Stop-Leigod }
                else { Stop-Uu }
            }
        }
        'status' {
            if ($Frontend -eq 'netch') { Show-NetchFrontendStatus }
            Show-UuStatus
            Show-UuAdapterStatus
            Show-LeigodStatus
        }
        'doctor' { Show-Doctor }
    }
}
catch {
    Write-Host "[错误] $($_.Exception.Message)" -ForegroundColor Red
    exit 1
}
