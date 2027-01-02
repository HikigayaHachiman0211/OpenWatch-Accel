#![windows_subsystem = "windows"]

mod backend;
mod diag;
mod icons;
mod installer;
mod theme;

use backend::{
    apply_tank_region_fix, collect_status, detect_leigod_log_dir, detect_node_exe, detect_uu_dir,
    discover_launchers, is_elevated, join_log_root, local_hms, open_path, open_url,
    read_player_client_settings, region_by_key, region_short_name, relaunch_as_admin,
    set_clipboard_text, spawn_accel_worker, spawn_launcher_with_proxy,
    spawn_standalone_doctor_worker, workspace_root,
    AccelMode, LauncherOption, RegionOption, StatusSnapshot, UserConfig, WorkerEvent,
    GUIDE_SERVERS, REGIONS,
};
use diag::{
    analyze_diagnostics, build_sanitized_support_report, kill_stale_overwatch_processes,
    ping_all_servers_concurrent, DiagItem, DiagSeverity, QuickFix, ServerPingResult,
    TelemetryReport,
};
use installer::{
    default_game_extract_dir, disk_free_bytes, fix_baidu_downloading_suffix, inspect_game_archive,
    is_potential_ow2_dir, scan_components, spawn_install_task, ComponentInventory,
    DownloadChannel, GameArchiveInfo, InstallEvent, InstallTask, LauncherReleaseInfo,
    DOWNLOAD_CHANNELS, EXPECTED_OW1_ARCHIVE_SIZE, MIN_EXTRACT_FREE_BYTES,
};
use iced::alignment::{Horizontal, Vertical};
use iced::widget::{
    button, column, container, image, pick_list, row, scrollable, space, stack, text, text_input,
    toggler,
};
use iced::{window, Color, Element, Font, Length, Padding, Size, Subscription, Task, Theme};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::Duration;

const FONT_UI: Font = Font::with_name("Microsoft YaHei UI");
const FONT_MONO: Font = Font::with_name("Consolas");

const DISCLAIMER_TEXT: &str = "请仅将本项目用于个人学习、网络技术研究等合法用途，勿用于商业盈利、破坏网络秩序或违反你所在地法律法规及服务条款的场景。本项目按“现状”提供，不附带任何明示或暗示的担保；下载、使用或分发本项目及其衍生内容所产生的一切风险与后果均由使用者自行承担。继续阅读或使用即表示你已理解并接受以上说明。";
const OPENSOURCE_NOTICE: &str = "本项目为开源免费项目，仅供学习、技术研究与交流使用";
const GITHUB_USER: &str = "HikigayaHachiman0211";
const GITHUB_PROFILE_URL: &str = "https://github.com/HikigayaHachiman0211";
const GITHUB_REPO_NAME: &str = "OpenWatch-Accel";
const GITHUB_REPO_URL: &str = "https://github.com/HikigayaHachiman0211/OpenWatch-Accel";

// OW1 1.74 游戏本体下载方式（磁力 + 百度网盘）
const OW1_MAGNET_LINE_1: &str = "magnet:?xt=urn:btih:439c904fc7283b4f0e8cde3ad76dbbcb648798b9";
const OW1_MAGNET_LINE_2: &str = "&dn=overwatch.-multi.-1.74.0.0.104319-dev-hackers.-7z&xl=27732738048";
const OW1_MAGNET_LINE_3: &str = "&tr=http%3A%2F%2Fbt1.archive.org%3A6969%2Fannounce";
const OW1_MAGNET_LINE_4: &str = "&tr=http%3A%2F%2Fbt2.archive.org%3A6969%2Fannounce&ws=";
const OW1_MAGNET_URI: &str = concat!(
    "magnet:?xt=urn:btih:439c904fc7283b4f0e8cde3ad76dbbcb648798b9",
    "&dn=overwatch.-multi.-1.74.0.0.104319-dev-hackers.-7z&xl=27732738048",
    "&tr=http%3A%2F%2Fbt1.archive.org%3A6969%2Fannounce",
    "&tr=http%3A%2F%2Fbt2.archive.org%3A6969%2Fannounce&ws="
);
const OW1_PAN_URL: &str =
    "https://pan.baidu.com/s/1ju2f4l9CzIViwl-ExUzAgA?pwd=wk49";
const OW1_PAN_CODE: &str = "wk49";
const OW1_PAN_SHARE_TEXT: &str = concat!(
    "链接：https://pan.baidu.com/s/1ju2f4l9CzIViwl-ExUzAgA?pwd=wk49",
    "\n提取码：wk49"
);

#[cfg(test)]
mod download_link_tests {
    use super::*;

