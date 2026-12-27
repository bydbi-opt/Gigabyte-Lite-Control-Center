//! Update checks and installer download.
//! Port of V0.3 `UpdateService`: GitHub Releases first, `update.json` on
//! `main` as fallback, HTTPS-only trusted hosts, asset ranking and SHA-256
//! verification. HTTP is implemented with WinHTTP through `windows-sys`.
//!
//! V0.4 fix: the current version is taken from `log::VERSION` /
//! `log::VERSION_NUM` instead of a hard-coded fallback, so beta builds compare
//! correctly against stable releases of the same version.

use std::fs;
use std::path::{Path, PathBuf};

use crate::log;

pub const OWNER: &str = "bydbi-opt";
pub const REPOSITORY: &str = "Gigabyte-Lite-Control-Center";
pub const PROJECT_URL: &str = "https://github.com/bydbi-opt/Gigabyte-Lite-Control-Center";
pub const RELEASES_URL: &str = "https://github.com/bydbi-opt/Gigabyte-Lite-Control-Center/releases";
const RELEASES_API: &str =
    "https://api.github.com/repos/bydbi-opt/Gigabyte-Lite-Control-Center/releases?per_page=10";
const RAW_UPDATE_URL: &str =
    "https://raw.githubusercontent.com/bydbi-opt/Gigabyte-Lite-Control-Center/main/update.json";
const USER_AGENT: &str = "GigabyteLite";
const MIN_INSTALLER_SIZE: u64 = 100_000;

#[derive(Debug, Clone, Default)]
pub struct UpdateInfo {
    pub version: String,
    pub tag: String,
    pub notes: String,
    pub download_url: Option<String>,
    pub asset_name: String,
    pub page_url: String,
    pub sha256: String,
    pub size: u64,
    pub numeric: [u32; 4],
}

#[derive(Debug, Clone)]
pub struct UpdateCheckResult {
    pub success: bool,
    pub has_update: bool,
    pub error: Option<String>,
    pub info: Option<UpdateInfo>,
}

impl UpdateCheckResult {
    fn fail(error: String) -> Self {
        Self { success: false, has_update: false, error: Some(error), info: None }
    }
    fn current() -> Self {
        Self { success: true, has_update: false, error: None, info: None }
    }
    fn update(info: UpdateInfo) -> Self {
        Self { success: true, has_update: true, error: None, info: Some(info) }
    }
}

// ---------------------------------------------------------------------------
// Version parsing and comparison
// ---------------------------------------------------------------------------

/// Extract the first `major.minor[.build[.revision]]` sequence from text.
pub fn parse_version(text: &str) -> Option<[u32; 4]> {
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if !bytes[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let mut parts = [0u32; 4];
        let mut count = 0usize;
        loop {
            let num_start = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            if count < 4 {
                parts[count] = text[num_start..i].parse::<u32>().unwrap_or(0);
            }
            count += 1;
            if i < bytes.len() && bytes[i] == b'.' && i + 1 < bytes.len() && bytes[i + 1].is_ascii_digit() {
                i += 1;
                continue;
            }
            break;
        }
        if count >= 2 {
            return Some(parts);
        }
        // Not a version (single number); continue scanning after it.
    }
    None
}

pub fn normalize_version_text(value: &str) -> String {
    let text = value.trim();
    let text = text.strip_prefix('v').or_else(|| text.strip_prefix('V')).unwrap_or(text);
    text.to_string()
}

fn is_beta_text(text: &str) -> bool {
    let low = text.to_ascii_lowercase();
    low.contains("beta") || low.contains("pre")
}

/// Decide whether `info` is newer than the running build.
pub fn is_newer(info: &UpdateInfo, current_version: &str, current_tag: &str) -> bool {
    let current = parse_version(current_version)
        .or_else(|| parse_version(current_tag))
        .unwrap_or([0, 0, 0, 0]);
    if info.numeric > current {
        return true;
    }
    if info.numeric == current {
        // A beta build of V0.x is superseded by the stable V0.x release.
        let current_beta = is_beta_text(current_version) || is_beta_text(current_tag);
        // Matches V0.3: only the release tag decides whether the remote build
        // is a beta/prerelease.
        let remote_beta = is_beta_text(&info.tag);
        if current_beta && !remote_beta {
            return true;
        }
    }
    false
}

