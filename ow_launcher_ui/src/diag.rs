use crate::backend::{StatusSnapshot, GUIDE_SERVERS};
use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr, TcpStream, ToSocketAddrs};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagSeverity {
    Error,
    Warning,
    Healthy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuickFix {
    None,
    FixTankRegion,
    KillStaleOverwatch,
    StopAccel,
    OpenSettings,
    SwitchToLeigod,
    RunServerPing,
}

impl QuickFix {
    pub fn label(self) -> &'static str {
        match self {
            QuickFix::None => "",
            QuickFix::FixTankRegion => "一键补全防黑屏参数",
            QuickFix::KillStaleOverwatch => "一键清理残留 OW 进程",
            QuickFix::StopAccel => "停止并重置加速",
            QuickFix::OpenSettings => "前往路径设置",
            QuickFix::SwitchToLeigod => "切回雷神加速(含UDP)",
            QuickFix::RunServerPing => "立即测速检查在线服",
        }
    }
}

#[derive(Debug, Clone)]
pub struct DiagItem {
    pub id: String,
    pub code: String,
    pub title: String,
    pub summary: String,
    pub steps: Vec<String>,
    pub raw_snippet: String,
    pub severity: DiagSeverity,
    pub fix: QuickFix,
}

#[derive(Debug, Clone)]
pub struct RouteSample {
    pub ms: f32,
    pub loss_pct: u32,
}

#[derive(Debug, Clone, Default)]
pub struct TelemetryReport {
    pub target_addr: Option<String>,
    pub best_ms: Option<f32>,
    pub avg_ms: Option<f32>,
    pub max_loss_pct: u32,
    pub routes: Vec<RouteSample>,
    pub recent_loss_note: Option<String>,
    pub last_login_start: Option<String>,
    pub last_login_result: Option<String>,
    pub last_login_channel_ok: bool,
    pub last_login_stalled_15s: bool,
    pub report_fingerprint: String,
}

#[derive(Debug, Clone)]
pub struct ServerPingResult {
    pub tag: &'static str,
    pub name: &'static str,
    pub addr: &'static str,
    pub region_key: &'static str,
    pub ms: Option<u32>,
    pub via_accel: bool,
}

fn player_client_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(|d| PathBuf::from(d).join(r"OpenWatch\PlayerClient"))
}

fn find_latest_join_log(pc_dir: &Path) -> Option<PathBuf> {
    let installs = pc_dir.join("installs");
    let entries = std::fs::read_dir(installs).ok()?;
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    for entry in entries.flatten() {
        let cand = entry.path().join(r"logs\openwatch-join.log");
        if cand.exists() {
            let mt = std::fs::metadata(&cand)
                .and_then(|m| m.modified())
                .unwrap_or(std::time::UNIX_EPOCH);
            if best.as_ref().is_none_or(|(t, _)| mt > *t) {
                best = Some((mt, cand));
            }
        }
    }
    best.map(|(_, p)| p)
}

fn parse_route_samples(line: &str) -> (Option<String>, Vec<RouteSample>) {
    // Example:
    // [route] The game goes through the best of 8 routes to 150.158.106.142:13730: 27.8 ms/0%, 28.1 ms/0%, ...
    let Some(to_idx) = line.find(" to ") else {
        return (None, Vec::new());
    };
    let rest = &line[to_idx + 4..];
    let Some(colon_space) = rest.find(": ") else {
        return (None, Vec::new());
    };
    let addr = rest[..colon_space].trim().to_string();
    let samples_str = rest[colon_space + 2..].trim_end_matches('.');
    let mut routes = Vec::new();
    for part in samples_str.split(',') {
        let p = part.trim();
        let Some((ms_part, loss_part)) = p.split_once('/') else {
            continue;
        };
        let ms_clean = ms_part.trim().trim_end_matches("ms").trim();
        let loss_clean = loss_part.trim().trim_end_matches('%').trim();
        if let (Ok(ms), Ok(loss)) = (ms_clean.parse::<f32>(), loss_clean.parse::<u32>()) {
            routes.push(RouteSample { ms, loss_pct: loss });
        }
    }
    (Some(addr), routes)
}