    #[test]
    fn game_download_links_are_complete() {
        assert_eq!(
            format!(
                "{}{}{}{}",
                OW1_MAGNET_LINE_1, OW1_MAGNET_LINE_2, OW1_MAGNET_LINE_3, OW1_MAGNET_LINE_4
            ),
            OW1_MAGNET_URI
        );
        assert!(OW1_MAGNET_URI.starts_with("magnet:?xt=urn:btih:439c904fc7283b4f0e8cde3ad76dbbcb648798b9"));
        assert!(OW1_MAGNET_URI.ends_with("&tr=http%3A%2F%2Fbt2.archive.org%3A6969%2Fannounce&ws="));
        assert!(OW1_PAN_URL.ends_with("?pwd=wk49"));
        assert_eq!(OW1_PAN_CODE, "wk49");
        assert!(OW1_PAN_SHARE_TEXT.contains(OW1_PAN_URL));
        assert!(OW1_PAN_SHARE_TEXT.contains(OW1_PAN_CODE));
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NavTab {
    Dashboard,
    Diagnostics,
    Installer,
    Guide,
    Settings,
    Logs,
    About,
}

#[derive(Debug, Clone)]
enum ModalKind {
    Info { title: String, body: String },
    Confirm { title: String, body: String, action: ConfirmAction },
}

#[derive(Debug, Clone)]
enum ConfirmAction {
    ElevateAndRestart,
    StartIgnoringBnet { open_launcher: bool },
    StartIgnoringClash { open_launcher: bool },
}

#[derive(Debug, Clone)]
enum Message {
    SwitchTab(NavTab),
    SelectMode(AccelMode),
    SelectLauncher(LauncherOption),
    SelectRegion(RegionOption),
    BrowseLauncher,
    ToggleAutoFollow(bool),
    ToggleAutoStop(bool),
    ToggleLauncherUpdate(bool),
    ToggleOopz(bool),
    StartClicked { open_launcher: bool },
    StopClicked,
    DoctorClicked,
    RefreshClicked,
    ElevateClicked,
    OpenLogsFolder,
    CopyLogs,
    ClearLogs,
    FixTankRegion,
    OpenGuideDoc,
    CopyText { label: String, value: String },
    CopyDownloadText { label: &'static str, value: &'static str },
    OpenExternalUrl(String),
    ShowDisclaimerModal,
    AcceptDisclaimer,
    DeclineDisclaimer,
    ManualErrorInputChanged(String),
    AnalyzeManualError,
    ClearManualError,
    DismissDiagBanner,
    RunQuickFix(QuickFix),
    PingAllServers,
    ServerPingsLoaded(Vec<ServerPingResult>),
    ApplyPingRegion(&'static str),
    CopySupportReport,
    CancelAutoStop,
    StopNowFromGuard,
    CountdownTick,
    SelectDownloadChannel(DownloadChannel),
    RunInstallTask(InstallTask),
    CancelInstallTask,
    PickGameArchive,
    FixArchiveSuffix,
    PickGameExtractDir,
    ExtractDirChanged(String),
    VerifyGameMd5,
    ExtractGameArchiveClicked,
    SettingsFieldChanged(usize, String),
    SettingsPickFile(usize),
    SettingsPickFolder(usize),
    SettingsSave,
    SettingsResetAuto,
    ModalConfirm,
    ModalDismiss,
    PollTick,
    DrainWorkerTick,
    StatusLoaded(StatusSnapshot),
}

struct App {
    root: PathBuf,
    cfg: UserConfig,
    draft_cfg: UserConfig,
    accel_script: PathBuf,
    uu_cli: PathBuf,
    join_logs: PathBuf,

    tab: NavTab,
    launchers: Vec<LauncherOption>,
    selected_launcher: Option<LauncherOption>,
    selected_region: RegionOption,

    mode: AccelMode,
    auto_follow_server: bool,
    auto_stop_on_exit: bool,
    with_launcher_update: bool,
    with_oopz: bool,
    busy: bool,
    refreshing: bool,

    status: StatusSnapshot,
    prev_ow_running: bool,
    auto_stop_countdown: Option<u32>,
    exit_remind_only: bool,
    last_seen_launcher_server: Option<String>,
    pending_auto_switch_region: Option<String>,
    last_auto_switch_target: Option<String>,
    auto_switch_wait_logged: bool,

    diag_items: Vec<DiagItem>,
    telemetry: TelemetryReport,
    manual_error_input: String,
    dismissed_diag_fp: Option<String>,
    server_pings: Vec<ServerPingResult>,
    pinging_servers: bool,

    logs: Vec<String>,
    toast: Option<(String, bool)>,
    modal: Option<ModalKind>,
    show_disclaimer: bool,

    app_icon_handle: image::Handle,
    worker_tx: Sender<WorkerEvent>,
    worker_rx: Receiver<WorkerEvent>,

    // v2.3.0 Download & Install Center state
    inventory: ComponentInventory,
    dl_channel: DownloadChannel,
    latest_release: Option<LauncherReleaseInfo>,
    install_busy: bool,
    install_pct: f32,
    install_detail: String,
    install_logs: Vec<String>,
    install_cancel: Arc<AtomicBool>,
    install_tx: Sender<InstallEvent>,
    install_rx: Receiver<InstallEvent>,
    game_archive_path: String,
    game_archive_info: Option<GameArchiveInfo>,
    game_extract_dir: String,
}

impl App {
    fn boot() -> (Self, Task<Message>) {
        let root = workspace_root();
        let cfg = UserConfig::load(&root);
        let accel_script = root.join(r"accelerator_adapt\scripts\OpenWatchAccel.ps1");
        let uu_cli = root.join(r"accelerator_adapt\bin\uu-cli.exe");
        let join_logs = join_log_root();
        let accel_root = root.join("accelerator_adapt");

        let launchers = discover_launchers(&root, &cfg);
        let selected_launcher = launchers.first().cloned();

        let has_accel = accel_script.exists();
        let has_mihomo = accel_root.join(r"bin\mihomo.exe").exists();
        let has_node = detect_node_exe(&accel_root, &cfg.node_path).is_some();
        let has_leigod_log = detect_leigod_log_dir(&cfg.leigod_path).is_some();
        let has_uu = detect_uu_dir(&cfg.uu_path).is_some();

        let (srv, gp, la) = read_player_client_settings();
        let detected = srv.as_deref().and_then(backend::map_server_to_region);
        let selected_region = detected.map(region_by_key).unwrap_or(REGIONS[0]);

        let initial_status = StatusSnapshot {
            admin: is_elevated(),
            accel_available: has_accel,
            mihomo_exists: has_mihomo,
            node_exists: has_node,
            leigod_log_found: has_leigod_log,
            uu_installed: has_uu,
            launcher_server: srv,
            detected_region: detected.map(str::to_string),
            game_path: gp.clone(),
            launch_args: la.clone(),
            ..Default::default()
        };

        let mut logs = Vec::new();
        let push_log = |buf: &mut Vec<String>, s: &str| {
            buf.push(format!("[{}] {}", local_hms(), s));
        };
        if has_accel {
            push_log(
                &mut logs,
                "就绪。默认「雷神 + 内置 Mihomo TUN + 自动跟随启动器换服」（OOPZ 默认关闭）。",
            );
            if !has_node {
                push_log(
                    &mut logs,
                    "[提示] 未检测到 Node.js：使用雷神/UU 加速前请安装 Node.js LTS 或完整解压便携包。",
                );
            }
        } else {
            push_log(
                &mut logs,
                "就绪（免提权国服轻量版）。直接点「一键打开 OpenWatch 启动器」即可开玩。",
            );
        }
        if let Some(ref g) = gp {
            if g.to_ascii_lowercase().ends_with("overwatch launcher.exe") {
                push_log(
                    &mut logs,
                    "[注意] 游戏路径指向了 Overwatch Launcher.exe，请改选 Overwatch\\_retail_\\Overwatch.exe！",
                );
            } else if !Path::new(g).exists() {
                push_log(&mut logs, &format!("[注意] 已配置的游戏路径不存在：{}", g));
            }
        } else {
            push_log(
                &mut logs,
                "首次使用可切到左侧「新手与区服」核对体检状态并一键复制国服上海/济南地址。",
            );
        }
        if let Some(ref a) = la {
            if a.contains("- -tank_Region") {
                push_log(
                    &mut logs,
                    "[注意] Launch arguments 存在空格拼写错误（- -tank_Region），点「一键补全防黑屏」即可自动修复！",
                );
            }
        }
        if has_accel {
            push_log(&mut logs, "提示：玩完记得点「停止并暂停计时」，防止雷神后台持续扣时长。");
        }

        let args: Vec<String> = std::env::args().collect();
        let force_disclaimer = args.iter().any(|a| a == "--show-disclaimer");
        let start_tab = args
            .windows(2)
            .find(|w| w[0] == "--tab")
            .map(|w| w[1].to_ascii_lowercase());
        let initial_tab = match start_tab.as_deref() {
            Some("about") => NavTab::About,
            Some("diag") | Some("diagnostics") => NavTab::Diagnostics,
            Some("install") | Some("installer") | Some("download") => NavTab::Installer,
            Some("guide") => NavTab::Guide,
            Some("settings") => NavTab::Settings,
            Some("logs") => NavTab::Logs,
            _ => NavTab::Dashboard,
        };
        let start_mode = args
            .windows(2)
            .find(|w| w[0] == "--mode")
            .map(|w| w[1].to_ascii_lowercase());
        let initial_mode = if has_accel {
            match start_mode.as_deref() {
                Some("uu") => AccelMode::Uu,
                Some("direct") => AccelMode::Direct,
                _ => AccelMode::Leigod,
            }
        } else {
            AccelMode::Direct
        };
        let show_disclaimer = force_disclaimer || !cfg.disclaimer_accepted;
        let auto_stop_on_exit = cfg.auto_stop_on_exit;
        let with_launcher_update = cfg.with_launcher_update;
        let (diag_items, telemetry) = analyze_diagnostics(&initial_status, &logs, "");

        let inventory = scan_components(&root, &cfg);
        let default_extract = default_game_extract_dir(&root).to_string_lossy().to_string();
        let (worker_tx, worker_rx) = mpsc::channel();
        let (install_tx, install_rx) = mpsc::channel();
        let mut app = Self {
            root: root.clone(),
            draft_cfg: cfg.clone(),
            cfg,
            accel_script,
            uu_cli,
            join_logs,
            tab: initial_tab,
            launchers,
            selected_launcher,
            selected_region,
            mode: initial_mode,
            auto_follow_server: true,
            auto_stop_on_exit,
            with_launcher_update,
            with_oopz: false,
            busy: false,
            refreshing: false,
            status: initial_status,
            prev_ow_running: false,
            auto_stop_countdown: None,
            exit_remind_only: false,
            last_seen_launcher_server: None,
            pending_auto_switch_region: None,
            last_auto_switch_target: None,
            auto_switch_wait_logged: false,
            diag_items,
            telemetry,
            manual_error_input: String::new(),
            dismissed_diag_fp: None,
            server_pings: Vec::new(),
            pinging_servers: false,
            logs,
            toast: None,
            modal: None,
            show_disclaimer,
            app_icon_handle: icons::app_icon_image_handle(),
            worker_tx,
            worker_rx,
            inventory,
            dl_channel: DownloadChannel::Auto,
            latest_release: None,
            install_busy: false,
            install_pct: 0.0,
            install_detail: String::new(),
            install_logs: vec![
                "就绪。支持一键加速下载最新版 OpenWatch 启动器、自动补齐缺失运行组件，以及 OW1 1.74 游戏本体下载与本地游戏包一键安装向导。".into()
            ],
            install_cancel: Arc::new(AtomicBool::new(false)),
            install_tx,
            install_rx,
            game_archive_path: String::new(),
            game_archive_info: None,
            game_extract_dir: default_extract,
        };
        let mut tasks = vec![app.trigger_refresh()];
        if initial_tab == NavTab::Diagnostics {
            tasks.push(app.trigger_server_pings());
        }
        (app, Task::batch(tasks))
    }

    fn title(&self) -> String {
        if self.status.accel_available {
            "OpenWatch 一键加速启动器".to_string()
        } else {
            "OpenWatch 国服 / 社区服一键助手".to_string()
        }
    }

    fn theme(&self) -> Theme {
        theme::app_theme()
    }

    fn subscription(&self) -> Subscription<Message> {
        let mut subs = vec![iced::time::every(Duration::from_secs(4)).map(|_| Message::PollTick)];
        if self.busy || self.install_busy {
            subs.push(
                iced::time::every(Duration::from_millis(80)).map(|_| Message::DrainWorkerTick),
            );
        }
        if self.auto_stop_countdown.is_some() {
            subs.push(iced::time::every(Duration::from_secs(1)).map(|_| Message::CountdownTick));
        }
        Subscription::batch(subs)
    }

    fn start_install_job(&mut self, task: InstallTask, initial_detail: &str) {
        if self.install_busy {
            return;
        }
        self.install_busy = true;
        self.install_pct = 0.0;
        self.install_detail = initial_detail.to_string();
        self.install_cancel = Arc::new(AtomicBool::new(false));
        self.install_logs
            .push(format!("[{}] {}", local_hms(), initial_detail));
        if self.install_logs.len() > 200 {
            let drain = self.install_logs.len() - 120;
            self.install_logs.drain(0..drain);
        }
        spawn_install_task(
            self.root.clone(),
            self.cfg.clone(),
            task,
            self.dl_channel,
            self.status.oopz_proxy_port,
            self.install_cancel.clone(),
            self.install_tx.clone(),
        );
    }

    fn refresh_diagnostics(&mut self) {
        let (items, telem) =
            analyze_diagnostics(&self.status, &self.logs, &self.manual_error_input);
        self.diag_items = items;
        self.telemetry = telem;
    }

    fn trigger_server_pings(&mut self) -> Task<Message> {
        if self.pinging_servers {
            return Task::none();
        }
        self.pinging_servers = true;
        let active_region = if self.status.mihomo_tun_up {
            self.status.active_region.clone()
        } else {
            None
        };
        let accel_socks_port = if self.status.mihomo_tun_up {
            match self.status.active_provider.as_deref() {
                Some("leigod") => Some(17894),
                Some("uu") => Some(17895),
                _ => None,
            }
        } else {
            None
        };
        Task::perform(
            async move {
                let handle = std::thread::spawn(move || {
                    ping_all_servers_concurrent(active_region, accel_socks_port)
                });
                handle.join().unwrap_or_default()
            },
            Message::ServerPingsLoaded,
        )
    }

    fn log(&mut self, msg: impl AsRef<str>) {
        self.logs.push(format!("[{}] {}", local_hms(), msg.as_ref()));
        if self.logs.len() > 800 {
            let drop_n = self.logs.len() - 600;
            self.logs.drain(0..drop_n);
        }
    }

    fn trigger_refresh(&mut self) -> Task<Message> {
        if self.refreshing {
            return Task::none();
        }
        self.refreshing = true;
        let root = self.root.clone();
        let uu_cli = self.uu_cli.clone();
        let cfg = self.cfg.clone();
        Task::perform(
            async move {
                let handle = std::thread::spawn(move || collect_status(&root, &uu_cli, &cfg));
                handle.join().unwrap_or_default()
            },
            Message::StatusLoaded,
        )
    }

    fn start_accel_or_direct(&mut self, open_launcher: bool, skip_bnet: bool, skip_clash: bool) {
        if self.busy {
            self.log("当前已有任务正在执行，请稍候...");
            return;
        }
        let mut launch_target: Option<PathBuf> = None;
        if open_launcher {
            let Some(ref sel) = self.selected_launcher else {
                self.modal = Some(ModalKind::Info {
                    title: "请选择启动器".into(),
                    body: "未选中 OpenWatchLauncher.exe，请先点击「浏览...」手动选择。".into(),
                });
                return;
            };
            if !sel.path.exists() {
                self.modal = Some(ModalKind::Info {
                    title: "启动器文件缺失".into(),
                    body: format!("找不到选中的启动器：\n{}", sel.path.display()),
                });
                return;
            }
            if !skip_bnet && self.status.bnet_running {
                self.modal = Some(ModalKind::Confirm {
                    title: "检测到暴雪战网仍在运行".into(),
                    body: "战网未彻底退出可能会导致 OW1 进游戏黑屏或报错。\n仍要继续启动吗？".into(),
                    action: ConfirmAction::StartIgnoringBnet { open_launcher },
                });
                return;
            }
            if self.mode == AccelMode::Direct {
                if self.with_launcher_update {
                    if let Some(p) = self.status.oopz_proxy_port {
                        match spawn_launcher_with_proxy(&sel.path, Some(p)) {
                            Ok(()) => {
                                self.log(format!(
                                    "[更新加速] 直连模式已为启动器注入本机代理 http://127.0.0.1:{}（仅加速更新下载，游戏仍直连）: {}",
                                    p,
                                    sel.path.display()
                                ));
                                self.toast = Some((
                                    format!("已打开启动器（更新走本机代理 {}，游戏直连）", p),
                                    true,
                                ));
                            }
                            Err(e) => {
                                open_path(&sel.path);
                                self.log(format!(
                                    "[更新加速] 注入代理启动失败（{}），已普通启动: {}",
                                    e,
                                    sel.path.display()
                                ));
                            }
                        }
                    } else {
                        open_path(&sel.path);
                        self.log(format!(
                            "直连模式：已启动 {}（未检测到本机代理端口；如需加速启动器更新请开启 Clash 等本机代理或切用雷神外服）",
                            sel.path.display()
                        ));
                        self.toast = Some((
                            "已打开启动器（未检测到本机代理，更新暂走直连）".into(),
                            false,
                        ));
                    }
                } else {
                    open_path(&sel.path);
                    self.log(format!("直连模式：已启动 {}", sel.path.display()));
                    self.toast = Some(("已打开 OpenWatch 启动器（直连模式）".into(), true));
                }
                return;
            }
            launch_target = Some(sel.path.clone());
        } else if self.mode == AccelMode::Direct {
            self.modal = Some(ModalKind::Info {
                title: "提示".into(),
                body: "当前选的是「直连启动」，无需开启加速。\n请先选择「雷神加速」或「UU 加速」。".into(),
            });
            return;
        }

        if !self.status.admin {
            self.modal = Some(ModalKind::Confirm {
                title: "需要管理员权限".into(),
                body: "开启加速（内置 Mihomo TUN 虚拟网卡）需要管理员权限。\n是否立即以管理员身份重启本程序？".into(),
                action: ConfirmAction::ElevateAndRestart,
            });
            return;
        }
        if !skip_clash && self.status.clash_tun_up {
            self.modal = Some(ModalKind::Confirm {
                title: "检测到代理 TUN 冲突".into(),
                body: "检测到 Clash Verge 的 TUN 模式（Meta）正在开启，与游戏虚拟网卡同时运行可能导致断连。\n仍要继续吗？".into(),
                action: ConfirmAction::StartIgnoringClash { open_launcher },
            });
            return;
        }
        if !self.accel_script.exists() {
            self.modal = Some(ModalKind::Info {
                title: "未包含加速组件".into(),
                body: "当前为国服免提权轻量模式，未携带加速脚本。\n请改选「直连启动」，或使用完整便携工具包。".into(),
            });
            return;
        }
        if !self.status.node_exists {
            self.modal = Some(ModalKind::Info {
                title: "缺少 Node.js 运行环境".into(),
                body: "开启雷神/UU 加速桥需要 Node.js LTS（22+）。\n请完整解压自带绿色 Node.js 的便携工具包，或在「路径与环境」指定 node.exe。".into(),
            });
            return;
        }
        if !self.status.mihomo_exists {
            self.modal = Some(ModalKind::Info {
                title: "缺少内置 TUN 核心".into(),
                body: "未找到 accelerator_adapt\\bin\\mihomo.exe，请重新完整解压便携工具包。".into(),
            });
            return;
        }

        let provider = match self.mode {
            AccelMode::Leigod => "leigod",
            AccelMode::Uu => {
                if let Some(ref g) = self.status.uu_active_game {
                    if !g.contains("守望先锋") {
                        self.modal = Some(ModalKind::Info {
                            title: "UU 占用保护".into(),
                            body: format!(
                                "UU 当前正在加速「{}」。\n为避免中断你正在玩的游戏，请先在 UU 停掉该加速，或改选「雷神加速」。",
                                g
                            ),
                        });
                        return;
                    }
                }
                "uu"
            }
            AccelMode::Direct => unreachable!(),
        };

        let title = if open_launcher {
            format!(
                "开启 {} [{}] 内置 Mihomo TUN 加速并打开启动器",
                provider, self.selected_region.label
            )
        } else {
            format!(
                "仅开启 {} [{}] 内置 Mihomo TUN 加速（不启动启动器）",
                provider, self.selected_region.label
            )
        };

        let mut args = vec![
            "-Action".into(),
            "start".into(),
            "-Provider".into(),
            provider.into(),
            "-Region".into(),
            self.selected_region.key.into(),
        ];
        if self.with_oopz {
            args.push("-WithOopz".into());
        }
        if self.with_launcher_update {
            args.push("-WithLauncherUpdate".into());
        }
        if self.with_oopz || self.with_launcher_update {
            if let Some(p) = self.status.oopz_proxy_port {
                args.push("-OopzProxyPort".into());
                args.push(p.to_string());
            }
        }
        self.cfg.append_ps_args(&mut args);
        self.launch_worker(&title, args, launch_target);
    }

    fn launch_worker(&mut self, title: &str, args: Vec<String>, launch_after: Option<PathBuf>) {
        self.busy = true;
        self.log(format!("=== {} ===", title));
        spawn_accel_worker(
            self.accel_script.clone(),
            args,
            launch_after,
            self.worker_tx.clone(),
        );
    }

    fn trigger_auto_switch(&mut self, target_reg: &str) {
        let provider = match self.status.active_provider.as_deref() {
            Some("uu") => "uu",
            Some("leigod") => "leigod",
            _ => match self.mode {
                AccelMode::Uu => "uu",
                _ => "leigod",
            },
        };
        let from_lbl = self
            .status
            .active_region
            .as_deref()
            .map(region_short_name)
            .unwrap_or("旧区服");
        let to_lbl = region_short_name(target_reg);
        let title = format!("自动换服：{} [{} → {}]", provider, from_lbl, to_lbl);
        let mut args = vec![
            "-Action".into(),
            "start".into(),
            "-Provider".into(),
            provider.into(),
            "-Region".into(),
            target_reg.into(),
        ];
        if self.with_oopz {
            args.push("-WithOopz".into());
        }
        if self.with_launcher_update {
            args.push("-WithLauncherUpdate".into());
        }
        if self.with_oopz || self.with_launcher_update {
            if let Some(p) = self.status.oopz_proxy_port {
                args.push("-OopzProxyPort".into());
                args.push(p.to_string());
            }
        }
        self.cfg.append_ps_args(&mut args);
        self.last_auto_switch_target = Some(target_reg.to_string());
        self.pending_auto_switch_region = None;
        self.auto_switch_wait_logged = false;
        self.launch_worker(&title, args, None);
    }

    fn update(&mut self, msg: Message) -> Task<Message> {
        match msg {
            Message::SwitchTab(tab) => {
                self.tab = tab;
                if tab == NavTab::Settings {
                    self.draft_cfg = self.cfg.clone();
                } else if tab == NavTab::Installer {
                    self.inventory = scan_components(&self.root, &self.cfg);
                } else if tab == NavTab::Diagnostics {
                    self.refresh_diagnostics();
                    if self.server_pings.is_empty() && !self.pinging_servers {
                        return self.trigger_server_pings();
                    }
                }
                Task::none()
            }
            Message::SelectMode(m) => {
                self.mode = m;
                Task::none()
            }
            Message::SelectLauncher(l) => {
                self.selected_launcher = Some(l);
                Task::none()
            }
            Message::SelectRegion(r) => {
                self.selected_region = r;
                Task::none()
            }
            Message::BrowseLauncher => {
                if let Some(chosen) = rfd::FileDialog::new()
                    .set_title("选择 OpenWatchLauncher.exe")
                    .set_directory(&self.root)
                    .add_filter("可执行文件", &["exe"])
                    .pick_file()
                {
                    let opt = LauncherOption {
                        label: format!("自定义 - {}", chosen.display()),
                        path: chosen.clone(),
                    };
                    self.launchers.push(opt.clone());
                    self.selected_launcher = Some(opt);
                    self.log(format!("已选择自定义启动器: {}", chosen.display()));
                }
                Task::none()
            }
            Message::ToggleAutoFollow(v) => {
                self.auto_follow_server = v;
                if v {
                    self.log("[自动换服] 已开启：在 OpenWatch 启动器切服时会自动同步并切换加速节点。");
                    if let Some(reg) = self.status.detected_region.clone() {
                        self.selected_region = region_by_key(&reg);
                        let accel_live = self.status.mihomo_tun_up;
                        if accel_live
                            && self
                                .status
                                .active_region
                                .as_deref()
                                .is_some_and(|cur| cur != reg.as_str())
                        {
                            self.pending_auto_switch_region = Some(reg);
                            self.last_auto_switch_target = None;
                            return self.trigger_refresh();
                        }
                    }
                } else {
                    self.pending_auto_switch_region = None;
                    self.log("[自动换服] 已关闭：将完全按你手动选择的区服加速。");
                }
                Task::none()
            }
            Message::ToggleAutoStop(v) => {
                self.auto_stop_on_exit = v;
                self.cfg.auto_stop_on_exit = v;
                self.draft_cfg.auto_stop_on_exit = v;
                let _ = self.cfg.save(&self.root);
                if !v {
                    self.auto_stop_countdown = None;
                    self.log("[退游守卫] 已关闭 60 秒自动停止：退游后仅做文字提醒，不自动断加速。");
                } else {
                    self.log("[退游守卫] 已开启：检测到 Overwatch.exe 退出后 60 秒自动停止加速并暂停雷神计时。");
                }
                Task::none()
            }
            Message::ToggleLauncherUpdate(v) => {
                self.with_launcher_update = v;
                self.cfg.with_launcher_update = v;
                self.draft_cfg.with_launcher_update = v;
                let _ = self.cfg.save(&self.root);
                if v {
                    self.log("[更新加速] 已开启：下次开启加速时将自动加速 OpenWatch 启动器更新源（172.234.43.81:80/443）；直连模式将自动走本机代理。");
                } else {
                    self.log("[更新加速] 已关闭：启动器更新恢复直连。");
                }
                Task::none()
            }
            Message::ToggleOopz(v) => {
                self.with_oopz = v;
                Task::none()
            }
            Message::StartClicked { open_launcher } => {
                if !open_launcher && !self.status.accel_available {
                    return self.update(Message::FixTankRegion);
                }
                self.start_accel_or_direct(open_launcher, false, false);
                Task::none()
            }
            Message::StopClicked => {
                if !self.status.accel_available {
                    self.tab = NavTab::Guide;
                    return Task::none();
                }
                if !self.status.admin {
                    self.modal = Some(ModalKind::Info {
                        title: "需要管理员权限".into(),
                        body: "停止加速与移除虚拟网卡需要管理员权限。\n请先点左下角「未提权 · 点此重启」。".into(),
                    });
                    return Task::none();
                }
                if self.busy {
                    self.log("当前已有任务正在执行，请稍候...");
                    return Task::none();
                }
                let mut args = vec![
                    "-Action".into(),
                    "stop".into(),
                    "-Provider".into(),
                    "all".into(),
                ];
                self.cfg.append_ps_args(&mut args);
                self.launch_worker("停止 OpenWatch 加速并暂停雷神计时", args, None);
                Task::none()
            }
            Message::DoctorClicked => {
                if self.busy {
                    self.log("当前已有任务正在执行，请稍候...");
                    return Task::none();
                }
                if self.accel_script.exists() {
                    let mut args = vec![
                        "-Action".into(),
                        "doctor".into(),
                        "-Region".into(),
                        self.selected_region.key.into(),
                    ];
                    if self.with_oopz {
                        args.push("-WithOopz".into());
                        if let Some(p) = self.status.oopz_proxy_port {
                            args.push("-OopzProxyPort".into());
                            args.push(p.to_string());
                        }
                    }
                    self.cfg.append_ps_args(&mut args);
                    self.launch_worker("环境自检 (doctor)", args, None);
                } else {
                    self.busy = true;
                    self.log("=== 国服 / 社区服直连体检与测速 ===");
                    let ls: Vec<(String, bool)> = self
                        .launchers
                        .iter()
                        .map(|l| (l.path.display().to_string(), l.path.exists()))
                        .collect();
                    spawn_standalone_doctor_worker(
                        ls,
                        self.status.clone(),
                        self.worker_tx.clone(),
                    );
                }
                Task::none()
            }
            Message::RefreshClicked => {
                self.log("正在刷新运行状态...");
                self.trigger_refresh()
            }
            Message::ElevateClicked => {
                if relaunch_as_admin("--no-elevate") {
                    std::process::exit(0);
                }
                Task::none()
            }
            Message::OpenLogsFolder => {
                let target = if self.join_logs.exists() {
                    &self.join_logs
                } else {
                    &self.root
                };
                open_path(target);
                Task::none()
            }
            Message::CopyLogs => {
                let txt = self.logs.join("\r\n");
                if !txt.is_empty() {
                    set_clipboard_text(&txt);
                    self.toast = Some(("✓ 已复制全部运行日志到剪贴板".into(), true));
                }
                Task::none()
            }
            Message::ClearLogs => {
                self.logs.clear();
                Task::none()
            }
            Message::FixTankRegion => {
                match apply_tank_region_fix() {
                    Ok(val) => {
                        self.status.launch_args = Some(val.clone());
                        self.log(format!("[防黑屏] 已一键写入启动参数：{}", val));
                        self.toast = Some((format!("✓ 已写入防黑屏参数：{}", val), true));
                    }
                    Err(e) => {
                        self.toast = Some((format!("写入失败：{}", e), false));
                    }
                }
                Task::none()
            }
            Message::OpenGuideDoc => {
                let cn_md = self.root.join("国服开玩指南（先看我）.md");
                let md = self.root.join("小白极速开玩指南.md");
                let txt = self.root.join("README_给朋友先看.txt");
                if cn_md.exists() {
                    open_path(&cn_md);
                } else if md.exists() {
                    open_path(&md);
                } else if txt.exists() {
                    open_path(&txt);
                } else {
                    self.toast = Some(("当前目录未找到指南文档，可直接参考本页说明".into(), false));
                }
                Task::none()
            }
            Message::CopyText { label, value } => {
                set_clipboard_text(&value);
                self.toast = Some((format!("✓ 已复制 {}：{}", label, value), true));
                Task::none()
            }
            Message::CopyDownloadText { label, value } => {
                set_clipboard_text(value);
                self.toast = Some((format!("✓ 已复制{}，可直接粘贴使用", label), true));
                Task::none()
            }
            Message::OpenExternalUrl(url) => {
                open_url(&url);
                self.toast = Some((format!("已在浏览器打开：{}", url), true));
                Task::none()
            }
            Message::ShowDisclaimerModal => {
                self.show_disclaimer = true;
                Task::none()
            }
            Message::AcceptDisclaimer => {
                self.show_disclaimer = false;
                if !self.cfg.disclaimer_accepted {
                    self.cfg.disclaimer_accepted = true;
                    self.draft_cfg.disclaimer_accepted = true;
                    let _ = self.cfg.save(&self.root);
                }
                Task::none()
            }
            Message::DeclineDisclaimer => {
                std::process::exit(0);
            }
            Message::ManualErrorInputChanged(v) => {
                self.manual_error_input = v;
                Task::none()
            }
            Message::AnalyzeManualError => {
                self.refresh_diagnostics();
                self.toast = Some(("✓ 已按最新日志与输入内容完成中文诊断".into(), true));
                Task::none()
            }
            Message::ClearManualError => {
                self.manual_error_input.clear();
                self.refresh_diagnostics();
                Task::none()
            }
            Message::DismissDiagBanner => {
                self.dismissed_diag_fp = Some(self.telemetry.report_fingerprint.clone());
                Task::none()
            }
            Message::RunQuickFix(fix) => match fix {
                QuickFix::None => Task::none(),
                QuickFix::FixTankRegion => {
                    let t = self.update(Message::FixTankRegion);
                    self.refresh_diagnostics();
                    t
                }
                QuickFix::KillStaleOverwatch => {
                    match kill_stale_overwatch_processes() {
                        Ok(msg) => {
                            self.log(format!("[环境急救] {}", msg));
                            self.toast = Some((format!("✓ {}", msg), true));
                        }
                        Err(e) => {
                            self.toast = Some((format!("清理失败：{}", e), false));
                        }
                    }
                    self.trigger_refresh()
                }
                QuickFix::StopAccel => self.update(Message::StopClicked),
                QuickFix::OpenSettings => self.update(Message::SwitchTab(NavTab::Settings)),
                QuickFix::SwitchToLeigod => {
                    self.mode = AccelMode::Leigod;
                    self.tab = NavTab::Dashboard;
                    self.toast = Some(("已切换至「雷神加速 (TCP+UDP)」，点击启动即可".into(), true));
                    Task::none()
                }
                QuickFix::RunServerPing => {
                    self.tab = NavTab::Diagnostics;
                    self.trigger_server_pings()
                }
            },
            Message::PingAllServers => self.trigger_server_pings(),
            Message::ServerPingsLoaded(results) => {
                self.pinging_servers = false;
                let fastest = results
                    .iter()
                    .filter_map(|r| r.ms.map(|m| (m, r.name)))
                    .min_by_key(|(m, _)| *m);
                if let Some((ms, name)) = fastest {
                    self.log(format!(
                        "[全服测速] 完成 8 服并发测速，当前最低延迟：{} ({} ms)",
                        name, ms
                    ));
                    self.toast = Some((format!("✓ 测速完成 · 当前最快：{} ({} ms)", name, ms), true));
                } else {
                    self.toast = Some(("测速完成：所有社区服均超时，请检查网络连接".into(), false));
                }
                self.server_pings = results;
                Task::none()
            }
            Message::ApplyPingRegion(reg_key) => {
                self.selected_region = region_by_key(reg_key);
                self.tab = NavTab::Dashboard;
                self.toast = Some((
                    format!("已将目标区服切换为「{}」", self.selected_region.label),
                    true,
                ));
                Task::none()
            }
            Message::CopySupportReport => {
                self.refresh_diagnostics();
                let report = build_sanitized_support_report(
                    &self.status,
                    &self.diag_items,
                    &self.telemetry,
                    &self.server_pings,
                    &self.logs,
                );
                set_clipboard_text(&report);
                self.toast = Some(("✓ 已复制脱敏诊断报告（已自动抹去用户名与凭据），可直接粘贴求助".into(), true));
                Task::none()
            }
            Message::CancelAutoStop => {
                self.auto_stop_countdown = None;
                self.exit_remind_only = false;
                self.log("[退游守卫] 已取消自动停止，继续保持当前加速。");
                Task::none()
            }
            Message::StopNowFromGuard => {
                self.auto_stop_countdown = None;
                self.exit_remind_only = false;
                self.update(Message::StopClicked)
            }
            Message::CountdownTick => {
                if let Some(secs) = self.auto_stop_countdown {
                    if secs <= 1 {
                        self.auto_stop_countdown = None;
                        self.exit_remind_only = false;
                        self.log("[退游守卫] 60 秒倒计时结束，自动停止加速并暂停雷神计时...");
                        return self.update(Message::StopClicked);
                    } else {
                        self.auto_stop_countdown = Some(secs - 1);
                    }
                }
                Task::none()
            }
            Message::SelectDownloadChannel(ch) => {
                self.dl_channel = ch;
                Task::none()
            }
            Message::RunInstallTask(task) => {
                let desc = match &task {
                    InstallTask::CheckLauncherUpdate => "正在检查 OpenWatch 官方最新版本...",
                    InstallTask::DownloadOpenWatchLauncher => "开始一键加速下载并校验最新版 OpenWatch 启动器...",
                    InstallTask::DownloadMihomo => "开始下载官方 Mihomo TUN 核心...",
                    InstallTask::DownloadPortableNode => "开始从国内官方镜像下载便携 Node.js...",
                    InstallTask::Download7zr => "开始下载官方绿色 7zr.exe...",
                    InstallTask::BootstrapAllMissing => "开始一键补齐全部缺失运行组件...",
                    InstallTask::VerifyGameArchiveMd5 { .. } => "开始流式校验本地游戏包 MD5...",
                    InstallTask::ExtractGameArchive { .. } => "开始 7z 解压游戏包并自动配置启动器...",
                };
                self.start_install_job(task, desc);
                Task::none()
            }
            Message::CancelInstallTask => {
                self.install_cancel.store(true, Ordering::Relaxed);
                self.install_detail = "正在中止当前任务...".into();
                Task::none()
            }
            Message::PickGameArchive => {
                if let Some(p) = rfd::FileDialog::new()
                    .set_title("选择你下载好的 OW1 1.74 游戏压缩包（支持 .7z 或未改名 .downloading）")
                    .set_directory(self.root.parent().unwrap_or(&self.root))
                    .add_filter("游戏压缩包 / 网盘未改名文件", &["7z", "downloading", "td", "zip"])
                    .add_filter("所有文件", &["*"])
                    .pick_file()
                {
                    self.game_archive_path = p.to_string_lossy().to_string();
                    match inspect_game_archive(&p) {
                        Ok(info) => {
                            self.game_archive_info = Some(info);
                        }
                        Err(e) => {
                            self.game_archive_info = None;
                            self.toast = Some((e, false));
                        }
                    }
                }
                Task::none()
            }
            Message::FixArchiveSuffix => {
                let p = PathBuf::from(self.game_archive_path.trim());
                match fix_baidu_downloading_suffix(&p) {
                    Ok(renamed) => {
                        self.game_archive_path = renamed.to_string_lossy().to_string();
                        self.game_archive_info = inspect_game_archive(&renamed).ok();
                        self.install_logs.push(format!(
                            "[{}] [后缀修复] 已重命名为 {}",
                            local_hms(),
                            renamed.display()
                        ));
                        self.toast = Some(("✓ 已修复百度网盘下载后缀，可直接解压！".into(), true));
                    }
                    Err(e) => {
                        self.toast = Some((e, false));
                    }
                }
                Task::none()
            }
            Message::PickGameExtractDir => {
                if let Some(p) = rfd::FileDialog::new()
                    .set_title("选择独立的 OW1 解压目录（请勿覆盖守望先锋 2 目录）")
                    .set_directory(self.root.parent().unwrap_or(&self.root))
                    .pick_folder()
                {
                    self.game_extract_dir = p.to_string_lossy().to_string();
                }
                Task::none()
            }
            Message::ExtractDirChanged(v) => {
                self.game_extract_dir = v;
                Task::none()
            }
            Message::VerifyGameMd5 => {
                let p = PathBuf::from(self.game_archive_path.trim());
                if !p.exists() {
                    self.toast = Some(("请先选择本地 OW1 游戏压缩包".into(), false));
                    return Task::none();
                }
                self.start_install_job(
                    InstallTask::VerifyGameArchiveMd5 { archive: p },
                    "正在流式计算 25.8 GB 游戏包 MD5（可随时中止）...",
                );
                Task::none()
            }
            Message::ExtractGameArchiveClicked => {
                let archive = PathBuf::from(self.game_archive_path.trim());
                let target_dir = PathBuf::from(self.game_extract_dir.trim());
                if !archive.exists() {
                    self.toast = Some(("请先选择本地 OW1 游戏压缩包".into(), false));
                    return Task::none();
                }
                if self.game_extract_dir.trim().is_empty() {
                    self.toast = Some(("请先选择独立的解压目标目录".into(), false));
                    return Task::none();
                }
                self.start_install_job(
                    InstallTask::ExtractGameArchive {
                        archive,
                        target_dir,
                    },
                    "准备校验空间并调用 7z 解压游戏包...",
                );
                Task::none()
            }
            Message::SettingsFieldChanged(idx, val) => {
                match idx {
                    0 => self.draft_cfg.launcher_path = val,
                    1 => self.draft_cfg.game_path = val,
                    2 => self.draft_cfg.leigod_path = val,
                    3 => self.draft_cfg.uu_path = val,
                    4 => self.draft_cfg.node_path = val,
                    5 => self.draft_cfg.oopz_proxy_port = val,
                    _ => {}
                }
                Task::none()
            }
            Message::SettingsPickFile(idx) => {
                if let Some(p) = rfd::FileDialog::new()
                    .set_title("选择可执行文件")
                    .set_directory(&self.root)
                    .add_filter("可执行文件", &["exe"])
                    .pick_file()
                {
                    return self.update(Message::SettingsFieldChanged(
                        idx,
                        p.to_string_lossy().to_string(),
                    ));
                }
                Task::none()
            }
            Message::SettingsPickFolder(idx) => {
                if let Some(p) = rfd::FileDialog::new()
                    .set_title("选择安装目录")
                    .set_directory(&self.root)
                    .pick_folder()
                {
                    return self.update(Message::SettingsFieldChanged(
                        idx,
                        p.to_string_lossy().to_string(),
                    ));
                }
                Task::none()
            }
            Message::SettingsSave => {
                let cleaned = UserConfig {
                    launcher_path: self.draft_cfg.launcher_path.trim().to_string(),
                    game_path: self.draft_cfg.game_path.trim().to_string(),
                    leigod_path: self.draft_cfg.leigod_path.trim().to_string(),
                    uu_path: self.draft_cfg.uu_path.trim().to_string(),
                    node_path: self.draft_cfg.node_path.trim().to_string(),
                    oopz_proxy_port: self.draft_cfg.oopz_proxy_port.trim().to_string(),
                    disclaimer_accepted: self.cfg.disclaimer_accepted,
                    auto_stop_on_exit: self.cfg.auto_stop_on_exit,
                    with_launcher_update: self.cfg.with_launcher_update,
                };
                match cleaned.save(&self.root) {
                    Ok(()) => {
                        self.cfg = cleaned.clone();
                        self.draft_cfg = cleaned;
                        self.launchers = discover_launchers(&self.root, &self.cfg);
                        self.selected_launcher = self.launchers.first().cloned();
                        self.log("已保存自定义路径设置，正在重新检测环境...");
                        self.toast = Some(("✓ 路径设置已保存并重新检测环境".into(), true));
                        self.trigger_refresh()
                    }
                    Err(e) => {
                        self.toast = Some((format!("保存失败：{}", e), false));
                        Task::none()
                    }
                }
            }
            Message::SettingsResetAuto => {
                self.draft_cfg = UserConfig {
                    disclaimer_accepted: self.cfg.disclaimer_accepted,
                    auto_stop_on_exit: self.cfg.auto_stop_on_exit,
                    with_launcher_update: self.cfg.with_launcher_update,
                    ..UserConfig::default()
                };
                self.toast = Some(("已清空所有路径，点击「保存并刷新」即可恢复全自动检测".into(), true));
                Task::none()
            }
            Message::ModalDismiss => {
                self.modal = None;
                Task::none()
            }
            Message::ModalConfirm => {
                let modal = self.modal.take();
                if let Some(ModalKind::Confirm { action, .. }) = modal {
                    match action {
                        ConfirmAction::ElevateAndRestart => {
                            if relaunch_as_admin("--no-elevate") {
                                std::process::exit(0);
                            }
                        }
                        ConfirmAction::StartIgnoringBnet { open_launcher } => {
                            self.start_accel_or_direct(open_launcher, true, false);
                        }
                        ConfirmAction::StartIgnoringClash { open_launcher } => {
                            self.start_accel_or_direct(open_launcher, true, true);
                        }
                    }
                }
                Task::none()
            }
            Message::PollTick => {
                if !self.busy {
                    self.trigger_refresh()
                } else {
                    Task::none()
                }
            }
            Message::DrainWorkerTick => {
                let mut need_refresh = false;
                while let Ok(ev) = self.worker_rx.try_recv() {
                    match ev {
                        WorkerEvent::Log(line) => self.log(line),
                        WorkerEvent::Done { code, launch_after } => {
                            self.busy = false;
                            need_refresh = true;
                            if code == 0 {
                                self.log("任务完成（退出码 0）。");
                                self.toast = Some(("✓ 操作已成功完成".into(), true));
                                if let Some(exe) = launch_after {
                                    if exe.exists() {
                                        open_path(&exe);
                                        self.log(format!(
                                            "已启动 OpenWatch 启动器: {}",
                                            exe.display()
                                        ));
                                    }
                                }
                            } else {
                                self.log(format!(
                                    "任务未成功（退出码 {}），请查看上方日志。",
                                    code
                                ));
                                self.toast = Some((
                                    format!("任务未成功（退出码 {}），请查看运行日志", code),
                                    false,
                                ));
                            }
                        }
                    }
                }
                while let Ok(iev) = self.install_rx.try_recv() {
                    match iev {
                        InstallEvent::Log(line) => {
                            self.install_logs.push(format!("[{}] {}", local_hms(), line));
                            if self.install_logs.len() > 200 {
                                let drain = self.install_logs.len() - 120;
                                self.install_logs.drain(0..drain);
                            }
                        }
                        InstallEvent::Progress { pct, detail } => {
                            self.install_pct = pct.clamp(0.0, 100.0);
                            self.install_detail = detail;
                        }
                        InstallEvent::ReleaseChecked(info) => {
                            self.latest_release = Some(info);
                        }
                        InstallEvent::ArchiveRenamed(p) => {
                            self.game_archive_path = p.to_string_lossy().to_string();
                            self.game_archive_info = inspect_game_archive(&p).ok();
                        }
                        InstallEvent::GameConfigured(exe) => {
                            self.status.game_path = Some(exe.to_string_lossy().to_string());
                            self.status.launch_args = Some("--tank_Region=US".into());
                            self.log(format!(
                                "[安装向导] 已自动配置游戏路径与防黑屏参数：{}",
                                exe.display()
                            ));
                        }
                        InstallEvent::Done { ok, summary } => {
                            self.install_busy = false;
                            if ok {
                                self.install_pct = 100.0;
                            }
                            self.install_detail = summary.clone();
                            self.inventory = scan_components(&self.root, &self.cfg);
                            self.launchers = discover_launchers(&self.root, &self.cfg);
                            if let Some(first) = self.launchers.first() {
                                if first.path.exists() {
                                    self.selected_launcher = Some(first.clone());
                                }
                            }
                            self.toast = Some((
                                if ok {
                                    format!("✓ {}", summary)
                                } else {
                                    summary
                                },
                                ok,
                            ));
                            need_refresh = true;
                        }
                    }
                }
                if need_refresh {
                    self.refresh_diagnostics();
                    self.trigger_refresh()
                } else {
                    Task::none()
                }
            }
            Message::StatusLoaded(snap) => {
                self.refreshing = false;
                let prev_srv = self.last_seen_launcher_server.clone();
                let new_srv = snap.launcher_server.clone();
                let detected = snap.detected_region.clone();
                let accel_live = snap.mihomo_tun_up;
                let now_ow_running = snap.ow_pid.is_some();

                // Auto-Pause Guard: detect Overwatch.exe transition from running -> exited while accel is active
                if self.prev_ow_running && !now_ow_running && accel_live && self.status.accel_available && !self.busy {
                    if self.auto_stop_on_exit && self.status.admin {
                        self.auto_stop_countdown = Some(60);
                        self.exit_remind_only = false;
                        self.log("[退游守卫] 检测到 Overwatch.exe 已关闭，60 秒后将自动停止加速并暂停雷神计时（可随时取消）。");
                    } else {
                        self.exit_remind_only = true;
                        self.log("[退游提醒] 检测到游戏已关闭，加速仍在运行，玩完记得点「停止并暂停计时」。");
                    }
                } else if now_ow_running || !accel_live {
                    if self.auto_stop_countdown.is_some() && now_ow_running {
                        self.log("[退游守卫] 检测到游戏重新启动，已自动取消停止倒计时。");
                    }
                    self.auto_stop_countdown = None;
                    self.exit_remind_only = false;
                }
                self.prev_ow_running = now_ow_running;

                self.status = snap;
                self.refresh_diagnostics();

                if new_srv != prev_srv {
                    self.last_seen_launcher_server = new_srv.clone();
                    self.last_auto_switch_target = None;
                    self.auto_switch_wait_logged = false;
                    if self.auto_follow_server {
                        if let (Some(srv_str), Some(reg_key)) =
                            (new_srv.as_deref(), detected.as_deref())
                        {
                            self.selected_region = region_by_key(reg_key);
                            if prev_srv.is_none() {
                                self.log(format!(
                                    "[自动识别] 检测到启动器当前服务器：{} → 已对齐区服「{}」",
                                    srv_str,
                                    region_short_name(reg_key)
                                ));
                            } else {
                                self.log(format!(
                                    "[自动识别] 检测到启动器切换服务器：{} → 区服已同步为「{}」",
                                    srv_str,
                                    region_short_name(reg_key)
                                ));
                            }
                            if accel_live
                                && self
                                    .status
                                    .active_region
                                    .as_deref()
                                    .is_some_and(|cur| cur != reg_key)
                            {
                                self.pending_auto_switch_region = Some(reg_key.to_string());
                            }
                        }
                    }
                }

                if self.auto_follow_server
                    && !self.busy
                    && accel_live
                    && self.status.admin
                    && self.status.accel_available
                    && self.status.node_exists
                {
                    if let Some(target_reg) = self.pending_auto_switch_region.clone() {
                        if self.status.active_region.as_deref() == Some(target_reg.as_str()) {
                            self.pending_auto_switch_region = None;
                            self.auto_switch_wait_logged = false;
                        } else if let Some(ow_pid) = self.status.ow_pid {
                            if !self.auto_switch_wait_logged {
                                self.log(format!(
                                    "[自动换服] 目标服已变为「{}」，但游戏正在运行中（PID {}），为防断线将在退出游戏后自动切换节点。",
                                    region_short_name(&target_reg),
                                    ow_pid
                                ));
                                self.auto_switch_wait_logged = true;
                            }
                        } else if self.last_auto_switch_target.as_deref()
                            != Some(target_reg.as_str())
                        {
                            self.log(format!(
                                "[自动换服] 正在将加速节点自动切换为「{}」...",
                                region_short_name(&target_reg)
                            ));
                            self.trigger_auto_switch(&target_reg);
                        }
                    }
                }
                Task::none()
            }
        }
    }

    // -----------------------------------------------------------------------
    // Views
    // -----------------------------------------------------------------------

    fn view(&self) -> Element<'_, Message> {
        let sidebar = self.view_sidebar();
        let page: Element<'_, Message> = match self.tab {
            NavTab::Dashboard => self.view_dashboard(),
            NavTab::Diagnostics => self.view_diagnostics(),
            NavTab::Installer => self.view_installer(),
            NavTab::Guide => self.view_guide(),
            NavTab::Settings => self.view_settings(),
            NavTab::Logs => self.view_logs(),
            NavTab::About => self.view_about(),
        };

        let notice_strip = container(
            row![
                icons::svg_icon(icons::SHIELD, 14.0, theme::AMBER_HI),
                text(OPENSOURCE_NOTICE)
                    .size(12)
                    .color(theme::AMBER_HI)
                    .font(Font {
                        weight: iced::font::Weight::Semibold,
                        ..FONT_UI
                    }),
                space::horizontal(),
                button(
                    row![
                        icons::svg_icon(icons::GITHUB, 13.0, theme::TEXT_PRIMARY),
                        text("开源仓库").size(11),
                    ]
                    .spacing(5)
                    .align_y(Vertical::Center),
                )
                .padding([3, 9])
                .style(theme::subtle_chip_button_style)
                .on_press(Message::SwitchTab(NavTab::About)),
            ]
            .spacing(8)
            .align_y(Vertical::Center),
        )
        .width(Length::Fill)
        .padding([7, 12])
        .style(theme::notice_banner_style);

        let main_col = column![notice_strip, page]
            .spacing(12)
            .width(Length::Fill)
            .height(Length::Fill);

        let sidebar_divider = container(space::vertical())
            .width(Length::Fixed(1.0))
            .height(Length::Fill)
            .style(|_| container::Style {
                background: Some(theme::BORDER_DIVIDER.into()),
                ..Default::default()
            });

        let shell = container(
            row![
                sidebar,
                sidebar_divider,
                container(main_col)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .padding([14, 20])
            ]
            .width(Length::Fill)
            .height(Length::Fill),
        )
        .style(theme::canvas_style)
        .width(Length::Fill)
        .height(Length::Fill);

        if self.show_disclaimer {
            stack![shell, self.view_disclaimer_modal()].into()
        } else if let Some(ref modal) = self.modal {
            stack![shell, self.view_modal(modal)].into()
        } else {
            shell.into()
        }
    }

    fn view_sidebar(&self) -> Element<'_, Message> {
        let brand = row![
            image(self.app_icon_handle.clone())
                .width(Length::Fixed(42.0))
                .height(Length::Fixed(42.0)),
            column![
                text("OpenWatch")
                    .size(18)
                    .color(theme::TEXT_PRIMARY)
                    .font(Font {
                        weight: iced::font::Weight::Bold,
                        ..FONT_UI
                    }),
                text(if self.status.accel_available {
                    "OW1 1.74 加速启动器"
                } else {
                    "OW1 1.74 国服助手"
                })
                .size(11)
                .color(theme::TEXT_MUTED),
            ]
            .spacing(2),
        ]
        .spacing(11)
        .align_y(Vertical::Center);

        let nav_item = |tab: NavTab, svg_data: &'static [u8], label: &'static str, badge: Option<String>| {
            let active = self.tab == tab;
            let icon_col = if active {
                theme::AMBER_HI
            } else {
                theme::TEXT_SECONDARY
            };
            let mut inner = row![
                icons::svg_icon(svg_data, 17.0, icon_col),
                text(label).size(14),
                space::horizontal(),
            ]
            .spacing(10)
            .align_y(Vertical::Center);
            if let Some(b) = badge {
                inner = inner.push(
                    container(text(b).size(10).color(theme::TEXT_SECONDARY))
                        .padding([2, 6])
                        .style(theme::badge_style(
                            Color::from_rgba(1.0, 1.0, 1.0, 0.06),
                            theme::BORDER_SUBTLE,
                        )),
                );
            }
            button(inner)
                .width(Length::Fill)
                .padding([10, 12])
                .style(theme::nav_button_style(active))
                .on_press(Message::SwitchTab(tab))
        };

        let log_count = if self.logs.is_empty() {
            None
        } else {
            Some(self.logs.len().to_string())
        };

        let issue_cnt = self
            .diag_items
            .iter()
            .filter(|d| d.severity != DiagSeverity::Healthy)
            .count();
        let diag_badge = if issue_cnt > 0 {
            Some(format!("{} 异常", issue_cnt))
        } else {
            Some("正常".into())
        };

        let miss_cnt = self.inventory.missing_downloadable_count();
        let inst_badge = if self.install_busy {
            Some(format!("{:.0}%", self.install_pct))
        } else if miss_cnt > 0 {
            Some(format!("缺 {}", miss_cnt))
        } else {
            Some("就绪".into())
        };

        let nav_list = column![
            nav_item(NavTab::Dashboard, icons::ZAP, "加速与启动", None),
            nav_item(NavTab::Diagnostics, icons::RADAR, "诊断与测速", diag_badge),
            nav_item(NavTab::Installer, icons::DOWNLOAD, "下载与安装", inst_badge),
            nav_item(NavTab::Guide, icons::COMPASS, "新手与区服", Some("8 服".into())),
            nav_item(NavTab::Settings, icons::SLIDERS, "路径与环境", None),
            nav_item(NavTab::Logs, icons::TERMINAL, "运行日志", log_count),
            nav_item(NavTab::About, icons::INFO, "关于项目", Some("开源".into())),
        ]
        .spacing(6);

        // Live Accel Status Pill
        let accel_live = self.status.mihomo_tun_up;
        let (live_dot, live_txt, live_bg, live_bd) = if !self.status.accel_available {
            (
                theme::CYAN,
                "免提权轻量模式".to_string(),
                theme::CYAN_BG,
                Color::from_rgba(0.220, 0.741, 0.973, 0.35),
            )
        } else if accel_live {
            let reg = self
                .status
                .active_region
                .as_deref()
                .map(region_short_name)
                .unwrap_or("已连接");
            (
                theme::GREEN,
                format!("加速中 · {}", reg),
                theme::GREEN_BG,
                Color::from_rgba(0.133, 0.773, 0.369, 0.45),
            )
        } else {
            (
                theme::TEXT_MUTED,
                "加速待机中".to_string(),
                Color::from_rgba(1.0, 1.0, 1.0, 0.03),
                theme::BORDER_SUBTLE,
            )
        };

        let live_pill = container(
            row![
                container(space::horizontal())
                    .width(Length::Fixed(8.0))
                    .height(Length::Fixed(8.0))
                    .style(theme::dot_style(live_dot)),
                text(live_txt).size(12).color(if accel_live {
                    theme::GREEN_SOFT
                } else {
                    theme::TEXT_SECONDARY
                }),
            ]
            .spacing(8)
            .align_y(Vertical::Center),
        )
        .width(Length::Fill)
        .padding([8, 12])
        .style(theme::badge_style(live_bg, live_bd));

        // Privilege Pill (clickable to elevate when needed)
        let priv_widget: Element<'_, Message> = if !self.status.accel_available {
            container(
                row![
                    icons::svg_icon(icons::SHIELD, 14.0, theme::GREEN_SOFT),
                    text("纯用户态 · 无 UAC").size(12).color(theme::GREEN_SOFT),
                ]
                .spacing(8)
                .align_y(Vertical::Center),
            )
            .width(Length::Fill)
            .padding([8, 12])
            .style(theme::badge_style(
                theme::GREEN_BG,
                Color::from_rgba(0.133, 0.773, 0.369, 0.40),
            ))
            .into()
        } else if self.status.admin {
            container(
                row![
                    icons::svg_icon(icons::SHIELD, 14.0, theme::GREEN_SOFT),
                    text("管理员权限已就绪").size(12).color(theme::GREEN_SOFT),
                ]
                .spacing(8)
                .align_y(Vertical::Center),
            )
            .width(Length::Fill)
            .padding([8, 12])
            .style(theme::badge_style(
                theme::GREEN_BG,
                Color::from_rgba(0.133, 0.773, 0.369, 0.40),
            ))
            .into()
        } else {
            button(
                row![
                    icons::svg_icon(icons::ALERT, 14.0, theme::AMBER_HI),
                    text("未提权 · 点此重启").size(12).color(theme::AMBER_HI),
                ]
                .spacing(8)
                .align_y(Vertical::Center),
            )
            .width(Length::Fill)
            .padding([8, 12])
            .style(theme::amber_outline_button_style)
            .on_press(Message::ElevateClicked)
            .into()
        };