// ---------------------------------------------------------------------------
// URL trust and asset ranking
// ---------------------------------------------------------------------------

/// Only HTTPS links on github.com / *.github.com / *.githubusercontent.com.
pub fn is_trusted_url(url: &str) -> bool {
    let rest = match url.strip_prefix("https://") {
        Some(r) => r,
        None => return false,
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() {
        return false;
    }
    // Reject userinfo tricks such as https://github.com@evil.example
    let host_port = authority.rsplit('@').next().unwrap_or("");
    let host = if host_port.starts_with('[') {
        // IPv6 literal: never a trusted GitHub host.
        return false;
    } else {
        host_port.split(':').next().unwrap_or("")
    };
    let host = host.to_ascii_lowercase();
    if host.is_empty() || host.contains('\\') || host.contains(' ') {
        return false;
    }
    host == "github.com"
        || host.ends_with(".github.com")
        || host.ends_with(".githubusercontent.com")
}

/// Rank release assets: exact setup name 3, other setup exe 2, any exe 1.
pub fn asset_rank(name: &str) -> u8 {
    let low = name.to_ascii_lowercase();
    if low == "gigabytelitesetup.exe" {
        3
    } else if low.contains("setup") && low.ends_with(".exe") {
        2
    } else if low.ends_with(".exe") {
        1
    } else {
        0
    }
}

// ---------------------------------------------------------------------------
// Parsing GitHub responses
// ---------------------------------------------------------------------------

fn json_str(v: &serde_json::Value, key: &str) -> Option<String> {
    v.get(key).and_then(|x| x.as_str()).map(|s| s.to_string())
}

fn json_u64(v: &serde_json::Value, key: &str) -> u64 {
    v.get(key).and_then(|x| x.as_u64()).unwrap_or(0)
}

fn parse_release(release: &serde_json::Value) -> Option<UpdateInfo> {
    let tag = json_str(release, "tag_name")?;
    if tag.trim().is_empty() {
        return None;
    }
    let numeric = parse_version(&tag)?;
    let mut info = UpdateInfo {
        version: normalize_version_text(&tag),
        tag: tag.clone(),
        notes: json_str(release, "body").unwrap_or_default(),
        page_url: json_str(release, "html_url").unwrap_or_default(),
        numeric,
        ..Default::default()
    };
    if let Some(assets) = release.get("assets").and_then(|a| a.as_array()) {
        let mut best: Option<&serde_json::Value> = None;
        let mut best_rank = 0u8;
        for asset in assets {
            let name = json_str(asset, "name").unwrap_or_default();
            let rank = asset_rank(&name);
            if rank > best_rank {
                best_rank = rank;
                best = Some(asset);
            }
        }
        if let Some(asset) = best {
            info.asset_name = json_str(asset, "name").unwrap_or_default();
            info.download_url = json_str(asset, "browser_download_url");
            info.size = json_u64(asset, "size");
            if let Some(digest) = json_str(asset, "digest") {
                if digest.len() > 7 && digest[..7].eq_ignore_ascii_case("sha256:") {
                    info.sha256 = digest[7..].trim().to_string();
                }
            }
        }
    }
    // Releases with source archives only are still reported so the user can
    // open the release page.
    Some(info)
}

fn parse_releases(json: &str) -> Option<UpdateInfo> {
    let value: serde_json::Value = serde_json::from_str(json).ok()?;
    let list = value.as_array()?;
    for item in list {
        if item.get("draft").and_then(|d| d.as_bool()).unwrap_or(false) {
            continue;
        }
        if let Some(info) = parse_release(item) {
            return Some(info);
        }
    }
    None
}

fn parse_raw_manifest(json: &str) -> Option<UpdateInfo> {
    let root: serde_json::Value = serde_json::from_str(json).ok()?;
    let version = json_str(&root, "version")?;
    if version.trim().is_empty() {
        return None;
    }
    let numeric = parse_version(&version)?;
    let mut download_url = json_str(&root, "url").or_else(|| json_str(&root, "setup"));
    if let Some(url) = &download_url {
        if !is_trusted_url(url) {
            download_url = None;
        }
    }
    Some(UpdateInfo {
        version: normalize_version_text(&version),
        tag: version,
        notes: json_str(&root, "notes").unwrap_or_default(),
        page_url: json_str(&root, "page").unwrap_or_else(|| RELEASES_URL.to_string()),
        download_url,
        asset_name: "GigabyteLiteSetup.exe".to_string(),
        sha256: json_str(&root, "sha256").unwrap_or_default(),
        size: 0,
        numeric,
    })
}

fn is_not_found_message(message: &str) -> bool {
    message.contains("404") || message.to_ascii_lowercase().contains("not found")
}

// ---------------------------------------------------------------------------
// Public API
// ---------------------------------------------------------------------------

/// Check GitHub for a newer release. Never panics; network errors are returned
/// in `UpdateCheckResult::error`.
pub fn check() -> UpdateCheckResult {
    let mut releases_error: Option<String> = None;
    match http_get(RELEASES_API, 15_000) {
        Ok(bytes) => {
            let text = String::from_utf8_lossy(&bytes);
            if let Some(info) = parse_releases(&text) {
                return compare(info);
            }
        }
        Err(e) => {
            log::write(&format!("Update check: releases failed: {e}"));
            releases_error = Some(e);
        }
    }

    match http_get(RAW_UPDATE_URL, 15_000) {
        Ok(bytes) => {
            let text = String::from_utf8_lossy(&bytes);
            if let Some(info) = parse_raw_manifest(&text) {
                return compare(info);
            }
            UpdateCheckResult::current()
        }
        Err(e) => {
            // Missing update.json or no published releases is not an error.
            let not_found = is_not_found_message(&e);
            if !not_found {
                log::write(&format!("Update check: update.json failed: {e}"));
            }
            match &releases_error {
                None => UpdateCheckResult::current(),
                Some(re) if is_not_found_message(re) || not_found => UpdateCheckResult::current(),
                Some(re) => UpdateCheckResult::fail(format!("{re} / {e}")),
            }
        }
    }
}

fn compare(info: UpdateInfo) -> UpdateCheckResult {
    if is_newer(&info, log::VERSION, log::VERSION_NUM) {
        UpdateCheckResult::update(info)
    } else {
        UpdateCheckResult::current()
    }
}

/// Download and verify the installer. Returns the path to the verified exe.
pub fn download(info: &UpdateInfo, progress: &dyn Fn(u32)) -> Result<PathBuf, String> {
    let url = info
        .download_url
        .as_deref()
        .filter(|u| !u.is_empty())
        .ok_or_else(|| "The release does not contain GigabyteLiteSetup.exe.".to_string())?;
    if !is_trusted_url(url) {
        return Err("The update link does not point to GitHub. Download cancelled.".to_string());
    }
    let dir = std::env::temp_dir().join("GigabyteLiteUpdate");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join("GigabyteLiteSetup.exe");
    let temp = dir.join("GigabyteLiteSetup.exe.part");
    let _ = fs::remove_file(&temp);

    let result = (|| -> Result<(), String> {
        http_download(url, &temp, progress)?;
        let length = fs::metadata(&temp).map_err(|e| e.to_string())?.len();
        if length < MIN_INSTALLER_SIZE {
            return Err("The downloaded installer is too small and was rejected.".to_string());
        }
        if info.size > 0 && length != info.size {
            return Err("The installer size does not match the release description.".to_string());
        }
        if !info.sha256.is_empty() {
            let actual = sha256_file(&temp)?;
            if !actual.eq_ignore_ascii_case(info.sha256.trim()) {
                return Err("The installer checksum does not match. Download cancelled.".to_string());
            }
        }
        if path.exists() {
            let _ = fs::remove_file(&path);
        }
        fs::rename(&temp, &path).map_err(|e| e.to_string())?;
        Ok(())
    })();

    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result.map(|_| path)
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let mut file = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = file.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    let mut out = String::with_capacity(digest.len() * 2);
    for b in digest {
        out.push_str(&format!("{b:02X}"));
    }
    Ok(out)
}

/// Launch the downloaded installer elevated (UAC prompt).
pub fn run_installer(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let verb: Vec<u16> = "runas".encode_utf16().chain(std::iter::once(0)).collect();
        let file: Vec<u16> = path.to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
        let dir = path.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        let dir_w: Vec<u16> = dir.encode_utf16().chain(std::iter::once(0)).collect();
        let rc = ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            dir_w.as_ptr(),
            SW_SHOWNORMAL,
        );
        if rc as isize > 32 {
            Ok(())
        } else {
            Err(format!("ShellExecuteW failed ({})", rc as isize))
        }
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Err("not supported".to_string())
    }
}