pub fn analyze_diagnostics(
    snap: &StatusSnapshot,
    app_logs: &[String],
    manual_text: &str,
) -> (Vec<DiagItem>, TelemetryReport) {
    let mut telem = TelemetryReport::default();
    let mut latest_session_lines: Vec<String> = Vec::new();
    let mut login_report_text = String::new();

    if let Some(pc_dir) = player_client_dir() {
        let lr_path = pc_dir.join("last-login-report.txt");
        if let Ok(txt) = std::fs::read_to_string(&lr_path) {
            login_report_text = txt;
            for line in login_report_text.lines() {
                let t = line.trim();
                if let Some(s) = t.strip_prefix("Start ") {
                    telem.last_login_start = Some(s.trim().to_string());
                } else if let Some(r) = t.strip_prefix("Result: ") {
                    telem.last_login_result = Some(r.trim().to_string());
                } else if t.contains("Game channel opened") {
                    telem.last_login_channel_ok = true;
                } else if t.contains("Still waiting after 15s") {
                    telem.last_login_stalled_15s = true;
                }
            }
        }

        if let Some(join_log) = find_latest_join_log(&pc_dir) {
            if let Ok(full) = std::fs::read_to_string(&join_log) {
                let all_lines: Vec<&str> = full.lines().collect();
                // Find the start of the most recent launch session
                let start_idx = all_lines
                    .iter()
                    .rposition(|l| l.contains("Launcher account ready for "))
                    .unwrap_or_else(|| all_lines.len().saturating_sub(120));
                for &ln in &all_lines[start_idx..] {
                    latest_session_lines.push(ln.to_string());
                    if ln.contains("[route] The game goes through") {
                        let (addr, routes) = parse_route_samples(ln);
                        if addr.is_some() {
                            telem.target_addr = addr;
                        }
                        if !routes.is_empty() {
                            let best = routes
                                .iter()
                                .map(|r| r.ms)
                                .fold(f32::INFINITY, f32::min);
                            let avg = routes.iter().map(|r| r.ms).sum::<f32>()
                                / (routes.len() as f32);
                            let max_loss =
                                routes.iter().map(|r| r.loss_pct).max().unwrap_or(0);
                            telem.best_ms = Some(best);
                            telem.avg_ms = Some(avg);
                            telem.max_loss_pct = max_loss;
                            telem.routes = routes;
                        }
                    } else if ln.contains("[route] The game's route lost ") {
                        if ln.contains("lost 0 of") || ln.contains("lost nothing") {
                            telem.recent_loss_note = Some("链路已恢复 0% 丢包".into());
                        } else if let Some(idx) = ln.find("[route] ") {
                            telem.recent_loss_note = Some(ln[idx + 8..].trim().to_string());
                        }
                    }
                }
            }
        }
    }

    // Build combined searchable corpus: manual paste + login report + latest join session + recent app logs
    let recent_app: Vec<&str> = app_logs
        .iter()
        .rev()
        .take(40)
        .map(String::as_str)
        .collect();
    let manual_trimmed = manual_text.trim();
    let mut combined = String::new();
    if !manual_trimmed.is_empty() {
        combined.push_str(manual_trimmed);
        combined.push('\n');
    }
    combined.push_str(&login_report_text);
    combined.push('\n');
    for l in &latest_session_lines {
        combined.push_str(l);
        combined.push('\n');
    }
    for l in recent_app.iter().rev() {
        combined.push_str(l);
        combined.push('\n');
    }
    let lower = combined.to_ascii_lowercase();

    let find_line = |needle: &str| -> String {
        let n = needle.to_ascii_lowercase();
        combined
            .lines()
            .rev()
            .find(|l| l.to_ascii_lowercase().contains(&n))
            .map(|s| s.trim().to_string())
            .unwrap_or_default()
    };

    let mut items: Vec<DiagItem> = Vec::new();
    let mut push_once = |item: DiagItem| {
        if !items.iter().any(|x| x.id == item.id) {
            items.push(item);
        }
    };

    // 1. Wrong executable / CASC process mismatch
    let bad_game_exe = snap
        .game_path
        .as_deref()
        .is_some_and(|p| p.to_ascii_lowercase().ends_with("overwatch launcher.exe"));
    if bad_game_exe
        || lower.contains("casc: cannot identify a running game process")
        || lower.contains("overwatch launcher.exe")
    {
        push_once(DiagItem {
            id: "casc_exe".into(),
            code: "CASC / EXE 路径错误".into(),
            title: "游戏路径误选了 Launcher.exe 或后台残留旧进程".into(),
            summary: "OpenWatch 需要直接注入 Overwatch\\_retail_\\Overwatch.exe；选成外层暴雪启动器或后台残留僵尸进程会导致 CASC 无法识别。".into(),
            steps: vec![
                "打开 OpenWatch 启动器左侧 Settings，将 Game executable 改为 Overwatch\\_retail_\\Overwatch.exe".into(),
                "点击右侧「一键清理残留 OW 进程」清空旧 Overwatch.exe 后重试".into(),
            ],
            raw_snippet: find_line("casc:"),
            severity: DiagSeverity::Error,
            fix: QuickFix::KillStaleOverwatch,
        });
    }

    // 2. Missing or malformed --tank_Region=US
    let args_bad = snap
        .launch_args
        .as_deref()
        .is_some_and(|a| a.contains("- -tank_Region"));
    let args_missing = !snap
        .launch_args
        .as_deref()
        .is_some_and(|a| a.contains("--tank_Region=") && !a.contains("- -tank_Region"));
    if args_bad
        || lower.contains("- -tank_region")
        || lower.contains("uses unknown")
        || (args_missing && (telem.last_login_stalled_15s || !manual_trimmed.is_empty() && lower.contains("黑屏")))
    {
        push_once(DiagItem {
            id: "tank_region".into(),
            code: "LAUNCH_ARGS_INVALID".into(),
            title: if args_bad {
                "防黑屏参数拼写错误（短横线中间多了空格）".into()
            } else {
                "缺少防黑屏参数 --tank_Region=US（进游戏易卡连接/黑屏）".into()
            },
            summary: "OW1 国服客户端缺少 --tank_Region=US 会一直尝试连暴雪国服网关，表现为进游戏黑屏或 15 秒未建立游戏通道；添加该参数不影响中文界面与中文语音。".into(),
            steps: vec![
                "点击下方「一键补全防黑屏参数」自动修复 OpenWatch 启动器配置".into(),
                "确认暴雪战网已从右下角托盘彻底退出后重新点击 Play".into(),
            ],
            raw_snippet: find_line("tank_Region"),
            severity: DiagSeverity::Error,
            fix: QuickFix::FixTankRegion,
        });
    }

    // 3. Server refused game channel (signon error)
    if lower.contains("the server refused the channel")
        || lower.contains("signon:")
        || lower.contains("游戏通道被拒")
    {
        push_once(DiagItem {
            id: "signon_refused".into(),
            code: "SIGNON_CHANNEL_REFUSED".into(),
            title: "社区服拒绝建立游戏通道（登录态失效或多代理出口冲突）".into(),
            summary: "当同时开启多个代理/加速器、中途切换出口 IP 或登录令牌过期时，社区服会拒绝建立 Battle.net 游戏通道。".into(),
            steps: vec![
                "先点「停止并重置加速」，并关闭 Clash Verge 的 TUN 模式（只留一个网络出口）".into(),
                "在 OpenWatch 启动器里点 Switch account 重新登录一次后再点 Play".into(),
            ],
            raw_snippet: find_line("refused the channel"),
            severity: DiagSeverity::Error,
            fix: QuickFix::StopAccel,
        });
    }

    // 4. UDP 13730 probe failed (gameroute)
    if lower.contains("gameroute: the game server answered no probe")
        || lower.contains("answered no probe")
    {
        push_once(DiagItem {
            id: "gameroute_udp".into(),
            code: "GAMEROUTE_UDP_TIMEOUT".into(),
            title: "对局 UDP 13730 路由探针无响应".into(),
            summary: "社区服大厅已通，但对局 UDP 端口（13730）未收到服务器回包；常见于目标服临时维护、本地防火墙拦截或 UU 仅加速 TCP。".into(),
            steps: vec![
                "点下方「立即测速检查在线服」确认目标社区服当前在线".into(),
                "进外服对局优先使用「雷神加速（TCP + UDP）」，并确保 Windows 防火墙放行 OpenWatchLauncher.exe 与 Overwatch.exe".into(),
            ],
            raw_snippet: find_line("answered no probe"),
            severity: DiagSeverity::Error,
            fix: QuickFix::SwitchToLeigod,
        });
    }

    // 5. Game closed with non-zero exit code
    let abnormal_exit = combined.lines().rev().find(|l| {
        let t = l.trim();
        (t.contains("Game closed (code ") && !t.contains("code 0)"))
            || (t.contains("Game exit code ") && !t.contains("code 0."))
            || (t.contains("The game ended with code ") && !t.contains("code 0."))
    });
    if let Some(ex_line) = abnormal_exit {
        push_once(DiagItem {
            id: "abnormal_exit".into(),
            code: "GAME_EXIT_NONZERO".into(),
            title: "游戏进程非正常退出（退出码非 0）".into(),
            summary: "Overwatch.exe 意外崩溃或被安全软件/冲突进程强行终止（常见为战网残留、显卡覆盖层冲突或杀软拦截 openwatch.dll 注入）。".into(),
            steps: vec![
                "彻底退出暴雪战网，并关闭 RivaTuner/微星小飞机等注入类覆盖层".into(),
                "检查 Windows 安全中心隔离区，确保未误杀 OpenWatchLauncher 或 openwatch.dll".into(),
                "点击下方「一键清理残留 OW 进程」后再从 OpenWatch 启动器点 Play".into(),
            ],
            raw_snippet: ex_line.trim().to_string(),
            severity: DiagSeverity::Error,
            fix: QuickFix::KillStaleOverwatch,
        });
    }

    // 6. Integrity check violation / consent expired
    if lower.contains("integrity violation")
        || lower.contains("integrity consent refused")
        || lower.contains("integrity check didn't pass")
        || lower.contains("integrity policy changed")
        || lower.contains("does not match server disclosure digest")
    {
        push_once(DiagItem {
            id: "integrity_err".into(),
            code: "INTEGRITY_CHECK_FAILED".into(),
            title: "服务器完整性校验未通过或合规同意书已更新".into(),
            summary: "社区服启用了反作弊/纯净客户端校验；可能是服务器更新了校验策略、登录会话过期或游戏目录混入了非原版 DLL/Mod。".into(),
            steps: vec![
                "在 OpenWatch 启动器 Settings → Server Integrity 中点 Revoke 后重新登录并重新同意弹窗".into(),
                "确认游戏目录是纯净的 1.74.0.0.104319 客户端（未覆盖 OW2 文件、未放第三方画质补丁 DLL）".into(),
            ],
            raw_snippet: find_line("integrity"),
            severity: DiagSeverity::Error,
            fix: QuickFix::None,
        });
    }

    // 7. Saved login rejected / sign in failed
    if lower.contains("saved login rejected")
        || lower.contains("sign in failed")
        || lower.contains("invalid credentials")
    {
        push_once(DiagItem {
            id: "login_rejected".into(),
            code: "AUTH_LOGIN_REJECTED".into(),
            title: "社区服登录凭证失效或账号密码错误".into(),
            summary: "本地保存的登录令牌已过期，或当前选中的是另一个社区服（各社区服账号彼此独立、互不通用）。".into(),
            steps: vec![
                "核对当前选中的服务器是否是你注册账号的那个服（上海服/济南服/新加坡服账号不互通）".into(),
                "在 OpenWatch 启动器里点 Switch account 重新输入账号密码（首次玩该服需点 Create account 注册）".into(),
            ],
            raw_snippet: find_line("login"),
            severity: DiagSeverity::Warning,
            fix: QuickFix::None,
        });
    }

    // 8. 15s stall without game channel (only warn if channel NEVER opened in that report)
    if telem.last_login_stalled_15s && !telem.last_login_channel_ok {
        push_once(DiagItem {
            id: "stall_15s".into(),
            code: "CHANNEL_WAIT_TIMEOUT".into(),
            title: "游戏启动 15 秒仍未建立游戏通道（典型黑屏/卡加载）".into(),
            summary: "游戏进程已联系到启动器但长时间没有发起游戏登录通道，通常由战网未退出、缺少 --tank_Region=US 或代理回环引起。".into(),
            steps: vec![
                "确认暴雪战网已彻底退出，且已写入 --tank_Region=US 启动参数".into(),
                "若使用了加速，检查是否和 Clash TUN 冲突；可先停掉加速用国服上海直连验证".into(),
            ],
            raw_snippet: find_line("Still waiting after 15s"),
            severity: DiagSeverity::Warning,
            fix: QuickFix::FixTankRegion,
        });
    }

    // 9. High packet loss detected in recent match route
    let high_loss = telem.max_loss_pct >= 6
        || telem
            .recent_loss_note
            .as_deref()
            .is_some_and(|n| n.contains("lost ") && !n.contains("lost 0") && !n.contains("已恢复"));
    if high_loss {
        push_once(DiagItem {
            id: "route_loss".into(),
            code: "UDP_PACKET_LOSS".into(),
            title: "检测到近期对局存在 UDP 丢包波动".into(),
            summary: format!(
                "最近一次对局日志记录到路由探针丢包（{}），可能导致游戏内人物瞬移或技能吞指令。",
                telem
                    .recent_loss_note
                    .as_deref()
                    .unwrap_or("探针丢包偏高")
            ),
            steps: vec![
                "若在直连国服且晚高峰跨网丢包，建议切「雷神加速」走免费国内 BGP 线路".into(),
                "若是外服，确认使用「雷神加速（TCP+UDP）」而非仅 TCP 模式，并用右侧测速选更低延迟区服".into(),
            ],
            raw_snippet: telem.recent_loss_note.clone().unwrap_or_default(),
            severity: DiagSeverity::Warning,
            fix: QuickFix::RunServerPing,
        });
    }

    // 10. Accelerator Bridge specific error codes
    if lower.contains("leigod_log_unavailable") {
        push_once(DiagItem {
            id: "lg_log".into(),
            code: "LEIGOD_LOG_UNAVAILABLE".into(),
            title: "找不到雷神加速器日志目录".into(),
            summary: "未在常见盘符检测到雷神安装目录下的 resources\\llogs 文件夹。".into(),
            steps: vec![
                "先确认电脑已安装并打开过一次雷神加速器".into(),
                "点击下方「前往路径设置」手动选中你的雷神安装目录或 leigod.exe".into(),
            ],
            raw_snippet: find_line("LEIGOD_LOG_UNAVAILABLE"),
            severity: DiagSeverity::Error,
            fix: QuickFix::OpenSettings,
        });
    }
    if lower.contains("leigod_log_token_missing") {
        push_once(DiagItem {
            id: "lg_token".into(),
            code: "LEIGOD_LOG_TOKEN_MISSING".into(),
            title: "未读取到雷神当前登录会话".into(),
            summary: "雷神加速器未登录、刚重装尚未产生心跳日志，或已退出账号。".into(),
            steps: vec![
                "打开雷神加速器客户端并完成账号登录，等待 5 秒左右即可自动刷新会话".into(),
                "然后重新点击「仅开启加速」或「加速并打开启动器」".into(),
            ],
            raw_snippet: find_line("LEIGOD_LOG_TOKEN_MISSING"),
            severity: DiagSeverity::Error,
            fix: QuickFix::None,
        });
    }
    if lower.contains("leigod_http_") || lower.contains("leigod_start_failed") || lower.contains("leigod_no_line") {
        push_once(DiagItem {
            id: "lg_api".into(),
            code: "LEIGOD_CLOUD_API_ERROR".into(),
            title: "雷神云端申请节点失败或接口临时波动".into(),
            summary: "雷神官方云端返回了 5xx 临时错误、线路为空或账号时长已暂停/不足。".into(),
            steps: vec![
                "等待 10 秒后重试，并在雷神客户端确认账号有剩余可用时长（国服条目为免费加速）".into(),
                "如果持续报错，可临时切换「UU 加速」或「直连启动」".into(),
            ],
            raw_snippet: find_line("LEIGOD_"),
            severity: DiagSeverity::Error,
            fix: QuickFix::None,
        });
    }
    if lower.contains("uu_not_running") || lower.contains("uu 服务未就绪") {
        push_once(DiagItem {
            id: "uu_off".into(),
            code: "UU_NOT_RUNNING".into(),
            title: "网易 UU 加速器未启动或未登录".into(),
            summary: "UU 控制端仅在 UU 客户端主界面已打开并登录时才会响应加速请求。".into(),
            steps: vec![
                "先手动打开网易 UU 加速器并登录账号，再回来点击启动加速".into(),
            ],
            raw_snippet: find_line("UU"),
            severity: DiagSeverity::Error,
            fix: QuickFix::None,
        });
    }
    if lower.contains("转发探针未通过") || lower.contains("隧道探针验证失败") {
        push_once(DiagItem {
            id: "probe_fail".into(),
            code: "TUNNEL_PROBE_FAILED".into(),
            title: "加速节点真实转发探针未通过".into(),
            summary: "可能是当前目标社区服临时离线维护，或所选节点到社区服端口不通（保护机制已自动中止，避免开了空加速）。".into(),
            steps: vec![
                "点击下方「立即测速检查在线服」确认目标社区服是否在线".into(),
                "关闭 Clash TUN 等冲突代理后重试；国服请优先选「国服上海 (150.158)」".into(),
            ],
            raw_snippet: find_line("探针"),
            severity: DiagSeverity::Error,
            fix: QuickFix::RunServerPing,
        });
    }

    // 11. Live environment checks (UU UDP limit / Battle.net / Clash TUN)
    let uu_active = snap.active_provider.as_deref() == Some("uu");
    let manual_uu_loss = !manual_trimmed.is_empty()
        && lower.contains("uu")
        && (lower.contains("丢包") || lower.contains("loss") || lower.contains("udp") || lower.contains("卡"));
    if uu_active || manual_uu_loss {
        push_once(DiagItem {
            id: "uu_no_udp".into(),
            code: "UU_NO_UDP_LIMIT".into(),
            title: "当前 UU 模式无法代理对局 UDP 13730（对局丢包根因）".into(),
            summary: "受限于网易 UU 本机代理仅开放 TCP 且闭源驱动白名单只放行暴雪官服 IP，社区服对局核心 UDP 13730 实际仍在裸连公网（UU 界面显示的 0% 丢包仅为官服探针）。该限制在不破解驱动的前提下无法绕过。".into(),
            steps: vec![
                "强烈推荐点击右侧「切换雷神加速（TCP+UDP）」，完整接管大厅 TCP 与对局 UDP 13730 实现零丢包".into(),
                "若只玩国服上海/济南且本地宽带直连不抖动，也可直接使用「直连启动」".into(),
            ],
            raw_snippet: if uu_active {
                "当前激活加速通道: provider=uu (TCP-only, UDP 13730 回落直连)".into()
            } else {
                find_line("uu")
            },
            severity: DiagSeverity::Warning,
            fix: QuickFix::SwitchToLeigod,
        });
    }
    if snap.bnet_running {
        push_once(DiagItem {
            id: "env_bnet".into(),
            code: "CONFLICT_BATTLENET".into(),
            title: "检测到暴雪战网正在后台运行".into(),
            summary: "战网客户端会劫持或干扰 OW1 1.74 进程启动，极易导致进游戏黑屏或通道异常。".into(),
            steps: vec!["右键电脑右下角系统托盘里的暴雪战网图标 → 选择「退出」".into()],
            raw_snippet: "Battle.net.exe 正在运行".into(),
            severity: DiagSeverity::Warning,
            fix: QuickFix::None,
        });
    }
    if snap.accel_available && snap.clash_tun_up {
        push_once(DiagItem {
            id: "env_clash_tun".into(),
            code: "CONFLICT_CLASH_TUN".into(),
            title: "检测到代理软件 TUN 虚拟网卡（Meta）正在开启".into(),
            summary: "Clash Verge 等工具的全局 TUN 会与内置 OWAccel 虚拟网卡争夺路由，导致游戏延迟暴涨或断连。".into(),
            steps: vec![
                "打开 Clash Verge，暂时关闭「TUN 模式」（保留系统代理即可，不影响加速 OOPZ）".into(),
            ],
            raw_snippet: "虚拟网卡 Meta 处于 Up 状态".into(),
            severity: DiagSeverity::Warning,
            fix: QuickFix::None,
        });
    }

    // If user pasted unknown text and nothing matched, provide a helpful fallback explanation
    if !manual_trimmed.is_empty() && items.is_empty() {
        items.push(DiagItem {
            id: "manual_unknown".into(),
            code: "CUSTOM_LOG_INFO".into(),
            title: "未命中常见高危报错规则".into(),
            summary: "你粘贴的内容未包含已知严重报错码，可能属于普通运行日志或社区服端临时提示。".into(),
            steps: vec![
                "点击右侧「复制脱敏求助报告」连同该段文字发到交流群或 GitHub Issue 获取协助".into(),
                "也可先点「立即测速」检查目标社区服当前是否在线".into(),
            ],
            raw_snippet: manual_trimmed.lines().next().unwrap_or("").to_string(),
            severity: DiagSeverity::Healthy,
            fix: QuickFix::RunServerPing,
        });
    }

    // If completely clean, add a reassuring healthy summary card
    if items.is_empty() {
        let healthy_desc = match (&telem.last_login_result, telem.best_ms) {
            (Some(res), Some(ms)) => format!(
                "最近一次启动记录正常（{}），实测最佳路由 {:.1} ms / 最大丢包 {}%，当前环境无冲突。",
                res, ms, telem.max_loss_pct
            ),
            (Some(res), None) => format!("最近一次启动记录正常（{}），当前环境无冲突。", res),
            _ => "未发现启动器或加速链路报错，本机环境检查健康，可直接开玩！".into(),
        };
        items.push(DiagItem {
            id: "all_ok".into(),
            code: "STATUS_HEALTHY".into(),
            title: "运行环境与最近一次启动均正常".into(),
            summary: healthy_desc,
            steps: vec![
                "如遇进服慢或卡顿，可点击上方「全区服一键测速」对比各社区服实时延迟".into(),
            ],
            raw_snippet: telem.last_login_result.clone().unwrap_or_default(),
            severity: DiagSeverity::Healthy,
            fix: QuickFix::None,
        });
    }

    // Sort: Errors first, then Warnings, then Healthy
    items.sort_by_key(|d| match d.severity {
        DiagSeverity::Error => 0,
        DiagSeverity::Warning => 1,
        DiagSeverity::Healthy => 2,
    });

    telem.report_fingerprint = format!(
        "{}|{}|{}",
        telem.last_login_start.as_deref().unwrap_or(""),
        items.first().map(|i| i.id.as_str()).unwrap_or(""),
        items.len()
    );

    (items, telem)
}