        let open_logs_btn = button(
            row![
                icons::svg_icon(icons::FOLDER, 14.0, theme::TEXT_SECONDARY),
                text("打开游戏日志目录").size(12),
            ]
            .spacing(8)
            .align_y(Vertical::Center),
        )
        .width(Length::Fill)
        .padding([8, 12])
        .style(theme::subtle_chip_button_style)
        .on_press(Message::OpenLogsFolder);

        container(
            column![
                brand,
                container(space::horizontal())
                    .width(Length::Fill)
                    .height(Length::Fixed(1.0))
                    .style(|_| container::Style {
                        background: Some(theme::BORDER_DIVIDER.into()),
                        ..Default::default()
                    }),
                nav_list,
                space::vertical(),
                column![live_pill, priv_widget, open_logs_btn].spacing(8),
            ]
            .spacing(16)
            .height(Length::Fill),
        )
        .width(Length::Fixed(214.0))
        .height(Length::Fill)
        .padding(16)
        .style(theme::sidebar_style)
        .into()
    }

    fn view_dashboard(&self) -> Element<'_, Message> {
        // 1. 4 Telemetry Status Cards
        let mut issues = Vec::new();
        if self.status.bnet_running {
            issues.push("战网".to_string());
        }
        if self.status.accel_available && self.status.clash_tun_up {
            issues.push("Clash TUN".to_string());
        }
        if let Some(pid) = self.status.ow_pid {
            issues.push(format!("OW({})", pid));
        }
        if self.status.accel_available && !self.status.node_exists {
            issues.push("缺Node".to_string());
        }
        let conflict_lbl = if issues.is_empty() {
            "无冲突".to_string()
        } else {
            issues.join(" / ")
        };
        let conflict_col = if issues.is_empty() {
            theme::GREEN_SOFT
        } else {
            theme::AMBER_HI
        };

        let metric_card = |label: &str, value: String, col: Color| {
            container(
                column![
                    row![
                        container(space::horizontal())
                            .width(Length::Fixed(7.0))
                            .height(Length::Fixed(7.0))
                            .style(theme::dot_style(col)),
                        text(label.to_string()).size(11).color(theme::TEXT_MUTED),
                    ]
                    .spacing(6)
                    .align_y(Vertical::Center),
                    text(value)
                        .size(14)
                        .color(col)
                        .font(Font {
                            weight: iced::font::Weight::Semibold,
                            ..FONT_UI
                        }),
                ]
                .spacing(6),
            )
            .width(Length::Fill)
            .padding([11, 13])
            .style(theme::card_style)
        };

        let cards_row = if !self.status.accel_available {
            let has_l = self.launchers.iter().any(|l| l.path.exists());
            let (g_txt, g_col) = match self.status.game_path.as_deref() {
                Some(gp) if gp.to_ascii_lowercase().ends_with("overwatch launcher.exe") => {
                    ("选错 Launcher".into(), theme::AMBER_HI)
                }
                Some(gp) if Path::new(gp).exists() => ("已配置".into(), theme::GREEN_SOFT),
                _ => ("待在启动器设置".into(), theme::AMBER_HI),
            };
            let args_ok = self
                .status
                .launch_args
                .as_deref()
                .is_some_and(|a| a.contains("--tank_Region=") && !a.contains("- -tank_Region"));
            row![
                metric_card(
                    "OpenWatch 启动器",
                    if has_l { "已就绪".into() } else { "未找到".into() },
                    if has_l { theme::GREEN_SOFT } else { theme::RED }
                ),
                metric_card("OW1 1.74 本体", g_txt, g_col),
                metric_card(
                    "防黑屏参数",
                    if args_ok {
                        "已配置 US".into()
                    } else {
                        "未配置(点修复)".into()
                    },
                    if args_ok {
                        theme::GREEN_SOFT
                    } else {
                        theme::AMBER_HI
                    }
                ),
                metric_card("环境与冲突", conflict_lbl, conflict_col),
            ]
            .spacing(10)
        } else {
            let (lg_txt, lg_col) = if self.status.leigod_running {
                if self.status.leigod_log_found {
                    ("运行中".into(), theme::GREEN_SOFT)
                } else {
                    ("运行中(缺路径)".into(), theme::AMBER_HI)
                }
            } else if self.status.leigod_log_found {
                ("未启动(已识别)".into(), theme::TEXT_SECONDARY)
            } else {
                ("未找到(点路径设置)".into(), theme::RED)
            };

            let (uu_txt, uu_col) = if !self.status.uu_running {
                if self.status.uu_installed {
                    ("未启动(已识别)".into(), theme::TEXT_SECONDARY)
                } else {
                    ("未启动".into(), theme::TEXT_MUTED)
                }
            } else if let Some(ref g) = self.status.uu_active_game {
                (format!("加速: {}", g), theme::AMBER_HI)
            } else {
                ("已就绪".into(), theme::GREEN_SOFT)
            };

            let (fe_txt, fe_col) = if self.status.mihomo_tun_up {
                if let Some(ref reg) = self.status.active_region {
                    (format!("加速中 [{}]", region_short_name(reg)), theme::GREEN_SOFT)
                } else {
                    ("加速中 (OWAccel)".into(), theme::GREEN_SOFT)
                }
            } else if self.status.mihomo_exists {
                ("已就绪".into(), theme::TEXT_SECONDARY)
            } else {
                ("组件缺失".into(), theme::RED)
            };

            row![
                metric_card("雷神加速器", lg_txt, lg_col),
                metric_card("UU 加速器", uu_txt, uu_col),
                metric_card("内置 TUN (Mihomo)", fe_txt, fe_col),
                metric_card("环境与冲突", conflict_lbl, conflict_col),
            ]
            .spacing(10)
        };

        // 2. Live Detected Server Telemetry Strip
        let srv_text = match (
            self.status.launcher_server.as_deref(),
            self.status.detected_region.as_deref(),
        ) {
            (Some(s), Some(r)) => format!(
                "启动器当前目标：{}   →   自动识别区服 [{}]",
                s,
                region_short_name(r)
            ),
            (Some(s), None) => format!("启动器当前目标：{}（自定义服 · 按下方所选区服加速）", s),
            _ => "未检测到启动器历史选服，可直接在下方选择目标区服".to_string(),
        };
        let mut tele_row = row![
            icons::svg_icon(icons::GLOBE, 15.0, theme::CYAN),
            text(srv_text).size(12).color(theme::TEXT_PRIMARY),
            space::horizontal(),
        ]
        .spacing(8)
        .align_y(Vertical::Center);

        if let Some(best_ms) = self.telemetry.best_ms {
            let loss = self.telemetry.max_loss_pct;
            let (p_col, p_bg, p_bd) = if loss == 0 && best_ms < 75.0 {
                (
                    theme::GREEN_SOFT,
                    theme::GREEN_BG,
                    Color::from_rgba(0.133, 0.773, 0.369, 0.40),
                )
            } else if loss <= 3 && best_ms < 160.0 {
                (
                    theme::CYAN,
                    theme::CYAN_BG,
                    Color::from_rgba(0.220, 0.741, 0.973, 0.40),
                )
            } else {
                (
                    theme::AMBER_HI,
                    theme::AMBER_BG,
                    Color::from_rgba(0.976, 0.620, 0.102, 0.45),
                )
            };
            tele_row = tele_row.push(
                button(
                    text(format!("最近对局 {:.0}ms · {}%丢包", best_ms, loss))
                        .size(11)
                        .color(p_col),
                )
                .padding([2, 8])
                .style(move |_t, _s| button::Style {
                    background: Some(p_bg.into()),
                    text_color: p_col,
                    border: iced::Border {
                        color: p_bd,
                        width: 1.0,
                        radius: 999.0.into(),
                    },
                    ..Default::default()
                })
                .on_press(Message::SwitchTab(NavTab::Diagnostics)),
            );
        }

        tele_row = tele_row.push(if self.busy {
            text("执行中...").size(11).color(theme::AMBER_HI)
        } else if self.refreshing {
            text("刷新中...").size(11).color(theme::TEXT_MUTED)
        } else {
            text("4s 自动同步").size(11).color(theme::TEXT_MUTED)
        });

        let telemetry_bar = container(tele_row)
            .width(Length::Fill)
            .padding([8, 12])
            .style(theme::banner_style);

        // 3. 3-Column Mode Selector Cards
        let mode_card = |m: AccelMode,
                         svg_data: &'static [u8],
                         tag: &'static str,
                         title: &'static str,
                         desc: &'static str,
                         warn_tag: bool| {
            let selected = self.mode == m;
            let accent = if warn_tag {
                theme::RED_SOFT
            } else if selected {
                theme::AMBER_HI
            } else {
                theme::TEXT_SECONDARY
            };
            let (tag_fg, tag_bg, tag_bd) = if warn_tag {
                (
                    theme::RED_SOFT,
                    theme::RED_BG,
                    Color::from_rgba(0.957, 0.247, 0.369, 0.48),
                )
            } else if selected {
                (
                    theme::AMBER_HI,
                    theme::AMBER_BG,
                    Color::from_rgba(0.976, 0.620, 0.102, 0.5),
                )
            } else {
                (
                    theme::TEXT_SECONDARY,
                    Color::from_rgba(1.0, 1.0, 1.0, 0.05),
                    theme::BORDER_SUBTLE,
                )
            };
            let header = row![
                icons::svg_icon(svg_data, 18.0, accent),
                container(text(tag).size(10).color(tag_fg))
                    .padding([2, 7])
                    .style(theme::badge_style(tag_bg, tag_bd)),
                space::horizontal(),
                if selected {
                    Element::from(icons::svg_icon(icons::CHECK, 16.0, theme::AMBER_HI))
                } else {
                    Element::from(space::horizontal())
                }
            ]
            .spacing(8)
            .align_y(Vertical::Center);

            button(
                column![
                    header,
                    text(title)
                        .size(14)
                        .color(theme::TEXT_PRIMARY)
                        .font(Font {
                            weight: iced::font::Weight::Semibold,
                            ..FONT_UI
                        }),
                    text(desc).size(11).color(theme::TEXT_SECONDARY),
                ]
                .spacing(6),
            )
            .width(Length::Fill)
            .padding([12, 14])
            .style(theme::mode_card_button_style(selected))
            .on_press(Message::SelectMode(m))
        };

        let mode_row = row![
            mode_card(
                AccelMode::Leigod,
                icons::ZAP,
                "首选推荐 · TCP+UDP",
                "雷神加速",
                "唯一完整加速大厅 TCP + 对局 UDP 13730（防丢包核心）；含国服免费 BGP 与全外服，停后自动暂停计时。",
                false
            ),
            mode_card(
                AccelMode::Uu,
                icons::ALERT,
                "仅 TCP · 对局易丢包",
                "UU 加速（受限备选）",
                "受 UU 闭源驱动白名单限制，无法代理对局 UDP 13730（实际裸连公网易丢包），强烈建议优先用雷神。",
                true
            ),
            mode_card(
                AccelMode::Direct,
                icons::GLOBE,
                "国服直连 · 0 代理",
                "直连启动",
                "国服上海 (~27ms) / 济南 (~43ms) 直连或排查网络问题时首选。",
                false
            ),
        ]
        .spacing(10);

        // 4. Unified Config Card (Launcher + Region PickLists + 3 Modern Togglers)
        let launcher_picker = pick_list(
            self.launchers.as_slice(),
            self.selected_launcher.as_ref(),
            Message::SelectLauncher,
        )
        .width(Length::Fill)
        .padding([7, 10])
        .text_size(12)
        .style(theme::pick_list_style)
        .menu_style(theme::pick_list_menu_style);

        let region_picker = pick_list(
            &REGIONS[..],
            Some(self.selected_region),
            Message::SelectRegion,
        )
        .width(Length::Fill)
        .padding([7, 10])
        .text_size(12)
        .style(theme::pick_list_style)
        .menu_style(theme::pick_list_menu_style);

        let oopz_lbl = match self.status.oopz_proxy_port {
            Some(p) => format!("加速 OOPZ (代理 {})", p),
            None => "加速 OOPZ (未检测到代理)".to_string(),
        };
        let is_domestic = matches!(self.selected_region.key, "sh" | "cn");
        let upd_lbl = if self.mode == AccelMode::Direct {
            match self.status.oopz_proxy_port {
                Some(p) => format!("加速启动器更新 (本机代理 {})", p),
                None => "加速启动器更新 (需雷神或本机代理)".to_string(),
            }
        } else if is_domestic {
            match self.status.oopz_proxy_port {
                Some(p) => format!("加速启动器更新 (本机代理 {})", p),
                None => "加速启动器更新 (经加速通道)".to_string(),
            }
        } else {
            "加速启动器更新 (经雷神/加速专线)".to_string()
        };

        let config_card = container(
            column![
                row![
                    column![
                        text("OpenWatch 启动器").size(11).color(theme::TEXT_MUTED),
                        row![
                            launcher_picker,
                            button(text("浏览").size(12))
                                .padding([7, 12])
                                .style(theme::secondary_button_style)
                                .on_press(Message::BrowseLauncher),
                        ]
                        .spacing(6)
                        .align_y(Vertical::Center),
                    ]
                    .spacing(5)
                    .width(Length::FillPortion(6)),
                    column![
                        text("目标加速区服").size(11).color(theme::TEXT_MUTED),
                        region_picker,
                    ]
                    .spacing(5)
                    .width(Length::FillPortion(5)),
                ]
                .spacing(12),
                column![
                    row![
                        container(
                            toggler(self.auto_follow_server)
                                .label("自动跟随启动器换服")
                                .text_size(12)
                                .size(18)
                                .spacing(8)
                                .style(theme::toggler_style(theme::GREEN))
                                .on_toggle(Message::ToggleAutoFollow),
                        )
                        .width(Length::FillPortion(1)),
                        container(
                            toggler(self.auto_stop_on_exit)
                                .label("退游 60s 自动停雷神")
                                .text_size(12)
                                .size(18)
                                .spacing(8)
                                .style(theme::toggler_style(theme::AMBER))
                                .on_toggle(Message::ToggleAutoStop),
                        )
                        .width(Length::FillPortion(1)),
                    ]
                    .spacing(12)
                    .align_y(Vertical::Center),
                    row![
                        container(
                            toggler(self.with_launcher_update)
                                .label(upd_lbl)
                                .text_size(12)
                                .size(18)
                                .spacing(8)
                                .style(theme::toggler_style(theme::CYAN))
                                .on_toggle(Message::ToggleLauncherUpdate),
                        )
                        .width(Length::FillPortion(1)),
                        container(
                            toggler(self.with_oopz)
                                .label(oopz_lbl)
                                .text_size(12)
                                .size(18)
                                .spacing(8)
                                .style(theme::toggler_style(theme::CYAN))
                                .on_toggle(Message::ToggleOopz),
                        )
                        .width(Length::FillPortion(1)),
                    ]
                    .spacing(12)
                    .align_y(Vertical::Center),
                ]
                .spacing(8),
            ]
            .spacing(10),
        )
        .width(Length::Fill)
        .padding([12, 14])
        .style(theme::card_style);

        // 5. Hero Action Bar
        let start_lbl = if self.status.accel_available {
            "加速并打开启动器"
        } else {
            "一键打开 OpenWatch 启动器"
        };
        let aux_lbl = if self.status.accel_available {
            "仅开启加速"
        } else {
            "一键补全防黑屏"
        };
        let stop_lbl = if self.status.accel_available {
            "停止并暂停计时"
        } else {
            "查看新手指南"
        };

        let mut btn_hero = button(
            container(
                row![
                    icons::svg_icon(icons::PLAY, 15.0, if self.busy { theme::TEXT_MUTED } else { theme::BG_CANVAS }),
                    text(start_lbl).size(14).font(Font {
                        weight: iced::font::Weight::Bold,
                        ..FONT_UI
                    }),
                ]
                .spacing(8)
                .align_y(Vertical::Center),
            )
            .width(Length::Fill)
            .align_x(Horizontal::Center),
        )
        .width(Length::FillPortion(4))
        .padding([11, 14])
        .style(theme::hero_button_style);
        if !self.busy {
            btn_hero = btn_hero.on_press(Message::StartClicked { open_launcher: true });
        }

        let mut btn_aux = button(
            container(
                row![
                    icons::svg_icon(
                        if self.status.accel_available { icons::ZAP } else { icons::WRENCH },
                        15.0,
                        if self.busy { theme::TEXT_MUTED } else { theme::AMBER_HI }
                    ),
                    text(aux_lbl).size(13).font(Font {
                        weight: iced::font::Weight::Semibold,
                        ..FONT_UI
                    }),
                ]
                .spacing(7)
                .align_y(Vertical::Center),
            )
            .width(Length::Fill)
            .align_x(Horizontal::Center),
        )
        .width(Length::FillPortion(3))
        .padding([11, 12])
        .style(theme::amber_outline_button_style);
        if !self.busy {
            btn_aux = btn_aux.on_press(Message::StartClicked {
                open_launcher: false,
            });
        }

        let mut btn_stop = button(
            container(
                row![
                    icons::svg_icon(
                        if self.status.accel_available { icons::STOP } else { icons::COMPASS },
                        14.0,
                        if self.busy {
                            theme::TEXT_MUTED
                        } else if self.status.accel_available {
                            theme::RED_SOFT
                        } else {
                            theme::GREEN_SOFT
                        }
                    ),
                    text(stop_lbl).size(13).font(Font {
                        weight: iced::font::Weight::Semibold,
                        ..FONT_UI
                    }),
                ]
                .spacing(7)
                .align_y(Vertical::Center),
            )
            .width(Length::Fill)
            .align_x(Horizontal::Center),
        )
        .width(Length::FillPortion(3))
        .padding([11, 12])
        .style(if self.status.accel_available {
            theme::danger_button_style
        } else {
            theme::green_button_style
        });
        if !self.busy {
            btn_stop = btn_stop.on_press(Message::StopClicked);
        }

        let mut btn_doc = button(
            row![
                icons::svg_icon(icons::ACTIVITY, 14.0, theme::TEXT_PRIMARY),
                text("自检").size(12),
            ]
            .spacing(5)
            .align_y(Vertical::Center),
        )
        .padding([11, 12])
        .style(theme::secondary_button_style);
        if !self.busy {
            btn_doc = btn_doc.on_press(Message::DoctorClicked);
        }

        let mut btn_ref = button(icons::svg_icon(icons::REFRESH, 15.0, theme::TEXT_PRIMARY))
            .padding([11, 11])
            .style(theme::secondary_button_style);
        if !self.busy {
            btn_ref = btn_ref.on_press(Message::RefreshClicked);
        }

        let action_row = row![btn_hero, btn_aux, btn_stop, btn_doc, btn_ref]
            .spacing(8)
            .align_y(Vertical::Center);

        // 6. Compact Live Console
        let log_lines: Element<'_, Message> = {
            let mut c = column![].spacing(3);
            let start = self.logs.len().saturating_sub(60);
            for line in &self.logs[start..] {
                let col = log_line_color(line);
                c = c.push(text(line).size(11.5).font(FONT_MONO).color(col));
            }
            scrollable(c.padding(Padding::from([4, 6])))
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        };

        let mini_console = container(
            column![
                row![
                    icons::svg_icon(icons::TERMINAL, 13.0, theme::TEXT_MUTED),
                    text("实时运行日志").size(12).color(theme::TEXT_SECONDARY),
                    space::horizontal(),
                    button(text("展开全屏").size(11))
                        .padding([3, 8])
                        .style(theme::subtle_chip_button_style)
                        .on_press(Message::SwitchTab(NavTab::Logs)),
                    button(text("复制").size(11))
                        .padding([3, 8])
                        .style(theme::subtle_chip_button_style)
                        .on_press(Message::CopyLogs),
                    button(text("清空").size(11))
                        .padding([3, 8])
                        .style(theme::subtle_chip_button_style)
                        .on_press(Message::ClearLogs),
                ]
                .spacing(6)
                .align_y(Vertical::Center),
                log_lines,
            ]
            .spacing(6)
            .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .padding([10, 12])
        .style(theme::terminal_style);

        let mut root_col = column![cards_row, telemetry_bar]
            .spacing(10)
            .height(Length::Fill);

        // Conditional Auto-Stop Guard Countdown / Reminder Banner
        if let Some(secs) = self.auto_stop_countdown {
            let guard_bar = container(
                row![
                    icons::svg_icon(icons::CLOCK, 16.0, theme::AMBER_HI),
                    text(format!(
                        "退游守卫：检测到游戏已退出，将于 {} 秒后自动停止加速并暂停雷神计时",
                        secs
                    ))
                    .size(12)
                    .color(theme::AMBER_HI)
                    .font(Font {
                        weight: iced::font::Weight::Semibold,
                        ..FONT_UI
                    }),
                    space::horizontal(),
                    button(text("立即停止").size(11))
                        .padding([4, 10])
                        .style(theme::danger_button_style)
                        .on_press(Message::StopNowFromGuard),
                    button(text("取消（还要打）").size(11))
                        .padding([4, 10])
                        .style(theme::secondary_button_style)
                        .on_press(Message::CancelAutoStop),
                ]
                .spacing(8)
                .align_y(Vertical::Center),
            )
            .width(Length::Fill)
            .padding([7, 12])
            .style(theme::alert_banner_style(false));
            root_col = root_col.push(guard_bar);
        } else if self.exit_remind_only {
            let remind_bar = container(
                row![
                    icons::svg_icon(icons::CLOCK, 15.0, theme::AMBER_HI),
                    text("检测到游戏已关闭，加速仍在运行；不玩了请记得停止并暂停雷神计时。")
                        .size(12)
                        .color(theme::AMBER_HI),
                    space::horizontal(),
                    button(text("停止并暂停").size(11))
                        .padding([4, 10])
                        .style(theme::danger_button_style)
                        .on_press(Message::StopNowFromGuard),
                    button(text("知道了").size(11))
                        .padding([4, 8])
                        .style(theme::subtle_chip_button_style)
                        .on_press(Message::CancelAutoStop),
                ]
                .spacing(8)
                .align_y(Vertical::Center),
            )
            .width(Length::Fill)
            .padding([7, 12])
            .style(theme::alert_banner_style(false));
            root_col = root_col.push(remind_bar);
        }

        // Conditional Smart Chinese Diagnostic Alert Banner (auto-surfaces top real Error/Warning)
        let show_diag_banner = self.dismissed_diag_fp.as_deref()
            != Some(self.telemetry.report_fingerprint.as_str());
        if show_diag_banner {
            if let Some(top_err) = self
                .diag_items
                .iter()
                .find(|d| d.severity != DiagSeverity::Healthy)
            {
                let is_err = top_err.severity == DiagSeverity::Error;
                let col = if is_err { theme::RED_SOFT } else { theme::AMBER_HI };
                let mut bar_row = row![
                    icons::svg_icon(icons::ALERT, 15.0, col),
                    text(format!("【智能诊断】{} — {}", top_err.code, top_err.title))
                        .size(12)
                        .color(col)
                        .font(Font {
                            weight: iced::font::Weight::Semibold,
                            ..FONT_UI
                        }),
                    space::horizontal(),
                ]
                .spacing(8)
                .align_y(Vertical::Center);
                if top_err.fix != QuickFix::None {
                    bar_row = bar_row.push(
                        button(text(top_err.fix.label()).size(11))
                            .padding([4, 10])
                            .style(theme::amber_outline_button_style)
                            .on_press(Message::RunQuickFix(top_err.fix)),
                    );
                }
                bar_row = bar_row
                    .push(
                        button(text("查看解析").size(11))
                            .padding([4, 9])
                            .style(theme::secondary_button_style)
                            .on_press(Message::SwitchTab(NavTab::Diagnostics)),
                    )
                    .push(
                        button(text("忽略").size(11))
                            .padding([4, 7])
                            .style(theme::subtle_chip_button_style)
                            .on_press(Message::DismissDiagBanner),
                    );
                root_col = root_col.push(
                    container(bar_row)
                        .width(Length::Fill)
                        .padding([7, 12])
                        .style(theme::alert_banner_style(is_err)),
                );
            }
        }

        root_col = root_col.push(mode_row);

        // Prominent UU UDP Technical Barrier Alert whenever UU mode is selected
        if self.mode == AccelMode::Uu {
            let uu_warn = container(
                row![
                    icons::svg_icon(icons::ALERT, 16.0, theme::RED_SOFT),
                    column![
                        text("【UU 加速存在底层技术阻碍 · 强烈推荐优先使用雷神】")
                            .size(12)
                            .color(theme::RED_SOFT)
                            .font(Font {
                                weight: iced::font::Weight::Bold,
                                ..FONT_UI
                            }),
                        text("UU 本地代理仅开放 TCP，且闭源驱动白名单只放行暴雪官服 IP，无法代理社区服对局核心 UDP 13730（UU 面板显示 0% 丢包仅为官服探针，实际对局仍在直连公网易丢包）。")
                            .size(11.5)
                            .color(theme::TEXT_PRIMARY),
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                    button(
                        row![
                            icons::svg_icon(icons::ZAP, 13.0, theme::BG_CANVAS),
                            text("改用雷神（推荐）").size(11.5).font(Font {
                                weight: iced::font::Weight::Bold,
                                ..FONT_UI
                            }),
                        ]
                        .spacing(5)
                        .align_y(Vertical::Center),
                    )
                    .padding([6, 12])
                    .style(theme::hero_button_style)
                    .on_press(Message::SelectMode(AccelMode::Leigod)),
                ]
                .spacing(10)
                .align_y(Vertical::Center),
            )
            .width(Length::Fill)
            .padding([8, 12])
            .style(theme::alert_banner_style(true));
            root_col = root_col.push(uu_warn);
        }

        root_col = root_col.push(config_card).push(action_row);
        if let Some((ref t_msg, ok)) = self.toast {
            root_col = root_col.push(
                container(
                    text(t_msg)
                        .size(12)
                        .color(if ok { theme::GREEN_SOFT } else { theme::AMBER_HI }),
                )
                .width(Length::Fill)
                .padding([6, 12])
                .style(theme::badge_style(
                    if ok { theme::GREEN_BG } else { theme::AMBER_BG },
                    if ok {
                        Color::from_rgba(0.133, 0.773, 0.369, 0.45)
                    } else {
                        Color::from_rgba(0.976, 0.620, 0.102, 0.45)
                    },
                )),
            );
        }
        root_col.push(mini_console).into()
    }

    fn view_diagnostics(&self) -> Element<'_, Message> {
        let mut btn_ping = button(
            row![
                icons::svg_icon(
                    icons::RADAR,
                    14.0,
                    if self.pinging_servers {
                        theme::TEXT_MUTED
                    } else {
                        theme::BG_CANVAS
                    }
                ),
                text(if self.pinging_servers {
                    "正在并发测速..."
                } else {
                    "一键全服测速"
                })
                .size(12)
                .font(Font {
                    weight: iced::font::Weight::Bold,
                    ..FONT_UI
                }),
            ]
            .spacing(6)
            .align_y(Vertical::Center),
        )
        .padding([8, 14])
        .style(theme::hero_button_style);
        if !self.pinging_servers {
            btn_ping = btn_ping.on_press(Message::PingAllServers);
        }

        let header = row![
            column![
                text("智能中文报错诊断 & 实时网络雷达")
                    .size(18)
                    .font(Font {
                        weight: iced::font::Weight::Bold,
                        ..FONT_UI
                    }),
                text("自动读取 OpenWatch 启动器报告、对局 8 路探针与加速桥日志，支持粘贴报错中文解读")
                    .size(11.5)
                    .color(theme::TEXT_SECONDARY),
            ]
            .spacing(3)
            .width(Length::Fill),
            btn_ping,
            button(
                row![
                    icons::svg_icon(icons::COPY, 12.0, theme::AMBER_HI),
                    text("复制脱敏报告").size(12),
                ]
                .spacing(5)
                .align_y(Vertical::Center),
            )
            .padding([8, 13])
            .style(theme::amber_outline_button_style)
            .on_press(Message::CopySupportReport),
        ]
        .spacing(8)
        .align_y(Vertical::Center);

        // Section 1: All-Server Concurrent Latency Radar
        let fastest_ms = self.server_pings.iter().filter_map(|p| p.ms).min();
        let mut ping_col = column![row![
            icons::svg_icon(icons::RADAR, 15.0, theme::CYAN),
            text("一、全区服实时延迟雷达（8 服并发直连/经当前路由测速）")
                .size(13)
                .color(theme::TEXT_PRIMARY)
                .font(Font {
                    weight: iced::font::Weight::Semibold,
                    ..FONT_UI
                }),
            space::horizontal(),
            if self.pinging_servers {
                text("测速中（约 2 秒）...").size(11).color(theme::AMBER_HI)
            } else if !self.server_pings.is_empty() {
                text("点右侧可直接切换目标区服").size(11).color(theme::TEXT_MUTED)
            } else {
                text("尚未测速").size(11).color(theme::TEXT_MUTED)
            },
        ]
        .spacing(7)
        .align_y(Vertical::Center)]
        .spacing(7);

        if self.server_pings.is_empty() {
            ping_col = ping_col.push(
                text("点击右上角「一键全服测速」，2 秒内并发探测国服电信 BGP (202.189)、国服上海、国服济南、新加坡、美西、美东、欧服和大洋洲延迟。")
                    .size(12)
                    .color(theme::TEXT_SECONDARY),
            );
        } else {
            for p in &self.server_pings {
                let (ms_txt, bar_col, fill_w) = match p.ms {
                    Some(m) => {
                        let col = if m < 55 {
                            theme::GREEN_SOFT
                        } else if m < 130 {
                            theme::CYAN
                        } else if m < 220 {
                            theme::AMBER_HI
                        } else {
                            theme::RED_SOFT
                        };
                        // Map 0..320ms onto 18..150px visual bar
                        let w = (150.0 - (m.min(300) as f32 / 300.0) * 126.0).clamp(18.0, 150.0);
                        (format!("{} ms", m), col, w)
                    }
                    None => ("超时/离线".to_string(), theme::RED_SOFT, 10.0),
                };
                let is_best = p.ms.is_some() && p.ms == fastest_ms;

                let bar = container(
                    container(space::horizontal())
                        .width(Length::Fixed(fill_w))
                        .height(Length::Fixed(7.0))
                        .style(theme::bar_fill_style(bar_col)),
                )
                .width(Length::Fixed(150.0))
                .height(Length::Fixed(7.0))
                .style(theme::bar_track_style);

                let mut left_info = row![
                    container(
                        text(p.tag)
                            .size(10)
                            .font(FONT_MONO)
                            .color(theme::CYAN)
                    )
                    .width(Length::Fixed(48.0))
                    .align_x(Horizontal::Center)
                    .padding([2, 0])
                    .style(theme::badge_style(
                        theme::CYAN_BG,
                        Color::from_rgba(0.220, 0.741, 0.973, 0.35),
                    )),
                    text(p.name).size(12.5).color(theme::TEXT_PRIMARY),
                ]
                .spacing(8)
                .align_y(Vertical::Center);
                if p.via_accel {
                    left_info = left_info.push(
                        container(text("加速实测").size(10).color(theme::AMBER_HI))
                            .padding([2, 6])
                            .style(theme::badge_style(
                                theme::AMBER_BG,
                                Color::from_rgba(0.976, 0.620, 0.102, 0.45),
                            )),
                    );
                }
                if is_best {
                    left_info = left_info.push(
                        container(text("最快推荐").size(10).color(theme::GREEN_SOFT))
                            .padding([2, 6])
                            .style(theme::badge_style(
                                theme::GREEN_BG,
                                Color::from_rgba(0.133, 0.773, 0.369, 0.45),
                            )),
                    );
                }

                ping_col = ping_col.push(
                    row![
                        left_info.width(Length::FillPortion(5)),
                        text(p.addr)
                            .size(11)
                            .font(FONT_MONO)
                            .color(theme::TEXT_MUTED)
                            .width(Length::FillPortion(4)),
                        bar,
                        text(ms_txt)
                            .size(12)
                            .font(FONT_MONO)
                            .color(bar_col)
                            .align_x(Horizontal::Right)
                            .width(Length::Fixed(68.0)),
                        button(text("选用此区").size(11))
                            .padding([4, 9])
                            .style(theme::secondary_button_style)
                            .on_press(Message::ApplyPingRegion(p.region_key)),
                    ]
                    .spacing(8)
                    .align_y(Vertical::Center),
                );
            }
        }
        let ping_card = container(ping_col)
            .width(Length::Fill)
            .padding([12, 14])
            .style(theme::card_style);

        // Section 2: Recent Match 8-Route Telemetry (from openwatch-join.log & last-login-report.txt)
        let mut telem_col = column![row![
            icons::svg_icon(icons::ACTIVITY, 15.0, theme::GREEN_SOFT),
            text("二、最近对局 8 路探针质量 & 启动器报告遥测")
                .size(13)
                .color(theme::TEXT_PRIMARY)
                .font(Font {
                    weight: iced::font::Weight::Semibold,
                    ..FONT_UI
                }),
            space::horizontal(),
            if let Some(ref addr) = self.telemetry.target_addr {
                text(format!("对局目标 {}", addr))
                    .size(11)
                    .font(FONT_MONO)
                    .color(theme::CYAN)
            } else {
                text("暂无对局日志").size(11).color(theme::TEXT_MUTED)
            },
        ]
        .spacing(7)
        .align_y(Vertical::Center)]
        .spacing(8);

        if let Some(ref res) = self.telemetry.last_login_result {
            telem_col = telem_col.push(
                text(format!(
                    "最近登录报告：{}  （时间：{}）",
                    res,
                    self.telemetry.last_login_start.as_deref().unwrap_or("未知")
                ))
                .size(12)
                .color(theme::TEXT_SECONDARY),
            );
        }
        if !self.telemetry.routes.is_empty() {
            let mut r_row = row![].spacing(6);
            for (idx, r) in self.telemetry.routes.iter().take(8).enumerate() {
                let col = if r.loss_pct == 0 && r.ms < 75.0 {
                    theme::GREEN_SOFT
                } else if r.loss_pct <= 3 {
                    theme::CYAN
                } else {
                    theme::AMBER_HI
                };
                r_row = r_row.push(
                    container(
                        text(format!("R{} {:.0}ms/{}%", idx + 1, r.ms, r.loss_pct))
                            .size(10.5)
                            .font(FONT_MONO)
                            .color(col),
                    )
                    .padding([3, 7])
                    .style(theme::badge_style(
                        Color::from_rgba(1.0, 1.0, 1.0, 0.04),
                        Color { a: 0.45, ..col },
                    )),
                );
            }
            telem_col = telem_col.push(r_row);
        }
        if let Some(ref note) = self.telemetry.recent_loss_note {
            telem_col = telem_col.push(
                text(format!("对局路由波动记录：{}", note))
                    .size(11.5)
                    .color(theme::AMBER_HI),
            );
        }
        let telem_card = container(telem_col)
            .width(Length::Fill)
            .padding([12, 14])
            .style(theme::card_style);

        // Section 3: Chinese Error Diagnostic Engine + Manual Paste Box
        let manual_bar = container(
            column![
                text("三、智能中文报错分析（自动联动读取日志，也可手动粘贴任意报错代码）")
                    .size(13)
                    .color(theme::AMBER_HI)
                    .font(Font {
                        weight: iced::font::Weight::Semibold,
                        ..FONT_UI
                    }),
                row![
                    text_input(
                        "粘贴 OpenWatch 启动器或加速器报错原文（如 casc: / code 1 / signon / integrity / LEIGOD_...）",
                        &self.manual_error_input
                    )
                    .on_input(Message::ManualErrorInputChanged)
                    .on_submit(Message::AnalyzeManualError)
                    .padding([8, 10])
                    .size(12)
                    .style(theme::text_input_style),
                    button(text("立即分析").size(12).font(Font {
                        weight: iced::font::Weight::Bold,
                        ..FONT_UI
                    }))
                    .padding([8, 14])
                    .style(theme::hero_button_style)
                    .on_press(Message::AnalyzeManualError),
                    button(text("清空").size(12))
                        .padding([8, 11])
                        .style(theme::secondary_button_style)
                        .on_press(Message::ClearManualError),
                ]
                .spacing(6)
                .align_y(Vertical::Center),
            ]
            .spacing(8),
        )
        .width(Length::Fill)
        .padding([12, 14])
        .style(theme::card_style);

        let mut diag_list = column![].spacing(8);
        for d in &self.diag_items {
            let (accent, bg, bd) = match d.severity {
                DiagSeverity::Error => (
                    theme::RED_SOFT,
                    theme::RED_BG,
                    Color::from_rgba(0.957, 0.247, 0.369, 0.50),
                ),
                DiagSeverity::Warning => (
                    theme::AMBER_HI,
                    theme::AMBER_BG,
                    Color::from_rgba(0.976, 0.620, 0.102, 0.50),
                ),
                DiagSeverity::Healthy => (
                    theme::GREEN_SOFT,
                    theme::GREEN_BG,
                    Color::from_rgba(0.133, 0.773, 0.369, 0.45),
                ),
            };
            let mut title_row = row![
                container(text(&d.code).size(10.5).font(FONT_MONO).color(accent))
                    .padding([2, 7])
                    .style(theme::badge_style(bg, bd)),
                text(&d.title).size(13.5).color(theme::TEXT_PRIMARY).font(Font {
                    weight: iced::font::Weight::Semibold,
                    ..FONT_UI
                }),
                space::horizontal(),
            ]
            .spacing(8)
            .align_y(Vertical::Center);
            if d.fix != QuickFix::None {
                title_row = title_row.push(
                    button(text(d.fix.label()).size(11.5).font(Font {
                        weight: iced::font::Weight::Bold,
                        ..FONT_UI
                    }))
                    .padding([6, 12])
                    .style(theme::amber_outline_button_style)
                    .on_press(Message::RunQuickFix(d.fix)),
                );
            }

            let mut card_col = column![
                title_row,
                text(&d.summary).size(12).color(theme::TEXT_SECONDARY),
            ]
            .spacing(6);
            for (si, st) in d.steps.iter().enumerate() {
                card_col = card_col.push(
                    text(format!("  {}. {}", si + 1, st))
                        .size(12)
                        .color(theme::TEXT_PRIMARY),
                );
            }
            if !d.raw_snippet.is_empty() {
                card_col = card_col.push(
                    container(
                        text(format!("命中原文：{}", d.raw_snippet))
                            .size(11)
                            .font(FONT_MONO)
                            .color(theme::TEXT_MUTED),
                    )
                    .width(Length::Fill)
                    .padding([5, 8])
                    .style(theme::terminal_style),
                );
            }

            diag_list = diag_list.push(
                container(card_col)
                    .width(Length::Fill)
                    .padding([11, 14])
                    .style(theme::diag_card_style(bd)),
            );
        }

        let mut content = column![header].spacing(12);
        if let Some((ref t_msg, ok)) = self.toast {
            content = content.push(
                container(
                    text(t_msg)
                        .size(12)
                        .color(if ok { theme::GREEN_SOFT } else { theme::AMBER_HI }),
                )
                .width(Length::Fill)
                .padding([7, 12])
                .style(theme::badge_style(
                    if ok { theme::GREEN_BG } else { theme::AMBER_BG },
                    if ok {
                        Color::from_rgba(0.133, 0.773, 0.369, 0.45)
                    } else {
                        Color::from_rgba(0.976, 0.620, 0.102, 0.45)
                    },
                )),
            );
        }
        content = content
            .push(ping_card)
            .push(telem_card)
            .push(manual_bar)
            .push(diag_list);

        scrollable(content.padding(Padding {
            top: 0.0,
            right: 8.0,
            bottom: 8.0,
            left: 0.0,
        }))
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    fn view_installer(&self) -> Element<'_, Message> {
        let ch_picker = pick_list(
            &DOWNLOAD_CHANNELS[..],
            Some(self.dl_channel),
            Message::SelectDownloadChannel,
        )
        .width(Length::Fixed(275.0))
        .padding([7, 10])
        .text_size(12)
        .style(theme::pick_list_style)
        .menu_style(theme::pick_list_menu_style);

        let header = row![
            column![
                text("下载与一键安装中心")
                    .size(18)
                    .font(Font {
                        weight: iced::font::Weight::Bold,
                        ..FONT_UI
                    }),
                text("一键加速拉取最新版 OpenWatch 启动器、补齐缺失加速组件，以及 OW1 1.74 游戏本体下载与本地游戏包一键安装")
                    .size(11.5)
                    .color(theme::TEXT_SECONDARY),
            ]
            .spacing(3)
            .width(Length::Fill),
            column![
                text("下载加速通道").size(10.5).color(theme::TEXT_MUTED),
                ch_picker,
            ]
            .spacing(3),
        ]
        .spacing(10)
        .align_y(Vertical::Center);

        // Live Progress Bar Card (shown while busy or after progress update)
        let progress_card: Option<Element<'_, Message>> =
            if self.install_busy || !self.install_detail.is_empty() {
                let fill_w = (self.install_pct / 100.0 * 520.0).clamp(8.0, 520.0);
                let fill_col = if self.install_busy {
                    theme::AMBER_HI
                } else if self.install_pct >= 99.9 {
                    theme::GREEN_SOFT
                } else {
                    theme::CYAN
                };
                let bar = container(
                    container(space::horizontal())
                        .width(Length::Fixed(fill_w))
                        .height(Length::Fixed(8.0))
                        .style(theme::bar_fill_style(fill_col)),
                )
                .width(Length::Fixed(520.0))
                .height(Length::Fixed(8.0))
                .style(theme::bar_track_style);

                let mut top_row = row![
                    text(&self.install_detail)
                        .size(12)
                        .color(theme::TEXT_PRIMARY)
                        .width(Length::Fill),
                    text(format!("{:.0}%", self.install_pct))
                        .size(12)
                        .font(FONT_MONO)
                        .color(fill_col),
                ]
                .spacing(10)
                .align_y(Vertical::Center);

                if self.install_busy {
                    top_row = top_row.push(
                        button(text("中止任务").size(11))
                            .padding([4, 10])
                            .style(theme::danger_button_style)
                            .on_press(Message::CancelInstallTask),
                    );
                }

                Some(
                    container(column![top_row, bar].spacing(7))
                        .width(Length::Fill)
                        .padding([10, 14])
                        .style(theme::banner_style)
                        .into(),
                )
            } else {
                None
            };

        // Section 1: OpenWatch Launcher Accelerated Downloader
        let latest_desc = match &self.latest_release {
            Some(r) => format!(
                "官方最新：{}（{:.2} MB · 官方 SHA-256 强制校验）",
                r.version,
                r.size as f64 / 1048576.0
            ),
            None => "官方源：http://172.234.43.81/openwatch/latest.json（自动走代理/雷神专线加速下载 + SHA-256 校验）"
                .into(),
        };

        let mut btn_check_rel = button(text("检查最新版").size(12))
            .padding([8, 12])
            .style(theme::secondary_button_style);
        let mut btn_dl_launcher = button(
            row![
                icons::svg_icon(
                    icons::DOWNLOAD,
                    14.0,
                    if self.install_busy {
                        theme::TEXT_MUTED
                    } else {
                        theme::BG_CANVAS
                    }
                ),
                text("一键加速下载最新版").size(12).font(Font {
                    weight: iced::font::Weight::Bold,
                    ..FONT_UI
                }),
            ]
            .spacing(6)
            .align_y(Vertical::Center),
        )
        .padding([8, 14])
        .style(theme::hero_button_style);

        if !self.install_busy {
            btn_check_rel =
                btn_check_rel.on_press(Message::RunInstallTask(InstallTask::CheckLauncherUpdate));
            btn_dl_launcher = btn_dl_launcher
                .on_press(Message::RunInstallTask(InstallTask::DownloadOpenWatchLauncher));
        }

        let launcher_card = container(
            row![
                column![
                    row![
                        icons::svg_icon(icons::DOWNLOAD, 15.0, theme::AMBER_HI),
                        text("一、最新版 OpenWatch 启动器一键加速下载 / 更新")
                            .size(13)
                            .color(theme::TEXT_PRIMARY)
                            .font(Font {
                                weight: iced::font::Weight::Semibold,
                                ..FONT_UI
                            }),
                    ]
                    .spacing(7)
                    .align_y(Vertical::Center),
                    text(format!("本机当前：{}", self.inventory.launcher_label))
                        .size(12)
                        .color(if self.inventory.launcher_found {
                            theme::GREEN_SOFT
                        } else {
                            theme::AMBER_HI
                        }),
                    text(latest_desc).size(11.5).color(theme::TEXT_SECONDARY),
                ]
                .spacing(4)
                .width(Length::Fill),
                btn_check_rel,
                btn_dl_launcher,
            ]
            .spacing(8)
            .align_y(Vertical::Center),
        )
        .width(Length::Fill)
        .padding([12, 14])
        .style(theme::card_style);

        // Section 2: Runtime Components Bootstrapper
        let miss_cnt = self.inventory.missing_downloadable_count();
        let mut btn_boot_all = button(
            text(if miss_cnt > 0 {
                format!("一键补齐 {} 项缺失", miss_cnt)
            } else {
                "全部核心已就绪".into()
            })
            .size(12)
            .font(Font {
                weight: iced::font::Weight::Semibold,
                ..FONT_UI
            }),
        )
        .padding([6, 12])
        .style(if miss_cnt > 0 {
            theme::amber_outline_button_style
        } else {
            theme::secondary_button_style
        });
        if !self.install_busy && miss_cnt > 0 {
            btn_boot_all =
                btn_boot_all.on_press(Message::RunInstallTask(InstallTask::BootstrapAllMissing));
        }

        let comp_row = |ready: bool,
                        name: &'static str,
                        desc: &'static str,
                        action_lbl: &'static str,
                        task_opt: Option<InstallTask>,
                        external_url: Option<&'static str>| {
            let (st_txt, st_col, st_bg, st_bd) = if ready {
                (
                    "已就绪",
                    theme::GREEN_SOFT,
                    theme::GREEN_BG,
                    Color::from_rgba(0.133, 0.773, 0.369, 0.45),
                )
            } else {
                (
                    "缺失",
                    theme::AMBER_HI,
                    theme::AMBER_BG,
                    Color::from_rgba(0.976, 0.620, 0.102, 0.45),
                )
            };

            let mut act_btn = button(text(action_lbl).size(11))
                .padding([5, 10])
                .style(if ready {
                    theme::secondary_button_style
                } else {
                    theme::amber_outline_button_style
                });
            if let Some(t) = task_opt {
                if !self.install_busy {
                    act_btn = act_btn.on_press(Message::RunInstallTask(t));
                }
            } else if let Some(u) = external_url {
                act_btn = act_btn.on_press(Message::OpenExternalUrl(u.to_string()));
            }

            row![
                container(text(st_txt).size(10).color(st_col))
                    .width(Length::Fixed(52.0))
                    .align_x(Horizontal::Center)
                    .padding([2, 0])
                    .style(theme::badge_style(st_bg, st_bd)),
                text(name)
                    .size(12.5)
                    .color(theme::TEXT_PRIMARY)
                    .width(Length::Fixed(155.0)),
                text(desc)
                    .size(11.5)
                    .color(theme::TEXT_SECONDARY)
                    .width(Length::Fill),
                act_btn,
            ]
            .spacing(8)
            .align_y(Vertical::Center)
        };

        let comps_card = container(
            column![
                row![
                    icons::svg_icon(icons::PACKAGE, 15.0, theme::CYAN),
                    text("二、加速运行组件一键补齐（适合单 EXE 玩家免手动找依赖）")
                        .size(13)
                        .color(theme::TEXT_PRIMARY)
                        .font(Font {
                            weight: iced::font::Weight::Semibold,
                            ..FONT_UI
                        }),
                    space::horizontal(),
                    btn_boot_all,
                ]
                .spacing(7)
                .align_y(Vertical::Center),
                comp_row(
                    self.inventory.mihomo_ready,
                    "Mihomo TUN 核心",
                    "MetaCubeX 官方 windows-amd64-compatible（代理/雷神/国内镜像加速）",
                    if self.inventory.mihomo_ready { "重新拉取" } else { "一键下载" },
                    Some(InstallTask::DownloadMihomo),
                    None,
                ),
                comp_row(
                    self.inventory.node_ready,
                    "便携 Node.js (LTS)",
                    "直连阿里官方国内镜像 npmmirror.com（免代理满速，提取单文件 node.exe）",
                    if self.inventory.node_portable { "重新拉取" } else { "一键下载" },
                    Some(InstallTask::DownloadPortableNode),
                    None,
                ),
                comp_row(
                    self.inventory.seven_zip_path.is_some(),
                    "绿色 7-Zip (7zr.exe)",
                    "7-Zip 官方 600 KB 独立解压引擎，用于高速解压 25.8 GB OW1 .7z 包",
                    if self.inventory.seven_zip_path.is_some() { "已检出" } else { "一键下载" },
                    Some(InstallTask::Download7zr),
                    None,
                ),
                comp_row(
                    self.inventory.leigod_oss_ready && self.inventory.uu_cli_ready,
                    "雷神核心 / UU 控制端",
                    "随 Releases 完整便携包提供（leigod-oss-core.exe + uu-cli.exe）",
                    "打开 Releases",
                    None,
                    Some("https://github.com/HikigayaHachiman0211/OpenWatch-Accel/releases"),
                ),
            ]
            .spacing(8),
        )
        .width(Length::Fill)
        .padding([12, 14])
        .style(theme::card_style);

        // Section 3: OW1 Game Download Links + Local Archive Installer Wizard
        let archive_status: Element<'_, Message> = if let Some(ref info) = self.game_archive_info {
            let mut st_row = row![
                text(format!(
                    "已选文件：{:.2} GiB ({} 字节)",
                    info.size_bytes as f64 / 1073741824.0,
                    info.size_bytes
                ))
                .size(11.5)
                .font(FONT_MONO)
                .color(if info.size_exact_match {
                    theme::GREEN_SOFT
                } else {
                    theme::AMBER_HI
                }),
                container(
                    text(if info.size_exact_match {
                        "✓ 大小与原版 1.74 完全吻合"
                    } else {
                        "⚠ 与标准 27,710,552,582 字节不符"
                    })
                    .size(10.5)
                    .color(if info.size_exact_match {
                        theme::GREEN_SOFT
                    } else {
                        theme::AMBER_HI
                    })
                )
                .padding([2, 7])
                .style(theme::badge_style(
                    if info.size_exact_match {
                        theme::GREEN_BG
                    } else {
                        theme::AMBER_BG
                    },
                    if info.size_exact_match {
                        Color::from_rgba(0.133, 0.773, 0.369, 0.45)
                    } else {
                        Color::from_rgba(0.976, 0.620, 0.102, 0.45)
                    }
                )),
                space::horizontal(),
            ]
            .spacing(8)
            .align_y(Vertical::Center);

            if info.needs_suffix_fix {
                let mut btn_fix = button(text("一键修复网盘后缀 (.7z)").size(11))
                    .padding([4, 10])
                    .style(theme::amber_outline_button_style);
                if !self.install_busy {
                    btn_fix = btn_fix.on_press(Message::FixArchiveSuffix);
                }
                st_row = st_row.push(btn_fix);
            }
            st_row.into()
        } else {
            text(format!(
                "支持选中原版 OW1 1.74 压缩包（标准大小 {} 字节 / 25.81 GiB），未改名的 .baiduyun.p.downloading 也可直接选入自动修复。",
                EXPECTED_OW1_ARCHIVE_SIZE
            ))
            .size(11.5)
            .color(theme::TEXT_MUTED)
            .into()
        };

        let target_p = Path::new(self.game_extract_dir.trim());
        let ow2_danger = !self.game_extract_dir.trim().is_empty() && is_potential_ow2_dir(target_p);
        let free_hint: Element<'_, Message> = if ow2_danger {
            text("⚠ 警告：目标路径疑似守望先锋 2 目录，请务必换一个独立目录避免覆盖 OW2！")
                .size(11.5)
                .color(theme::RED_SOFT)
                .into()
        } else if let Some(free) = disk_free_bytes(target_p) {
            let ok = free >= MIN_EXTRACT_FREE_BYTES;
            text(format!(
                "目标磁盘剩余可用：{:.1} GiB（解压 25.8 GB 游戏本体至少需 29 GiB{}）",
                free as f64 / 1073741824.0,
                if ok { " · 空间充足" } else { " · ⚠ 空间不足" }
            ))
            .size(11.5)
            .color(if ok { theme::GREEN_SOFT } else { theme::RED_SOFT })
            .into()
        } else {
            text("提示：解压目标请与守望先锋 2 目录完全分开存放。").size(11.5).color(theme::TEXT_MUTED).into()
        };

        let has_archive = !self.game_archive_path.trim().is_empty();
        let mut btn_md5 = button(text("完整 MD5 校验（可选）").size(12))
            .padding([8, 12])
            .style(theme::secondary_button_style);
        let mut btn_extract = button(
            row![
                icons::svg_icon(
                    icons::PACKAGE,
                    14.0,
                    if self.install_busy || !has_archive || ow2_danger {
                        theme::TEXT_MUTED
                    } else {
                        theme::BG_CANVAS
                    }
                ),
                text("一键 7z 解压并自动配置启动器").size(12.5).font(Font {
                    weight: iced::font::Weight::Bold,
                    ..FONT_UI
                }),
            ]
            .spacing(6)
            .align_y(Vertical::Center),
        )
        .padding([8, 16])
        .style(theme::hero_button_style);

        if !self.install_busy && has_archive {
            btn_md5 = btn_md5.on_press(Message::VerifyGameMd5);
            if !ow2_danger {
                btn_extract = btn_extract.on_press(Message::ExtractGameArchiveClicked);
            }
        }

        let magnet_download_card = container(
            column![
                row![
                    icons::svg_icon(icons::DOWNLOAD, 13.0, theme::CYAN),
                    text("方式一：磁力链接")
                        .size(12.5)
                        .color(theme::TEXT_PRIMARY)
                        .font(Font {
                            weight: iced::font::Weight::Semibold,
                            ..FONT_UI
                        }),
                    container(
                        text("BT / 迅雷 / qBittorrent")
                            .size(10)
                            .color(theme::CYAN)
                    )
                    .padding([2, 7])
                    .style(theme::badge_style(
                        theme::CYAN_BG,
                        Color::from_rgba(0.220, 0.741, 0.973, 0.45),
                    )),
                ]
                .spacing(7)
                .align_y(Vertical::Center),
                text(OW1_MAGNET_LINE_1)
                    .size(10.5)
                    .font(FONT_MONO)
                    .color(theme::TEXT_SECONDARY),
                text(OW1_MAGNET_LINE_2)
                    .size(10.5)
                    .font(FONT_MONO)
                    .color(theme::TEXT_SECONDARY),
                text(OW1_MAGNET_LINE_3)
                    .size(10.5)
                    .font(FONT_MONO)
                    .color(theme::TEXT_SECONDARY),
                text(OW1_MAGNET_LINE_4)
                    .size(10.5)
                    .font(FONT_MONO)
                    .color(theme::TEXT_SECONDARY),
                button(text("复制完整磁力链接").size(11.5))
                    .padding([6, 12])
                    .style(theme::amber_outline_button_style)
                    .on_press(Message::CopyDownloadText {
                        label: "磁力链接",
                        value: OW1_MAGNET_URI,
                    }),
                text("复制后可在迅雷、qBittorrent 等 BT 客户端打开，或粘贴到支持离线下载的网盘。")
                    .size(10.5)
                    .color(theme::TEXT_MUTED),
            ]
            .spacing(4),
        )
        .width(Length::Fill)
        .padding([9, 12])
        .style(theme::terminal_style);

        let pan_download_card = container(
            column![
                row![
                    icons::svg_icon(icons::GLOBE, 13.0, theme::AMBER_HI),
                    text("方式二：百度网盘")
                        .size(12.5)
                        .color(theme::TEXT_PRIMARY)
                        .font(Font {
                            weight: iced::font::Weight::Semibold,
                            ..FONT_UI
                        }),
                    container(
                        text(format!("提取码：{}", OW1_PAN_CODE))
                            .size(10)
                            .color(theme::AMBER_HI)
                    )
                    .padding([2, 7])
                    .style(theme::badge_style(
                        theme::AMBER_BG,
                        Color::from_rgba(0.976, 0.620, 0.102, 0.45),
                    )),
                ]
                .spacing(7)
                .align_y(Vertical::Center),
                text("分享文件夹：Overwatch1")
                    .size(11)
                    .color(theme::TEXT_SECONDARY),
                text(OW1_PAN_URL)
                    .size(11)
                    .font(FONT_MONO)
                    .color(theme::CYAN),
                row![
                    button(text("复制链接与提取码").size(11.5))
                        .padding([6, 12])
                        .style(theme::secondary_button_style)
                        .on_press(Message::CopyDownloadText {
                            label: "百度网盘链接与提取码",
                            value: OW1_PAN_SHARE_TEXT,
                        }),
                    button(text("复制提取码").size(11.5))
                        .padding([6, 12])
                        .style(theme::secondary_button_style)
                        .on_press(Message::CopyDownloadText {
                            label: "百度网盘提取码",
                            value: OW1_PAN_CODE,
                        }),
                    button(text("打开百度网盘").size(11.5))
                        .padding([6, 12])
                        .style(theme::amber_outline_button_style)
                        .on_press(Message::OpenExternalUrl(OW1_PAN_URL.to_string())),
                ]
                .spacing(8)
                .align_y(Vertical::Center),
                text("也可复制链接与提取码后，在百度网盘客户端中打开；下载完成后回到下方选择压缩包。")
                    .size(10.5)
                    .color(theme::TEXT_MUTED),
            ]
            .spacing(4),
        )
        .width(Length::Fill)
        .padding([9, 12])
        .style(theme::terminal_style);

        let game_wizard_card = container(
            column![
                row![
                    icons::svg_icon(icons::DOWNLOAD, 15.0, theme::CYAN),
                    text("三、下载 OW1 1.74 游戏本体并一键安装")
                        .size(13)
                        .color(theme::TEXT_PRIMARY)
                        .font(Font {
                            weight: iced::font::Weight::Semibold,
                            ..FONT_UI
                        }),
                ]
                .spacing(7)
                .align_y(Vertical::Center),
                text("OW1 1.74 游戏本体（约 25.8 GB）可选下方磁力链接或百度网盘任一方式下载。下载完成后，在下面选入压缩包与独立解压目录，一键完成后缀修复、校验、7z 解压，并自动写好启动器路径与 --tank_Region=US。")
                    .size(11.5)
                    .color(theme::TEXT_SECONDARY),
                magnet_download_card,
                pan_download_card,
                row![
                    text_input("点击右侧选择本地 OW1 1.74 压缩包（.7z / .baiduyun.p.downloading）", &self.game_archive_path)
                        .padding([7, 10])
                        .size(12)
                        .style(theme::text_input_style),
                    button(text("选择压缩包...").size(12))
                        .padding([7, 12])
                        .style(theme::secondary_button_style)
                        .on_press(Message::PickGameArchive),
                ]
                .spacing(6)
                .align_y(Vertical::Center),
                archive_status,
                row![
                    text_input("独立解压目标目录（切勿选 OW2 目录）", &self.game_extract_dir)
                        .on_input(Message::ExtractDirChanged)
                        .padding([7, 10])
                        .size(12)
                        .style(theme::text_input_style),
                    button(text("选择目录...").size(12))
                        .padding([7, 12])
                        .style(theme::secondary_button_style)
                        .on_press(Message::PickGameExtractDir),
                ]
                .spacing(6)
                .align_y(Vertical::Center),
                free_hint,
                row![btn_extract, btn_md5, space::horizontal()]
                    .spacing(8)
                    .align_y(Vertical::Center),
            ]
            .spacing(8),
        )
        .width(Length::Fill)
        .padding([12, 14])
        .style(theme::card_style);

        // Compact Installer Log Box
        let mut log_col = column![].spacing(3);
        let start = self.install_logs.len().saturating_sub(25);
        for l in &self.install_logs[start..] {
            log_col = log_col.push(
                text(l)
                    .size(11)
                    .font(FONT_MONO)
                    .color(log_line_color(l)),
            );
        }
        let log_box = container(
            column![
                text("下载与安装日志").size(11.5).color(theme::TEXT_MUTED),
                log_col,
            ]
            .spacing(5),
        )
        .width(Length::Fill)
        .padding([9, 12])
        .style(theme::terminal_style);

        let mut content = column![header].spacing(10);
        if let Some((ref t_msg, ok)) = self.toast {
            content = content.push(
                container(
                    text(t_msg)
                        .size(12)
                        .color(if ok { theme::GREEN_SOFT } else { theme::AMBER_HI }),
                )
                .width(Length::Fill)
                .padding([7, 12])
                .style(theme::badge_style(
                    if ok { theme::GREEN_BG } else { theme::AMBER_BG },
                    if ok {
                        Color::from_rgba(0.133, 0.773, 0.369, 0.45)
                    } else {
                        Color::from_rgba(0.976, 0.620, 0.102, 0.45)
                    },
                )),
            );
        }
        if let Some(pcard) = progress_card {
            content = content.push(pcard);
        }
        content = content
            .push(launcher_card)
            .push(comps_card)
            .push(game_wizard_card)
            .push(log_box);

        scrollable(content.padding(Padding {
            top: 0.0,
            right: 8.0,
            bottom: 8.0,
            left: 0.0,
        }))
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    fn view_guide(&self) -> Element<'_, Message> {
        let header = row![
            column![
                text("新手 3 分钟开玩指南 & 社区服目录")
                    .size(18)
                    .font(Font {
                        weight: iced::font::Weight::Bold,
                        ..FONT_UI
                    }),
                text("实时检测本机环境状态，一键补全防黑屏参数并复制各区服地址与邀请码")
                    .size(12)
                    .color(theme::TEXT_SECONDARY),
            ]
            .spacing(3),
            space::horizontal(),
            button(
                row![
                    icons::svg_icon(icons::WRENCH, 13.0, theme::BG_CANVAS),
                    text("一键补全防黑屏").size(12).font(Font {
                        weight: iced::font::Weight::Bold,
                        ..FONT_UI
                    }),
                ]
                .spacing(6)
                .align_y(Vertical::Center),
            )
            .padding([8, 12])
            .style(theme::hero_button_style)
            .on_press(Message::FixTankRegion),
            button(text("打开完整文档").size(12))
                .padding([8, 12])
                .style(theme::secondary_button_style)
                .on_press(Message::OpenGuideDoc),
        ]
        .spacing(8)
        .align_y(Vertical::Center);

        // Live Readiness Checklist
        let has_launcher = self.launchers.iter().any(|l| l.path.exists());
        let (game_ok, game_msg) = match self.status.game_path.as_deref() {
            Some(gp) if gp.to_ascii_lowercase().ends_with("overwatch launcher.exe") => (
                false,
                "路径选错了 Overwatch Launcher.exe，请改选 Overwatch\\_retail_\\Overwatch.exe",
            ),
            Some(gp) if Path::new(gp).exists() => (true, "OW1 1.74 游戏本体路径已正确配置"),
            Some(_) => (false, "已记录的游戏路径不存在，请在启动器 Settings 重新选择"),
            None => (false, "尚未配置游戏路径（打开启动器 Settings 选中 _retail_\\Overwatch.exe）"),
        };
        let args_ok = self
            .status
            .launch_args
            .as_deref()
            .is_some_and(|a| a.contains("--tank_Region=") && !a.contains("- -tank_Region"));
        let bnet_ok = !self.status.bnet_running;
        let accel_ok = self.status.leigod_running || self.status.uu_running;

        let checks: [(bool, bool, &str); 5] = [
            (
                has_launcher,
                false,
                if has_launcher {
                    "OpenWatch 启动器已就绪（支持自动更新）"
                } else {
                    "未检测到 OpenWatchLauncher.exe，请完整解压工具包或浏览选择"
                },
            ),
            (game_ok, false, game_msg),
            (
                args_ok,
                false,
                if args_ok {
                    "防黑屏启动参数 --tank_Region=US 已配置"
                } else {
                    "缺少防黑屏参数 --tank_Region=US（点右上角「一键补全防黑屏」）"
                },
            ),
            (
                bnet_ok,
                false,
                if bnet_ok {
                    "暴雪战网已彻底退出（无冲突）"
                } else {
                    "检测到暴雪战网仍在运行，请彻底退出右下角托盘图标"
                },
            ),
            (
                accel_ok,
                !accel_ok,
                if self.status.leigod_running {
                    "雷神加速器已运行（支持 TCP+UDP；玩完记得点停止防扣时长）"
                } else if self.status.uu_running {
                    "UU 加速器已运行（全区服仅 TCP；从启动器点 Play 后自动接管）"
                } else {
                    "雷神/UU 未启动（玩国服上海/济南可直接直连，外服建议开加速）"
                },
            ),
        ];

        let mut chk_col = column![text("一、开玩前实时体检")
            .size(13)
            .color(theme::AMBER_HI)
            .font(Font {
                weight: iced::font::Weight::Semibold,
                ..FONT_UI
            })]
        .spacing(7);
        for (ok, neutral, label) in checks {
            let (col, ic) = if ok {
                (theme::GREEN_SOFT, icons::CHECK)
            } else if neutral {
                (theme::TEXT_SECONDARY, icons::GLOBE)
            } else {
                (theme::AMBER_HI, icons::ALERT)
            };
            chk_col = chk_col.push(
                row![icons::svg_icon(ic, 14.0, col), text(label).size(12).color(col)]
                    .spacing(8)
                    .align_y(Vertical::Center),
            );
        }
        let chk_card = container(chk_col)
            .width(Length::Fill)
            .padding([12, 14])
            .style(theme::card_style);

        // Server List
        let mut srv_col = column![text("二、社区服地址与邀请码（各服账号不互通，开黑请选同一服）")
            .size(13)
            .color(theme::TEXT_PRIMARY)
            .font(Font {
                weight: iced::font::Weight::Semibold,
                ..FONT_UI
            })]
        .spacing(8);

        for s in &GUIDE_SERVERS {
            let is_cn = s.region_key == "sh" || s.region_key == "cn";
            let tag_badge = container(text(s.tag).size(10).color(if is_cn {
                theme::AMBER_HI
            } else {
                theme::CYAN
            }))
            .padding([2, 7])
            .style(theme::badge_style(
                if is_cn {
                    theme::AMBER_BG
                } else {
                    theme::CYAN_BG
                },
                if is_cn {
                    Color::from_rgba(0.976, 0.620, 0.102, 0.45)
                } else {
                    Color::from_rgba(0.220, 0.741, 0.973, 0.40)
                },
            ));

            let mut btns = row![button(
                row![
                    icons::svg_icon(icons::COPY, 12.0, theme::TEXT_PRIMARY),
                    text("复制地址").size(11),
                ]
                .spacing(5)
                .align_y(Vertical::Center),
            )
            .padding([6, 10])
            .style(theme::secondary_button_style)
            .on_press(Message::CopyText {
                label: format!("{} 地址", s.name),
                value: s.addr.to_string(),
            })]
            .spacing(6);

            if !s.code.is_empty() {
                btns = btns.push(
                    button(text("复制邀请码").size(11))
                        .padding([6, 10])
                        .style(theme::amber_outline_button_style)
                        .on_press(Message::CopyText {
                            label: format!("{} 邀请码", s.name),
                            value: s.code.to_string(),
                        }),
                );
            }

            let meta_str = if s.code.is_empty() {
                format!("{}   ·   在启动器点 Add 手动添加", s.addr)
            } else {
                format!("{}   ·   邀请码: {}", s.addr, s.code)
            };

            let row_card = container(
                row![
                    column![
                        row![
                            tag_badge,
                            text(s.name).size(13).font(Font {
                                weight: iced::font::Weight::Semibold,
                                ..FONT_UI
                            }),
                            text(s.note).size(11).color(theme::TEXT_MUTED),
                        ]
                        .spacing(8)
                        .align_y(Vertical::Center),
                        text(meta_str)
                            .size(11.5)
                            .font(FONT_MONO)
                            .color(theme::TEXT_SECONDARY),
                    ]
                    .spacing(4),
                    space::horizontal(),
                    btns,
                ]
                .align_y(Vertical::Center),
            )
            .width(Length::Fill)
            .padding([9, 12])
            .style(theme::card_style);

            srv_col = srv_col.push(row_card);
        }

        // 2x2 Quick Tips Grid
        let tip_box = |title: &'static str, body: &'static str| {
            container(
                column![
                    text(title)
                        .size(12.5)
                        .color(theme::AMBER_HI)
                        .font(Font {
                            weight: iced::font::Weight::Semibold,
                            ..FONT_UI
                        }),
                    text(body).size(11.5).color(theme::TEXT_SECONDARY),
                ]
                .spacing(4),
            )
            .width(Length::Fill)
            .padding([10, 12])
            .style(theme::card_style)
        };

        let tips_grid = column![
            row![
                tip_box(
                    "1. 账号密码隔离",
                    "社区服非暴雪官方服，注册时务必使用全新独立密码，绝对不要填写战网密码。"
                ),
                tip_box(
                    "2. 自动跟随换服",
                    "保持「自动跟随启动器换服」开启，在 OpenWatch 切换上海/济南/外服时自动同步加速节点。"
                ),
            ]
            .spacing(10),
            row![
                tip_box(
                    "3. 单人靶场秒退",
                    "单人训练靶场秒退是社区服已知限制，去「自定义游戏」里找训练靶场房间即可练枪。"
                ),
                tip_box(
                    "4. 退游自动防忘停",
                    "默认开启「退游 60s 自动停雷神」，关闭游戏后 60 秒自动停止加速并暂停计时；也可手动点停止。"
                ),
            ]
            .spacing(10),
        ]
        .spacing(10);

        let accel_choice_card = container(
            column![
                row![
                    icons::svg_icon(icons::ALERT, 15.0, theme::RED_SOFT),
                    text("加速器选择建议：强烈推荐优先使用「雷神加速」（UU 丢包技术阻碍说明）")
                        .size(13)
                        .color(theme::RED_SOFT)
                        .font(Font {
                            weight: iced::font::Weight::Bold,
                            ..FONT_UI
                        }),
                ]
                .spacing(7)
                .align_y(Vertical::Center),
                text("• OpenWatch 大厅登录走 TCP（13726），但真正决定对局手感、子弹与技能同步的核心流量走 UDP 13730。")
                    .size(12)
                    .color(theme::TEXT_PRIMARY),
                text("• 雷神加速（强烈推荐）：提供完整 TCP + UDP 代理通道，内置 Mihomo TUN 可将整个社区服 /32 全流量送入专线，实测 0% 丢包（且支持国服免费 BGP 线路与退游自动暂停计时）。")
                    .size(12)
                    .color(theme::GREEN_SOFT),
                text("• 网易 UU（技术受限）：UU 本机代理端口仅开放 TCP 转发，且其闭源驱动仅放行暴雪官方服 IP 白名单，无法在不逆向破解驱动的前提下接管第三方社区服 UDP 13730。开启 UU 后对局 UDP 实际仍在裸连公网（UU 客户端显示的 0% 丢包仅为暴雪官服探针），因此对局极易丢包，仅作登录备选。")
                    .size(12)
                    .color(theme::AMBER_HI),
            ]
            .spacing(5),
        )
        .width(Length::Fill)
        .padding([12, 14])
        .style(theme::alert_banner_style(true));

        let mut content = column![header].spacing(12);
        if let Some((ref t_msg, ok)) = self.toast {
            content = content.push(
                container(
                    text(t_msg)
                        .size(12)
                        .color(if ok { theme::GREEN_SOFT } else { theme::AMBER_HI }),
                )
                .width(Length::Fill)
                .padding([7, 12])
                .style(theme::badge_style(
                    if ok { theme::GREEN_BG } else { theme::AMBER_BG },
                    if ok {
                        Color::from_rgba(0.133, 0.773, 0.369, 0.45)
                    } else {
                        Color::from_rgba(0.976, 0.620, 0.102, 0.45)
                    },
                )),
            );
        }
        content = content
            .push(accel_choice_card)
            .push(chk_card)
            .push(srv_col)
            .push(tips_grid);

        scrollable(content.padding(Padding {
            top: 0.0,
            right: 8.0,
            bottom: 8.0,
            left: 0.0,
        }))
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    fn view_settings(&self) -> Element<'_, Message> {
        let header = row![
            column![
                text("路径与环境设置")
                    .size(18)
                    .font(Font {
                        weight: iced::font::Weight::Bold,
                        ..FONT_UI
                    }),
                text("留空的项自动检测；保存写入 openwatch_launcher_config.json（绝不打包进分享压缩包）")
                    .size(12)
                    .color(theme::TEXT_SECONDARY),
            ]
            .spacing(3),
            space::horizontal(),
            button(text("恢复自动检测").size(12))
                .padding([8, 12])
                .style(theme::secondary_button_style)
                .on_press(Message::SettingsResetAuto),
            button(text("保存并刷新").size(12).font(Font {
                weight: iced::font::Weight::Bold,
                ..FONT_UI
            }))
            .padding([8, 16])
            .style(theme::hero_button_style)
            .on_press(Message::SettingsSave),
        ]
        .spacing(8)
        .align_y(Vertical::Center);

        let rows_meta: [(&str, &str, &str, bool); 6] = [
            ("OpenWatch 启动器", "留空自动扫描同目录与上级目录；手动指定 OpenWatchLauncher.exe", &self.draft_cfg.launcher_path, true),
            ("OW1 1.74 游戏本体", "留空读取启动器配置；选择 Overwatch\\_retail_\\Overwatch.exe", &self.draft_cfg.game_path, true),
            ("雷神加速器路径", "选择 leigod.exe、安装目录或 resources\\llogs 文件夹", &self.draft_cfg.leigod_path, true),
            ("UU 加速器路径", "选择 uu.exe 或 UU 安装目录（可留空自动识别）", &self.draft_cfg.uu_path, true),
            ("Node.js 路径", "留空优先使用内置绿色 Node.js 或系统 PATH", &self.draft_cfg.node_path, true),
            ("OOPZ 本机代理端口", "例如 7897；留空或 0 表示自动探测 Clash / 代理端口", &self.draft_cfg.oopz_proxy_port, false),
        ];

        let mut form = column![].spacing(10);
        for (i, (label, hint, val, has_picker)) in rows_meta.iter().enumerate() {
            let inp = text_input(*hint, *val)
                .on_input(move |s| Message::SettingsFieldChanged(i, s))
                .padding([8, 10])
                .size(12)
                .style(theme::text_input_style);

            let mut line = row![inp].spacing(6).align_y(Vertical::Center);
            if *has_picker {
                line = line
                    .push(
                        button(text("选文件").size(12))
                            .padding([8, 11])
                            .style(theme::secondary_button_style)
                            .on_press(Message::SettingsPickFile(i)),
                    )
                    .push(
                        button(text("选目录").size(12))
                            .padding([8, 11])
                            .style(theme::secondary_button_style)
                            .on_press(Message::SettingsPickFolder(i)),
                    );
            }

            form = form.push(
                container(
                    column![
                        row![
                            text(*label).size(13).font(Font {
                                weight: iced::font::Weight::Semibold,
                                ..FONT_UI
                            }),
                            space::horizontal(),
                            text(*hint).size(11).color(theme::TEXT_MUTED),
                        ]
                        .align_y(Vertical::Center),
                        line,
                    ]
                    .spacing(6),
                )
                .width(Length::Fill)
                .padding([10, 12])
                .style(theme::card_style),
            );
        }

        let mut content = column![header].spacing(12);
        if let Some((ref t_msg, ok)) = self.toast {
            content = content.push(
                container(
                    text(t_msg)
                        .size(12)
                        .color(if ok { theme::GREEN_SOFT } else { theme::AMBER_HI }),
                )
                .width(Length::Fill)
                .padding([7, 12])
                .style(theme::badge_style(
                    if ok { theme::GREEN_BG } else { theme::AMBER_BG },
                    if ok {
                        Color::from_rgba(0.133, 0.773, 0.369, 0.45)
                    } else {
                        Color::from_rgba(0.976, 0.620, 0.102, 0.45)
                    },
                )),
            );
        }
        content = content.push(form);

        scrollable(content.padding(Padding {
            top: 0.0,
            right: 8.0,
            bottom: 8.0,
            left: 0.0,
        }))
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    fn view_logs(&self) -> Element<'_, Message> {
        let mut btn_doc = button(
            row![
                icons::svg_icon(icons::ACTIVITY, 13.0, theme::TEXT_PRIMARY),
                text("立即自检").size(12),
            ]
            .spacing(6)
            .align_y(Vertical::Center),
        )
        .padding([7, 12])
        .style(theme::secondary_button_style);
        if !self.busy {
            btn_doc = btn_doc.on_press(Message::DoctorClicked);
        }

        let header = row![
            column![
                text("运行日志终端")
                    .size(18)
                    .font(Font {
                        weight: iced::font::Weight::Bold,
                        ..FONT_UI
                    }),
                text(format!("共 {} 条记录 · 加速/测速与自动换服事件均在此实时输出", self.logs.len()))
                    .size(12)
                    .color(theme::TEXT_SECONDARY),
            ]
            .spacing(3),
            space::horizontal(),
            btn_doc,
            button(text("打开游戏日志").size(12))
                .padding([7, 12])
                .style(theme::secondary_button_style)
                .on_press(Message::OpenLogsFolder),
            button(text("复制全部").size(12))
                .padding([7, 12])
                .style(theme::amber_outline_button_style)
                .on_press(Message::CopyLogs),
            button(text("清空").size(12))
                .padding([7, 12])
                .style(theme::danger_button_style)
                .on_press(Message::ClearLogs),
        ]
        .spacing(8)
        .align_y(Vertical::Center);

        let mut list = column![].spacing(4);
        for line in &self.logs {
            list = list.push(
                text(line)
                    .size(12)
                    .font(FONT_MONO)
                    .color(log_line_color(line)),
            );
        }

        let term = container(
            scrollable(list.padding(10))
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::terminal_style);

        column![header, term]
            .spacing(12)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn view_about(&self) -> Element<'_, Message> {
        let hero_card = container(
            row![
                image(self.app_icon_handle.clone())
                    .width(Length::Fixed(64.0))
                    .height(Length::Fixed(64.0)),
                column![
                    row![
                        text("OpenWatch 一键加速启动器")
                            .size(20)
                            .font(Font {
                                weight: iced::font::Weight::Bold,
                                ..FONT_UI
                            }),
                        container(text(concat!("v", env!("CARGO_PKG_VERSION"))).size(11).color(theme::AMBER_HI))
                            .padding([2, 8])
                            .style(theme::badge_style(
                                theme::AMBER_BG,
                                Color::from_rgba(0.976, 0.620, 0.102, 0.45),
                            )),
                        container(text("开源免费").size(11).color(theme::GREEN_SOFT))
                            .padding([2, 8])
                            .style(theme::badge_style(
                                theme::GREEN_BG,
                                Color::from_rgba(0.133, 0.773, 0.369, 0.45),
                            )),
                    ]
                    .spacing(8)
                    .align_y(Vertical::Center),
                    text(OPENSOURCE_NOTICE)
                        .size(13)
                        .color(theme::AMBER_HI)
                        .font(Font {
                            weight: iced::font::Weight::Semibold,
                            ..FONT_UI
                        }),
                    text("基于 Rust + iced 0.14 原生构建 · 静态链接零运行库依赖 · 适配雷神 / UU / 内置 Mihomo TUN")
                        .size(11.5)
                        .color(theme::TEXT_SECONDARY),
                ]
                .spacing(6),
            ]
            .spacing(16)
            .align_y(Vertical::Center),
        )
        .width(Length::Fill)
        .padding([18, 20])
        .style(theme::card_style);

        let link_card = |badge: &'static str,
                         title: &'static str,
                         subtitle: &'static str,
                         url: &'static str,
                         btn_lbl: &'static str,
                         copy_lbl: &'static str| {
            container(
                row![
                    container(icons::svg_icon(icons::GITHUB, 22.0, theme::TEXT_PRIMARY))
                        .padding(10)
                        .style(theme::badge_style(
                            Color::from_rgba(1.0, 1.0, 1.0, 0.06),
                            theme::BORDER_SUBTLE,
                        )),
                    column![
                        row![
                            text(title).size(14).font(Font {
                                weight: iced::font::Weight::Semibold,
                                ..FONT_UI
                            }),
                            container(text(badge).size(10).color(theme::CYAN))
                                .padding([2, 7])
                                .style(theme::badge_style(
                                    theme::CYAN_BG,
                                    Color::from_rgba(0.220, 0.741, 0.973, 0.40),
                                )),
                        ]
                        .spacing(8)
                        .align_y(Vertical::Center),
                        text(subtitle).size(11.5).color(theme::TEXT_MUTED),
                        text(url)
                            .size(12)
                            .font(FONT_MONO)
                            .color(theme::CYAN),
                    ]
                    .spacing(4),
                    space::horizontal(),
                    row![
                        button(
                            row![
                                icons::svg_icon(icons::COPY, 12.0, theme::TEXT_PRIMARY),
                                text("复制").size(12),
                            ]
                            .spacing(5)
                            .align_y(Vertical::Center),
                        )
                        .padding([8, 12])
                        .style(theme::secondary_button_style)
                        .on_press(Message::CopyText {
                            label: copy_lbl.to_string(),
                            value: url.to_string(),
                        }),
                        button(
                            row![
                                icons::svg_icon(icons::EXTERNAL_LINK, 13.0, theme::BG_CANVAS),
                                text(btn_lbl).size(12).font(Font {
                                    weight: iced::font::Weight::Bold,
                                    ..FONT_UI
                                }),
                            ]
                            .spacing(6)
                            .align_y(Vertical::Center),
                        )
                        .padding([8, 14])
                        .style(theme::hero_button_style)
                        .on_press(Message::OpenExternalUrl(url.to_string())),
                    ]
                    .spacing(8),
                ]
                .spacing(14)
                .align_y(Vertical::Center),
            )
            .width(Length::Fill)
            .padding([14, 16])
            .style(theme::card_style)
        };

        let profile_card = link_card(
            "Author",
            GITHUB_USER,
            "作者 GitHub 主页 · 欢迎交流反馈与关注更多开源工具",
            GITHUB_PROFILE_URL,
            "访问主页",
            "GitHub 主页",
        );

        let repo_card = link_card(
            "Repository",
            GITHUB_REPO_NAME,
            "本项目官方开源仓库 · 源码、更新发布与 Issue 反馈",
            GITHUB_REPO_URL,
            "打开项目仓库",
            "项目仓库地址",
        );

        let disclaimer_card = container(
            column![
                row![
                    icons::svg_icon(icons::ALERT, 16.0, theme::AMBER_HI),
                    text("使用须知与免责声明")
                        .size(14)
                        .color(theme::AMBER_HI)
                        .font(Font {
                            weight: iced::font::Weight::Semibold,
                            ..FONT_UI
                        }),
                    space::horizontal(),
                    button(text("弹出免责声明窗口").size(11.5))
                        .padding([5, 11])
                        .style(theme::amber_outline_button_style)
                        .on_press(Message::ShowDisclaimerModal),
                ]
                .spacing(8)
                .align_y(Vertical::Center),
                container(
                    text(DISCLAIMER_TEXT)
                        .size(12.5)
                        .color(theme::TEXT_SECONDARY),
                )
                .width(Length::Fill)
                .padding([12, 14])
                .style(theme::disclaimer_body_style),
            ]
            .spacing(10),
        )
        .width(Length::Fill)
        .padding([14, 16])
        .style(theme::card_style);

        let mut content = column![].spacing(12);
        if let Some((ref t_msg, ok)) = self.toast {
            content = content.push(
                container(
                    text(t_msg)
                        .size(12)
                        .color(if ok { theme::GREEN_SOFT } else { theme::AMBER_HI }),
                )
                .width(Length::Fill)
                .padding([7, 12])
                .style(theme::badge_style(
                    if ok { theme::GREEN_BG } else { theme::AMBER_BG },
                    if ok {
                        Color::from_rgba(0.133, 0.773, 0.369, 0.45)
                    } else {
                        Color::from_rgba(0.976, 0.620, 0.102, 0.45)
                    },
                )),
            );
        }
        content = content
            .push(hero_card)
            .push(repo_card)
            .push(profile_card)
            .push(disclaimer_card);

        scrollable(content.padding(Padding {
            top: 0.0,
            right: 8.0,
            bottom: 8.0,
            left: 0.0,
        }))
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    fn view_disclaimer_modal(&self) -> Element<'_, Message> {
        let top_bar = container(space::horizontal())
            .width(Length::Fill)
            .height(Length::Fixed(4.0))
            .style(theme::disclaimer_accent_bar_style);

        let title_row = row![
            container(icons::svg_icon(icons::ALERT, 22.0, theme::AMBER_HI))
                .padding(9)
                .style(theme::badge_style(
                    theme::AMBER_BG,
                    Color::from_rgba(0.976, 0.620, 0.102, 0.55),
                )),
            column![
                text("重要提示 · 使用前必读与免责声明")
                    .size(17)
                    .color(theme::TEXT_PRIMARY)
                    .font(Font {
                        weight: iced::font::Weight::Bold,
                        ..FONT_UI
                    }),
                text(OPENSOURCE_NOTICE)
                    .size(12)
                    .color(theme::AMBER_HI)
                    .font(Font {
                        weight: iced::font::Weight::Semibold,
                        ..FONT_UI
                    }),
            ]
            .spacing(3),
        ]
        .spacing(12)
        .align_y(Vertical::Center);

        let body_box = container(
            text(DISCLAIMER_TEXT)
                .size(13.5)
                .color(theme::TEXT_PRIMARY),
        )
        .width(Length::Fill)
        .padding([16, 18])
        .style(theme::disclaimer_body_style);

        let actions = row![
            button(
                container(text("不同意并退出").size(13))
                    .width(Length::Fill)
                    .align_x(Horizontal::Center),
            )
            .width(Length::FillPortion(2))
            .padding([10, 14])
            .style(theme::danger_button_style)
            .on_press(Message::DeclineDisclaimer),
            button(
                container(
                    row![
                        icons::svg_icon(icons::CHECK, 15.0, theme::BG_CANVAS),
                        text("我已阅读并同意继续（首次确认后不再提示）")
                            .size(13)
                            .font(Font {
                                weight: iced::font::Weight::Bold,
                                ..FONT_UI
                            }),
                    ]
                    .spacing(7)
                    .align_y(Vertical::Center),
                )
                .width(Length::Fill)
                .align_x(Horizontal::Center),
            )
            .width(Length::FillPortion(4))
            .padding([10, 16])
            .style(theme::hero_button_style)
            .on_press(Message::AcceptDisclaimer),
        ]
        .spacing(12);

        let dialog = container(
            column![
                top_bar,
                title_row,
                body_box,
                text("后续可随时在左侧「关于项目」页面重新查阅本声明与项目开源地址。")
                    .size(11.5)
                    .color(theme::TEXT_MUTED),
                actions,
            ]
            .spacing(15),
        )
        .width(Length::Fixed(560.0))
        .padding(22)
        .style(theme::modal_card_style);

        container(dialog)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Horizontal::Center)
            .align_y(Vertical::Center)
            .style(theme::modal_backdrop_style)
            .into()
    }

    fn view_modal<'a>(&'a self, modal: &'a ModalKind) -> Element<'a, Message> {
        let (title, body, is_confirm) = match modal {
            ModalKind::Info { title, body } => (title.as_str(), body.as_str(), false),
            ModalKind::Confirm { title, body, .. } => (title.as_str(), body.as_str(), true),
        };

        let actions = if is_confirm {
            row![
                space::horizontal(),
                button(text("取消").size(13))
                    .padding([8, 16])
                    .style(theme::secondary_button_style)
                    .on_press(Message::ModalDismiss),
                button(text("确认继续").size(13).font(Font {
                    weight: iced::font::Weight::Bold,
                    ..FONT_UI
                }))
                .padding([8, 18])
                .style(theme::hero_button_style)
                .on_press(Message::ModalConfirm),
            ]
            .spacing(10)
        } else {
            row![
                space::horizontal(),
                button(text("我知道了").size(13).font(Font {
                    weight: iced::font::Weight::Bold,
                    ..FONT_UI
                }))
                .padding([8, 20])
                .style(theme::hero_button_style)
                .on_press(Message::ModalDismiss),
            ]
        };

        let dialog = container(
            column![
                row![
                    icons::svg_icon(icons::ALERT, 18.0, theme::AMBER_HI),
                    text(title).size(16).font(Font {
                        weight: iced::font::Weight::Bold,
                        ..FONT_UI
                    }),
                ]
                .spacing(9)
                .align_y(Vertical::Center),
                text(body).size(13).color(theme::TEXT_SECONDARY),
                actions,
            ]
            .spacing(16),
        )
        .width(Length::Fixed(440.0))
        .padding(20)
        .style(theme::modal_card_style);

        container(dialog)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Horizontal::Center)
            .align_y(Vertical::Center)
            .style(theme::modal_backdrop_style)
            .into()
    }
}

