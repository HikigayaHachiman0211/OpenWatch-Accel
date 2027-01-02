#![allow(non_snake_case, non_camel_case_types, dead_code)]

use std::ffi::OsStr;
use std::io::{BufRead, BufReader};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::ptr::{null, null_mut};
use std::sync::mpsc::Sender;
use std::thread;

// ---------------------------------------------------------------------------
// Minimal Win32 FFI (privilege elevation, ShellExecute, clipboard, local time)
// ---------------------------------------------------------------------------

type HWND = *mut core::ffi::c_void;
type HINSTANCE = *mut core::ffi::c_void;
type HANDLE = *mut core::ffi::c_void;
type BOOL = i32;
type DWORD = u32;
type UINT = u32;

const SW_SHOWNORMAL: i32 = 1;
const CREATE_NO_WINDOW: DWORD = 0x0800_0000;
const TOKEN_QUERY: DWORD = 0x0008;
const TOKEN_ELEVATION_CLASS: u32 = 20;
const CF_UNICODETEXT: UINT = 13;
const GMEM_MOVEABLE: UINT = 0x0002;

#[repr(C)]
struct TOKEN_ELEVATION {
    TokenIsElevated: DWORD,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentProcess() -> HANDLE;
    fn CloseHandle(h: HANDLE) -> BOOL;
    fn GlobalAlloc(flags: UINT, bytes: usize) -> HANDLE;
    fn GlobalLock(mem: HANDLE) -> *mut u8;
    fn GlobalUnlock(mem: HANDLE) -> BOOL;
}

#[link(name = "advapi32")]
extern "system" {
    fn OpenProcessToken(proc_h: HANDLE, access: DWORD, token: *mut HANDLE) -> BOOL;
    fn GetTokenInformation(
        token: HANDLE,
        class: u32,
        info: *mut core::ffi::c_void,
        len: DWORD,
        ret_len: *mut DWORD,
    ) -> BOOL;
}

#[link(name = "shell32")]
extern "system" {
    fn ShellExecuteW(
        hwnd: HWND,
        op: *const u16,
        file: *const u16,
        params: *const u16,
        dir: *const u16,
        show: i32,
    ) -> HINSTANCE;
}

#[link(name = "user32")]
extern "system" {
    fn OpenClipboard(hwnd: HWND) -> BOOL;
    fn CloseClipboard() -> BOOL;
    fn EmptyClipboard() -> BOOL;
    fn SetClipboardData(fmt: UINT, mem: HANDLE) -> HANDLE;
}

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

pub fn is_elevated() -> bool {
    unsafe {
        let mut token: HANDLE = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elev = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut ret: DWORD = 0;
        let ok = GetTokenInformation(
            token,
            TOKEN_ELEVATION_CLASS,
            (&mut elev as *mut TOKEN_ELEVATION).cast(),
            core::mem::size_of::<TOKEN_ELEVATION>() as DWORD,
            &mut ret,
        );
        CloseHandle(token);
        ok != 0 && elev.TokenIsElevated != 0
    }
}

pub fn relaunch_as_admin(extra_args: &str) -> bool {
    let exe = match std::env::current_exe() {
        Ok(p) => p,
        Err(_) => return false,
    };
    let dir = exe
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let op = wide("runas");
    let file = wide(&exe.to_string_lossy());
    let params = wide(extra_args);
    let wd = wide(&dir.to_string_lossy());
    let res = unsafe {
        ShellExecuteW(
            null_mut(),
            op.as_ptr(),
            file.as_ptr(),
            params.as_ptr(),
            wd.as_ptr(),
            SW_SHOWNORMAL,
        )
    };
    (res as isize) > 32
}

pub fn open_path(path: &Path) {
    let op = wide("open");
    let file = wide(&path.to_string_lossy());
    let wd = path.parent().map(|p| wide(&p.to_string_lossy()));
    let wd_ptr = wd.as_ref().map(|v| v.as_ptr()).unwrap_or(null());
    unsafe {
        ShellExecuteW(
            null_mut(),
            op.as_ptr(),
            file.as_ptr(),
            null(),
            wd_ptr,
            SW_SHOWNORMAL,
        );
    }
}

pub fn spawn_launcher_with_proxy(exe: &Path, proxy_port: Option<u16>) -> Result<(), String> {
    let Some(port) = proxy_port else {
        open_path(exe);
        return Ok(());
    };
    let proxy_url = format!("http://127.0.0.1:{}", port);
    let mut cmd = Command::new(exe);
    if let Some(dir) = exe.parent() {
        cmd.current_dir(dir);
    }
    cmd.env("HTTP_PROXY", &proxy_url)
        .env("HTTPS_PROXY", &proxy_url)
        .env("http_proxy", &proxy_url)
        .env("https_proxy", &proxy_url)
        .env("NO_PROXY", "127.0.0.1,localhost")
        .env("no_proxy", "127.0.0.1,localhost");
    cmd.spawn().map(|_| ()).map_err(|e| e.to_string())
}