fn region_covered_by_active(srv_reg: &str, active_reg: Option<&str>) -> bool {
    let Some(act) = active_reg else {
        return false;
    };
    if srv_reg == act {
        return true;
    }
    matches!((srv_reg, act), ("sh", "cn") | ("cn", "sh"))
}

fn socks5_connect_rtt_ms(proxy_port: u16, addr: &str, timeout: Duration) -> Option<u32> {
    let target = addr.to_socket_addrs().ok()?.next()?;
    let IpAddr::V4(ip4) = target.ip() else {
        return None;
    };
    let proxy_sa = SocketAddr::from(([127, 0, 0, 1], proxy_port));
    let mut s = TcpStream::connect_timeout(&proxy_sa, Duration::from_millis(800)).ok()?;
    let _ = s.set_nodelay(true);
    let _ = s.set_read_timeout(Some(timeout));
    let _ = s.set_write_timeout(Some(timeout));

    // SOCKS5 no-auth greeting
    s.write_all(&[0x05, 0x01, 0x00]).ok()?;
    let mut g_rep = [0u8; 2];
    s.read_exact(&mut g_rep).ok()?;
    if g_rep != [0x05, 0x00] {
        return None;
    }

    // Measure actual SOCKS5 CONNECT through accelerator node (avoids TUN fake 1ms SYN-ACK)
    let oct = ip4.octets();
    let port_be = target.port().to_be_bytes();
    let req = [
        0x05, 0x01, 0x00, 0x01, oct[0], oct[1], oct[2], oct[3], port_be[0], port_be[1],
    ];
    let start = Instant::now();
    s.write_all(&req).ok()?;
    let mut hdr = [0u8; 4];
    s.read_exact(&mut hdr).ok()?;
    if hdr[0] != 0x05 || hdr[1] != 0x00 {
        return None;
    }
    let tail_len = match hdr[3] {
        0x01 => 6usize,
        0x04 => 18usize,
        0x03 => {
            let mut lb = [0u8; 1];
            s.read_exact(&mut lb).ok()?;
            lb[0] as usize + 2
        }
        _ => return None,
    };
    let mut tail = vec![0u8; tail_len];
    s.read_exact(&mut tail).ok()?;
    Some(start.elapsed().as_millis().max(1) as u32)
}

