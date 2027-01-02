#![allow(dead_code)]

use crate::backend::{
    apply_game_path_and_tank_region, detect_node_exe, discover_launchers, json_str_field,
    UserConfig,
};
use std::ffi::OsStr;
use std::fs::File;
use std::io::{BufReader, Read};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::thread;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub const DEFAULT_OPENWATCH_ORIGIN: &str = "http://172.234.43.81/openwatch";
pub const EXPECTED_OW1_ARCHIVE_SIZE: u64 = 27_710_552_582;
pub const EXPECTED_OW1_ARCHIVE_MD5: &str = "a1bce8df5ca3b7f5ab21aed60b18257b";
pub const MIN_EXTRACT_FREE_BYTES: u64 = 29 * 1024 * 1024 * 1024; // 29 GiB

const MIHOMO_FALLBACK_VER: &str = "v1.19.36";
const MIHOMO_FALLBACK_URL: &str = "https://github.com/MetaCubeX/mihomo/releases/download/v1.19.36/mihomo-windows-amd64-compatible-v1.19.36.zip";
const NODE_FALLBACK_VER: &str = "v24.12.0";
const SEVEN_ZR_URL: &str = "https://www.7-zip.org/a/7zr.exe";

#[link(name = "kernel32")]
extern "system" {
    fn GetDiskFreeSpaceExW(
        directory: *const u16,
        free_bytes_available: *mut u64,
        total_bytes: *mut u64,
        total_free_bytes: *mut u64,
    ) -> i32;
}

pub fn disk_free_bytes(path: &Path) -> Option<u64> {
    let mut probe = path.to_path_buf();
    while !probe.exists() {
        if !probe.pop() {
            break;
        }
    }
    let dir_str = if probe.as_os_str().is_empty() {
        path.to_string_lossy().to_string()
    } else {
        probe.to_string_lossy().to_string()
    };
    let wide: Vec<u16> = OsStr::new(&dir_str)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut avail: u64 = 0;
    let mut total: u64 = 0;
    let mut free: u64 = 0;
    let ok = unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut avail, &mut total, &mut free) };
    if ok != 0 {
        Some(avail)
    } else {
        None
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DownloadChannel {
    Auto,
    LocalProxy,
    LeigodSocks,
    DirectOrMirror,
}

impl std::fmt::Display for DownloadChannel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Auto => write!(f, "自动优选（代理 / 雷神 / 国内镜像）"),
            Self::LocalProxy => write!(f, "仅走本机代理（Clash 等）"),
            Self::LeigodSocks => write!(f, "仅走雷神加速专线（127.0.0.1:17894）"),
            Self::DirectOrMirror => write!(f, "直连 / 国内开源镜像源"),
        }
    }
}

pub const DOWNLOAD_CHANNELS: [DownloadChannel; 4] = [
    DownloadChannel::Auto,
    DownloadChannel::LocalProxy,
    DownloadChannel::LeigodSocks,
    DownloadChannel::DirectOrMirror,
];

#[derive(Clone, Debug, Default)]
pub struct ComponentInventory {
    pub launcher_found: bool,
    pub launcher_label: String,
    pub mihomo_ready: bool,
    pub node_ready: bool,
    pub node_portable: bool,
    pub seven_zip_path: Option<PathBuf>,
    pub leigod_oss_ready: bool,
    pub uu_cli_ready: bool,
}

impl ComponentInventory {
    pub fn missing_downloadable_count(&self) -> usize {
        let mut n = 0;
        if !self.mihomo_ready {
            n += 1;
        }
        if !self.node_ready {
            n += 1;
        }
        if self.seven_zip_path.is_none() {
            n += 1;
        }
        n
    }
}

#[derive(Clone, Debug)]
pub struct LauncherReleaseInfo {
    pub origin: String,
    pub version: String,
    pub zip_rel: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Clone, Debug)]
pub struct GameArchiveInfo {
    pub path: PathBuf,
    pub size_bytes: u64,
    pub size_exact_match: bool,
    pub needs_suffix_fix: bool,
    pub cleaned_name: Option<String>,
}

#[derive(Clone, Debug)]
pub enum InstallEvent {
    Log(String),
    Progress { pct: f32, detail: String },
    ReleaseChecked(LauncherReleaseInfo),
    ArchiveRenamed(PathBuf),
    GameConfigured(PathBuf),
    Done { ok: bool, summary: String },
}

#[derive(Clone, Debug)]
pub enum InstallTask {
    CheckLauncherUpdate,
    DownloadOpenWatchLauncher,
    DownloadMihomo,
    DownloadPortableNode,
    Download7zr,
    BootstrapAllMissing,
    VerifyGameArchiveMd5 { archive: PathBuf },
    ExtractGameArchive { archive: PathBuf, target_dir: PathBuf },
}

pub fn detect_seven_zip(root: &Path) -> Option<PathBuf> {
    let mut cands = vec![
        root.join(r"7z解压工具\7z.exe"),
        root.join(r"7z解压工具\7zr.exe"),
        root.join(r"accelerator_adapt\bin\7z.exe"),
        root.join(r"accelerator_adapt\bin\7zr.exe"),
    ];
    if let Some(parent) = root.parent() {
        cands.push(parent.join(r"7z解压工具\7z.exe"));
        cands.push(parent.join(r"7z解压工具\7zr.exe"));
    }
    if let Some(pf) = std::env::var_os("ProgramFiles") {
        cands.push(PathBuf::from(pf).join(r"7-Zip\7z.exe"));
    }
    if let Some(pf86) = std::env::var_os("ProgramFiles(x86)") {
        cands.push(PathBuf::from(pf86).join(r"7-Zip\7z.exe"));
    }
    for c in cands {
        if c.exists() {
            return Some(c);
        }
    }
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            for name in ["7z.exe", "7zr.exe"] {
                let p = dir.join(name);
                if p.exists() {
                    return Some(p);
                }
            }
        }
    }
    None
}