/// Open the GitHub releases page in the default browser.
pub fn open_releases_page() {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let verb: Vec<u16> = "open".encode_utf16().chain(std::iter::once(0)).collect();
        let url: Vec<u16> = RELEASES_URL.encode_utf16().chain(std::iter::once(0)).collect();
        ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), url.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL);
    }
}

// ---------------------------------------------------------------------------
// WinHTTP
// ---------------------------------------------------------------------------

#[cfg(windows)]
mod http {
    use super::*;
    use std::ffi::c_void;
    use std::io::Write;
    use windows_sys::Win32::Networking::WinHttp::*;

    struct Handle(*mut c_void);
    unsafe impl Send for Handle {}
    impl Drop for Handle {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { WinHttpCloseHandle(self.0) };
            }
        }
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    struct ParsedUrl {
        host: String,
        port: u16,
        path: String,
    }

    fn parse_url(url: &str) -> Result<ParsedUrl, String> {
        let rest = url.strip_prefix("https://").ok_or_else(|| "only https URLs are allowed".to_string())?;
        let (authority, path) = match rest.find('/') {
            Some(i) => (&rest[..i], &rest[i..]),
            None => (rest, "/"),
        };
        let authority = authority.rsplit('@').next().unwrap_or(authority);
        let (host, port) = match authority.rsplit_once(':') {
            Some((h, p)) => (h.to_string(), p.parse::<u16>().map_err(|_| "invalid port".to_string())?),
            None => (authority.to_string(), 443u16),
        };
        if host.is_empty() {
            return Err("empty host".to_string());
        }
        Ok(ParsedUrl { host, port, path: path.to_string() })
    }

    fn open_request(url: &str, timeout_ms: i32) -> Result<(Handle, Handle, Handle), String> {
        let parsed = parse_url(url)?;
        let agent = wide(&format!("{USER_AGENT}/{}", log::VERSION_NUM));
        let session_raw = unsafe {
            let s = WinHttpOpen(
                agent.as_ptr(),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                std::ptr::null(),
                std::ptr::null(),
                0,
            );
            if s.is_null() {
                WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, std::ptr::null(), std::ptr::null(), 0)
            } else {
                s
            }
        };
        if session_raw.is_null() {
            return Err("WinHttpOpen failed".to_string());
        }
        let session = Handle(session_raw);
        unsafe {
            WinHttpSetTimeouts(session.0, timeout_ms, timeout_ms, timeout_ms, timeout_ms);
        }
        let host_w = wide(&parsed.host);
        let conn_raw = unsafe { WinHttpConnect(session.0, host_w.as_ptr(), parsed.port, 0) };
        if conn_raw.is_null() {
            return Err(format!("WinHttpConnect failed for {}", parsed.host));
        }
        let conn = Handle(conn_raw);
        let verb = wide("GET");
        let path_w = wide(&parsed.path);
        let req_raw = unsafe {
            WinHttpOpenRequest(
                conn.0,
                verb.as_ptr(),
                path_w.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                WINHTTP_FLAG_SECURE,
            )
        };
        if req_raw.is_null() {
            return Err("WinHttpOpenRequest failed".to_string());
        }
        let req = Handle(req_raw);
        // Follow redirects (GitHub release assets redirect to a CDN).
        let policy: u32 = WINHTTP_OPTION_REDIRECT_POLICY_ALWAYS;
        unsafe {
            WinHttpSetOption(
                req.0,
                WINHTTP_OPTION_REDIRECT_POLICY,
                &policy as *const u32 as *const c_void,
                std::mem::size_of::<u32>() as u32,
            );
        }
        let headers = wide(&format!(
            "User-Agent: {USER_AGENT}/{}\r\nAccept: application/vnd.github+json\r\n",
            log::VERSION_NUM
        ));
        let ok = unsafe {
            WinHttpSendRequest(req.0, headers.as_ptr(), u32::MAX, std::ptr::null(), 0, 0, 0)
        };
        if ok == 0 {
            return Err(format!("WinHttpSendRequest failed ({})", std::io::Error::last_os_error()));
        }
        let ok = unsafe { WinHttpReceiveResponse(req.0, std::ptr::null_mut()) };
        if ok == 0 {
            return Err(format!("WinHttpReceiveResponse failed ({})", std::io::Error::last_os_error()));
        }
        let mut status: u32 = 0;
        let mut len = std::mem::size_of::<u32>() as u32;
        let ok = unsafe {
            WinHttpQueryHeaders(
                req.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                std::ptr::null(),
                &mut status as *mut u32 as *mut c_void,
                &mut len,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            return Err("WinHttpQueryHeaders failed".to_string());
        }
        if status == 404 {
            return Err("HTTP 404 Not Found".to_string());
        }
        if !(200..300).contains(&status) {
            return Err(format!("HTTP {status}"));
        }
        Ok((session, conn, req))
    }

    fn content_length(req: &Handle) -> u64 {
        let mut total: u32 = 0;
        let mut len = std::mem::size_of::<u32>() as u32;
        let ok = unsafe {
            WinHttpQueryHeaders(
                req.0,
                WINHTTP_QUERY_CONTENT_LENGTH | WINHTTP_QUERY_FLAG_NUMBER,
                std::ptr::null(),
                &mut total as *mut u32 as *mut c_void,
                &mut len,
                std::ptr::null_mut(),
            )
        };
        if ok != 0 { total as u64 } else { 0 }
    }

    fn read_chunk(req: &Handle, buf: &mut [u8]) -> Result<usize, String> {
        let mut available: u32 = 0;
        let ok = unsafe { WinHttpQueryDataAvailable(req.0, &mut available) };
        if ok == 0 {
            return Err(format!("WinHttpQueryDataAvailable failed ({})", std::io::Error::last_os_error()));
        }
        if available == 0 {
            return Ok(0);
        }
        let want = (available as usize).min(buf.len());
        let mut read: u32 = 0;
        let ok = unsafe {
            WinHttpReadData(req.0, buf.as_mut_ptr() as *mut c_void, want as u32, &mut read)
        };
        if ok == 0 {
            return Err(format!("WinHttpReadData failed ({})", std::io::Error::last_os_error()));
        }
        Ok(read as usize)
    }

    pub fn get(url: &str, timeout_ms: i32) -> Result<Vec<u8>, String> {
        let (_session, _conn, req) = open_request(url, timeout_ms)?;
        let mut out = Vec::new();
        let mut buf = [0u8; 16384];
        loop {
            let n = read_chunk(&req, &mut buf)?;
            if n == 0 {
                break;
            }
            out.extend_from_slice(&buf[..n]);
            if out.len() > 8 * 1024 * 1024 {
                return Err("response too large".to_string());
            }
        }
        Ok(out)
    }

    pub fn download(url: &str, dest: &Path, progress: &dyn Fn(u32)) -> Result<(), String> {
        let (_session, _conn, req) = open_request(url, 30_000)?;
        let total = content_length(&req);
        let mut file = fs::File::create(dest).map_err(|e| e.to_string())?;
        let mut buf = [0u8; 65536];
        let mut done: u64 = 0;
        let mut last_percent: i32 = -1;
        loop {
            let n = read_chunk(&req, &mut buf)?;
            if n == 0 {
                break;
            }
            file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
            done += n as u64;
            let percent = if total > 0 { ((done * 100 / total).min(100)) as u32 } else { 0 };
            if percent as i32 != last_percent {
                last_percent = percent as i32;
                progress(percent);
            }
        }
        file.flush().map_err(|e| e.to_string())?;
        Ok(())
    }
}