pub fn ping_all_servers_concurrent(
    active_region: Option<String>,
    accel_socks_port: Option<u16>,
) -> Vec<ServerPingResult> {
    let handles: Vec<_> = GUIDE_SERVERS
        .iter()
        .map(|srv| {
            let tag = srv.tag;
            let name = srv.name;
            let addr = srv.addr;
            let region_key = srv.region_key;
            let use_accel = accel_socks_port
                .filter(|_| region_covered_by_active(region_key, active_region.as_deref()));
            std::thread::spawn(move || {
                let (ms, via_accel) = if let Some(p) = use_accel {
                    (
                        socks5_connect_rtt_ms(p, addr, Duration::from_millis(3200)),
                        true,
                    )
                } else {
                    let start = Instant::now();
                    let direct_ms = addr
                        .to_socket_addrs()
                        .ok()
                        .and_then(|mut it| it.next())
                        .and_then(|sa| {
                            TcpStream::connect_timeout(&sa, Duration::from_millis(2400)).ok()
                        })
                        .map(|_| start.elapsed().as_millis().max(1) as u32);
                    (direct_ms, false)
                };
                ServerPingResult {
                    tag,
                    name,
                    addr,
                    region_key,
                    ms,
                    via_accel,
                }
            })
        })
        .collect();

    handles
        .into_iter()
        .filter_map(|h| h.join().ok())
        .collect()
}