pub fn scan_components(root: &Path, cfg: &UserConfig) -> ComponentInventory {
    let acc = root.join("accelerator_adapt");
    let launchers = discover_launchers(root, cfg);
    let (launcher_found, launcher_label) = match launchers.first() {
        Some(l) if l.path.exists() => (true, l.label.clone()),
        _ => (false, "未检测到本地 OpenWatch 启动器".into()),
    };
    let node_portable = acc.join(r"runtime\node\node.exe").exists();
    let node_ready = node_portable || detect_node_exe(&acc, &cfg.node_path).is_some();
    ComponentInventory {
        launcher_found,
        launcher_label,
        mihomo_ready: acc.join(r"bin\mihomo.exe").exists(),
        node_ready,
        node_portable,
        seven_zip_path: detect_seven_zip(root),
        leigod_oss_ready: acc.join(r"bin\leigod-oss-core.exe").exists(),
        uu_cli_ready: acc.join(r"bin\uu-cli.exe").exists(),
    }
}

pub fn inspect_game_archive(path: &Path) -> Result<GameArchiveInfo, String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("无法读取文件信息：{}", e))?;
    let size_bytes = meta.len();
    let fname = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let lower = fname.to_ascii_lowercase();
    let cleaned = if lower.ends_with(".baiduyun.p.downloading") {
        Some(fname[..fname.len() - ".baiduyun.p.downloading".len()].to_string())
    } else if lower.ends_with(".downloading") {
        Some(fname[..fname.len() - ".downloading".len()].to_string())
    } else if lower.ends_with(".td") {
        Some(fname[..fname.len() - ".td".len()].to_string())
    } else {
        None
    };
    let needs_suffix_fix = cleaned.is_some();
    Ok(GameArchiveInfo {
        path: path.to_path_buf(),
        size_bytes,
        size_exact_match: size_bytes == EXPECTED_OW1_ARCHIVE_SIZE,
        needs_suffix_fix,
        cleaned_name: cleaned,
    })
}

pub fn fix_baidu_downloading_suffix(path: &Path) -> Result<PathBuf, String> {
    let info = inspect_game_archive(path)?;
    let Some(new_name) = info.cleaned_name else {
        return Ok(path.to_path_buf());
    };
    if !info.size_exact_match {
        return Err(format!(
            "当前文件大小为 {} 字节，与完整包 {} 字节不符（可能尚未下载完成），暂不自动改名。",
            info.size_bytes, EXPECTED_OW1_ARCHIVE_SIZE
        ));
    }
    let dst = path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(&new_name);
    if dst.exists() {
        return Err(format!("目标文件已存在：{}", dst.display()));
    }
    std::fs::rename(path, &dst).map_err(|e| {
        format!(
            "重命名失败（{}）。请先彻底退出百度网盘/迅雷客户端解除文件占用后再试。",
            e
        )
    })?;
    Ok(dst)
}

pub fn default_game_extract_dir(root: &Path) -> PathBuf {
    root.parent()
        .unwrap_or(root)
        .join("OverwatchClient")
}

pub fn is_potential_ow2_dir(dir: &Path) -> bool {
    let lower = dir.to_string_lossy().to_ascii_lowercase();
    if lower.contains("overwatch 2") || lower.contains("overwatch2") || lower.contains("steamapps") {
        return true;
    }
    // Check if an existing Overwatch.exe looks like a much newer OW2 install inside Program Files
    if lower.contains("program files") && dir.join(r"_retail_\Overwatch.exe").exists() {
        return true;
    }
    false
}

// ---------------------------------------------------------------------------
// Base64 + Pure-Rust SHA-256 (FIPS 180-4) & MD5 (RFC 1321)
// ---------------------------------------------------------------------------

pub fn base64_decode(input: &str) -> Result<Vec<u8>, String> {
    let mut vals = Vec::with_capacity(input.len());
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' => vals.push(b - b'A'),
            b'a'..=b'z' => vals.push(b - b'a' + 26),
            b'0'..=b'9' => vals.push(b - b'0' + 52),
            b'+' | b'-' => vals.push(62),
            b'/' | b'_' => vals.push(63),
            b'=' | b'\r' | b'\n' | b' ' | b'\t' => {}
            _ => return Err(format!("invalid base64 byte: {}", b)),
        }
    }
    let mut out = Vec::with_capacity(vals.len() * 3 / 4);
    let mut i = 0;
    while i + 1 < vals.len() {
        let a = vals[i];
        let b = vals[i + 1];
        out.push((a << 2) | (b >> 4));
        if i + 2 < vals.len() {
            let c = vals[i + 2];
            out.push((b << 4) | (c >> 2));
            if i + 3 < vals.len() {
                let d = vals[i + 3];
                out.push((c << 6) | d);
            }
        }
        i += 4;
    }
    Ok(out)
}

struct Sha256 {
    h: [u32; 8],
    buf: [u8; 64],
    buf_len: usize,
    total_len: u64,
}

impl Sha256 {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];

    fn new() -> Self {
        Self {
            h: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c,
                0x1f83d9ab, 0x5be0cd19,
            ],
            buf: [0; 64],
            buf_len: 0,
            total_len: 0,
        }
    }

    fn compress(&mut self, block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                block[i * 4],
                block[i * 4 + 1],
                block[i * 4 + 2],
                block[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = self.h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(Self::K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        self.h[0] = self.h[0].wrapping_add(a);
        self.h[1] = self.h[1].wrapping_add(b);
        self.h[2] = self.h[2].wrapping_add(c);
        self.h[3] = self.h[3].wrapping_add(d);
        self.h[4] = self.h[4].wrapping_add(e);
        self.h[5] = self.h[5].wrapping_add(f);
        self.h[6] = self.h[6].wrapping_add(g);
        self.h[7] = self.h[7].wrapping_add(h);
    }

    fn update(&mut self, mut data: &[u8]) {
        self.total_len += data.len() as u64;
        if self.buf_len > 0 {
            let take = (64 - self.buf_len).min(data.len());
            self.buf[self.buf_len..self.buf_len + take].copy_from_slice(&data[..take]);
            self.buf_len += take;
            data = &data[take..];
            if self.buf_len == 64 {
                let blk = self.buf;
                self.compress(&blk);
                self.buf_len = 0;
            }
        }
        while data.len() >= 64 {
            let blk: [u8; 64] = data[..64].try_into().unwrap();
            self.compress(&blk);
            data = &data[64..];
        }
        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.buf_len = data.len();
        }
    }

    fn finalize_hex(mut self) -> String {
        let bit_len = self.total_len * 8;
        self.update(&[0x80]);
        if self.buf_len > 56 {
            let zeros = [0u8; 64];
            self.update(&zeros[..64 - self.buf_len]);
        }
        let pad_zeros = [0u8; 56];
        let rem = 56 - self.buf_len;
        if rem > 0 {
            self.update(&pad_zeros[..rem]);
        }
        self.update(&bit_len.to_be_bytes());
        let mut s = String::with_capacity(64);
        for word in self.h {
            s.push_str(&format!("{:08x}", word));
        }
        s
    }
}