pub fn open_url(url: &str) {
    let op = wide("open");
    let target = wide(url);
    unsafe {
        ShellExecuteW(
            null_mut(),
            op.as_ptr(),
            target.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        );
    }
}

pub fn set_clipboard_text(text: &str) {
    let data = wide(text);
    let byte_len = data.len() * 2;
    unsafe {
        if OpenClipboard(null_mut()) == 0 {
            return;
        }
        EmptyClipboard();
        let hmem = GlobalAlloc(GMEM_MOVEABLE, byte_len);
        if !hmem.is_null() {
            let dst = GlobalLock(hmem).cast::<u16>();
            if !dst.is_null() {
                core::ptr::copy_nonoverlapping(data.as_ptr(), dst, data.len());
                GlobalUnlock(hmem);
                SetClipboardData(CF_UNICODETEXT, hmem);
            }
        }
        CloseClipboard();
    }
}

pub fn local_hms() -> String {
    #[repr(C)]
    struct SYSTEMTIME {
        wYear: u16,
        wMonth: u16,
        wDayOfWeek: u16,
        wDay: u16,
        wHour: u16,
        wMinute: u16,
        wSecond: u16,
        wMilliseconds: u16,
    }
    extern "system" {
        fn GetLocalTime(st: *mut SYSTEMTIME);
    }
    let mut st = SYSTEMTIME {
        wYear: 0,
        wMonth: 0,
        wDayOfWeek: 0,
        wDay: 0,
        wHour: 0,
        wMinute: 0,
        wSecond: 0,
        wMilliseconds: 0,
    };
    unsafe {
        GetLocalTime(&mut st);
    }
    format!("{:02}:{:02}:{:02}", st.wHour, st.wMinute, st.wSecond)
}

pub fn workspace_root() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn join_log_root() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\"))
        .join(r"OpenWatch\PlayerClient\installs")
}

pub fn ps_quote(arg: &str) -> String {
    if arg.is_empty() {
        return "''".to_string();
    }
    if arg
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':' | '/'))
    {
        return arg.to_string();
    }
    format!("'{}'", arg.replace('\'', "''"))
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(c),
        }
    }
    out
}

pub fn json_str_field(json: &str, key: &str) -> Option<String> {
    let pat = format!("\"{}\":", key);
    let idx = json.find(&pat)?;
    let rest = json[idx + pat.len()..].trim_start();
    if let Some(s) = rest.strip_prefix('"') {
        let mut out = String::new();
        let mut chars = s.chars();
        while let Some(c) = chars.next() {
            if c == '\\' {
                if let Some(esc) = chars.next() {
                    out.push(esc);
                }
            } else if c == '"' {
                return Some(out);
            } else {
                out.push(c);
            }
        }
        None
    } else {
        let end = rest.find([',', '}', ']', '\r', '\n']).unwrap_or(rest.len());
        Some(rest[..end].trim().to_string())
    }
}

// ---------------------------------------------------------------------------
// Data Models
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AccelMode {
    Leigod,
    Uu,
    Direct,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LauncherOption {
    pub label: String,
    pub path: PathBuf,
}

impl std::fmt::Display for LauncherOption {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.label)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct RegionOption {
    pub key: &'static str,
    pub short_name: &'static str,
    pub label: &'static str,
}

impl std::fmt::Display for RegionOption {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.label)
    }
}

pub const REGIONS: [RegionOption; 9] = [
    RegionOption { key: "sh",  short_name: "国服上海", label: "国服上海 (SH · 腾讯云 150.158)" },
    RegionOption { key: "cn",  short_name: "国服电信/济南", label: "国服电信 / 济南 (CN · 202.189 / 43.249)" },
    RegionOption { key: "sg",  short_name: "新加坡",   label: "新加坡 (SG · 海外低延迟)" },
    RegionOption { key: "jp",  short_name: "日服",     label: "日服 (JP · 预置/自建日服)" },
    RegionOption { key: "kr",  short_name: "韩服",     label: "韩服 (KR · 预置/自建韩服)" },
    RegionOption { key: "tw",  short_name: "港台",     label: "港台服 (TW/HK · 预置/自建港台)" },
    RegionOption { key: "na",  short_name: "北美",     label: "北美 (NA · 美西洛杉矶 / Glorp)" },
    RegionOption { key: "eu",  short_name: "欧洲",     label: "欧洲 (EU · 法兰克福 1/2)" },
    RegionOption { key: "oce", short_name: "澳服",     label: "大洋洲 (OCE · 新西兰)" },
];

pub struct GuideServerRow {
    pub tag: &'static str,
    pub name: &'static str,
    pub note: &'static str,
    pub addr: &'static str,
    pub code: &'static str,
    pub region_key: &'static str,
}