pub fn kill_stale_overwatch_processes() -> Result<String, String> {
    let out = Command::new("taskkill")
        .args(["/IM", "Overwatch.exe", "/F"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok("已强制清理残留的 Overwatch.exe 进程".into())
    } else {
        Ok("当前没有运行中的 Overwatch.exe 残留进程".into())
    }
}

fn sanitize_text(input: &str) -> String {
    let mut s = input.to_string();
    if let Ok(profile) = std::env::var("USERPROFILE") {
        if !profile.is_empty() {
            s = s.replace(&profile, "<USERPROFILE>");
        }
    }
    if let Ok(user) = std::env::var("USERNAME") {
        if !user.is_empty() {
            s = s.replace(&user, "<USER>");
        }
    }
    // Redact common OpenWatch / LeiGod inline tokens if present in pasted logs
    let mut cleaned_lines = Vec::new();
    for line in s.lines() {
        if let Some(pos) = line.find("Saved login for ") {
            let prefix = &line[..pos + "Saved login for ".len()];
            cleaned_lines.push(format!("{}<ACCOUNT>", prefix));
        } else {
            cleaned_lines.push(line.to_string());
        }
    }
    cleaned_lines.join("\n")
}

pub fn build_sanitized_support_report(
    snap: &StatusSnapshot,
    diags: &[DiagItem],
    telem: &TelemetryReport,
    pings: &[ServerPingResult],
    app_logs: &[String],
) -> String {
    let mut out = String::new();
    out.push_str("## OpenWatch Accel 脱敏诊断报告\n");
    out.push_str(&format!(
        "- 模式: {} | 管理员: {} | Mihomo TUN: {} | 战网运行: {} | Clash TUN: {}\n",
        if snap.accel_available { "完整加速版" } else { "国服轻量版" },
        snap.admin,
        snap.mihomo_tun_up,
        snap.bnet_running,
        snap.clash_tun_up
    ));
    out.push_str(&format!(
        "- 启动器目标服: {:?} | 识别区服: {:?} | 激活加速: {:?}/{:?}\n",
        snap.launcher_server, snap.detected_region, snap.active_provider, snap.active_region
    ));
    out.push_str(&format!(
        "- 防黑屏参数: {:?}\n",
        snap.launch_args
    ));
    if let Some(ref res) = telem.last_login_result {
        out.push_str(&format!(
            "- 最近登录结果: {} (时间: {})\n",
            res,
            telem.last_login_start.as_deref().unwrap_or("未知")
        ));
    }
    if let Some(best) = telem.best_ms {
        out.push_str(&format!(
            "- 最近对局路由: {} | 最佳 {:.1} ms | 最大丢包 {}%\n",
            telem.target_addr.as_deref().unwrap_or("未知"),
            best,
            telem.max_loss_pct
        ));
    }
    out.push_str("\n### 自动诊断结果\n");
    for d in diags {
        out.push_str(&format!("- [{}] {}: {}\n", d.code, d.title, d.summary));
    }
    if !pings.is_empty() {
        out.push_str("\n### 全区服测速结果\n");
        for p in pings {
            let ms_str = p
                .ms
                .map(|m| format!("{} ms", m))
                .unwrap_or_else(|| "超时".into());
            out.push_str(&format!("- {} ({}): {}\n", p.name, p.addr, ms_str));
        }
    }
    out.push_str("\n### 最近运行日志（已脱敏）\n```text\n");
    let start = app_logs.len().saturating_sub(20);
    for l in &app_logs[start..] {
        out.push_str(&sanitize_text(l));
        out.push('\n');
    }
    out.push_str("```\n");
    sanitize_text(&out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clean_snap() -> StatusSnapshot {
        StatusSnapshot {
            accel_available: true,
            launch_args: Some("--tank_Region=US".into()),
            ..StatusSnapshot::default()
        }
    }

    #[test]
    fn diagnoses_casc_and_signon_and_gameroute() {
        let snap = clean_snap();
        let (items, _) = analyze_diagnostics(
            &snap,
            &[],
            "casc: cannot identify a running game process\nsignon: the server refused the channel\ngameroute: the game server answered no probe",
        );
        let codes: Vec<&str> = items.iter().map(|i| i.code.as_str()).collect();
        assert!(codes.contains(&"CASC / EXE 路径错误"), "codes={:?}", codes);
        assert!(codes.contains(&"SIGNON_CHANNEL_REFUSED"), "codes={:?}", codes);
        assert!(codes.contains(&"GAMEROUTE_UDP_TIMEOUT"), "codes={:?}", codes);
    }

    #[test]
    fn diagnoses_leigod_and_uu_and_bad_tank_region() {
        let mut snap = clean_snap();
        snap.launch_args = Some("- -tank_Region=US".into());
        let (items, _) =
            analyze_diagnostics(&snap, &[], "LEIGOD_LOG_TOKEN_MISSING\nUU_NOT_RUNNING");
        let codes: Vec<&str> = items.iter().map(|i| i.code.as_str()).collect();
        assert!(codes.contains(&"LAUNCH_ARGS_INVALID"), "codes={:?}", codes);
        assert!(codes.contains(&"LEIGOD_LOG_TOKEN_MISSING"), "codes={:?}", codes);
        assert!(codes.contains(&"UU_NOT_RUNNING"), "codes={:?}", codes);
    }

    #[test]
    fn diagnoses_uu_udp_limitation() {
        let mut snap = clean_snap();
        snap.active_provider = Some("uu".into());
        let (items, _) = analyze_diagnostics(&snap, &[], "");
        let codes: Vec<&str> = items.iter().map(|i| i.code.as_str()).collect();
        assert!(codes.contains(&"UU_NO_UDP_LIMIT"), "codes={:?}", codes);
    }

    #[test]
    fn active_region_matching_covers_domestic_pair() {
        assert!(region_covered_by_active("sh", Some("sh")));
        assert!(region_covered_by_active("cn", Some("sh")));
        assert!(region_covered_by_active("sh", Some("cn")));
        assert!(region_covered_by_active("sg", Some("sg")));
        assert!(!region_covered_by_active("sg", Some("sh")));
        assert!(!region_covered_by_active("sg", None));
        assert_eq!(crate::backend::map_server_to_region("202.189.21.244:13726"), Some("cn"));
    }

    #[test]
    fn sanitizes_account_and_user_paths() {
        let s = sanitize_text("Saved login for SecretPlayer123\nhello world");
        assert!(s.contains("Saved login for <ACCOUNT>"), "s={}", s);
        assert!(!s.contains("SecretPlayer123"));
    }
}