struct Md5 {
    state: [u32; 4],
    buf: [u8; 64],
    buf_len: usize,
    total_len: u64,
}

impl Md5 {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22,
        5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20,
        4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23,
        6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613, 0xfd469501,
        0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193, 0xa679438e, 0x49b40821,
        0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d, 0x02441453, 0xd8a1e681, 0xe7d3fbc8,
        0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed, 0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a,
        0xfffa3942, 0x8771f681, 0x6d9d6122, 0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70,
        0x289b7ec6, 0xeaa127fa, 0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665,
        0xf4292244, 0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb, 0xeb86d391,
    ];

    fn new() -> Self {
        Self {
            state: [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476],
            buf: [0; 64],
            buf_len: 0,
            total_len: 0,
        }
    }

    fn compress(&mut self, block: &[u8; 64]) {
        let mut m = [0u32; 16];
        for i in 0..16 {
            m[i] = u32::from_le_bytes([
                block[i * 4],
                block[i * 4 + 1],
                block[i * 4 + 2],
                block[i * 4 + 3],
            ]);
        }
        let [mut a, mut b, mut c, mut d] = self.state;
        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | ((!b) & d), i),
                16..=31 => ((d & b) | ((!d) & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | (!d)), (7 * i) % 16),
            };
            let f = f
                .wrapping_add(a)
                .wrapping_add(Self::K[i])
                .wrapping_add(m[g]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(f.rotate_left(Self::S[i]));
        }
        self.state[0] = self.state[0].wrapping_add(a);
        self.state[1] = self.state[1].wrapping_add(b);
        self.state[2] = self.state[2].wrapping_add(c);
        self.state[3] = self.state[3].wrapping_add(d);
    }

    fn update(&mut self, mut data: &[u8]) {
        self.total_len += data.len() as u64;
        if self.buf_len > 0 {
            let take = (64 - self.buf_len).min(data.len());
            self.buf[self.buf_len..self.buf_len + take].copy_from_slice(&data[..take]);
            self.buf_len += take;
            data = &data[take..];
            if self.buf_len == 64 {
                let blk = self.buf;
                self.compress(&blk);
                self.buf_len = 0;
            }
        }
        while data.len() >= 64 {
            let blk: [u8; 64] = data[..64].try_into().unwrap();
            self.compress(&blk);
            data = &data[64..];
        }
        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.buf_len = data.len();
        }
    }

    fn finalize_hex(mut self) -> String {
        let bit_len = self.total_len * 8;
        self.update(&[0x80]);
        if self.buf_len > 56 {
            let zeros = [0u8; 64];
            self.update(&zeros[..64 - self.buf_len]);
        }
        let pad_zeros = [0u8; 56];
        let rem = 56 - self.buf_len;
        if rem > 0 {
            self.update(&pad_zeros[..rem]);
        }
        self.update(&bit_len.to_le_bytes());
        let mut s = String::with_capacity(32);
        for word in self.state {
            for b in word.to_le_bytes() {
                s.push_str(&format!("{:02x}", b));
            }
        }
        s
    }
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    let f = File::open(path).map_err(|e| e.to_string())?;
    let mut r = BufReader::with_capacity(512 * 1024, f);
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 512 * 1024];
    loop {
        let n = r.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize_hex())
}

fn md5_file_with_progress(
    path: &Path,
    cancel: &AtomicBool,
    tx: &Sender<InstallEvent>,
) -> Result<String, String> {
    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    let total = meta.len().max(1);
    let f = File::open(path).map_err(|e| e.to_string())?;
    let mut r = BufReader::with_capacity(2 * 1024 * 1024, f);
    let mut hasher = Md5::new();
    let mut buf = vec![0u8; 2 * 1024 * 1024];
    let mut done: u64 = 0;
    let mut last_pct: i32 = -1;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err("用户已取消校验".into());
        }
        let n = r.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        done += n as u64;
        let pct = ((done as f64 / total as f64) * 100.0) as f32;
        let ipct = pct as i32;
        if ipct != last_pct {
            last_pct = ipct;
            let _ = tx.send(InstallEvent::Progress {
                pct,
                detail: format!(
                    "MD5 校验中：{:.2} / {:.2} GiB ({:.0}%)",
                    done as f64 / 1073741824.0,
                    total as f64 / 1073741824.0,
                    pct
                ),
            });
        }
    }
    Ok(hasher.finalize_hex())
}

// ---------------------------------------------------------------------------
// Curl Streaming Downloader + Channel Selection
// ---------------------------------------------------------------------------

fn probe_port_open(port: u16) -> bool {
    use std::net::{Ipv4Addr, SocketAddr, TcpStream};
    use std::time::Duration;
    TcpStream::connect_timeout(
        &SocketAddr::from((Ipv4Addr::LOCALHOST, port)),
        Duration::from_millis(120),
    )
    .is_ok()
}