pub const GUIDE_SERVERS: [GuideServerRow; 8] = [
    GuideServerRow { tag: "CN-CT", name: "国服电信 BGP (山东/北京)", note: "直连 ~33ms · 0% 丢包 · 热门国服", addr: "202.189.21.244:13726", code: "", region_key: "cn" },
    GuideServerRow { tag: "CN-SH", name: "国服上海 (腾讯云)", note: "直连 ~27ms · 0% 丢包 · 华东首选", addr: "150.158.106.142:13726", code: "", region_key: "sh" },
    GuideServerRow { tag: "CN-JN", name: "国服济南 GBS", note: "直连 ~43ms · 官方内置", addr: "43.249.194.61:13726", code: "OW1-F32NT-JoPtb-xnVmx-wB7f8", region_key: "cn" },
    GuideServerRow { tag: "SG",    name: "新加坡 Triple Fault", note: "海外低延迟 · ~47ms 加速", addr: "35.213.172.108:13726", code: "12bff186ee59a59f1a738550", region_key: "sg" },
    GuideServerRow { tag: "NA-W",  name: "美西洛杉矶 NA West", note: "比美东快 ~60ms", addr: "172.233.155.136:13726", code: "east-d86196", region_key: "na" },
    GuideServerRow { tag: "NA-E",  name: "美东 Glorp NA East", note: "北美主力服 · 人数多", addr: "glorpwatch.duckdns.org:13726", code: "12345", region_key: "na" },
    GuideServerRow { tag: "EU",    name: "欧服法兰克福 1/2", note: "EU Frankfurt", addr: "35.207.93.2:13726", code: "53eeb88f93c33665ef9fbbda", region_key: "eu" },
    GuideServerRow { tag: "OCE",   name: "大洋洲 OCE", note: "新西兰 / 澳洲节点", addr: "203.84.232.104:13726", code: "openwatch", region_key: "oce" },
];

#[derive(Clone, Debug)]
pub struct UserConfig {
    pub launcher_path: String,
    pub game_path: String,
    pub leigod_path: String,
    pub uu_path: String,
    pub node_path: String,
    pub oopz_proxy_port: String,
    pub disclaimer_accepted: bool,
    pub auto_stop_on_exit: bool,
    pub with_launcher_update: bool,
}

impl Default for UserConfig {
    fn default() -> Self {
        Self {
            launcher_path: String::new(),
            game_path: String::new(),
            leigod_path: String::new(),
            uu_path: String::new(),
            node_path: String::new(),
            oopz_proxy_port: String::new(),
            disclaimer_accepted: false,
            auto_stop_on_exit: true,
            with_launcher_update: false,
        }
    }
}

impl UserConfig {
    pub fn config_file(root: &Path) -> PathBuf {
        root.join("openwatch_launcher_config.json")
    }

    pub fn load(root: &Path) -> Self {
        let path = Self::config_file(root);
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(_) => return Self::default(),
        };
        Self {
            launcher_path: json_str_field(&text, "launcher_path").unwrap_or_default(),
            game_path: json_str_field(&text, "game_path").unwrap_or_default(),
            leigod_path: json_str_field(&text, "leigod_path").unwrap_or_default(),
            uu_path: json_str_field(&text, "uu_path").unwrap_or_default(),
            node_path: json_str_field(&text, "node_path").unwrap_or_default(),
            oopz_proxy_port: json_str_field(&text, "oopz_proxy_port").unwrap_or_default(),
            disclaimer_accepted: json_str_field(&text, "disclaimer_accepted")
                .is_some_and(|v| v.eq_ignore_ascii_case("true")),
            auto_stop_on_exit: json_str_field(&text, "auto_stop_on_exit")
                .map(|v| !v.eq_ignore_ascii_case("false"))
                .unwrap_or(true),
            with_launcher_update: json_str_field(&text, "with_launcher_update")
                .is_some_and(|v| v.eq_ignore_ascii_case("true")),
        }
    }

    pub fn save(&self, root: &Path) -> Result<(), String> {
        let json = format!(
            "{{\n  \"launcher_path\": \"{}\",\n  \"game_path\": \"{}\",\n  \"leigod_path\": \"{}\",\n  \"uu_path\": \"{}\",\n  \"node_path\": \"{}\",\n  \"oopz_proxy_port\": \"{}\",\n  \"disclaimer_accepted\": {},\n  \"auto_stop_on_exit\": {},\n  \"with_launcher_update\": {}\n}}\n",
            json_escape(&self.launcher_path),
            json_escape(&self.game_path),
            json_escape(&self.leigod_path),
            json_escape(&self.uu_path),
            json_escape(&self.node_path),
            json_escape(&self.oopz_proxy_port),
            if self.disclaimer_accepted { "true" } else { "false" },
            if self.auto_stop_on_exit { "true" } else { "false" },
            if self.with_launcher_update { "true" } else { "false" },
        );
        std::fs::write(Self::config_file(root), json).map_err(|e| e.to_string())
    }

    pub fn parsed_oopz_port(&self) -> Option<u16> {
        let s = self.oopz_proxy_port.trim();
        if s.is_empty() || s == "0" {
            return None;
        }
        s.parse::<u16>().ok().filter(|&p| p > 0)
    }

    pub fn append_ps_args(&self, args: &mut Vec<String>) {
        let lg = self.leigod_path.trim();
        if !lg.is_empty() {
            args.push("-LeigodDir".into());
            args.push(lg.into());
        }
        let uu = self.uu_path.trim();
        if !uu.is_empty() {
            args.push("-UuDir".into());
            args.push(uu.into());
        }
        let nd = self.node_path.trim();
        if !nd.is_empty() {
            args.push("-NodeExe".into());
            args.push(nd.into());
        }
        let gm = self.game_path.trim();
        if !gm.is_empty() {
            args.push("-GameExe".into());
            args.push(gm.into());
        }
    }
}