fn log_line_color(line: &str) -> Color {
    if line.contains("[ERR]") || line.contains("[错误]") || line.contains("未成功") || line.contains("×") {
        theme::RED_SOFT
    } else if line.contains("[  OK  ]") || line.contains("✓") || line.contains("退出码 0") {
        theme::GREEN_SOFT
    } else if line.contains("[ WARN ]") || line.contains("[注意]") || line.contains("⚠") || line.contains("[提示]") {
        theme::AMBER_HI
    } else if line.contains("[自动识别]") || line.contains("[自动换服]") || line.contains("[直连测速]") {
        theme::CYAN
    } else if line.contains("===") {
        theme::TEXT_PRIMARY
    } else {
        theme::TEXT_SECONDARY
    }
}

fn run_headless_self_check(out_path: Option<&String>) {
    let root = workspace_root();
    let cfg = UserConfig::load(&root);
    let uu_cli = root.join(r"accelerator_adapt\bin\uu-cli.exe");
    let snap = collect_status(&root, &uu_cli, &cfg);
    let launchers = discover_launchers(&root, &cfg);
    let mode = if snap.accel_available {
        "full"
    } else {
        "standalone"
    };
    let report = format!(
        "SELF_CHECK_OK\nui_framework=iced-0.14\nicon_embedded=true\nmode={}\nroot={}\naccel_script_exists={}\nmihomo_exists={}\nnode_exists={}\nleigod_log_found={}\nuu_installed={}\nuu_cli_exists={}\noopz_proxy_port={:?}\nwith_oopz_default=false\nauto_follow_default=true\nlaunchers_found={}\nlauncher_server={:?}\ndetected_region={:?}\nactive_provider={:?}\nactive_region={:?}\ngame_path={:?}\nlaunch_args={:?}\nadmin={}\nleigod_running={}\nuu_running={}\nuu_active_game={:?}\nmihomo_tun_up={}\nbnet_running={}\nclash_tun_up={}\now_pid={:?}\n",
        mode,
        root.display(),
        snap.accel_available,
        snap.mihomo_exists,
        snap.node_exists,
        snap.leigod_log_found,
        snap.uu_installed,
        uu_cli.exists(),
        snap.oopz_proxy_port,
        launchers.len(),
        snap.launcher_server,
        snap.detected_region,
        snap.active_provider,
        snap.active_region,
        snap.game_path,
        snap.launch_args,
        snap.admin,
        snap.leigod_running,
        snap.uu_running,
        snap.uu_active_game,
        snap.mihomo_tun_up,
        snap.bnet_running,
        snap.clash_tun_up,
        snap.ow_pid
    );
    if let Some(p) = out_path {
        let _ = std::fs::write(p, report);
    }
}

fn main() -> iced::Result {
    let args: Vec<String> = std::env::args().collect();
    if let Some(pos) = args.iter().position(|a| a == "--self-check") {
        run_headless_self_check(args.get(pos + 1));
        std::process::exit(0);
    }

    let root = workspace_root();
    let accel_script = root.join(r"accelerator_adapt\scripts\OpenWatchAccel.ps1");
    let no_elevate = args.iter().any(|a| a == "--no-elevate");
    if accel_script.exists() && !is_elevated() && !no_elevate && relaunch_as_admin("--no-elevate") {
        return Ok(());
    }

    let win_icon = window::icon::from_file_data(icons::APP_ICON_PNG, None).ok();

    iced::application(App::boot, App::update, App::view)
        .title(App::title)
        .theme(App::theme)
        .subscription(App::subscription)
        .default_font(FONT_UI)
        .window(window::Settings {
            size: Size::new(1020.0, 690.0),
            min_size: Some(Size::new(900.0, 610.0)),
            position: window::Position::Centered,
            icon: win_icon,
            ..Default::default()
        })
        .run()
}