fn resolve_proxy_arg(
    channel: DownloadChannel,
    local_proxy_port: Option<u16>,
    prefer_domestic_direct: bool,
) -> (Option<String>, &'static str) {
    if prefer_domestic_direct && channel == DownloadChannel::Auto {
        return (None, "国内官方镜像直连");
    }
    match channel {
        DownloadChannel::DirectOrMirror => (None, "直连 / 国内镜像"),
        DownloadChannel::LocalProxy => match local_proxy_port {
            Some(p) => (Some(format!("http://127.0.0.1:{}", p)), "本机代理"),
            None => (None, "直连（未检测到本机代理）"),
        },
        DownloadChannel::LeigodSocks => {
            if probe_port_open(17894) {
                (Some("socks5h://127.0.0.1:17894".into()), "雷神加速专线")
            } else {
                (None, "直连（雷神加速未启动）")
            }
        }
        DownloadChannel::Auto => {
            if let Some(p) = local_proxy_port {
                (Some(format!("http://127.0.0.1:{}", p)), "本机代理")
            } else if probe_port_open(17894) {
                (Some("socks5h://127.0.0.1:17894".into()), "雷神加速专线")
            } else {
                (None, "直连 / 国内镜像")
            }
        }
    }
}

fn curl_fetch_text(url: &str, proxy: Option<&str>, timeout_secs: u32) -> Result<String, String> {
    let mut cmd = Command::new("curl.exe");
    cmd.args([
        "-sS",
        "-L",
        "--fail",
        "--connect-timeout",
        "10",
        "--max-time",
        &timeout_secs.to_string(),
        "-H",
        "User-Agent: OpenWatch-Accel",
    ]);
    if let Some(p) = proxy {
        cmd.args(["-x", p]);
    }
    cmd.arg(url).creation_flags(CREATE_NO_WINDOW);
    let out = cmd
        .output()
        .map_err(|e| format!("无法调用系统 curl.exe：{}", e))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if err.is_empty() {
            format!("HTTP 请求失败（退出码 {:?}）", out.status.code())
        } else {
            err
        });
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

fn parse_last_percent(text: &str) -> Option<f32> {
    let mut best: Option<f32> = None;
    for tok in text.split(|c: char| c.is_whitespace() || c == '\r' || c == '\n') {
        if let Some(num) = tok.strip_suffix('%') {
            if let Ok(v) = num.trim().parse::<f32>() {
                if (0.0..=100.0).contains(&v) {
                    best = Some(v);
                }
            }
        }
    }
    best
}

fn curl_download_with_progress(
    url: &str,
    dest: &Path,
    proxy: Option<&str>,
    label: &str,
    cancel: &Arc<AtomicBool>,
    tx: &Sender<InstallEvent>,
) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let tmp = dest.with_extension("part");
    let _ = std::fs::remove_file(&tmp);

    let mut cmd = Command::new("curl.exe");
    cmd.args([
        "-L",
        "--fail",
        "--connect-timeout",
        "12",
        "--retry",
        "2",
        "--progress-bar",
        "-H",
        "User-Agent: OpenWatch-Accel",
    ]);
    if let Some(p) = proxy {
        cmd.args(["-x", p]);
    }
    cmd.arg("-o")
        .arg(&tmp)
        .arg(url)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW);

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("启动 curl.exe 失败：{}", e))?;
    let stderr = child.stderr.take();
    let cancel_reader = cancel.clone();
    let tx_reader = tx.clone();
    let lbl = label.to_string();

    let reader_handle = thread::spawn(move || {
        let mut last_err = String::new();
        if let Some(mut s) = stderr {
            let mut chunk = [0u8; 256];
            let mut acc = String::new();
            let mut last_pct: i32 = -1;
            while let Ok(n) = s.read(&mut chunk) {
                if n == 0 || cancel_reader.load(Ordering::Relaxed) {
                    break;
                }
                let piece = String::from_utf8_lossy(&chunk[..n]);
                acc.push_str(&piece);
                if acc.len() > 512 {
                    let keep = acc.len().saturating_sub(256);
                    acc = acc[keep..].to_string();
                }
                if let Some(pct) = parse_last_percent(&acc) {
                    let ipct = pct as i32;
                    if ipct != last_pct {
                        last_pct = ipct;
                        let _ = tx_reader.send(InstallEvent::Progress {
                            pct,
                            detail: format!("正在下载 {}... {:.0}%", lbl, pct),
                        });
                    }
                } else {
                    let trimmed = piece.trim();
                    if !trimmed.is_empty() && !trimmed.contains('#') {
                        last_err = trimmed.to_string();
                    }
                }
            }
        }
        last_err
    });

    let status = loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            let _ = std::fs::remove_file(&tmp);
            return Err("用户已中止下载".into());
        }
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => thread::sleep(std::time::Duration::from_millis(120)),
            Err(e) => {
                let _ = std::fs::remove_file(&tmp);
                return Err(e.to_string());
            }
        }
    };
    let err_tail = reader_handle.join().unwrap_or_default();
    if !status.success() {
        let _ = std::fs::remove_file(&tmp);
        return Err(if err_tail.is_empty() {
            format!("下载失败（curl 退出码 {:?}）", status.code())
        } else {
            format!("下载失败：{}", err_tail)
        });
    }
    let _ = std::fs::remove_file(dest);
    std::fs::rename(&tmp, dest).map_err(|e| format!("保存下载文件失败：{}", e))?;
    Ok(())
}

fn extract_zip_to(zip_path: &Path, dest_dir: &Path) -> Result<(), String> {
    let _ = std::fs::create_dir_all(dest_dir);
    let out = Command::new("tar.exe")
        .arg("-xf")
        .arg(zip_path)
        .arg("-C")
        .arg(dest_dir)
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    if let Ok(o) = out {
        if o.status.success() {
            return Ok(());
        }
    }
    // Fallback: PowerShell Expand-Archive
    let ps = format!(
        "Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force",
        zip_path.to_string_lossy().replace('\'', "''"),
        dest_dir.to_string_lossy().replace('\'', "''")
    );
    let o2 = Command::new("powershell.exe")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &ps])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    if o2.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&o2.stderr).trim().to_string())
    }
}