#[derive(Clone, Default, Debug)]
pub struct StatusSnapshot {
    pub admin: bool,
    pub accel_available: bool,
    pub mihomo_exists: bool,
    pub mihomo_tun_up: bool,
    pub node_exists: bool,
    pub leigod_running: bool,
    pub leigod_log_found: bool,
    pub uu_running: bool,
    pub uu_installed: bool,
    pub uu_active_game: Option<String>,
    pub oopz_proxy_port: Option<u16>,
    pub bnet_running: bool,
    pub clash_tun_up: bool,
    pub ow_pid: Option<u32>,
    pub launcher_server: Option<String>,
    pub detected_region: Option<String>,
    pub game_path: Option<String>,
    pub launch_args: Option<String>,
    pub active_provider: Option<String>,
    pub active_region: Option<String>,
}

#[derive(Debug, Clone)]
pub enum WorkerEvent {
    Log(String),
    Done { code: i32, launch_after: Option<PathBuf> },
}

// ---------------------------------------------------------------------------
// Discovery & System Probing
// ---------------------------------------------------------------------------

pub fn discover_launchers(root: &Path, cfg: &UserConfig) -> Vec<LauncherOption> {
    let mut found: Vec<(std::time::SystemTime, String, PathBuf)> = Vec::new();
    let mut push_if_exists = |label: String, path: PathBuf| {
        if path.exists() && !found.iter().any(|(_, _, p)| p == &path) {
            let mtime = std::fs::metadata(&path)
                .and_then(|m| m.modified())
                .unwrap_or(std::time::UNIX_EPOCH);
            found.push((mtime, label, path));
        }
    };

    let custom = cfg.launcher_path.trim().trim_matches('"');
    if !custom.is_empty() {
        let p = PathBuf::from(custom);
        if p.exists() {
            let name = p
                .parent()
                .and_then(|d| d.file_name())
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            push_if_exists(format!("自定义启动器 ({})", name), p);
        }
    }

    push_if_exists("OpenWatch 启动器（同目录）".into(), root.join("OpenWatchLauncher.exe"));

    let mut scan_dirs: Vec<(PathBuf, bool)> = vec![(root.to_path_buf(), false)];
    if let Some(parent) = root.parent() {
        scan_dirs.push((parent.to_path_buf(), true));
    }

    for (dir, is_parent) in scan_dirs {
        if is_parent {
            push_if_exists("OpenWatch 启动器（上级目录）".into(), dir.join("OpenWatchLauncher.exe"));
        }
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if !p.is_dir() {
                    continue;
                }
                let name = entry.file_name().to_string_lossy().to_string();
                if !name.to_ascii_lowercase().starts_with("openwatchlauncher") {
                    continue;
                }
                let scope = if is_parent { "上级目录" } else { "内置" };
                let label = if let Some(ver) = name.strip_prefix("OpenWatchLauncher-") {
                    format!("OpenWatch {}（{}）", ver, scope)
                } else {
                    format!("OpenWatch（{} · {}）", name, scope)
                };
                push_if_exists(label.clone(), p.join("windows-gui").join("OpenWatchLauncher.exe"));
                push_if_exists(label, p.join("OpenWatchLauncher.exe"));
            }
        }
    }

    found.sort_by(|a, b| {
        let a_new = a.1.contains("v1.");
        let b_new = b.1.contains("v1.");
        b_new.cmp(&a_new).then_with(|| b.0.cmp(&a.0))
    });

    let mut out: Vec<LauncherOption> = found
        .into_iter()
        .map(|(_, label, path)| LauncherOption { label, path })
        .collect();
    if out.is_empty() {
        out.push(LauncherOption {
            label: "未检测到启动器（请点右侧浏览...）".into(),
            path: root.join("OpenWatchLauncher.exe"),
        });
    }
    out
}

pub fn read_player_client_settings() -> (Option<String>, Option<String>, Option<String>) {
    let settings = match std::env::var_os("LOCALAPPDATA") {
        Some(dir) => PathBuf::from(dir).join(r"OpenWatch\PlayerClient\settings.json"),
        None => return (None, None, None),
    };
    let text = match std::fs::read_to_string(settings) {
        Ok(t) => t,
        Err(_) => return (None, None, None),
    };
    (
        json_str_field(&text, "server"),
        json_str_field(&text, "game"),
        json_str_field(&text, "launchArgs"),
    )
}

