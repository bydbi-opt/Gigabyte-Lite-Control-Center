//! Environment probe, official GCC download/verification/install workflow and
//! Authenticode checks for the Rust installer (port of `GccSetup.cs`).

use std::ffi::c_void;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use crate::gcc;
use crate::model;
use crate::setup_core::{self, Progress};
use crate::setup_win::{self, WaitOutcome};

pub const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36";
const PAGE_HEADERS: &str =
    "Accept: text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8\r\nAccept-Language: en-US,en;q=0.9,ru;q=0.8\r\n";

// ---------------------------------------------------------------------------
// Environment report / probe
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
pub struct GccEnvironmentReport {
    pub model_supported: bool,
    pub model: Option<String>,
    pub model_code: Option<String>,
    pub wmi_ok: bool,
    pub wmi_detail: Option<String>,
    pub acpimof_found: bool,
    pub acpimof_path: Option<String>,
    pub yccdrv_found: bool,
    pub yccdrv_path: Option<String>,
    pub gcc_installed: bool,
    pub gcc_version: Option<String>,
    pub gcc_evidence: Vec<gcc::GccEvidence>,
}

impl GccEnvironmentReport {
    pub fn core_ready(&self) -> bool {
        self.wmi_ok && self.acpimof_found
    }

    pub fn drivers_ready(&self) -> bool {
        self.core_ready() && self.yccdrv_found
    }
}

pub struct GccEnvironmentProbe;

impl GccEnvironmentProbe {
    pub fn check(progress: &Progress) -> GccEnvironmentReport {
        let mut report = GccEnvironmentReport::default();

        progress.report("Проверка модели ноутбука…");
        let detected = model::detect();
        report.model_supported = detected.is_ok();
        let raw = model::detected_name();
        report.model = if raw.is_empty() { None } else { Some(raw) };
        report.model_code = model::current().map(|m| m.code);
        gcc::log_install(
            "model",
            &format!(
                "{} supported={}",
                report.model.as_deref().unwrap_or("(unknown)"),
                report.model_supported
            ),
        );
        if progress.cancelled() {
            return report;
        }

        progress.report("Проверка WMI-интерфейса…");
        let (wmi_ok, wmi_detail) = check_wmi(&|| progress.cancelled());
        report.wmi_ok = wmi_ok;
        report.wmi_detail = if wmi_detail.is_empty() { None } else { Some(wmi_detail) };
        gcc::log_install(
            "wmi",
            &format!(
                "ok={} {}",
                report.wmi_ok,
                report.wmi_detail.as_deref().unwrap_or("")
            ),
        );
        if progress.cancelled() {
            return report;
        }

        progress.report("Проверка драйверов…");
        report.acpimof_path = gcc::find_acpimof();
        report.acpimof_found = report.acpimof_path.as_deref().map(|s| !s.is_empty()).unwrap_or(false);
        report.yccdrv_path = gcc::find_yccdrvv3();
        report.yccdrv_found = report.yccdrv_path.as_deref().map(|s| !s.is_empty()).unwrap_or(false);
        gcc::log_install("acpimof", report.acpimof_path.as_deref().unwrap_or("not found"));
        gcc::log_install("YccDrvv3.dll", report.yccdrv_path.as_deref().unwrap_or("not found"));
        {
            let mut state = gcc::load_state();
            state.acpimof_path = report.acpimof_path.clone();
            state.yccdrv_path = report.yccdrv_path.clone();
            state.wmi_ok = report.wmi_ok;
            if state.status.is_empty() {
                state.status = "preflight".to_string();
            }
            gcc::save_state(&state);
        }

        report.gcc_installed = gcc::is_installed();
        report.gcc_version = gcc::installed_version();
        // Always look for active GCC components, not only when the uninstall
        // entry is present: a partial uninstall can leave GCCOSD autostart or
        // OSDwindow behind, and those must still be offered for cleanup.
        progress.report("Проверка автозапуска GCC…");
        report.gcc_evidence = gcc::detect_active();
        for item in &report.gcc_evidence {
            gcc::log_install("gcc-active", &item.to_string());
        }
        report
    }