fn find_file_recursive(dir: &Path, target_name_lower: &str, max_depth: usize) -> Option<PathBuf> {
    if max_depth == 0 {
        return None;
    }
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file() {
            if p.file_name()
                .is_some_and(|n| n.to_string_lossy().to_ascii_lowercase() == target_name_lower)
            {
                return Some(p);
            }
        } else if p.is_dir() {
            if let Some(found) = find_file_recursive(&p, target_name_lower, max_depth - 1) {
                return Some(found);
            }
        }
    }
    None
}

fn find_file_prefix_ext(dir: &Path, prefix: &str, ext: &str) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file() {
            let name = p
                .file_name()
                .map(|n| n.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default();
            if name.starts_with(prefix) && name.ends_with(ext) {
                return Some(p);
            }
        } else if p.is_dir() {
            if let Some(found) = find_file_prefix_ext(&p, prefix, ext) {
                return Some(found);
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Task Implementations
// ---------------------------------------------------------------------------

fn read_synced_origin() -> String {
    if let Some(la) = std::env::var_os("LOCALAPPDATA") {
        let sf = PathBuf::from(la).join(r"OpenWatch\PlayerClient\synced-servers.json");
        if let Ok(txt) = std::fs::read_to_string(sf) {
            if let Some(orig) = json_str_field(&txt, "origin") {
                let t = orig.trim().trim_end_matches('/');
                if t.starts_with("http://") || t.starts_with("https://") {
                    return t.to_string();
                }
            }
        }
    }
    DEFAULT_OPENWATCH_ORIGIN.to_string()
}

fn parse_u64_field(json: &str, key: &str) -> Option<u64> {
    let pat = format!("\"{}\":", key);
    let idx = json.find(&pat)?;
    let rest = json[idx + pat.len()..].trim_start();
    let end = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    rest[..end].parse::<u64>().ok()
}

fn fetch_openwatch_release(
    channel: DownloadChannel,
    local_proxy_port: Option<u16>,
    tx: &Sender<InstallEvent>,
) -> Result<LauncherReleaseInfo, String> {
    let origin = read_synced_origin();
    let manifest_url = format!("{}/latest.json", origin);
    let (proxy, ch_label) = resolve_proxy_arg(channel, local_proxy_port, false);
    let _ = tx.send(InstallEvent::Log(format!(
        "[启动器更新] 正在检查官方最新清单（{}）：{}",
        ch_label, manifest_url
    )));
    let raw = curl_fetch_text(&manifest_url, proxy.as_deref(), 15)?;
    let b64 = json_str_field(&raw, "release")
        .ok_or_else(|| "官方清单缺少 release 字段".to_string())?;
    let decoded_bytes = base64_decode(&b64)?;
    let rel_json = String::from_utf8(decoded_bytes).map_err(|e| e.to_string())?;
    let version = json_str_field(&rel_json, "version")
        .ok_or_else(|| "release 缺少 version".to_string())?;
    let zip_rel = json_str_field(&rel_json, "zip")
        .ok_or_else(|| "release 缺少 zip 路径".to_string())?;
    let sha256 = json_str_field(&rel_json, "sha256").unwrap_or_default();
    let size = parse_u64_field(&rel_json, "size").unwrap_or(0);
    Ok(LauncherReleaseInfo {
        origin,
        version,
        zip_rel,
        size,
        sha256,
    })
}

fn do_download_openwatch_launcher(
    root: &Path,
    channel: DownloadChannel,
    local_proxy_port: Option<u16>,
    cancel: &Arc<AtomicBool>,
    tx: &Sender<InstallEvent>,
) -> Result<String, String> {
    let info = fetch_openwatch_release(channel, local_proxy_port, tx)?;
    let _ = tx.send(InstallEvent::ReleaseChecked(info.clone()));
    let zip_url = format!("{}/{}", info.origin, info.zip_rel.trim_start_matches('/'));
    let (proxy, ch_label) = resolve_proxy_arg(channel, local_proxy_port, false);
    let _ = tx.send(InstallEvent::Log(format!(
        "[启动器更新] 发现最新版本 {}（{:.2} MB），走「{}」下载...",
        info.version,
        info.size as f64 / 1048576.0,
        ch_label
    )));

    let tmp_dir = root.join(r"accelerator_adapt\state\_dl_tmp");
    let _ = std::fs::create_dir_all(&tmp_dir);
    let zip_path = tmp_dir.join(format!("OpenWatch-{}.zip", info.version));
    curl_download_with_progress(
        &zip_url,
        &zip_path,
        proxy.as_deref(),
        &format!("OpenWatch {}", info.version),
        cancel,
        tx,
    )?;

    if !info.sha256.is_empty() {
        let _ = tx.send(InstallEvent::Progress {
            pct: 95.0,
            detail: "正在校验官方 SHA-256 完整性...".into(),
        });
        let actual = sha256_file(&zip_path)?;
        if !actual.eq_ignore_ascii_case(&info.sha256) {
            let _ = std::fs::remove_file(&zip_path);
            return Err(format!(
                "SHA-256 校验失败！预期 {}，实测 {}",
                info.sha256, actual
            ));
        }
        let _ = tx.send(InstallEvent::Log(format!(
            "[校验通过] SHA-256 完全匹配 ({}...)",
            &actual[..16]
        )));
    }

    let target_dir = root.join(format!("OpenWatchLauncher-{}", info.version));
    let _ = tx.send(InstallEvent::Progress {
        pct: 98.0,
        detail: format!("正在解压到 {}...", target_dir.display()),
    });
    extract_zip_to(&zip_path, &target_dir)?;
    let _ = std::fs::remove_file(&zip_path);

    let exe = target_dir.join(r"windows-gui\OpenWatchLauncher.exe");
    if !exe.exists() {
        return Err(format!("解压完成但未找到 {}", exe.display()));
    }
    let _ = tx.send(InstallEvent::Progress {
        pct: 100.0,
        detail: format!("OpenWatch {} 安装就绪！", info.version),
    });
    Ok(format!(
        "已下载并验证 OpenWatch 启动器 {} → {}",
        info.version,
        exe.display()
    ))
}

fn do_download_mihomo(
    root: &Path,
    channel: DownloadChannel,
    local_proxy_port: Option<u16>,
    cancel: &Arc<AtomicBool>,
    tx: &Sender<InstallEvent>,
) -> Result<String, String> {
    let (proxy, ch_label) = resolve_proxy_arg(channel, local_proxy_port, false);
    let _ = tx.send(InstallEvent::Log(format!(
        "[组件补齐] 正在获取 Mihomo 最新版本（通道：{}）...",
        ch_label
    )));
    let (tag, base_url) = match curl_fetch_text(
        "https://api.github.com/repos/MetaCubeX/mihomo/releases/latest",
        proxy.as_deref(),
        12,
    ) {
        Ok(json) => {
            let t = json_str_field(&json, "tag_name").unwrap_or_else(|| MIHOMO_FALLBACK_VER.into());
            let u = format!(
                "https://github.com/MetaCubeX/mihomo/releases/download/{}/mihomo-windows-amd64-compatible-{}.zip",
                t, t
            );
            (t, u)
        }
        Err(_) => (MIHOMO_FALLBACK_VER.into(), MIHOMO_FALLBACK_URL.into()),
    };

    let tmp_dir = root.join(r"accelerator_adapt\state\_dl_tmp\mihomo");
    let _ = std::fs::remove_dir_all(&tmp_dir);
    let _ = std::fs::create_dir_all(&tmp_dir);
    let zip_path = tmp_dir.join("mihomo.zip");

    let mut dl_ok = false;
    let mut last_err = String::new();
    let candidates: Vec<(String, Option<String>)> = if proxy.is_some() {
        vec![(base_url.clone(), proxy.clone())]
    } else {
        vec![
            (format!("https://ghfast.top/{}", base_url), None),
            (base_url.clone(), None),
        ]
    };
    for (url, p) in candidates {
        let _ = tx.send(InstallEvent::Log(format!("[Mihomo] 下载源：{}", url)));
        match curl_download_with_progress(&url, &zip_path, p.as_deref(), &format!("Mihomo {}", tag), cancel, tx) {
            Ok(()) => {
                dl_ok = true;
                break;
            }
            Err(e) => {
                last_err = e;
                if cancel.load(Ordering::Relaxed) {
                    return Err(last_err);
                }
            }
        }
    }
    if !dl_ok {
        return Err(format!("Mihomo 下载失败：{}", last_err));
    }

    extract_zip_to(&zip_path, &tmp_dir)?;
    let exe_found = find_file_prefix_ext(&tmp_dir, "mihomo", ".exe")
        .ok_or_else(|| "压缩包内未找到 mihomo*.exe".to_string())?;
    let dst = root.join(r"accelerator_adapt\bin\mihomo.exe");
    if let Some(p) = dst.parent() {
        let _ = std::fs::create_dir_all(p);
    }
    let _ = std::fs::remove_file(&dst);
    std::fs::copy(&exe_found, &dst).map_err(|e| format!("写入 mihomo.exe 失败：{}", e))?;
    let _ = std::fs::remove_dir_all(&tmp_dir);
    Ok(format!("已补齐 Mihomo {} → {}", tag, dst.display()))
}

fn do_download_node(
    root: &Path,
    channel: DownloadChannel,
    local_proxy_port: Option<u16>,
    cancel: &Arc<AtomicBool>,
    tx: &Sender<InstallEvent>,
) -> Result<String, String> {
    // Node.js has official China mirror npmmirror.com -> fast direct in mainland China!
    let (proxy, ch_label) = resolve_proxy_arg(channel, local_proxy_port, true);
    let _ = tx.send(InstallEvent::Log(format!(
        "[组件补齐] 正在拉取便携 Node.js LTS（{}，阿里官方镜像）...",
        ch_label
    )));

    let ver = match curl_fetch_text("https://npmmirror.com/mirrors/node/index.json", proxy.as_deref(), 12) {
        Ok(idx) => {
            // Find first version entry whose lts is not false (simple scanner without serde)
            let mut chosen = NODE_FALLBACK_VER.to_string();
            for item in idx.split("{\"version\":\"") {
                if let Some(end_v) = item.find('"') {
                    let v = &item[..end_v];
                    if v.starts_with("v22.") || v.starts_with("v24.") {
                        if item.contains("\"win-x64-zip\"") && !item.contains("\"lts\":false") {
                            chosen = v.to_string();
                            break;
                        }
                    }
                }
            }
            chosen
        }
        Err(_) => NODE_FALLBACK_VER.to_string(),
    };

    let tmp_dir = root.join(r"accelerator_adapt\state\_dl_tmp\node");
    let _ = std::fs::remove_dir_all(&tmp_dir);
    let _ = std::fs::create_dir_all(&tmp_dir);
    let zip_path = tmp_dir.join("node.zip");

    let urls = [
        format!("https://npmmirror.com/mirrors/node/{}/node-{}-win-x64.zip", ver, ver),
        format!("https://nodejs.org/dist/{}/node-{}-win-x64.zip", ver, ver),
    ];
    let mut ok = false;
    let mut last_err = String::new();
    for u in urls {
        let _ = tx.send(InstallEvent::Log(format!("[Node.js] 下载源：{}", u)));
        match curl_download_with_progress(&u, &zip_path, proxy.as_deref(), &format!("Node.js {}", ver), cancel, tx) {
            Ok(()) => {
                ok = true;
                break;
            }
            Err(e) => {
                last_err = e;
                if cancel.load(Ordering::Relaxed) {
                    return Err(last_err);
                }
            }
        }
    }
    if !ok {
        return Err(format!("便携 Node.js 下载失败：{}", last_err));
    }

    let _ = tx.send(InstallEvent::Progress {
        pct: 96.0,
        detail: "正在提取 node.exe（约 3 秒）...".into(),
    });
    extract_zip_to(&zip_path, &tmp_dir)?;
    let node_exe = find_file_recursive(&tmp_dir, "node.exe", 3)
        .ok_or_else(|| "解压后未找到 node.exe".to_string())?;
    let dst = root.join(r"accelerator_adapt\runtime\node\node.exe");
    if let Some(p) = dst.parent() {
        let _ = std::fs::create_dir_all(p);
    }
    let _ = std::fs::remove_file(&dst);
    std::fs::copy(&node_exe, &dst).map_err(|e| format!("写入 node.exe 失败：{}", e))?;
    let _ = std::fs::remove_dir_all(&tmp_dir);
    Ok(format!("已补齐便携 Node.js {} → {}", ver, dst.display()))
}

fn do_download_7zr(
    root: &Path,
    channel: DownloadChannel,
    local_proxy_port: Option<u16>,
    cancel: &Arc<AtomicBool>,
    tx: &Sender<InstallEvent>,
) -> Result<PathBuf, String> {
    let (proxy, ch_label) = resolve_proxy_arg(channel, local_proxy_port, true);
    let dst = root.join(r"7z解压工具\7zr.exe");
    let _ = tx.send(InstallEvent::Log(format!(
        "[组件补齐] 正在下载官方绿色 7zr.exe（600 KB，通道：{}）...",
        ch_label
    )));
    curl_download_with_progress(SEVEN_ZR_URL, &dst, proxy.as_deref(), "7-Zip (7zr.exe)", cancel, tx)?;
    Ok(dst)
}

fn do_extract_game_archive(
    root: &Path,
    archive: &Path,
    target_dir: &Path,
    channel: DownloadChannel,
    local_proxy_port: Option<u16>,
    cancel: &Arc<AtomicBool>,
    tx: &Sender<InstallEvent>,
) -> Result<String, String> {
    if !archive.exists() {
        return Err(format!("找不到选中的压缩包：{}", archive.display()));
    }
    if is_potential_ow2_dir(target_dir) {
        return Err("所选解压目录疑似守望先锋 2 目录，为避免误覆盖 OW2 已中止，请换一个独立目录（如 D:\\Overwatch1\\OverwatchClient）。".into());
    }
    let info = inspect_game_archive(archive)?;
    let actual_archive = if info.needs_suffix_fix {
        let _ = tx.send(InstallEvent::Log(
            "[安装向导] 检测到未改名的网盘下载后缀，尝试自动修复为 .7z...".into(),
        ));
        let renamed = fix_baidu_downloading_suffix(archive)?;
        let _ = tx.send(InstallEvent::ArchiveRenamed(renamed.clone()));
        let _ = tx.send(InstallEvent::Log(format!(
            "[安装向导] 已自动重命名为：{}",
            renamed.display()
        )));
        renamed
    } else {
        archive.to_path_buf()
    };

    if let Some(free) = disk_free_bytes(target_dir) {
        if free < MIN_EXTRACT_FREE_BYTES {
            return Err(format!(
                "目标磁盘剩余空间不足（当前可用 {:.1} GiB，解压 25.8 GB 游戏包至少需要 29 GiB 剩余空间）。",
                free as f64 / 1073741824.0
            ));
        }
    }

    let seven_zip = match detect_seven_zip(root) {
        Some(p) => p,
        None => {
            let _ = tx.send(InstallEvent::Log(
                "[安装向导] 未检测到 7-Zip，先自动下载官方绿色 7zr.exe（600 KB）...".into(),
            ));
            do_download_7zr(root, channel, local_proxy_port, cancel, tx)?
        }
    };

    let _ = std::fs::create_dir_all(target_dir);
    let _ = tx.send(InstallEvent::Log(format!(
        "[安装向导] 使用 {} 解压到 {}（25.8 GB 约需 2~5 分钟）...",
        seven_zip.display(),
        target_dir.display()
    )));

    let mut cmd = Command::new(&seven_zip);
    cmd.arg("x")
        .arg(&actual_archive)
        .arg(format!("-o{}", target_dir.to_string_lossy()))
        .arg("-y")
        .arg("-bsp1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW);

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("启动 7-Zip 失败：{}", e))?;
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let cancel_out = cancel.clone();
    let tx_out = tx.clone();

    let out_handle = thread::spawn(move || {
        if let Some(mut s) = stdout {
            let mut buf = [0u8; 256];
            let mut last_pct: i32 = -1;
            while let Ok(n) = s.read(&mut buf) {
                if n == 0 || cancel_out.load(Ordering::Relaxed) {
                    break;
                }
                let text = String::from_utf8_lossy(&buf[..n]);
                if let Some(pct) = parse_last_percent(&text) {
                    let ipct = pct as i32;
                    if ipct != last_pct {
                        last_pct = ipct;
                        let _ = tx_out.send(InstallEvent::Progress {
                            pct,
                            detail: format!("正在解压 OW1 游戏资源... {:.0}%", pct),
                        });
                    }
                }
            }
        }
    });

    let err_handle = thread::spawn(move || {
        let mut msg = String::new();
        if let Some(mut s) = stderr {
            let _ = s.read_to_string(&mut msg);
        }
        msg
    });

    let status = loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("用户已中止解压".into());
        }
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => thread::sleep(std::time::Duration::from_millis(150)),
            Err(e) => return Err(e.to_string()),
        }
    };
    let _ = out_handle.join();
    let err_txt = err_handle.join().unwrap_or_default();
    if !status.success() {
        return Err(format!(
            "7-Zip 解压未成功（退出码 {:?}）：{}",
            status.code(),
            err_txt.trim()
        ));
    }

    let _ = tx.send(InstallEvent::Progress {
        pct: 99.0,
        detail: "解压完成，正在定位 Overwatch.exe 并自动写入启动器配置...".into(),
    });
    let mut game_exe = target_dir.join(r"Overwatch\_retail_\Overwatch.exe");
    if !game_exe.exists() {
        game_exe = target_dir.join(r"_retail_\Overwatch.exe");
    }
    if !game_exe.exists() {
        game_exe = find_file_recursive(target_dir, "overwatch.exe", 5)
            .ok_or_else(|| format!("解压成功但未在 {} 下找到 Overwatch.exe", target_dir.display()))?;
    }

    let fixed_args = apply_game_path_and_tank_region(&game_exe)?;
    let _ = tx.send(InstallEvent::GameConfigured(game_exe.clone()));
    let _ = tx.send(InstallEvent::Progress {
        pct: 100.0,
        detail: "游戏解压与启动器防黑屏参数配置全部完成！".into(),
    });
    Ok(format!(
        "解压完成并已自动配置 OpenWatch 启动器：{}（启动参数：{}）",
        game_exe.display(),
        fixed_args
    ))
}