pub fn map_server_to_region(server: &str) -> Option<&'static str> {
    let s = server.trim().to_ascii_lowercase();
    if s.is_empty() {
        return None;
    }
    let host = s.split(':').next().unwrap_or(&s);
    match host {
        "150.158.106.142" => Some("sh"),
        "202.189.21.244" | "43.249.194.61" => Some("cn"),
        "35.213.172.108" => Some("sg"),
        "glorpwatch.duckdns.org"
        | "132.145.201.135"
        | "159.195.232.123"
        | "172.234.43.81"
        | "172.233.155.136" => Some("na"),
        "35.207.93.2" | "104.111.32.148" | "62.83.128.108" | "188.186.15.103" => Some("eu"),
        "203.84.232.104" => Some("oce"),
        _ => {
            if s.contains("shanghai") || server.contains("上海") {
                Some("sh")
            } else if s.contains("china")
                || s.contains("gbs")
                || server.contains("国服")
                || server.contains("济南")
            {
                Some("cn")
            } else if s.contains("singapore") || s.contains("-sg") {
                Some("sg")
            } else if s.contains("japan")
                || s.contains("tokyo")
                || s.contains("osaka")
                || s.contains("-jp")
            {
                Some("jp")
            } else if s.contains("korea") || s.contains("seoul") || s.contains("-kr") {
                Some("kr")
            } else if s.contains("taiwan")
                || s.contains("taipei")
                || s.contains("hong")
                || s.contains("-hk")
                || s.contains("-tw")
            {
                Some("tw")
            } else if s.contains("glorp") || s.contains("na ") || s.contains("us-") {
                Some("na")
            } else if s.contains("frankfurt") || s.contains("eu") {
                Some("eu")
            } else if s.contains("oce") || s.contains("sydney") {
                Some("oce")
            } else {
                None
            }
        }
    }
}

pub fn region_short_name(key: &str) -> &'static str {
    REGIONS
        .iter()
        .find(|r| r.key == key)
        .map(|r| r.short_name)
        .unwrap_or("未知")
}

pub fn region_by_key(key: &str) -> RegionOption {
    REGIONS
        .iter()
        .copied()
        .find(|r| r.key == key)
        .unwrap_or(REGIONS[0])
}

pub fn read_active_accel_state(root: &Path) -> (Option<String>, Option<String>, Option<String>) {
    let state_dir = root.join(r"accelerator_adapt\state");
    let active_file = state_dir.join("active-accel.json");
    if let Ok(text) = std::fs::read_to_string(&active_file) {
        let p = json_str_field(&text, "provider").filter(|v| !v.is_empty());
        let r = json_str_field(&text, "region").filter(|v| !v.is_empty());
        let f = json_str_field(&text, "frontend").filter(|v| !v.is_empty());
        if p.is_some() || r.is_some() {
            return (p, r, f);
        }
    }
    if let Ok(text) = std::fs::read_to_string(state_dir.join("leigod-node.json")) {
        if let Some(r) = json_str_field(&text, "region").filter(|v| !v.is_empty()) {
            return (Some("leigod".into()), Some(r), None);
        }
    }
    if let Ok(r) = std::fs::read_to_string(state_dir.join("uu-region.txt")) {
        let t = r.trim().to_string();
        if !t.is_empty() {
            return (Some("uu".into()), Some(t), None);
        }
    }
    (None, None, None)
}

pub fn run_ps_capture(script: &str) -> Result<String, String> {
    let wrapped = format!(
        "[Console]::OutputEncoding=[Text.Encoding]::UTF8; $OutputEncoding=[Text.Encoding]::UTF8; {}",
        script
    );
    let out = Command::new("powershell.exe")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &wrapped])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    if out.status.success() {
        Ok(stdout)
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr).to_string();
        Err(format!("{}{}", stdout, stderr))
    }
}

pub fn apply_game_path_and_tank_region(game_exe: &Path) -> Result<String, String> {
    let gp = ps_quote(&game_exe.to_string_lossy());
    let ps = format!(
        r#"
$dir = Join-Path $env:LOCALAPPDATA 'OpenWatch\PlayerClient'
New-Item -ItemType Directory -Path $dir -Force | Out-Null
$f = Join-Path $dir 'settings.json'
if (Test-Path -LiteralPath $f) {{
    $obj = [IO.File]::ReadAllText($f, [Text.Encoding]::UTF8) | ConvertFrom-Json
}} else {{
    $obj = [pscustomobject]@{{}}
}}
$obj | Add-Member -NotePropertyName 'game' -NotePropertyValue {gp} -Force
$cur = ''
if ($obj.PSObject.Properties['launchArgs'] -and $obj.launchArgs) {{ $cur = [string]$obj.launchArgs }}
$fixed = $cur -replace '-\s+-tank_Region', '--tank_Region'
if ($fixed -notmatch '--tank_Region=') {{
    $fixed = if ([string]::IsNullOrWhiteSpace($fixed)) {{ '--tank_Region=US' }} else {{ ($fixed.Trim() + ' --tank_Region=US') }}
}}
$obj | Add-Member -NotePropertyName 'launchArgs' -NotePropertyValue $fixed -Force
$json = $obj | ConvertTo-Json -Depth 10
[IO.File]::WriteAllText($f, $json + "`n", (New-Object Text.UTF8Encoding($false)))
Write-Output $fixed
"#
    );
    run_ps_capture(&ps).map(|s| s.trim().to_string())
}