    pub fn wait_for_wmi(seconds: u64, progress: &Progress) -> bool {
        let end = Instant::now() + Duration::from_secs(seconds);
        while Instant::now() < end {
            if progress.cancelled() {
                return false;
            }
            let (ok, detail) = check_wmi(&|| progress.cancelled());
            if ok {
                return true;
            }
            if !progress.cancelled() {
                progress.report(&format!("Ожидание загрузки WMI… {detail}"));
            }
            for _ in 0..20 {
                if progress.cancelled() {
                    return false;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
        false
    }
}

/// Check the GIGABYTE ACPI-WMI interface with a bounded wait, mirroring the
/// C# `GccEnvironmentProbe.CheckWmi` detail strings.
pub fn check_wmi(cancel: &dyn Fn() -> bool) -> (bool, String) {
    if cancel() {
        return (false, String::new());
    }
    let (tx, rx) = mpsc::channel::<(bool, String)>();
    std::thread::spawn(move || {
        let result = check_wmi_blocking();
        let _ = tx.send(result);
    });
    let deadline = Instant::now() + Duration::from_secs(6);
    loop {
        if cancel() {
            return (false, String::new());
        }
        let now = Instant::now();
        if now >= deadline {
            return (false, "TimeoutOrError: WMI check timed out".to_string());
        }
        let wait = (deadline - now).min(Duration::from_millis(100));
        match rx.recv_timeout(wait) {
            Ok(result) => return result,
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                return (false, "TimeoutOrError: WMI check failed".to_string());
            }
        }
    }
}

fn check_wmi_blocking() -> (bool, String) {
    #[cfg(windows)]
    unsafe {
        windows_sys::Win32::System::Com::CoInitializeEx(
            std::ptr::null(),
            windows_sys::Win32::System::Com::COINIT_MULTITHREADED as u32,
        );
    }
    let conn = match wmi::WMIConnection::with_namespace_path("root\\WMI") {
        Ok(c) => c,
        Err(e) => return (false, format!("ClassMissing: {e}")),
    };

    let get_items = match conn.exec_query("SELECT * FROM GB_WMIACPI_Get") {
        Ok(v) => v,
        Err(e) => return (false, format!("ClassMissing: {e}")),
    };
    let mut get_path: Option<String> = None;
    for item in get_items {
        match item {
            Ok(obj) => {
                get_path = Some(obj.path().unwrap_or_else(|_| "GB_WMIACPI_Get".to_string()));
                break;
            }
            Err(e) => return (false, format!("ClassMissing: {e}")),
        }
    }
    let Some(get_path) = get_path else {
        return (false, "ClassMissing: GB_WMIACPI_Get has no instance".to_string());
    };

    let result = match conn.exec_method(&get_path, "getCpuTemp", None) {
        Ok(r) => r,
        Err(e) => {
            gcc::log_install("wmi-invoke-error", &e.to_string());
            return (false, format!("TimeoutOrError: {e}"));
        }
    };
    let Some(result) = result else {
        return (false, "TimeoutOrError: getCpuTemp returned no result".to_string());
    };
    let data = match result.get_property("Data") {
        Ok(v) => v,
        Err(_) => return (false, "TimeoutOrError: getCpuTemp returned no data".to_string()),
    };
    let Some(data_text) = crate::wmi_gb::variant_to_string(&data) else {
        return (false, "TimeoutOrError: getCpuTemp returned no data".to_string());
    };
    let detail = format!("Ok: getCpuTemp={data_text}");

    let set_items = match conn.exec_query("SELECT * FROM GB_WMIACPI_Set") {
        Ok(v) => v,
        Err(e) => return (false, format!("ClassMissing: {e}")),
    };
    let mut found = false;
    for item in set_items {
        if item.is_ok() {
            found = true;
        }
    }
    if !found {
        return (false, "ClassMissing: GB_WMIACPI_Set has no instance".to_string());
    }
    (true, detail)
}

// ---------------------------------------------------------------------------
// WinHTTP helpers
// ---------------------------------------------------------------------------

mod http {
    use super::*;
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

    pub struct RequestHandles {
        req: Handle,
        _conn: Handle,
        _session: Handle,
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    struct ParsedUrl {
        secure: bool,
        host: String,
        port: u16,
        path: String,
    }

    fn parse_url(url: &str) -> Result<ParsedUrl, String> {
        let scheme_end = url.find("://").ok_or_else(|| "invalid URL".to_string())?;
        let scheme = &url[..scheme_end];
        let secure = if scheme.eq_ignore_ascii_case("https") {
            true
        } else if scheme.eq_ignore_ascii_case("http") {
            false
        } else {
            return Err(format!("unsupported URL scheme: {scheme}"));
        };
        let rest = &url[scheme_end + 3..];
        let (authority, path_raw) = match rest.find(|c| c == '/' || c == '?' || c == '#') {
            Some(i) => (&rest[..i], &rest[i..]),
            None => (rest, "/"),
        };
        let mut path = if path_raw.is_empty() || path_raw.starts_with('#') {
            "/".to_string()
        } else if path_raw.starts_with('?') {
            format!("/{path_raw}")
        } else {
            path_raw.to_string()
        };
        if let Some(hash) = path.find('#') {
            path.truncate(hash);
        }
        let authority = authority.rsplit('@').next().unwrap_or(authority);
        let (host, port) = match authority.rsplit_once(':') {
            Some((h, p)) if !h.is_empty() && !p.is_empty() && !h.ends_with(']') && p.chars().all(|c| c.is_ascii_digit()) => (
                h.to_string(),
                p.parse::<u16>().map_err(|_| "invalid port".to_string())?,
            ),
            _ => (authority.to_string(), if secure { 443 } else { 80 }),
        };
        if host.is_empty() {
            return Err("empty host".to_string());
        }
        Ok(ParsedUrl { secure, host, port, path })
    }

    pub fn open_request(
        url: &str,
        timeouts: (i32, i32, i32, i32),
        headers: Option<&str>,
    ) -> Result<RequestHandles, String> {
        let parsed = parse_url(url)?;
        let agent = wide(USER_AGENT);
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
            WinHttpSetTimeouts(session.0, timeouts.0, timeouts.1, timeouts.2, timeouts.3);
        }
        let host_w = wide(&parsed.host);
        let conn_raw = unsafe { WinHttpConnect(session.0, host_w.as_ptr(), parsed.port, 0) };
        if conn_raw.is_null() {
            return Err(format!("WinHttpConnect failed for {}", parsed.host));
        }
        let conn = Handle(conn_raw);
        let verb = wide("GET");
        let path_w = wide(&parsed.path);
        let flags = if parsed.secure { WINHTTP_FLAG_SECURE } else { 0 };
        let req_raw = unsafe {
            WinHttpOpenRequest(
                conn.0,
                verb.as_ptr(),
                path_w.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                flags,
            )
        };
        if req_raw.is_null() {
            return Err("WinHttpOpenRequest failed".to_string());
        }
        let req = Handle(req_raw);
        let policy: u32 = WINHTTP_OPTION_REDIRECT_POLICY_ALWAYS;
        unsafe {
            WinHttpSetOption(
                req.0,
                WINHTTP_OPTION_REDIRECT_POLICY,
                &policy as *const u32 as *const c_void,
                std::mem::size_of::<u32>() as u32,
            );
        }
        let decompression: u32 = WINHTTP_DECOMPRESSION_FLAG_GZIP | WINHTTP_DECOMPRESSION_FLAG_DEFLATE;
        unsafe {
            WinHttpSetOption(
                req.0,
                WINHTTP_OPTION_DECOMPRESSION,
                &decompression as *const u32 as *const c_void,
                std::mem::size_of::<u32>() as u32,
            );
        }
        let headers_w = headers.map(wide);
        let (hdr_ptr, hdr_len) = match &headers_w {
            Some(h) => (h.as_ptr(), u32::MAX),
            None => (std::ptr::null(), 0),
        };
        let ok = unsafe {
            WinHttpSendRequest(req.0, hdr_ptr, hdr_len, std::ptr::null(), 0, 0, 0)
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
        if !(200..300).contains(&status) {
            return Err(format!("HTTP {status}"));
        }
        Ok(RequestHandles { req, _conn: conn, _session: session })
    }

    pub fn content_length(handles: &RequestHandles) -> u64 {
        let mut total: u32 = 0;
        let mut len = std::mem::size_of::<u32>() as u32;
        let ok = unsafe {
            WinHttpQueryHeaders(
                handles.req.0,
                WINHTTP_QUERY_CONTENT_LENGTH | WINHTTP_QUERY_FLAG_NUMBER,
                std::ptr::null(),
                &mut total as *mut u32 as *mut c_void,
                &mut len,
                std::ptr::null_mut(),
            )
        };
        if ok != 0 { total as u64 } else { 0 }
    }

    pub fn read_chunk(handles: &RequestHandles, buf: &mut [u8]) -> Result<usize, String> {
        let mut available: u32 = 0;
        let ok = unsafe { WinHttpQueryDataAvailable(handles.req.0, &mut available) };
        if ok == 0 {
            return Err(format!("WinHttpQueryDataAvailable failed ({})", std::io::Error::last_os_error()));
        }
        if available == 0 {
            return Ok(0);
        }
        let want = (available as usize).min(buf.len());
        let mut read: u32 = 0;
        let ok = unsafe {
            WinHttpReadData(handles.req.0, buf.as_mut_ptr() as *mut c_void, want as u32, &mut read)
        };
        if ok == 0 {
            return Err(format!("WinHttpReadData failed ({})", std::io::Error::last_os_error()));
        }
        Ok(read as usize)
    }

    pub fn get_string(url: &str) -> Result<String, String> {
        let handles = open_request(url, (20000, 20000, 20000, 20000), Some(PAGE_HEADERS))?;
        let mut out = Vec::new();
        let mut buf = [0u8; 16384];
        loop {
            let n = read_chunk(&handles, &mut buf)?;
            if n == 0 {
                break;
            }
            out.extend_from_slice(&buf[..n]);
            if out.len() > 32 * 1024 * 1024 {
                return Err("response too large".to_string());
            }
        }
        Ok(String::from_utf8_lossy(&out).into_owned())
    }
}

// ---------------------------------------------------------------------------
// GCC workflow
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct GccInstallResult {
    pub reboot_required: bool,
    pub cancelled: bool,
    pub success: bool,
    pub exit_code: i32,
    pub installer_path: Option<String>,
    pub error: Option<String>,
    pub zip_path: Option<String>,
}

impl Default for GccInstallResult {
    fn default() -> Self {
        Self {
            reboot_required: false,
            cancelled: false,
            success: false,
            exit_code: -1,
            installer_path: None,
            error: None,
            zip_path: None,
        }
    }
}

pub struct GccSetupWorkflow;

impl GccSetupWorkflow {
    pub fn download_and_install(progress: &Progress) -> GccInstallResult {
        let temp_root = std::env::temp_dir().join("GigabyteLite");
        let zip_path = temp_root.join("GCC.zip");
        let extract_dir = temp_root.join("gcc_extracted");
        let result = Self::download_and_install_inner(&temp_root, &zip_path, &extract_dir, progress);
        let _ = fs::remove_file(&zip_path);
        let _ = fs::remove_dir_all(&extract_dir);
        result
    }

    fn download_and_install_inner(
        temp_root: &Path,
        zip_path: &Path,
        extract_dir: &Path,
        progress: &Progress,
    ) -> GccInstallResult {
        let mut result = GccInstallResult::default();
        let outcome = (|| -> Result<(), String> {
            fs::create_dir_all(temp_root).map_err(|e| e.to_string())?;
            if extract_dir.exists() {
                let _ = fs::remove_dir_all(extract_dir);
            }

            progress.report("Поиск актуальной ссылки GCC на сайте GIGABYTE…");
            let found = find_gcc_zip_url(&|| progress.cancelled());
            let (page_url, download_url) = match found {
                Ok(v) => v,
                Err(e) if setup_core::is_cancelled_error(&e) => return Err(e),
                Err(e) => {
                    let error = if e.is_empty() {
                        "Не удалось найти ссылку на GCC.".to_string()
                    } else {
                        e
                    };
                    result.error = Some(error.clone());
                    gcc::log_install("gcc-download", &error);
                    return Ok(());
                }
            };
            gcc::log_install(
                "gcc-download",
                &format!("page={page_url} url={download_url}"),
            );

            progress.report("Скачивание GCC…");
            download_file(&download_url, zip_path, progress)?;
            result.zip_path = Some(zip_path.to_string_lossy().into_owned());

            if progress.cancelled() {
                return Err(setup_core::CANCELLED.to_string());
            }
            progress.report("Распаковка GCC…");
            fs::create_dir_all(extract_dir).map_err(|e| e.to_string())?;
            extract_zip(zip_path, extract_dir)?;
            if progress.cancelled() {
                return Err(setup_core::CANCELLED.to_string());
            }

            Self::run_extracted_install(extract_dir, progress, true, &mut result);
            Ok(())
        })();
        match outcome {
            Ok(()) => {}
            Err(e) if setup_core::is_cancelled_error(&e) => {
                result.cancelled = true;
                result.error = Some("Установка GCC отменена.".to_string());
            }
            Err(e) => {
                result.error = Some(e.clone());
                gcc::log_install("gcc-install-error", &e);
            }
        }
        result
    }

    pub fn install_from_zip(zip_path: &str, progress: &Progress) -> GccInstallResult {
        let temp_root = std::env::temp_dir().join("GigabyteLite");
        let extract_dir = temp_root.join("gcc_extracted");
        let result = Self::install_from_zip_inner(zip_path, &temp_root, &extract_dir, progress);
        let _ = fs::remove_dir_all(&extract_dir);
        result
    }

    fn install_from_zip_inner(
        zip_path: &str,
        temp_root: &Path,
        extract_dir: &Path,
        progress: &Progress,
    ) -> GccInstallResult {
        let mut result = GccInstallResult {
            zip_path: Some(zip_path.to_string()),
            ..Default::default()
        };
        let outcome = (|| -> Result<(), String> {
            if zip_path.trim().is_empty() || !Path::new(zip_path).is_file() {
                return Err("Архив GCC не найден.".to_string());
            }
            fs::create_dir_all(temp_root).map_err(|e| e.to_string())?;
            if extract_dir.exists() {
                let _ = fs::remove_dir_all(extract_dir);
            }
            fs::create_dir_all(extract_dir).map_err(|e| e.to_string())?;

            progress.report("Распаковка GCC…");
            extract_zip(Path::new(zip_path), extract_dir)?;

            Self::run_extracted_install(extract_dir, progress, false, &mut result);
            Ok(())
        })();
        match outcome {
            Ok(()) => {}
            Err(e) if setup_core::is_cancelled_error(&e) => {
                result.cancelled = true;
                result.error = Some("Установка GCC отменена.".to_string());
            }
            Err(e) => {
                result.error = Some(e.clone());
                gcc::log_install("gcc-install-error", &e);
            }
        }
        result
    }

    fn run_extracted_install(
        extract_dir: &Path,
        progress: &Progress,
        log_wmi_ok: bool,
        result: &mut GccInstallResult,
    ) {
        let installer = match find_installer(extract_dir) {
            Ok(p) => p,
            Err(e) => {
                result.error = Some(e);
                return;
            }
        };
        let installer_text = installer.to_string_lossy().into_owned();
        result.installer_path = Some(installer_text.clone());
        gcc::log_install("gcc-installer", &installer_text);

        progress.report("Проверка цифровой подписи GCC…");
        match verify_authenticode(&installer) {
            Ok(subject) => {
                gcc::log_install("gcc-signature", &format!("OK subject={subject}"));
            }
            Err(sig_err) => {
                let error = format!(
                    "Установщик GCC не прошёл проверку подписи. Установка прервана ради безопасности.\r\n{sig_err}"
                );
                result.error = Some(error);
                gcc::log_install("gcc-signature", &format!("FAIL {sig_err}"));
                return;
            }
        }
        if progress.cancelled() {
            result.cancelled = true;
            result.error = Some("Установка GCC отменена.".to_string());
            return;
        }

        progress.disable_cancel();
        progress.report("Установка официального GCC… Не выключайте ноутбук.");
        let working = installer.parent().map(|p| p.to_path_buf());
        match setup_win::shell_execute_wait_poll(
            &installer_text,
            "",
            working.as_deref(),
            &|| progress.cancelled(),
            || progress.report("Установка официального GCC… Не выключайте ноутбук."),
        ) {
            Ok(WaitOutcome::Exited(code)) => {
                result.exit_code = code as i32;
            }
            Ok(WaitOutcome::Cancelled) => {
                result.cancelled = true;
                result.error = Some("Установка GCC отменена пользователем.".to_string());
                return;
            }
            Err(e) => {
                gcc::log_install("gcc-install-error", &e);
                result.error = Some(e);
                return;
            }
        }
        gcc::log_install("gcc-installer-exit", &result.exit_code.to_string());
        if result.exit_code == 3010 || result.exit_code == 1641 {
            result.reboot_required = true;
        }

        progress.report("Проверка WMI после установки GCC…");
        if GccEnvironmentProbe::wait_for_wmi(60, progress) {
            if log_wmi_ok {
                gcc::log_install("gcc-wmi-after-install", "OK");
            }
        } else {
            gcc::log_install("gcc-wmi-after-install", "not responding");
            if !result.reboot_required {
                result.reboot_required = true;
            }
        }
        result.success = true;
    }

    pub fn register_post_gcc_cleanup(setup_exe: &str) {
        gcc::register_post_gcc_cleanup(setup_exe);
    }

    pub fn remove_post_gcc_cleanup() {
        gcc::remove_post_gcc_cleanup();
    }
}

fn fmt_round1(v: f64) -> String {
    let r = (v * 10.0).round() / 10.0;
    if (r - r.round()).abs() < 1e-9 {
        format!("{r:.0}")
    } else {
        format!("{r:.1}")
    }
}

fn download_file(url: &str, path: &Path, progress: &Progress) -> Result<(), String> {
    let temp = PathBuf::from(format!("{}.part", path.to_string_lossy()));
    if temp.exists() {
        let _ = fs::remove_file(&temp);
    }
    let attempt = (|| -> Result<(), String> {
        let handles = http::open_request(url, (30000, 30000, 30000, 60000), None)?;
        let total = http::content_length(&handles);
        let mut output = fs::File::create(&temp).map_err(|e| e.to_string())?;
        let mut buffer = [0u8; 81920];
        let mut done: u64 = 0;
        let clock = Instant::now();
        loop {
            let read = http::read_chunk(&handles, &mut buffer)?;
            if read == 0 {
                break;
            }
            if progress.cancelled() {
                drop(output);
                let _ = fs::remove_file(&temp);
                return Err(setup_core::CANCELLED.to_string());
            }
            output.write_all(&buffer[..read]).map_err(|e| e.to_string())?;
            done += read as u64;
            let percent = if total > 0 {
                ((done * 100 / total).min(99)) as u32
            } else {
                0
            };
            progress.report_percent(percent);
            let seconds = clock.elapsed().as_secs_f64();
            let speed = if seconds > 0.2 {
                done as f64 / 1048576.0 / seconds
            } else {
                0.0
            };
            let speed_text = if speed > 0.0 {
                format!(" · {} МБ/с", fmt_round1(speed))
            } else {
                String::new()
            };
            if total > 0 {
                progress.report(&format!(
                    "Скачивание GCC… {} / {} МБ{}",
                    fmt_round1(done as f64 / 1048576.0),
                    fmt_round1(total as f64 / 1048576.0),
                    speed_text
                ));
            } else {
                progress.report(&format!(
                    "Скачивание GCC… {} МБ{}",
                    fmt_round1(done as f64 / 1048576.0),
                    speed_text
                ));
            }
        }
        output.flush().map_err(|e| e.to_string())?;
        drop(output);
        let length = fs::metadata(&temp).map_err(|e| e.to_string())?.len();
        if length < 10 * 1024 * 1024 {
            return Err(format!(
                "Скачанный архив GCC слишком мал ({length} байт) и был отклонён."
            ));
        }
        if path.exists() {
            let _ = fs::remove_file(path);
        }
        fs::rename(&temp, path).map_err(|e| e.to_string())?;
        progress.report_percent(100);
        Ok(())
    })();
    if attempt.is_err() {
        let _ = fs::remove_file(&temp);
    }
    attempt
}

// ---------------------------------------------------------------------------
// URL discovery
// ---------------------------------------------------------------------------

pub fn find_gcc_zip_url(cancel: &dyn Fn() -> bool) -> Result<(String, String), String> {
    let mut errors: Vec<String> = Vec::new();
    let mut pages: Vec<String> = vec![
        "https://www.gigabyte.com/Support/Utility".to_string(),
        "https://www.gigabyte.com/Consumer/Software/GIGABYTE-Control-Center/".to_string(),
    ];
    if let Some(current) = model::current() {
        let slug = current.name.replace(' ', "-").replace('(', "").replace(')', "");
        pages.insert(0, format!("https://www.gigabyte.com/Laptop/{slug}/support"));
    }

    for page in &pages {
        if cancel() {
            return Err(setup_core::CANCELLED.to_string());
        }
        match http::get_string(page) {
            Ok(html) => {
                if cancel() {
                    return Err(setup_core::CANCELLED.to_string());
                }
                if let Some(found) = find_zip_link_in_html(&html) {
                    gcc::log_install("gcc-url", &format!("found on {page}: {found}"));
                    return Ok((page.clone(), found));
                }
                errors.push(format!("{page}: ссылка GCC не найдена"));
            }
            Err(e) => {
                errors.push(format!("{page}: {e}"));
                gcc::log_install("gcc-url-error", &format!("{page}: {e}"));
            }
        }
    }
    Err(format!(
        "Не удалось автоматически найти ссылку на GCC.\r\n{}\r\n\r\nВы можете выбрать ZIP-архив GCC вручную или открыть сайт GIGABYTE.",
        errors.join("\r\n")
    ))
}

fn find_ci(haystack: &str, needle: &str, start: usize) -> Option<usize> {
    let hb = haystack.as_bytes();
    let nb = needle.as_bytes();
    if nb.is_empty() {
        return if start <= hb.len() { Some(start) } else { None };
    }
    if nb.len() > hb.len() {
        return None;
    }
    let mut i = start;
    while i + nb.len() <= hb.len() {
        if haystack.is_char_boundary(i) && hb[i..i + nb.len()].eq_ignore_ascii_case(nb) {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn is_url_delimiter(ch: char) -> bool {
    matches!(ch, '"' | '\'' | '<' | '>') || ch.is_whitespace()
}

fn find_download_gigabyte_link(html: &str) -> Option<String> {
    const HTTPS_PREFIX: &str = "https://download.gigabyte.com/";
    const HTTP_PREFIX: &str = "http://download.gigabyte.com/";
    let mut search = 0usize;
    loop {
        let https = find_ci(html, HTTPS_PREFIX, search);
        let http = find_ci(html, HTTP_PREFIX, search);
        let start = match (https, http) {
            (Some(a), Some(b)) => a.min(b),
            (Some(a), None) => a,
            (None, Some(b)) => b,
            (None, None) => return None,
        };
        let prefix_len = if find_ci(&html[start..], HTTPS_PREFIX, 0) == Some(0) {
            HTTPS_PREFIX.len()
        } else {
            HTTP_PREFIX.len()
        };
        let mut end = start + prefix_len;
        for (offset, ch) in html[start + prefix_len..].char_indices() {
            if is_url_delimiter(ch) {
                break;
            }
            end = start + prefix_len + offset + ch.len_utf8();
        }
        let token = &html[start..end];
        if let Some(gcc_pos) = find_ci(token, "gcc", prefix_len) {
            if let Some(rel_zip) = find_ci(token, ".zip", gcc_pos + 3) {
                return Some(token[..rel_zip + 4].to_string());
            }
        }
        search = start + 1;
    }
}

fn find_filelist_link(html: &str) -> Option<String> {
    const NEEDLE: &str = "FileList/Utility/GCC_";
    let mut search = 0usize;
    loop {
        let pos = find_ci(html, NEEDLE, search)?;
        let tail_start = pos + NEEDLE.len();
        let tail = &html[tail_start..];
        let bytes = tail.as_bytes();
        let mut digits = 0usize;
        while digits < bytes.len() && (bytes[digits].is_ascii_digit() || bytes[digits] == b'.') {
            digits += 1;
        }
        // `[0-9\.]+\.zip` backtracks over the dot that belongs to `.zip`.
        while digits > 0 && bytes[digits - 1] == b'.' {
            digits -= 1;
        }
        if digits > 0 && bytes.len() >= digits + 4 && bytes[digits..digits + 4].eq_ignore_ascii_case(b".zip") {
            let end = tail_start + digits + 4;
            // Find the beginning of the surrounding URL token.
            let mut token_start = pos;
            while token_start > 0 {
                let Some(prev) = html[..token_start].chars().next_back() else { break };
                if is_url_delimiter(prev) {
                    break;
                }
                token_start -= prev.len_utf8();
            }
            let before = &html[token_start..pos];
            let http_pos = match (find_ci(before, "http://", 0), find_ci(before, "https://", 0)) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (Some(a), None) => Some(a),
                (None, Some(b)) => Some(b),
                (None, None) => None,
            };
            let value_start = if let Some(h) = http_pos {
                token_start + h
            } else if html[..pos].ends_with('/') {
                pos - 1
            } else {
                pos
            };
            let value = &html[value_start..end];
            if value.starts_with('/') {
                return Some(format!("https://download.gigabyte.com{value}"));
            }
            if value.len() >= 4 && value[..4].eq_ignore_ascii_case("http") {
                return Some(value.to_string());
            }
            // Pattern matched, but the value is relative without a leading
            // slash: the C# code also returns null in this case.
            return None;
        }
        search = pos + 1;
    }
}

/// Find the GCC ZIP link in HTML, mirroring both regular expressions from
/// `GccSetup.cs` without pulling a regex engine into the installer.
pub fn find_zip_link_in_html(html: &str) -> Option<String> {
    if html.is_empty() {
        return None;
    }
    let decoded = html.replace("&amp;", "&").replace("\\/", "/");
    if let Some(found) = find_download_gigabyte_link(&decoded) {
        return Some(found);
    }
    find_filelist_link(&decoded)
}

// ---------------------------------------------------------------------------
// ZIP extraction and installer selection
// ---------------------------------------------------------------------------

fn extract_zip(zip_path: &Path, extract_dir: &Path) -> Result<(), String> {
    let file = fs::File::open(zip_path).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        let Some(relative) = entry.enclosed_name() else {
            return Err(format!("Недопустимый путь в архиве GCC: {}", entry.name()));
        };
        let out_path = extract_dir.join(&relative);
        if entry.is_dir() {
            fs::create_dir_all(&out_path).map_err(|e| e.to_string())?;
            continue;
        }
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut out = fs::File::create(&out_path).map_err(|e| e.to_string())?;
        std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn collect_exes(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("Не удалось прочитать архив GCC: {e}"))?;
    let mut paths: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            collect_exes(&path, out)?;
        } else if path.extension().map(|e| e.eq_ignore_ascii_case("exe")).unwrap_or(false) {
            out.push(path);
        }
    }
    Ok(())
}

pub fn installer_rank(file_name: &str) -> i32 {
    let name = file_name.to_ascii_lowercase();
    if name.starts_with("unins")
        || name.contains("vcredist")
        || name.contains("dotnet")
        || name == "instupd.exe"
    {
        return 0;
    }
    if name.contains("gigabyte control center") || name.contains("control center") {
        6
    } else if name.contains("gcc") {
        5
    } else if name.contains("setup") || name.contains("install") {
        4
    } else {
        1
    }
}

pub fn find_installer(root: &Path) -> Result<PathBuf, String> {
    let mut files = Vec::new();
    collect_exes(root, &mut files)?;
    let mut best: Option<PathBuf> = None;
    let mut best_rank = 0;
    for file in files {
        let name = file
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let rank = installer_rank(&name);
        if rank > best_rank {
            best_rank = rank;
            best = Some(file);
        }
    }
    best.ok_or_else(|| "В архиве GCC не найден установочный EXE.".to_string())
}

// ---------------------------------------------------------------------------
// Authenticode
// ---------------------------------------------------------------------------

pub fn extract_name_part(subject: &str, key: &str) -> Option<String> {
    if subject.is_empty() {
        return None;
    }
    let mut segments: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    for ch in subject.chars() {
        if ch == '"' {
            in_quotes = !in_quotes;
            current.push(ch);
        } else if ch == ',' && !in_quotes {
            segments.push(std::mem::take(&mut current));
        } else {
            current.push(ch);
        }
    }
    segments.push(current);
    for segment in segments {
        let segment = segment.trim();
        let Some(eq) = segment.find('=') else { continue };
        let name = segment[..eq].trim();
        if name.eq_ignore_ascii_case(key) {
            let mut value = segment[eq + 1..].trim().to_string();
            if value.len() >= 2 && value.starts_with('"') && value.ends_with('"') {
                value = value[1..value.len() - 1].to_string();
            }
            return Some(value);
        }
    }
    None
}

pub fn normalize_publisher(value: &str) -> String {
    let mut out = String::new();
    for ch in value.chars() {
        if ch.is_alphanumeric() {
            for upper in ch.to_uppercase() {
                out.push(upper);
            }
        }
    }
    out
}

pub fn is_expected_publisher(subject: &str) -> bool {
    const EXPECTED: &str = "GIGABYTETECHNOLOGYCOLTD";
    let cn = extract_name_part(subject, "CN").unwrap_or_default();
    if normalize_publisher(&cn) == EXPECTED {
        return true;
    }
    let org = extract_name_part(subject, "O").unwrap_or_default();
    normalize_publisher(&org) == EXPECTED
}

/// Read the signer certificate subject (X.500 string, like
/// `X509Certificate.CreateFromSignedFile(path).Subject`).
pub fn read_subject(path: &Path) -> Option<String> {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::Security::Cryptography::{
            CertCloseStore, CertFindCertificateInStore, CertFreeCertificateContext, CertNameToStrW,
            CryptMsgClose, CryptMsgGetParam, CryptQueryObject, CERT_FIND_SUBJECT_CERT,
            CERT_QUERY_CONTENT_FLAG_PKCS7_SIGNED_EMBED, CERT_QUERY_FORMAT_FLAG_BINARY,
            CERT_QUERY_OBJECT_FILE, CERT_X500_NAME_STR, CMSG_SIGNER_INFO, CMSG_SIGNER_INFO_PARAM,
        };
        let path_w: Vec<u16> = path
            .to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let mut encoding: u32 = 0;
        let mut content_type: u32 = 0;
        let mut format_type: u32 = 0;
        let mut store = std::ptr::null_mut();
        let mut msg: *mut c_void = std::ptr::null_mut();
        let mut context: *mut c_void = std::ptr::null_mut();
        let ok = CryptQueryObject(
            CERT_QUERY_OBJECT_FILE as u32,
            path_w.as_ptr() as *const c_void,
            CERT_QUERY_CONTENT_FLAG_PKCS7_SIGNED_EMBED,
            CERT_QUERY_FORMAT_FLAG_BINARY,
            0,
            &mut encoding,
            &mut content_type,
            &mut format_type,
            &mut store,
            &mut msg,
            &mut context,
        );
        if ok == 0 || msg.is_null() || store.is_null() {
            if !msg.is_null() {
                CryptMsgClose(msg);
            }
            if !store.is_null() {
                CertCloseStore(store, 0);
            }
            return None;
        }
        let mut subject: Option<String> = None;
        let mut signer_size: u32 = 0;
        if CryptMsgGetParam(
            msg,
            CMSG_SIGNER_INFO_PARAM,
            0,
            std::ptr::null_mut(),
            &mut signer_size,
        ) != 0
            && signer_size > 0
        {
            let words = (signer_size as usize + std::mem::size_of::<usize>() - 1)
                / std::mem::size_of::<usize>();
            let mut buffer = vec![0usize; words];
            if CryptMsgGetParam(
                msg,
                CMSG_SIGNER_INFO_PARAM,
                0,
                buffer.as_mut_ptr() as *mut c_void,
                &mut signer_size,
            ) != 0
            {
                let signer = buffer.as_ptr() as *const CMSG_SIGNER_INFO;
                let cert = CertFindCertificateInStore(
                    store,
                    encoding,
                    0,
                    CERT_FIND_SUBJECT_CERT,
                    signer as *const c_void,
                    std::ptr::null(),
                );
                if !cert.is_null() {
                    let needed = CertNameToStrW(
                        encoding,
                        &(*(*cert).pCertInfo).Subject as *const _,
                        CERT_X500_NAME_STR,
                        std::ptr::null_mut(),
                        0,
                    );
                    if needed > 0 {
                        let mut name_buf = vec![0u16; needed as usize];
                        let written = CertNameToStrW(
                            encoding,
                            &(*(*cert).pCertInfo).Subject as *const _,
                            CERT_X500_NAME_STR,
                            name_buf.as_mut_ptr(),
                            needed,
                        );
                        if written > 0 {
                            let end = name_buf.iter().position(|&c| c == 0).unwrap_or(name_buf.len());
                            let text = String::from_utf16_lossy(&name_buf[..end]);
                            if !text.is_empty() {
                                subject = Some(text);
                            }
                        }
                    }
                    CertFreeCertificateContext(cert);
                }
            }
        }
        CryptMsgClose(msg);
        CertCloseStore(store, 0);
        subject
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        None
    }
}

/// Verify Authenticode signature and publisher, returning the signer subject.
pub fn verify_authenticode(path: &Path) -> Result<String, String> {
    let subject = match read_subject(path) {
        Some(s) if !s.trim().is_empty() => s,
        _ => return Err("Файл не имеет цифровой подписи.".to_string()),
    };
    if !is_expected_publisher(&subject) {
        return Err(format!(
            "Подпись принадлежит другому издателю: {subject}\r\nОжидается GIGABYTE Technology Co., Ltd."
        ));
    }

    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::Security::WinTrust::{
            WinVerifyTrust, WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_DATA, WINTRUST_FILE_INFO,
            WTD_CHOICE_FILE, WTD_REVOCATION_CHECK_NONE, WTD_REVOKE_NONE, WTD_STATEACTION_CLOSE,
            WTD_STATEACTION_VERIFY, WTD_UI_NONE,
        };
        let path_w: Vec<u16> = path
            .to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let mut file_info: WINTRUST_FILE_INFO = std::mem::zeroed();
        file_info.cbStruct = std::mem::size_of::<WINTRUST_FILE_INFO>() as u32;
        file_info.pcwszFilePath = path_w.as_ptr();
        let mut data: WINTRUST_DATA = std::mem::zeroed();
        data.cbStruct = std::mem::size_of::<WINTRUST_DATA>() as u32;
        data.dwUIChoice = WTD_UI_NONE;
        data.fdwRevocationChecks = WTD_REVOKE_NONE;
        data.dwUnionChoice = WTD_CHOICE_FILE;
        data.Anonymous.pFile = &mut file_info;
        data.dwStateAction = WTD_STATEACTION_VERIFY;
        data.dwProvFlags = WTD_REVOCATION_CHECK_NONE;
        let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
        let result = WinVerifyTrust(
            std::ptr::null_mut(),
            &mut action,
            &mut data as *mut WINTRUST_DATA as *mut c_void,
        );
        data.dwStateAction = WTD_STATEACTION_CLOSE;
        WinVerifyTrust(
            std::ptr::null_mut(),
            &mut action,
            &mut data as *mut WINTRUST_DATA as *mut c_void,
        );
        if result != 0 {
            let code = result as u32;
            let mut error = format!("WinVerifyTrust: 0x{code:08X}");
            if code == 0x800B0100 {
                error.push_str(" (нет подписи)");
            } else if code == 0x800B0109 {
                error.push_str(" (недоверенный корневой сертификат)");
            } else if code == 0x80096010 {
                error.push_str(" (повреждённая подпись)");
            }
            return Err(error);
        }
    }
    #[cfg(not(windows))]
    {
        return Err("WinVerifyTrust is only available on Windows.".to_string());
    }
    Ok(subject)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn publisher_extraction_and_normalization() {
        // CertNameToStrW quotes values containing commas, as in the C# parser.
        let subject =
            "CN=\"GIGABYTE Technology Co., Ltd.\", O=\"GIGABYTE Technology Co., Ltd.\", C=TW";
        assert_eq!(
            extract_name_part(subject, "CN").as_deref(),
            Some("GIGABYTE Technology Co., Ltd.")
        );
        assert_eq!(
            extract_name_part(subject, "O").as_deref(),
            Some("GIGABYTE Technology Co., Ltd.")
        );
        assert!(is_expected_publisher(subject));
        assert_eq!(normalize_publisher("GIGABYTE Technology Co., Ltd."), "GIGABYTETECHNOLOGYCOLTD");
        let quoted = "O=\"GIGABYTE Technology Co., Ltd.\", CN=Other";
        assert_eq!(
            extract_name_part(quoted, "O").as_deref(),
            Some("GIGABYTE Technology Co., Ltd.")
        );
        assert!(is_expected_publisher(quoted));
        assert!(!is_expected_publisher("CN=GIGABYTE Technology Co., C=TW"));
        assert!(!is_expected_publisher("CN=Evil Corp, O=Evil Corp"));
        assert!(!is_expected_publisher("CN=NVIDIA Corporation"));
        assert!(extract_name_part("", "CN").is_none());
    }

    #[test]
    fn html_link_discovery() {
        // The C# regex ends at `.zip`; a query string after it is not captured.
        let html = r#"<a href="https:\/\/download.gigabyte.com\/FileList\/Utility\/GCC_25.09.12.01.zip?x=1&amp;y=2">GCC</a>"#;
        assert_eq!(
            find_zip_link_in_html(html).as_deref(),
            Some("https://download.gigabyte.com/FileList/Utility/GCC_25.09.12.01.zip")
        );
        let html2 = r#"<a href="/FileList/Utility/GCC_25.09.12.01.zip">GCC</a>"#;
        assert_eq!(
            find_zip_link_in_html(html2).as_deref(),
            Some("https://download.gigabyte.com/FileList/Utility/GCC_25.09.12.01.zip")
        );
        let html3 = r#"<a href="https://www.gigabyte.com/FileList/Utility/GCC_1.2.3.zip">x</a>"#;
        assert_eq!(
            find_zip_link_in_html(html3).as_deref(),
            Some("https://www.gigabyte.com/FileList/Utility/GCC_1.2.3.zip")
        );
        assert!(find_zip_link_in_html("<html><body>no links</body></html>").is_none());
        assert!(find_zip_link_in_html("").is_none());
        let bad = r#"<a href="https://download.gigabyte.com/FileList/Utility/Other.zip">x</a>"#;
        assert!(find_zip_link_in_html(bad).is_none());
    }

    #[test]
    fn installer_ranking_and_filtering() {
        assert_eq!(installer_rank("unins000.exe"), 0);
        assert_eq!(installer_rank("vcredist_x64.exe"), 0);
        assert_eq!(installer_rank("dotnet_runtime.exe"), 0);
        assert_eq!(installer_rank("instupd.exe"), 0);
        assert_eq!(installer_rank("Gigabyte Control Center Setup.exe"), 6);
        assert_eq!(installer_rank("GCC_Installer.exe"), 5);
        assert_eq!(installer_rank("setup.exe"), 4);
        assert_eq!(installer_rank("helper.exe"), 1);
    }

    #[test]
    fn installer_selection_prefers_control_center() {
        let root = std::env::temp_dir().join(format!("gl_setup_test_{}", setup_win::new_guid_n()));
        let _ = fs::create_dir_all(root.join("sub"));
        fs::write(root.join("unins000.exe"), b"x").unwrap();
        fs::write(root.join("helper.exe"), b"x").unwrap();
        fs::write(root.join("sub").join("GCC_Setup.exe"), b"x").unwrap();
        fs::write(root.join("Gigabyte Control Center.exe"), b"x").unwrap();
        let chosen = find_installer(&root).unwrap();
        assert_eq!(chosen.file_name().unwrap().to_string_lossy(), "Gigabyte Control Center.exe");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn environment_readiness_flags() {
        let mut r = GccEnvironmentReport::default();
        assert!(!r.core_ready());
        r.wmi_ok = true;
        assert!(!r.core_ready());
        r.acpimof_found = true;
        assert!(r.core_ready());
        assert!(!r.drivers_ready());
        r.yccdrv_found = true;
        assert!(r.drivers_ready());
    }
}