#[cfg(windows)]
fn http_get(url: &str, timeout_ms: i32) -> Result<Vec<u8>, String> {
    http::get(url, timeout_ms)
}

#[cfg(windows)]
fn http_download(url: &str, dest: &Path, progress: &dyn Fn(u32)) -> Result<(), String> {
    http::download(url, dest, progress)
}

#[cfg(not(windows))]
fn http_get(_url: &str, _timeout_ms: i32) -> Result<Vec<u8>, String> {
    Err("not supported".to_string())
}

#[cfg(not(windows))]
fn http_download(_url: &str, _dest: &Path, _progress: &dyn Fn(u32)) -> Result<(), String> {
    Err("not supported".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_parsing() {
        assert_eq!(parse_version("V0.4 BETA"), Some([0, 4, 0, 0]));
        assert_eq!(parse_version("v0.3.1"), Some([0, 3, 1, 0]));
        assert_eq!(parse_version("release-1.2.3.4-rc1"), Some([1, 2, 3, 4]));
        assert_eq!(parse_version("no version here"), None);
        assert_eq!(normalize_version_text(" v0.4 "), "0.4");
    }

    #[test]
    fn beta_is_superseded_by_stable_same_version() {
        let mut info = UpdateInfo { tag: "V0.4".into(), version: "0.4".into(), numeric: [0, 4, 0, 0], ..Default::default() };
        assert!(is_newer(&info, "V0.4 BETA", "0.4.0.0"));
        info.tag = "V0.4 BETA 2".into();
        assert!(!is_newer(&info, "V0.4 BETA", "0.4.0.0"));
        info.tag = "V0.5 BETA".into();
        info.numeric = [0, 5, 0, 0];
        assert!(is_newer(&info, "V0.4 BETA", "0.4.0.0"));
        info.tag = "V0.3 BETA".into();
        info.numeric = [0, 3, 0, 0];
        assert!(!is_newer(&info, "V0.4 BETA", "0.4.0.0"));
        // Stable current build is not "upgraded" to the same version.
        info.tag = "V0.4".into();
        info.numeric = [0, 4, 0, 0];
        assert!(!is_newer(&info, "V0.4", "0.4.0.0"));
    }

    #[test]
    fn trusted_urls_only() {
        assert!(is_trusted_url("https://github.com/bydbi-opt/x/releases/download/v1/GigabyteLiteSetup.exe"));
        assert!(is_trusted_url("https://objects.githubusercontent.com/abc"));
        assert!(is_trusted_url("https://api.github.com/repos/x"));
        assert!(!is_trusted_url("http://github.com/x"));
        assert!(!is_trusted_url("https://github.com.evil.example/x"));
        assert!(!is_trusted_url("https://github.com@evil.example/x"));
        assert!(!is_trusted_url("https://evilgithub.com/x"));
        assert!(!is_trusted_url("file:///C:/x.exe"));
    }

    #[test]
    fn asset_ranking() {
        assert_eq!(asset_rank("GigabyteLiteSetup.exe"), 3);
        assert_eq!(asset_rank("gigabytelitesetup.EXE"), 3);
        assert_eq!(asset_rank("MySetup.exe"), 2);
        assert_eq!(asset_rank("GigabyteLite.exe"), 1);
        assert_eq!(asset_rank("source.zip"), 0);
    }

    #[test]
    fn release_and_manifest_parsing() {
        let json = r#"[
            {"tag_name":"v0.5.0","draft":true,"assets":[]},
            {"tag_name":"V0.4.1 BETA","draft":false,"body":"notes","html_url":"https://github.com/x",
             "assets":[
               {"name":"GigabyteLite.exe","browser_download_url":"https://github.com/x/a.exe","size":10},
               {"name":"GigabyteLiteSetup.exe","browser_download_url":"https://github.com/x/s.exe","size":123456,"digest":"sha256:ABCDEF"}
             ]}
        ]"#;
        let info = parse_releases(json).unwrap();
        assert_eq!(info.version, "0.4.1 BETA");
        assert_eq!(info.asset_name, "GigabyteLiteSetup.exe");
        assert_eq!(info.download_url.as_deref(), Some("https://github.com/x/s.exe"));
        assert_eq!(info.sha256, "ABCDEF");
        assert_eq!(info.size, 123456);
        assert_eq!(info.numeric, [0, 4, 1, 0]);

        let manifest = r#"{"version":"0.6","notes":"n","url":"https://evil.example/x.exe","sha256":"AA"}"#;
        let info = parse_raw_manifest(manifest).unwrap();
        assert!(info.download_url.is_none());
        assert_eq!(info.page_url, RELEASES_URL);
        let manifest = r#"{"version":"0.6","url":"https://github.com/x/s.exe"}"#;
        assert_eq!(parse_raw_manifest(manifest).unwrap().download_url.as_deref(), Some("https://github.com/x/s.exe"));
    }
}