pub fn apply_tank_region_fix() -> Result<String, String> {
    let ps = r#"
$dir = Join-Path $env:LOCALAPPDATA 'OpenWatch\PlayerClient'
New-Item -ItemType Directory -Path $dir -Force | Out-Null
$f = Join-Path $dir 'settings.json'
if (Test-Path -LiteralPath $f) {
    $obj = [IO.File]::ReadAllText($f, [Text.Encoding]::UTF8) | ConvertFrom-Json
} else {
    $obj = [pscustomobject]@{}
}
$cur = ''
if ($obj.PSObject.Properties['launchArgs'] -and $obj.launchArgs) { $cur = [string]$obj.launchArgs }
$fixed = $cur -replace '-\s+-tank_Region', '--tank_Region'
if ($fixed -notmatch '--tank_Region=') {
    $fixed = if ([string]::IsNullOrWhiteSpace($fixed)) { '--tank_Region=US' } else { ($fixed.Trim() + ' --tank_Region=US') }
}
$obj | Add-Member -NotePropertyName 'launchArgs' -NotePropertyValue $fixed -Force
$json = $obj | ConvertTo-Json -Depth 10
[IO.File]::WriteAllText($f, $json + "`n", (New-Object Text.UTF8Encoding($false)))
Write-Output $fixed
"#;
    run_ps_capture(ps).map(|s| s.trim().to_string())
}

pub fn detect_node_exe(accel_root: &Path, custom_node: &str) -> Option<PathBuf> {
    let custom = custom_node.trim().trim_matches('"');
    if !custom.is_empty() {
        let cp = PathBuf::from(custom);
        if cp.is_dir() {
            let np = cp.join("node.exe");
            if np.exists() {
                return Some(np);
            }
        } else if cp.exists() {
            return Some(cp);
        }
    }
    if let Some(p) = std::env::var_os("OPENWATCH_NODE") {
        let pb = PathBuf::from(p);
        if pb.exists() {
            return Some(pb);
        }
    }
    let mut cands = vec![accel_root.join(r"runtime\node\node.exe")];
    if let Some(pf) = std::env::var_os("ProgramFiles") {
        cands.push(PathBuf::from(pf).join(r"nodejs\node.exe"));
    }
    if let Some(pf86) = std::env::var_os("ProgramFiles(x86)") {
        cands.push(PathBuf::from(pf86).join(r"nodejs\node.exe"));
    }
    if let Some(la) = std::env::var_os("LOCALAPPDATA") {
        cands.push(PathBuf::from(la).join(r"Programs\nodejs\node.exe"));
    }
    for c in cands {
        if c.exists() {
            return Some(c);
        }
    }
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let p = dir.join("node.exe");
            if p.exists() {
                return Some(p);
            }
        }
    }
    None
}

fn probe_tcp_localhost(port: u16, timeout_ms: u64) -> bool {
    use std::net::{Ipv4Addr, SocketAddr, TcpStream};
    use std::time::Duration;
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    TcpStream::connect_timeout(&addr, Duration::from_millis(timeout_ms)).is_ok()
}

pub fn detect_leigod_log_dir(custom: &str) -> Option<PathBuf> {
    let check_base = |input: &Path| -> Option<PathBuf> {
        if !input.exists() {
            return None;
        }
        let base = if input.is_dir() {
            input.to_path_buf()
        } else {
            input.parent()?.to_path_buf()
        };
        if base
            .file_name()
            .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("llogs"))
        {
            return Some(base);
        }
        let sub = base.join(r"resources\llogs");
        if sub.is_dir() {
            return Some(sub);
        }
        if let Some(parent) = base.parent() {
            let sub2 = parent.join(r"resources\llogs");
            if sub2.is_dir() {
                return Some(sub2);
            }
        }
        None
    };
    let c = custom.trim().trim_matches('"');
    if !c.is_empty() {
        if let Some(found) = check_base(Path::new(c)) {
            return Some(found);
        }
    }
    for drive in ["C:", "D:", "E:", "F:", "G:"] {
        for rel in [
            r"Program Files (x86)\LeiGod_Acc\resources\llogs",
            r"Program Files\LeiGod_Acc\resources\llogs",
            r"LeiGod_Acc\resources\llogs",
            r"LeiGod\resources\llogs",
            r"雷神加速器\resources\llogs",
        ] {
            let p = PathBuf::from(format!(r"{}\{}", drive, rel));
            if p.is_dir() {
                return Some(p);
            }
        }
    }
    None
}