pub fn spawn_install_task(
    root: PathBuf,
    cfg: UserConfig,
    task: InstallTask,
    channel: DownloadChannel,
    local_proxy_port: Option<u16>,
    cancel: Arc<AtomicBool>,
    tx: Sender<InstallEvent>,
) {
    thread::spawn(move || {
        let res = match task {
            InstallTask::CheckLauncherUpdate => {
                match fetch_openwatch_release(channel, local_proxy_port, &tx) {
                    Ok(info) => {
                        let msg = format!(
                            "官方最新版本：{}（{:.2} MB）",
                            info.version,
                            info.size as f64 / 1048576.0
                        );
                        let _ = tx.send(InstallEvent::ReleaseChecked(info));
                        Ok(msg)
                    }
                    Err(e) => Err(e),
                }
            }
            InstallTask::DownloadOpenWatchLauncher => {
                do_download_openwatch_launcher(&root, channel, local_proxy_port, &cancel, &tx)
            }
            InstallTask::DownloadMihomo => {
                do_download_mihomo(&root, channel, local_proxy_port, &cancel, &tx)
            }
            InstallTask::DownloadPortableNode => {
                do_download_node(&root, channel, local_proxy_port, &cancel, &tx)
            }
            InstallTask::Download7zr => {
                do_download_7zr(&root, channel, local_proxy_port, &cancel, &tx)
                    .map(|p| format!("已下载官方绿色 7zr.exe → {}", p.display()))
            }
            InstallTask::BootstrapAllMissing => {
                let inv = scan_components(&root, &cfg);
                let mut done_list = Vec::new();
                let mut err: Option<String> = None;
                if !inv.mihomo_ready {
                    match do_download_mihomo(&root, channel, local_proxy_port, &cancel, &tx) {
                        Ok(m) => done_list.push(m),
                        Err(e) => err = Some(e),
                    }
                }
                if err.is_none() && !inv.node_ready {
                    match do_download_node(&root, channel, local_proxy_port, &cancel, &tx) {
                        Ok(m) => done_list.push(m),
                        Err(e) => err = Some(e),
                    }
                }
                if err.is_none() && inv.seven_zip_path.is_none() {
                    match do_download_7zr(&root, channel, local_proxy_port, &cancel, &tx) {
                        Ok(p) => done_list.push(format!("已下载 7zr.exe → {}", p.display())),
                        Err(e) => err = Some(e),
                    }
                }
                if let Some(e) = err {
                    Err(e)
                } else if done_list.is_empty() {
                    Ok("所有可自动补齐的运行组件（Mihomo / Node.js / 7-Zip）均已就绪！".into())
                } else {
                    Ok(format!("全部补齐完成：{}", done_list.join("；")))
                }
            }
            InstallTask::VerifyGameArchiveMd5 { archive } => {
                let _ = tx.send(InstallEvent::Log(format!(
                    "[MD5 校验] 开始流式校验：{}",
                    archive.display()
                )));
                match md5_file_with_progress(&archive, &cancel, &tx) {
                    Ok(md5) => {
                        if md5.eq_ignore_ascii_case(EXPECTED_OW1_ARCHIVE_MD5) {
                            Ok(format!(
                                "MD5 校验 100% 通过！({}) — 确认为原版纯净 OW1 1.74 客户端压缩包。",
                                md5
                            ))
                        } else {
                            Err(format!(
                                "MD5 不匹配！实测 {}，标准值 {}（压缩包可能损坏或非 1.74 原版）。",
                                md5, EXPECTED_OW1_ARCHIVE_MD5
                            ))
                        }
                    }
                    Err(e) => Err(e),
                }
            }
            InstallTask::ExtractGameArchive {
                archive,
                target_dir,
            } => do_extract_game_archive(
                &root,
                &archive,
                &target_dir,
                channel,
                local_proxy_port,
                &cancel,
                &tx,
            ),
        };
        match res {
            Ok(summary) => {
                let _ = tx.send(InstallEvent::Log(format!("[完成] {}", summary)));
                let _ = tx.send(InstallEvent::Done { ok: true, summary });
            }
            Err(err) => {
                let _ = tx.send(InstallEvent::Log(format!("[失败] {}", err)));
                let _ = tx.send(InstallEvent::Done {
                    ok: false,
                    summary: err,
                });
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_matches_fips_vectors() {
        let h = Sha256::new();
        assert_eq!(
            h.finalize_hex(),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        let mut h2 = Sha256::new();
        h2.update(b"abc");
        assert_eq!(
            h2.finalize_hex(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn md5_matches_rfc1321_vectors() {
        let h = Md5::new();
        assert_eq!(h.finalize_hex(), "d41d8cd98f00b204e9800998ecf8427e");
        let mut h2 = Md5::new();
        h2.update(b"abc");
        assert_eq!(h2.finalize_hex(), "900150983cd24fb0d6963f7d28e17f72");
        let mut h3 = Md5::new();
        h3.update(b"The quick brown fox jumps over the lazy dog");
        assert_eq!(h3.finalize_hex(), "9e107d9d372bb6826bd81d3542a419d6");
    }

    #[test]
    fn base64_and_percent_parsing_work() {
        let dec = base64_decode("eyJ2ZXJzaW9uIjoidjEuMC4yNSJ9").unwrap();
        assert_eq!(String::from_utf8(dec).unwrap(), "{\"version\":\"v1.0.25\"}");
        assert_eq!(parse_last_percent("##### 42.7%"), Some(42.7));
        assert_eq!(parse_last_percent(" 73% 142 Overwatch/_retail_/data"), Some(73.0));
    }

    #[test]
    fn detects_ow2_path_guard() {
        assert!(is_potential_ow2_dir(Path::new(r"C:\Games\Overwatch 2")));
        assert!(!is_potential_ow2_dir(Path::new(r"E:\Overwatch1\OverwatchClient")));
    }
}