pub fn detect_uu_dir(custom: &str) -> Option<PathBuf> {
    let c = custom.trim().trim_matches('"');
    if !c.is_empty() {
        let p = PathBuf::from(c);
        if p.exists() {
            return Some(if p.is_dir() {
                p
            } else {
                p.parent().unwrap_or(&p).to_path_buf()
            });
        }
    }
    for drive in ["C:", "D:", "E:", "F:", "G:"] {
        for rel in [
            r"Program Files (x86)\Netease\UU",
            r"Program Files\Netease\UU",
            r"Netease\UU",
            r"UU",
        ] {
            let p = PathBuf::from(format!(r"{}\{}", drive, rel));
            if p.is_dir() {
                return Some(p);
            }
        }
    }
    None
}

pub fn detect_oopz_proxy_port(override_port: Option<u16>) -> Option<u16> {
    if let Some(p) = override_port {
        return Some(p);
    }
    if let Ok(out) = Command::new("reg")
        .args([
            "query",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings",
            "/v",
            "ProxyServer",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            for tok in text.split(|c: char| c.is_whitespace() || c == ';' || c == '=') {
                if let Some(rest) = tok
                    .strip_prefix("127.0.0.1:")
                    .or_else(|| tok.strip_prefix("localhost:"))
                {
                    if let Ok(port) = rest.parse::<u16>() {
                        if port > 0 && probe_tcp_localhost(port, 120) {
                            return Some(port);
                        }
                    }
                }
            }
        }
    }
    for port in [7897u16, 7890, 7891, 10808, 10809, 2080] {
        if probe_tcp_localhost(port, 80) {
            return Some(port);
        }
    }
    None
}

pub fn collect_status(root: &Path, uu_cli: &Path, cfg: &UserConfig) -> StatusSnapshot {
    let mut s = StatusSnapshot::default();
    let accel_root = root.join("accelerator_adapt");
    s.admin = is_elevated();
    s.accel_available = accel_root.join(r"scripts\OpenWatchAccel.ps1").exists();
    s.mihomo_exists = accel_root.join(r"bin\mihomo.exe").exists();
    s.node_exists = detect_node_exe(&accel_root, &cfg.node_path).is_some();
    s.leigod_log_found = detect_leigod_log_dir(&cfg.leigod_path).is_some();
    s.uu_installed = detect_uu_dir(&cfg.uu_path).is_some();
    s.oopz_proxy_port = detect_oopz_proxy_port(cfg.parsed_oopz_port());
    let (srv, gp, la) = read_player_client_settings();
    s.detected_region = srv
        .as_deref()
        .and_then(map_server_to_region)
        .map(|k| k.to_string());
    s.launcher_server = srv;
    s.game_path = gp;
    s.launch_args = la;
    let (ap, ar, _af) = read_active_accel_state(root);
    s.active_provider = ap;
    s.active_region = ar;

    let probe = r#"
$lg = @(Get-Process -Name leigod,leishenSdk -ErrorAction SilentlyContinue).Count -gt 0
$uu = @(Get-Process -Name uu,uu_service -ErrorAction SilentlyContinue).Count -gt 0
$bn = @(Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.ProcessName -eq 'Battle.net' }).Count -gt 0
$ct = @(Get-NetAdapter -ErrorAction SilentlyContinue | Where-Object { $_.Status -eq 'Up' -and $_.Name -match 'Meta' }).Count -gt 0
$mt = @(Get-NetAdapter -ErrorAction SilentlyContinue | Where-Object { $_.Status -eq 'Up' -and $_.Name -eq 'OWAccel' }).Count -gt 0
$ow = Get-Process -Name Overwatch -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty Id
"lg=$lg;uu=$uu;bn=$bn;ct=$ct;mt=$mt;ow=$ow"
"#;
    if let Ok(out) = run_ps_capture(probe) {
        let line = out.lines().rev().find(|l| l.contains("lg=")).unwrap_or("");
        for kv in line.trim().split(';') {
            if let Some((k, v)) = kv.split_once('=') {
                match k {
                    "lg" => s.leigod_running = v.eq_ignore_ascii_case("True"),
                    "uu" => s.uu_running = v.eq_ignore_ascii_case("True"),
                    "bn" => s.bnet_running = v.eq_ignore_ascii_case("True"),
                    "ct" => s.clash_tun_up = v.eq_ignore_ascii_case("True"),
                    "mt" => s.mihomo_tun_up = v.eq_ignore_ascii_case("True"),
                    "ow" => s.ow_pid = v.parse().ok(),
                    _ => {}
                }
            }
        }
    }

    if s.uu_running && uu_cli.exists() {
        if let Ok(out) = Command::new(uu_cli)
            .args(["--json", "status"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        {
            if out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout);
                if let Some(name) = json_str_field(&text, "gameName") {
                    if !name.is_empty() {
                        let ping = json_str_field(&text, "ping").unwrap_or_default();
                        s.uu_active_game = Some(if ping.is_empty() {
                            name
                        } else {
                            format!("{} ({} ms)", name, ping)
                        });
                    }
                }
            }
        }
    }

    s
}

pub fn spawn_accel_worker(
    accel_script: PathBuf,
    args: Vec<String>,
    launch_after: Option<PathBuf>,
    tx: Sender<WorkerEvent>,
) {
    let script_q = ps_quote(&accel_script.to_string_lossy());
    let joined = args.iter().map(|a| ps_quote(a)).collect::<Vec<_>>().join(" ");
    let cmd_str = format!(
        "[Console]::OutputEncoding=[Text.Encoding]::UTF8; $OutputEncoding=[Text.Encoding]::UTF8; & {} {}",
        script_q, joined
    );

    thread::spawn(move || {
        let mut child = match Command::new("powershell.exe")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &cmd_str])
            .creation_flags(CREATE_NO_WINDOW)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
        {
            Ok(c) => c,
            Err(e) => {
                let _ = tx.send(WorkerEvent::Log(format!("[ERR] 无法启动 PowerShell: {}", e)));
                let _ = tx.send(WorkerEvent::Done {
                    code: 1,
                    launch_after: None,
                });
                return;
            }
        };

        if let Some(stdout) = child.stdout.take() {
            let tx_out = tx.clone();
            thread::spawn(move || {
                for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                    if !line.trim().is_empty() {
                        let _ = tx_out.send(WorkerEvent::Log(line));
                    }
                }
            });
        }
        if let Some(stderr) = child.stderr.take() {
            let tx_err = tx.clone();
            thread::spawn(move || {
                for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                    if !line.trim().is_empty() {
                        let _ = tx_err.send(WorkerEvent::Log(format!("[ERR] {}", line)));
                    }
                }
            });
        }

        let code = child.wait().ok().and_then(|s| s.code()).unwrap_or(1);
        thread::sleep(std::time::Duration::from_millis(120));
        let _ = tx.send(WorkerEvent::Done { code, launch_after });
    });
}

pub fn spawn_standalone_doctor_worker(
    launchers: Vec<(String, bool)>,
    snap: StatusSnapshot,
    tx: Sender<WorkerEvent>,
) {
    thread::spawn(move || {
        use std::net::{TcpStream, ToSocketAddrs};
        use std::time::{Duration, Instant};

        if let Some((p, ok)) = launchers.first() {
            let _ = tx.send(WorkerEvent::Log(format!(
                "[启动器] {} ({})",
                p,
                if *ok { "已就绪" } else { "缺失" }
            )));
        }
        match snap.game_path.as_deref() {
            Some(gp) if gp.to_ascii_lowercase().ends_with("overwatch launcher.exe") => {
                let _ = tx.send(WorkerEvent::Log(
                    "[游戏本体] ⚠ 选错了 Overwatch Launcher.exe，请在启动器 Settings 改为 Overwatch\\_retail_\\Overwatch.exe！"
                        .into(),
                ));
            }
            Some(gp) if Path::new(gp).exists() => {
                let _ = tx.send(WorkerEvent::Log(format!("[游戏本体] ✓ 已就绪: {}", gp)));
            }
            Some(gp) => {
                let _ = tx.send(WorkerEvent::Log(format!("[游戏本体] × 路径不存在: {}", gp)));
            }
            None => {
                let _ = tx.send(WorkerEvent::Log(
                    "[游戏本体] ○ 尚未在 OpenWatch 启动器 Settings 中设置 Overwatch.exe 路径".into(),
                ));
            }
        }
        let args_ok = snap
            .launch_args
            .as_deref()
            .is_some_and(|a| a.contains("--tank_Region=") && !a.contains("- -tank_Region"));
        let _ = tx.send(WorkerEvent::Log(format!(
            "[防黑屏] {}",
            if args_ok {
                "✓ --tank_Region=US 已配置"
            } else {
                "× 尚未配置 --tank_Region=US（可点「一键补全防黑屏」）"
            }
        )));
        let _ = tx.send(WorkerEvent::Log(format!(
            "[战网冲突] {}",
            if snap.bnet_running {
                "⚠ 暴雪战网正在运行，请彻底退出托盘图标"
            } else {
                "✓ 无冲突"
            }
        )));

        let targets = [
            ("国服上海 (腾讯云)", "150.158.106.142:13726"),
            ("国服济南 GBS' Server", "43.249.194.61:13726"),
            ("新加坡 Triple Fault", "35.213.172.108:13726"),
            ("美东 Glorp (NA East)", "glorpwatch.duckdns.org:13726"),
        ];
        for (name, addr) in targets {
            let start = Instant::now();
            let res = addr
                .to_socket_addrs()
                .ok()
                .and_then(|mut it| it.next())
                .map(|sa| TcpStream::connect_timeout(&sa, Duration::from_millis(2500)));
            match res {
                Some(Ok(_)) => {
                    let _ = tx.send(WorkerEvent::Log(format!(
                        "[直连测速] {} ({}) → {:.0} ms",
                        name,
                        addr,
                        start.elapsed().as_secs_f64() * 1000.0
                    )));
                }
                _ => {
                    let _ = tx.send(WorkerEvent::Log(format!(
                        "[直连测速] {} ({}) → 超时或无法直连",
                        name, addr
                    )));
                }
            }
        }
        let _ = tx.send(WorkerEvent::Done {
            code: 0,
            launch_after: None,
        });
    });
}
