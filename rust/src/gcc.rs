//! GIGABYTE Control Center (GCC) runtime guard and cleanup.
//! Port of the V0.3 `GccManager` detection/disable/restore logic, sharing the
//! same `state.json` and `gcc_backup` directory in `%ProgramData%\GigabyteLite`.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use wmi::{Variant, WMIConnection};

use crate::autostart::run_hidden;
use crate::log;
use crate::wmi_gb::variant_to_string;

pub const KNOWN_PROCESS_NAMES: &[&str] = &[
    "GCC", "ControlCenter", "GigabyteControlCenter", "GBTService", "GNS", "GprocSrvc",
    "AiPowerGearService", "ApCent", "gcupd", "DrvUpd", "OSDwindow",
    // GCC 26.12.14.01 components: VGA/LCD service, Sidekick hardware monitor,
    // Notebook companion tools and the new launcher.
    "LaunchGCC", "Ai Power Gear", "ConsoleAppNvapi25", "NvWalkThrough",
    "AorusLcdService", "Gv.PresentMon", "GvFPS", "GvFvSDKCSharp", "AorusLcdAmdGpuHelper",
    "MSIV", "Monitor_SIV", "uthardwaremonitorcmd", "cpudump",
];

const KNOWN_SERVICES: &[&str] = &[
    "GprocSrvc", "GBTService", "GNS", "ApCent", "AiPowerGearService", "GCUpd", "DrvUpd",
    "GigabyteControlCenter", "GigabyteControlCenterService",
    // GCC 26.12.14.01 services
    "AorusLcdService", "MSIV", "AORUS LCD Panel Service", "AORUS AIO 2 Panel Service",
];

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GccServiceBackup {
    pub name: String,
    pub display_name: String,
    pub start_mode: String,
    pub was_running: bool,
    pub path: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GccTaskBackup {
    pub name: String,
    pub xml_file: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GccRunBackup {
    pub hive: String,
    pub key: String,
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GccShortcutBackup {
    pub original_path: String,
    pub backup_file: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GccState {
    pub gcc_cleanup_performed: bool,
    pub gcc_user_preference: String,
    pub gcc_blocked: bool,
    pub status: String,
    pub gcc_installed_waiting_reboot: bool,
    pub gcc_install_dir: Option<String>,
    pub last_setup_step: String,
    pub last_setup_error: String,
    pub acpimof_path: Option<String>,
    pub yccdrv_path: Option<String>,
    pub wmi_ok: bool,
    pub services: Vec<GccServiceBackup>,
    pub tasks: Vec<GccTaskBackup>,
    pub run_entries: Vec<GccRunBackup>,
    pub shortcuts: Vec<GccShortcutBackup>,
}

impl GccState {
    pub fn has_backup(&self) -> bool {
        self.gcc_cleanup_performed
            && (!self.services.is_empty()
                || !self.tasks.is_empty()
                || !self.run_entries.is_empty()
                || !self.shortcuts.is_empty())
    }
}

#[derive(Debug, Clone)]
pub struct GccEvidence {
    pub kind: &'static str,
    pub name: String,
    pub detail: String,
}

impl std::fmt::Display for GccEvidence {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.detail.is_empty() {
            write!(f, "{}: {}", self.kind, self.name)
        } else {
            write!(f, "{}: {} - {}", self.kind, self.name, self.detail)
        }
    }
}

pub fn state_path() -> PathBuf {
    log::data_dir().join("state.json")
}

pub fn backup_dir() -> PathBuf {
    log::data_dir().join("gcc_backup")
}

pub fn log_runtime(message: &str) {
    let path = log::data_dir().join("runtime.log");
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let line = format!("[{}] {}\r\n", log::timestamp(), message);
    use std::io::Write;
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = f.write_all(line.as_bytes());
    }
}

pub fn load_state() -> GccState {
    let path = state_path();
    for candidate in [path.clone(), path.with_extension("json.bak")] {
        if let Ok(text) = fs::read_to_string(&candidate) {
            if let Ok(state) = serde_json::from_str::<GccState>(&text) {
                return state;
            }
        }
    }
    GccState::default()
}

pub fn save_state(state: &GccState) {
    let path = state_path();
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let Ok(json) = serde_json::to_string(state) else { return };
    let tmp = path.with_extension("json.tmp");
    let bak = path.with_extension("json.bak");
    if fs::write(&tmp, json.as_bytes()).is_ok() {
        if path.exists() {
            let _ = fs::remove_file(&bak);
            let _ = fs::rename(&path, &bak);
        }
        let _ = fs::rename(&tmp, &path);
    }
}

pub fn set_user_preference(preference: &str, blocked: bool) {
    let mut state = load_state();
    state.gcc_user_preference = preference.to_string();
    state.gcc_blocked = blocked;
    if preference.eq_ignore_ascii_case("disabled") {
        state.gcc_cleanup_performed = true;
        state.gcc_blocked = false;
    }
    save_state(&state);
}

/// Persist the runtime block flag without changing the user's preference.
/// Mirrors the V0.3 `EnterGccBlockedState` / `ClearGccBlock` state updates when
/// GCC becomes active (or goes away) after startup.
pub fn set_blocked(blocked: bool) {
    let mut state = load_state();
    if state.gcc_blocked != blocked {
        state.gcc_blocked = blocked;
        save_state(&state);
    }
}

// ---------------------------------------------------------------------------
// Registry helpers
// ---------------------------------------------------------------------------

#[cfg(windows)]
mod reg {
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegDeleteValueW, RegEnumKeyExW,
        RegEnumValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
        HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_SET_VALUE, KEY_WRITE,
        REG_DWORD, REG_OPTION_NON_VOLATILE, REG_SZ,
    };

    const KEY_WOW64_64KEY: u32 = 0x0100;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn hive(name: &str) -> HKEY {
        if name.eq_ignore_ascii_case("HKCU") { HKEY_CURRENT_USER } else { HKEY_LOCAL_MACHINE }
    }

    pub struct Key(pub HKEY);
    impl Drop for Key {
        fn drop(&mut self) {
            unsafe { RegCloseKey(self.0) };
        }
    }

    pub fn open(h: HKEY, subkey: &str, write: bool) -> Option<Key> {
        let w = wide(subkey);
        let mut out: HKEY = std::ptr::null_mut();
        let access = if write { KEY_SET_VALUE | KEY_WRITE } else { KEY_READ } | KEY_WOW64_64KEY;
        let rc = unsafe { RegOpenKeyExW(h, w.as_ptr(), 0, access, &mut out) };
        if rc == ERROR_SUCCESS { Some(Key(out)) } else { None }
    }

    pub fn read_string(h: HKEY, subkey: &str, value: &str) -> Option<String> {
        let key = open(h, subkey, false)?;
        let wv = wide(value);
        let mut ty: u32 = 0;
        let mut size: u32 = 0;
        let rc = unsafe {
            RegQueryValueExW(key.0, wv.as_ptr(), std::ptr::null(), &mut ty, std::ptr::null_mut(), &mut size)
        };
        if rc != ERROR_SUCCESS || size == 0 {
            return None;
        }
        let mut buf = vec![0u8; size as usize + 2];
        let mut size2 = buf.len() as u32;
        let rc = unsafe {
            RegQueryValueExW(key.0, wv.as_ptr(), std::ptr::null(), &mut ty, buf.as_mut_ptr(), &mut size2)
        };
        if rc != ERROR_SUCCESS {
            return None;
        }
        if ty == REG_SZ || ty == 2 {
            let u16s: Vec<u16> = buf[..size2 as usize]
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .take_while(|c| *c != 0)
                .collect();
            Some(String::from_utf16_lossy(&u16s))
        } else if ty == 4 && size2 >= 4 {
            Some(u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]).to_string())
        } else {
            None
        }
    }

    pub fn read_dword(h: HKEY, subkey: &str, value: &str) -> Option<u32> {
        let key = open(h, subkey, false)?;
        let wv = wide(value);
        let mut ty: u32 = 0;
        let mut data: u32 = 0;
        let mut size: u32 = 4;
        let rc = unsafe {
            RegQueryValueExW(
                key.0,
                wv.as_ptr(),
                std::ptr::null(),
                &mut ty,
                &mut data as *mut u32 as *mut u8,
                &mut size,
            )
        };
        if rc == ERROR_SUCCESS && ty == 4 { Some(data) } else { None }
    }

    pub fn enum_values(h: HKEY, subkey: &str) -> Vec<(String, String)> {
        let mut out = Vec::new();
        let Some(key) = open(h, subkey, false) else { return out };
        let mut index = 0u32;
        loop {
            let mut name_buf = [0u16; 512];
            let mut name_len = name_buf.len() as u32;
            let mut ty: u32 = 0;
            let mut data_size: u32 = 0;
            let rc = unsafe {
                RegEnumValueW(
                    key.0,
                    index,
                    name_buf.as_mut_ptr(),
                    &mut name_len,
                    std::ptr::null(),
                    &mut ty,
                    std::ptr::null_mut(),
                    &mut data_size,
                )
            };
            if rc != ERROR_SUCCESS {
                break;
            }
            index += 1;
            let name = String::from_utf16_lossy(&name_buf[..name_len as usize]);
            if data_size == 0 {
                continue;
            }
            let mut buf = vec![0u8; data_size as usize + 2];
            let mut size2 = buf.len() as u32;
            let mut name_len2 = name_buf.len() as u32;
            let rc = unsafe {
                RegEnumValueW(
                    key.0,
                    index - 1,
                    name_buf.as_mut_ptr(),
                    &mut name_len2,
                    std::ptr::null(),
                    &mut ty,
                    buf.as_mut_ptr(),
                    &mut size2,
                )
            };
            if rc != ERROR_SUCCESS {
                continue;
            }
            if ty == REG_SZ || ty == 2 {
                let u16s: Vec<u16> = buf[..size2 as usize]
                    .chunks_exact(2)
                    .map(|c| u16::from_le_bytes([c[0], c[1]]))
                    .take_while(|c| *c != 0)
                    .collect();
                out.push((name, String::from_utf16_lossy(&u16s)));
            }
        }
        out
    }

    pub fn delete_value(h: HKEY, subkey: &str, value: &str) -> bool {
        let Some(key) = open(h, subkey, true) else { return false };
        let wv = wide(value);
        let rc = unsafe { RegDeleteValueW(key.0, wv.as_ptr()) };
        rc == ERROR_SUCCESS
    }

    fn create_key(h: HKEY, subkey: &str) -> Option<Key> {
        let w = wide(subkey);
        let mut out: HKEY = std::ptr::null_mut();
        let rc = unsafe {
            RegCreateKeyExW(
                h,
                w.as_ptr(),
                0,
                std::ptr::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE | KEY_WRITE | KEY_WOW64_64KEY,
                std::ptr::null(),
                &mut out,
                std::ptr::null_mut(),
            )
        };
        if rc == ERROR_SUCCESS {
            Some(Key(out))
        } else {
            None
        }
    }

    pub fn set_string(h: HKEY, subkey: &str, value: &str, data: &str) -> bool {
        let Some(key) = create_key(h, subkey) else { return false };
        let wv = wide(value);
        let wd = wide(data);
        let bytes = (wd.len() * 2) as u32;
        let rc = unsafe {
            RegSetValueExW(key.0, wv.as_ptr(), 0, REG_SZ, wd.as_ptr() as *const u8, bytes)
        };
        rc == ERROR_SUCCESS
    }

    pub fn set_dword(h: HKEY, subkey: &str, value: &str, data: u32) -> bool {
        let Some(key) = create_key(h, subkey) else { return false };
        let wv = wide(value);
        let rc = unsafe {
            RegSetValueExW(
                key.0,
                wv.as_ptr(),
                0,
                REG_DWORD,
                &data as *const u32 as *const u8,
                4,
            )
        };
        rc == ERROR_SUCCESS
    }

    pub fn enum_subkeys(h: HKEY, subkey: &str) -> Vec<String> {
        let mut out = Vec::new();
        let Some(key) = open(h, subkey, false) else { return out };
        let mut index = 0u32;
        loop {
            let mut name_buf = [0u16; 512];
            let mut name_len = (name_buf.len() - 1) as u32;
            let rc = unsafe {
                RegEnumKeyExW(
                    key.0,
                    index,
                    name_buf.as_mut_ptr(),
                    &mut name_len,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            };
            if rc != ERROR_SUCCESS {
                break;
            }
            index += 1;
            out.push(String::from_utf16_lossy(&name_buf[..name_len as usize]));
        }
        out
    }

    pub fn delete_tree(h: HKEY, subkey: &str) -> bool {
        // RegDeleteTreeW works on a parent key opened with KEY_READ/KEY_WRITE.
        let (parent, leaf) = match subkey.rsplit_once('\\') {
            Some((p, l)) => (p.to_string(), l.to_string()),
            None => (String::new(), subkey.to_string()),
        };
        if leaf.is_empty() {
            return false;
        }
        if parent.is_empty() {
            let wl = wide(&leaf);
            let rc = unsafe { RegDeleteTreeW(h, wl.as_ptr()) };
            return rc == ERROR_SUCCESS;
        }
        let Some(parent_key) = open(h, &parent, true) else {
            // The key may already be absent.
            return open(h, &parent, false).is_none();
        };
        let wl = wide(&leaf);
        let rc = unsafe { RegDeleteTreeW(parent_key.0, wl.as_ptr()) };
        rc == ERROR_SUCCESS
    }
}

#[cfg(not(windows))]
mod reg {
    pub type Hkey = isize;
    pub fn hive(_name: &str) -> Hkey { 0 }
    pub fn read_string(_h: Hkey, _subkey: &str, _value: &str) -> Option<String> { None }
    pub fn read_dword(_h: Hkey, _subkey: &str, _value: &str) -> Option<u32> { None }
    pub fn enum_values(_h: Hkey, _subkey: &str) -> Vec<(String, String)> { Vec::new() }
    pub fn delete_value(_h: Hkey, _subkey: &str, _value: &str) -> bool { false }
    pub fn set_string(_h: Hkey, _subkey: &str, _value: &str, _data: &str) -> bool { false }
    pub fn set_dword(_h: Hkey, _subkey: &str, _value: &str, _data: u32) -> bool { false }
    pub fn enum_subkeys(_h: Hkey, _subkey: &str) -> Vec<String> { Vec::new() }
    pub fn delete_tree(_h: Hkey, _subkey: &str) -> bool { false }
}

// ---------------------------------------------------------------------------
// Detection
// ---------------------------------------------------------------------------

pub fn is_gcc_product_name(name: &str) -> bool {
    let n = name.trim().to_ascii_uppercase();
    if n.is_empty() {
        return false;
    }
    n.contains("GIGABYTE CONTROL CENTER")
        || n.contains("GIGABYTE CONTROL CENTRE")
        || n == "GCC"
        || n.starts_with("GCC ")
}

pub fn is_gcc_service(name: &str, display: &str, path: &str) -> bool {
    let n = name.to_ascii_uppercase();
    let d = display.to_ascii_uppercase();
    let p = path.to_ascii_uppercase();
    if n == "GIGABYTELITE" || n == "GDRV3" {
        return false;
    }
    if p.contains("\\GIGABYTE\\CONTROL CENTER") || p.contains("\\GCC\\") {
        return true;
    }
    if d.contains("GIGABYTE CONTROL CENTER") || d.contains("GIGABYTE CONTROL CENTRE") {
        return true;
    }
    if n.starts_with("GIGABYTECONTROLCENTER") || n.starts_with("GBUPDATE") || n.starts_with("GCC") {
        return true;
    }
    if n.contains("AORUSLCD") || n.contains("AORUS LCD") || n.contains("AORUS AIO") {
        return true;
    }
    if n == "MSIV" && (p.contains("GIGABYTE") || p.contains("\\GCC") || p.contains("SIDEKICK")) {
        return true;
    }
    matches!(
        n.as_str(),
        "GBTSERVICE" | "GNS" | "GPROCSRVC" | "AIPOWERGEARSERVICE" | "APCENT" | "GCUPD" | "DRVUPD"
            | "AORUSLCDSERVICE" | "MSIV"
    )
}

fn is_gcc_process_name(name: &str) -> bool {
    let n = name.to_ascii_uppercase();
    if n == "GIGABYTELITE" {
        return false;
    }
    KNOWN_PROCESS_NAMES.iter().any(|k| k.eq_ignore_ascii_case(&n))
}

fn is_gcc_process(name: &str, path: Option<&str>) -> bool {
    let n = name.to_ascii_uppercase();
    let p = path.unwrap_or("").to_ascii_uppercase();
    if p.contains("\\GIGABYTELITE\\") {
        return false;
    }
    if n == "GCC" || n == "CONTROLCENTER" {
        return p.contains("GIGABYTE") || p.contains("\\CONTROL CENTER\\") || p.contains("\\GCC\\");
    }
    if n == "MSIV" && !p.is_empty() {
        return p.contains("GIGABYTE") || p.contains("\\GCC\\") || p.contains("SIDEKICK");
    }
    true
}

fn process_needs_path(name: &str) -> bool {
    matches!(name.to_ascii_uppercase().as_str(), "GCC" | "CONTROLCENTER" | "MSIV")
}

/// Return the PID and name of every running GCC process that belongs to GCC.
fn running_gcc_processes() -> Vec<(u32, String)> {
    let my_pid = std::process::id();
    let mut out = Vec::new();
    for (pid, name) in list_processes() {
        if pid == my_pid || !is_gcc_process_name(&name) {
            continue;
        }
        let path = if process_needs_path(&name) { process_path(pid) } else { None };
        if is_gcc_process(&name, path.as_deref()) {
            out.push((pid, name));
        }
    }
    out
}

#[cfg(windows)]
fn post_close_to_process(pid: u32) {
    use windows_sys::Win32::Foundation::{HWND, LPARAM, BOOL};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowThreadProcessId, PostMessageW, WM_CLOSE,
    };
    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let mut window_pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut window_pid);
        if window_pid == lparam as u32 {
            PostMessageW(hwnd, WM_CLOSE, 0, 0);
        }
        1
    }
    unsafe {
        EnumWindows(Some(enum_proc), pid as LPARAM);
    }
}

#[cfg(not(windows))]
fn post_close_to_process(_pid: u32) {}

#[cfg(windows)]
fn terminate_process(pid: u32) -> Result<(), String> {
    use windows_sys::Win32::Foundation::{
        CloseHandle, GetLastError, ERROR_INVALID_PARAMETER, WAIT_OBJECT_0, WAIT_TIMEOUT,
    };
    use windows_sys::Win32::System::Threading::{
        OpenProcess, TerminateProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
    };

    // Give windows a moment to close gracefully (OSDwindow has a tray icon),
    // then terminate the process if it is still alive.
    post_close_to_process(pid);
    unsafe {
        let handle = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, 0, pid);
        if handle.is_null() {
            let err = GetLastError();
            if err == ERROR_INVALID_PARAMETER {
                return Ok(()); // Process already exited.
            }
            return Err(format!("OpenProcess({pid}) failed: error {err}"));
        }
        let wait = WaitForSingleObject(handle, 1000);
        if wait == WAIT_OBJECT_0 {
            CloseHandle(handle);
            return Ok(());
        }
        if wait != WAIT_TIMEOUT {
            let err = GetLastError();
            CloseHandle(handle);
            return Err(format!("WaitForSingleObject({pid}) failed: error {err}"));
        }
        let terminated = TerminateProcess(handle, 1) != 0;
        let term_err = if terminated { 0 } else { GetLastError() };
        let wait = WaitForSingleObject(handle, 5000);
        let exit_err = if wait == WAIT_OBJECT_0 { 0 } else { GetLastError() };
        CloseHandle(handle);
        if wait == WAIT_OBJECT_0 {
            Ok(())
        } else if !terminated {
            Err(format!("TerminateProcess({pid}) failed: error {term_err}"))
        } else {
            Err(format!("Process {pid} did not exit after termination: error {exit_err}"))
        }
    }
}

#[cfg(not(windows))]
fn terminate_process(_pid: u32) -> Result<(), String> {
    Err("not supported".to_string())
}

/// Terminate every running GCC process (including OSDwindow.exe and the
/// GCC 26.12.14.01 companion services). Returns errors for processes that
/// could not be stopped.
fn terminate_gcc_processes() -> Vec<String> {
    let mut errors = Vec::new();
    let targets = running_gcc_processes();
    if targets.is_empty() {
        return errors;
    }
    for (pid, name) in &targets {
        log_runtime(&format!("GCC process stop: {name} (PID {pid})"));
    }
    for (pid, name) in &targets {
        match terminate_process(*pid) {
            Ok(()) => log_runtime(&format!("GCC process stopped: {name} (PID {pid})")),
            Err(e) => {
                let msg = format!("Process {name} (PID {pid}): {e}");
                log_runtime(&format!("GCC process stop failed: {msg}"));
                errors.push(msg);
            }
        }
    }
    // A process may have been restarted while we were terminating the others.
    let remaining: Vec<String> = running_gcc_processes()
        .into_iter()
        .map(|(pid, name)| format!("{name} (PID {pid})"))
        .collect();
    if !remaining.is_empty() {
        errors.push(format!("Running GCC processes remain: {}", remaining.join(", ")));
    }
    errors
}

fn is_gcc_task_name(name: &str) -> bool {
    let n = name.to_ascii_uppercase();
    if n.contains("GIGABYTELITE") {
        return false;
    }
    n.contains("GIGABYTE CONTROL CENTER")
        || n.contains("GIGABYTE CONTROL CENTRE")
        || n.contains("GBUPDATE")
        || n.contains("\\GCC\\")
        || n.starts_with("GCC ")
        || n.ends_with("\\GCC")
        || n == "GCC"
}

fn is_gcc_run_value(name: &str, value: &str) -> bool {
    let all = format!("{name} {value}").to_ascii_uppercase();
    if all.contains("GIGABYTELITE") {
        return false;
    }
    all.contains("GIGABYTE CONTROL CENTER")
        || all.contains("GIGABYTE CONTROL CENTRE")
        || all.contains("GBUPDATE")
        || all.contains("\\GCC\\")
        || all.contains("\\CONTROL CENTER\\")
}

fn is_gcc_shortcut_name(name: &str) -> bool {
    let n = name.to_ascii_uppercase();
    if n.contains("GIGABYTE LITE") || n.contains("AORUS LITE") {
        return false;
    }
    n.contains("GIGABYTE CONTROL CENTER")
        || n.contains("GIGABYTE CONTROL CENTRE")
        || n == "GCC"
        || n.starts_with("GCC ")
}

fn query_gcc_services() -> Vec<GccServiceBackup> {
    let mut out = Vec::new();
    let Ok(conn) = WMIConnection::with_namespace_path("root\\CIMV2") else { return out };
    let rows: Vec<HashMap<String, Variant>> = match conn.raw_query(
        "SELECT Name,DisplayName,State,StartMode,PathName FROM Win32_Service",
    ) {
        Ok(r) => r,
        Err(e) => {
            log_runtime(&format!("GCC service detect: {e}"));
            return out;
        }
    };
    for row in rows {
        let get = |k: &str| row.get(k).and_then(variant_to_string).unwrap_or_default();
        let name = get("Name");
        let display = get("DisplayName");
        let state = get("State");
        let start_mode = get("StartMode");
        let path = get("PathName");
        if is_gcc_service(&name, &display, &path) {
            out.push(GccServiceBackup {
                name,
                display_name: display,
                start_mode,
                was_running: state.eq_ignore_ascii_case("Running"),
                path,
            });
        }
    }
    out
}

fn detect_services() -> Vec<GccEvidence> {
    let mut out = Vec::new();
    for svc in query_gcc_services() {
        let active = svc.was_running || !svc.start_mode.eq_ignore_ascii_case("Disabled");
        if active {
            out.push(GccEvidence {
                kind: "service",
                name: svc.name.clone(),
                detail: format!(
                    "{} · {} · {}",
                    svc.display_name,
                    if svc.was_running { "Running" } else { "Stopped" },
                    svc.start_mode
                ),
            });
        }
    }
    out
}

fn split_csv_line(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    cur.push('"');
                    chars.next();
                } else {
                    in_quotes = false;
                }
            } else {
                cur.push(c);
            }
        } else if c == '"' {
            in_quotes = true;
        } else if c == ',' {
            fields.push(cur.trim().to_string());
            cur.clear();
        } else {
            cur.push(c);
        }
    }
    fields.push(cur.trim().to_string());
    fields
}

pub fn find_tasks() -> Vec<String> {
    let (code, output) = run_hidden("schtasks.exe", &["/query", "/fo", "csv", "/nh"]);
    if code != 0 {
        return Vec::new();
    }
    let mut out = Vec::new();
    for line in output.lines() {
        let fields = split_csv_line(line);
        if let Some(name) = fields.first() {
            let name = name.trim();
            if !name.is_empty() && is_gcc_task_name(name) {
                out.push(name.to_string());
            }
        }
    }
    out
}

/// Autostart locations checked for GCC entries. The 64-bit registry view is
/// opened with KEY_WOW64_64KEY, so the 32-bit view must be addressed through
/// its explicit `WOW6432Node` path. Older GCC builds (e.g. `GCCOSD` ->
/// OSDwindow.exe) register themselves only in the 32-bit Run key.
pub const RUN_KEYS: &[&str] = &[
    "Software\\Microsoft\\Windows\\CurrentVersion\\Run",
    "Software\\Microsoft\\Windows\\CurrentVersion\\RunOnce",
    "Software\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Run",
    "Software\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\RunOnce",
];

pub fn find_run_entries() -> Vec<GccRunBackup> {
    let mut out = Vec::new();
    for hive in ["HKLM", "HKCU"] {
        for key in RUN_KEYS {
            for (name, value) in reg::enum_values(reg::hive(hive), key) {
                if !value.is_empty() && is_gcc_run_value(&name, &value) {
                    out.push(GccRunBackup {
                        hive: hive.to_string(),
                        key: (*key).to_string(),
                        name,
                        value,
                    });
                }
            }
        }
    }
    out
}

fn shortcut_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(pd) = std::env::var("ProgramData") {
        dirs.push(Path::new(&pd).join("Microsoft\\Windows\\Start Menu\\Programs"));
        dirs.push(Path::new(&pd).join("Microsoft\\Windows\\Start Menu\\Programs\\StartUp"));
        dirs.push(Path::new(&pd).join("Desktop"));
    }
    if let Ok(ad) = std::env::var("APPDATA") {
        dirs.push(Path::new(&ad).join("Microsoft\\Windows\\Start Menu\\Programs"));
        dirs.push(Path::new(&ad).join("Microsoft\\Windows\\Start Menu\\Programs\\Startup"));
    }
    if let Ok(up) = std::env::var("USERPROFILE") {
        dirs.push(Path::new(&up).join("Desktop"));
    }
    if let Ok(public) = std::env::var("PUBLIC") {
        dirs.push(Path::new(&public).join("Desktop"));
    }
    dirs
}

fn walk_lnk(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    if depth > 5 {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else { return };
    for entry in rd.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk_lnk(&path, depth + 1, out);
        } else if path.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("lnk")) == Some(true) {
            out.push(path);
        }
    }
}

pub fn find_shortcuts() -> Vec<String> {
    let mut files = Vec::new();
    for dir in shortcut_dirs() {
        if dir.is_dir() {
            walk_lnk(&dir, 0, &mut files);
        }
    }
    let mut out = Vec::new();
    for file in files {
        let name = file.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        if is_gcc_shortcut_name(name) {
            out.push(file.to_string_lossy().into_owned());
        }
    }
    out
}

#[cfg(windows)]
fn process_path(pid: u32) -> Option<String> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(h);
        if ok != 0 {
            Some(String::from_utf16_lossy(&buf[..len as usize]))
        } else {
            None
        }
    }
}

#[cfg(windows)]
fn list_processes() -> Vec<(u32, String)> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
    };
    let mut out = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap.is_null() || snap == INVALID_HANDLE_VALUE {
            return out;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        if Process32FirstW(snap, &mut entry) != 0 {
            loop {
                let end = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
                let exe = String::from_utf16_lossy(&entry.szExeFile[..end]);
                let name = exe.strip_suffix(".exe").or_else(|| exe.strip_suffix(".EXE")).unwrap_or(&exe).to_string();
                out.push((entry.th32ProcessID, name));
                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
    }
    out
}

#[cfg(not(windows))]
fn list_processes() -> Vec<(u32, String)> { Vec::new() }
#[cfg(not(windows))]
fn process_path(_pid: u32) -> Option<String> { None }

fn detect_processes() -> Vec<GccEvidence> {
    running_gcc_processes()
        .into_iter()
        .map(|(pid, name)| GccEvidence { kind: "process", name, detail: format!("PID {pid}") })
        .collect()
}

/// Full detection used at startup and in the GCC dialog.
pub fn detect_active() -> Vec<GccEvidence> {
    let mut list = detect_services();
    for task in find_tasks() {
        list.push(GccEvidence { kind: "task", name: task, detail: String::new() });
    }
    for run in find_run_entries() {
        list.push(GccEvidence { kind: "run", name: run.name, detail: run.value });
    }
    for shortcut in find_shortcuts() {
        list.push(GccEvidence { kind: "shortcut", name: shortcut, detail: String::new() });
    }
    list.extend(detect_processes());
    list
}

pub fn is_active() -> bool {
    !detect_active().is_empty()
}

static LIGHT_CACHE: Mutex<Option<(Instant, bool)>> = Mutex::new(None);

/// Update the cached light-probe result after an operation that changed the
/// GCC state (for example `disable` removed the autostart entries and stopped
/// the processes), so the runtime guard and the independent fan loop see the
/// new state immediately instead of reusing a stale cached value.
fn store_light_cache(value: bool) {
    if let Ok(mut cache) = LIGHT_CACHE.lock() {
        *cache = Some((Instant::now(), value));
    }
}

fn invalidate_light_cache() {
    if let Ok(mut cache) = LIGHT_CACHE.lock() {
        *cache = None;
    }
}

/// Fast guard used by the Ready loop and the independent fan loop. The result
/// is cached for one second so the 500 ms independent tick and the 1 s UI tick
/// do not each walk the process list and registry.
pub fn detect_active_light() -> bool {
    if let Ok(mut cache) = LIGHT_CACHE.lock() {
        if let Some((t, v)) = *cache {
            if t.elapsed() < Duration::from_secs(1) {
                return v;
            }
        }
        let result = detect_active_light_uncached();
        *cache = Some((Instant::now(), result));
        return result;
    }
    detect_active_light_uncached()
}

fn detect_active_light_uncached() -> bool {
    if !running_gcc_processes().is_empty() {
        return true;
    }
    for name in KNOWN_SERVICES {
        let sub = format!("SYSTEM\\CurrentControlSet\\Services\\{name}");
        if let Some(start) = reg::read_dword(reg::hive("HKLM"), &sub, "Start") {
            if start != 4 {
                return true;
            }
        }
    }
    if !find_run_entries().is_empty() {
        return true;
    }
    false
}

// ---------------------------------------------------------------------------
// Disable / restore
// ---------------------------------------------------------------------------

fn safe_name(value: &str) -> String {
    value
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect()
}

fn normalize_start_mode(mode: &str) -> &'static str {
    let m = mode.to_ascii_lowercase();
    if m.contains("auto") {
        "auto"
    } else if m.contains("disable") {
        "disabled"
    } else {
        "demand"
    }
}

/// Task Scheduler exports its XML as UTF-16 and declares that encoding in the
/// `<?xml ...?>` header. Store backups in the same encoding the C# installer
/// used (`Encoding.Unicode`, little-endian with BOM) so `schtasks /Create /XML`
/// accepts the restored file.
fn encode_utf16le_with_bom(text: &str) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(2 + text.len() * 2);
    bytes.extend_from_slice(&[0xFF, 0xFE]);
    for unit in text.encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    bytes
}

/// Disable GCC services, tasks, autostart entries and shortcuts, backing
/// everything up first. Returns Ok(warnings) or Err(error).
pub fn disable(progress: &dyn Fn(&str)) -> Result<Vec<String>, String> {
    let mut warnings = Vec::new();
    let mut critical = Vec::new();
    let mut state = load_state();
    let bdir = backup_dir();
    let _ = fs::create_dir_all(&bdir);

    progress("Saving GCC service state...");
    for svc in query_gcc_services() {
        if state.services.iter().any(|s| s.name.eq_ignore_ascii_case(&svc.name)) {
            continue;
        }
        log::write(&format!("GCC backup service: {} ({})", svc.name, svc.start_mode));
        state.services.push(svc);
    }
    save_state(&state);

    progress("Stopping GCC services...");
    for svc in &state.services {
        let (c1, o1) = run_hidden("sc.exe", &["stop", &svc.name]);
        let (c2, o2) = run_hidden("sc.exe", &["config", &svc.name, "start=", "disabled"]);
        if c2 != 0 {
            critical.push(format!("{}: {}", svc.name, o2.trim()));
        }
        let _ = (c1, o1);
        log::write(&format!("GCC service disabled: {}", svc.name));
    }

    progress("Removing GCC scheduled tasks...");
    for task in find_tasks() {
        if !state.tasks.iter().any(|t| t.name.eq_ignore_ascii_case(&task)) {
            let (_, xml) = run_hidden("schtasks.exe", &["/query", "/tn", &task, "/xml"]);
            let xml = xml.trim();
            let mut xml_file = None;
            if !xml.is_empty() && !xml.contains("ERROR") {
                let dir = bdir.join("tasks");
                let _ = fs::create_dir_all(&dir);
                let file = dir.join(format!("{}.xml", safe_name(&task)));
                if fs::write(&file, encode_utf16le_with_bom(xml)).is_ok() {
                    xml_file = Some(file.to_string_lossy().into_owned());
                }
            }
            state.tasks.push(GccTaskBackup { name: task.clone(), xml_file });
            save_state(&state);
        }
        let (code, out) = run_hidden("schtasks.exe", &["/Delete", "/TN", &task, "/F"]);
        if code != 0 {
            critical.push(format!("Task {task}: {}", out.trim()));
        }
        log::write(&format!("GCC task removed: {task}"));
    }

    progress("Cleaning GCC autostart entries...");
    for run in find_run_entries() {
        if !state.run_entries.iter().any(|r| r.hive == run.hive && r.key == run.key && r.name == run.name) {
            state.run_entries.push(run.clone());
            save_state(&state);
        }
        if !reg::delete_value(reg::hive(&run.hive), &run.key, &run.name) {
            warnings.push(format!("Autostart {}", run.name));
        }
        log::write(&format!("GCC autostart removed: {}", run.name));
    }

    progress("Backing up and removing GCC shortcuts...");
    for shortcut in find_shortcuts() {
        let path = PathBuf::from(&shortcut);
        if !state.shortcuts.iter().any(|s| s.original_path.eq_ignore_ascii_case(&shortcut)) {
            let dir = bdir.join("shortcuts");
            let _ = fs::create_dir_all(&dir);
            let file_name = path.file_name().and_then(|s| s.to_str()).unwrap_or("shortcut.lnk");
            let dest = dir.join(format!("{}_{}", state.shortcuts.len(), safe_name(file_name)));
            match fs::copy(&path, &dest) {
                Ok(_) => {
                    state.shortcuts.push(GccShortcutBackup {
                        original_path: shortcut.clone(),
                        backup_file: dest.to_string_lossy().into_owned(),
                    });
                    save_state(&state);
                }
                Err(e) => {
                    warnings.push(format!("Shortcut {shortcut}: {e}"));
                    continue;
                }
            }
        }
        if let Err(e) = fs::remove_file(&path) {
            warnings.push(format!("Shortcut {shortcut}: {e}"));
        }
        log::write(&format!("GCC shortcut removed: {shortcut}"));
    }

    // Stop the running GCC processes last: services and autostart entries are
    // already disabled, so nothing can respawn them. This is required for
    // OSDwindow.exe (issue #2) and the GCC 26.12.14.01 companion tools, which
    // previously survived cleanup and kept the app blocked.
    progress("Stopping running GCC processes...");
    for err in terminate_gcc_processes() {
        critical.push(err);
    }
    log::write("GCC running processes terminated");

    state.gcc_cleanup_performed = true;
    state.gcc_user_preference = "disabled".to_string();
    state.gcc_blocked = false;
    state.status = "completed".to_string();
    save_state(&state);

    if !critical.is_empty() {
        invalidate_light_cache();
        return Err(critical.join("\r\n"));
    }
    let remaining = detect_active();
    let still_active = !remaining.is_empty();
    // Keep the shared light cache in sync with the outcome reported to the
    // user so the UI and the independent fan guard unlock immediately.
    store_light_cache(still_active);
    if still_active {
        let names: Vec<String> = remaining.iter().map(|e| e.to_string()).collect();
        return Err(format!("Still active: {}", names.join(" | ")));
    }
    progress("GCC services and autostart disabled.");
    Ok(warnings)
}

/// Restore GCC entries from the backup created by `disable`.
pub fn restore(progress: &dyn Fn(&str)) -> Result<(), String> {
    let mut errors = Vec::new();
    let mut state = load_state();
    if !state.gcc_cleanup_performed {
        return Err("GCC was not disabled by Gigabyte Lite.".to_string());
    }

    progress("Restoring GCC services...");
    for svc in &state.services {
        let mode = normalize_start_mode(&svc.start_mode);
        let (code, out) = run_hidden("sc.exe", &["config", &svc.name, "start=", mode]);
        if code != 0 {
            errors.push(format!("{}: {}", svc.name, out.trim()));
        }
        if svc.was_running {
            let (code, out) = run_hidden("sc.exe", &["start", &svc.name]);
            if code != 0 {
                errors.push(format!("{}: {}", svc.name, out.trim()));
            }
        }
    }

    progress("Restoring GCC scheduled tasks...");
    for task in &state.tasks {
        if let Some(file) = &task.xml_file {
            if Path::new(file).is_file() {
                let (code, out) = run_hidden("schtasks.exe", &["/Create", "/TN", &task.name, "/XML", file, "/F"]);
                if code != 0 {
                    errors.push(format!("{}: {}", task.name, out.trim()));
                }
            }
        }
    }

    progress("Restoring GCC autostart entries...");
    for run in &state.run_entries {
        if !reg::set_string(reg::hive(&run.hive), &run.key, &run.name, &run.value) {
            errors.push(format!("Autostart {}", run.name));
        }
    }

    progress("Restoring GCC shortcuts...");
    for shortcut in &state.shortcuts {
        let backup = Path::new(&shortcut.backup_file);
        if backup.is_file() {
            if let Some(parent) = Path::new(&shortcut.original_path).parent() {
                let _ = fs::create_dir_all(parent);
            }
            if let Err(e) = fs::copy(backup, &shortcut.original_path) {
                errors.push(format!("{}: {e}", shortcut.original_path));
            }
        }
    }

    state.gcc_cleanup_performed = false;
    state.gcc_user_preference = "left_as_is".to_string();
    state.gcc_blocked = false;
    save_state(&state);

    if errors.is_empty() {
        // Restored GCC services/autostart entries make GCC active again; the
        // runtime guard should notice it immediately on its next tick.
        store_light_cache(true);
        progress("GCC services and autostart restored.");
        Ok(())
    } else {
        invalidate_light_cache();
        Err(errors.join("\r\n"))
    }
}

// ---------------------------------------------------------------------------
// Setup helpers (installer parity with the C# GccManager)
// ---------------------------------------------------------------------------

static SETUP_LOG_LOCK: Mutex<()> = Mutex::new(());

pub fn install_log_path() -> PathBuf {
    log::data_dir().join("install.log")
}

pub fn uninstall_log_path() -> PathBuf {
    log::data_dir().join("uninstall.log")
}

fn append_setup_log(path: &Path, step: &str, message: &str) {
    let _guard = SETUP_LOG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let line = format!("{}  [{}]  {}\r\n", log::timestamp(), step, message);
    use std::io::Write;
    if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = file.write_all(line.as_bytes());
    }
}

pub fn log_install(step: &str, message: &str) {
    append_setup_log(&install_log_path(), step, message);
}

pub fn log_uninstall(step: &str, message: &str) {
    append_setup_log(&uninstall_log_path(), step, message);
}

pub fn registry_set_string(hive: &str, key: &str, value: &str, data: &str) -> bool {
    reg::set_string(reg::hive(hive), key, value, data)
}

pub fn registry_set_dword(hive: &str, key: &str, value: &str, data: u32) -> bool {
    reg::set_dword(reg::hive(hive), key, value, data)
}

pub fn registry_delete_value(hive: &str, key: &str, value: &str) -> bool {
    reg::delete_value(reg::hive(hive), key, value)
}

pub fn registry_delete_tree(hive: &str, key: &str) -> bool {
    reg::delete_tree(reg::hive(hive), key)
}

fn uninstall_key_paths() -> [&'static str; 2] {
    [
        "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
    ]
}

pub fn find_uninstall_string() -> Option<String> {
    for hive in ["HKLM", "HKCU"] {
        let h = reg::hive(hive);
        for root in uninstall_key_paths() {
            for sub in reg::enum_subkeys(h, root) {
                let key = format!("{root}\\{sub}");
                let Some(display) = reg::read_string(h, &key, "DisplayName") else { continue };
                if !is_gcc_product_name(&display) {
                    continue;
                }
                if let Some(uninstall) = reg::read_string(h, &key, "UninstallString") {
                    let trimmed = uninstall.trim();
                    if !trimmed.is_empty() {
                        return Some(trimmed.to_string());
                    }
                }
            }
        }
    }
    None
}

pub fn installed_version() -> Option<String> {
    for hive in ["HKLM", "HKCU"] {
        let h = reg::hive(hive);
        for root in uninstall_key_paths() {
            for sub in reg::enum_subkeys(h, root) {
                let key = format!("{root}\\{sub}");
                let Some(display) = reg::read_string(h, &key, "DisplayName") else { continue };
                if !is_gcc_product_name(&display) {
                    continue;
                }
                return reg::read_string(h, &key, "DisplayVersion").filter(|s| !s.is_empty());
            }
        }
    }
    None
}

pub fn find_install_dir() -> Option<String> {
    let bases = [
        std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".to_string()),
        std::env::var("ProgramFiles(x86)").unwrap_or_else(|_| r"C:\Program Files (x86)".to_string()),
    ];
    for base in bases {
        let dir = Path::new(&base).join("GIGABYTE").join("Control Center");
        if dir.is_dir() {
            return Some(dir.to_string_lossy().into_owned());
        }
    }
    None
}

pub fn is_installed() -> bool {
    find_uninstall_string().is_some() || find_install_dir().is_some()
}

pub fn find_acpimof() -> Option<String> {
    let windows = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".to_string());
    let win = Path::new(&windows);
    let paths = [
        win.join("System32").join("wbem").join("acpimof.dll"),
        win.join("SysWOW64").join("wbem").join("acpimof.dll"),
        win.join("System32").join("acpimof.dll"),
        win.join("SysWOW64").join("acpimof.dll"),
    ];
    paths.into_iter().find(|p| p.is_file()).map(|p| p.to_string_lossy().into_owned())
}

fn find_file_recursive(dir: &Path, name: &str, depth: u32) -> Option<PathBuf> {
    if depth > 4 || !dir.is_dir() {
        return None;
    }
    let direct = dir.join(name);
    if direct.is_file() {
        return Some(direct);
    }
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(found) = find_file_recursive(&path, name, depth + 1) {
                return Some(found);
            }
        }
    }
    None
}

pub fn find_yccdrvv3() -> Option<String> {
    let windows = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".to_string());
    let win = Path::new(&windows);
    let mut candidates = Vec::new();
    if let Some(dir) = find_install_dir() {
        candidates.push(Path::new(&dir).join("YccDrvv3.dll"));
    }
    candidates.push(win.join("System32").join("YccDrvv3.dll"));
    candidates.push(win.join("SysWOW64").join("YccDrvv3.dll"));
    for path in candidates {
        if path.is_file() {
            return Some(path.to_string_lossy().into_owned());
        }
    }
    let bases = [
        std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".to_string()),
        std::env::var("ProgramFiles(x86)").unwrap_or_else(|_| r"C:\Program Files (x86)".to_string()),
    ];
    for base in bases {
        let root = Path::new(&base).join("GIGABYTE");
        if let Some(found) = find_file_recursive(&root, "YccDrvv3.dll", 0) {
            return Some(found.to_string_lossy().into_owned());
        }
    }
    if let Ok(path_env) = std::env::var("PATH") {
        for dir in path_env.split(';') {
            let dir = dir.trim();
            if dir.is_empty() {
                continue;
            }
            let path = Path::new(dir).join("YccDrvv3.dll");
            if path.is_file() {
                return Some(path.to_string_lossy().into_owned());
            }
        }
    }
    None
}

/// Split a registry UninstallString into executable and argument string,
/// matching the C# `GccManager.SplitCommand` behavior.
pub fn split_command(command: &str) -> (String, String) {
    let command = command.trim();
    if let Some(rest) = command.strip_prefix('"') {
        if let Some(end) = rest.find('"') {
            let exe = rest[..end].to_string();
            let args = rest[end + 1..].trim().to_string();
            return (exe, args);
        }
    }
    if let Some(space) = command.find(' ') {
        (command[..space].to_string(), command[space + 1..].trim().to_string())
    } else {
        (command.to_string(), String::new())
    }
}

#[cfg(windows)]
fn shell_execute_wait(exe: &str, args: &str, working_dir: Option<&Path>, timeout_ms: u32) -> Result<u32, String> {
    use std::ffi::c_void;
    use windows_sys::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0, WAIT_TIMEOUT};
    use windows_sys::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
    use windows_sys::Win32::UI::Shell::{
        ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let verb: Vec<u16> = "open".encode_utf16().chain(std::iter::once(0)).collect();
    let file: Vec<u16> = exe.encode_utf16().chain(std::iter::once(0)).collect();
    let params: Vec<u16> = args.encode_utf16().chain(std::iter::once(0)).collect();
    let dir: Vec<u16> = working_dir
        .map(|d| d.to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect())
        .unwrap_or_else(|| vec![0]);
    unsafe {
        let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
        info.lpVerb = verb.as_ptr();
        info.lpFile = file.as_ptr();
        info.lpParameters = if args.is_empty() { std::ptr::null() } else { params.as_ptr() };
        info.lpDirectory = if working_dir.is_some() { dir.as_ptr() } else { std::ptr::null() };
        info.nShow = SW_SHOWNORMAL as i32;
        if ShellExecuteExW(&mut info) == 0 {
            return Err(format!("ShellExecuteExW failed: {}", std::io::Error::last_os_error()));
        }
        if info.hProcess.is_null() {
            return Err("ShellExecuteExW returned no process handle".to_string());
        }
        let wait = WaitForSingleObject(info.hProcess, timeout_ms);
        if wait == WAIT_TIMEOUT {
            CloseHandle(info.hProcess);
            return Err("timeout".to_string());
        }
        if wait != WAIT_OBJECT_0 {
            CloseHandle(info.hProcess);
            return Err(format!("WaitForSingleObject failed: {}", std::io::Error::last_os_error()));
        }
        let mut code: u32 = 0;
        let ok = GetExitCodeProcess(info.hProcess, &mut code);
        CloseHandle(info.hProcess);
        if ok == 0 {
            return Err(format!("GetExitCodeProcess failed: {}", std::io::Error::last_os_error()));
        }
        let _ = std::ptr::null::<c_void>();
        Ok(code)
    }
}

#[cfg(not(windows))]
fn shell_execute_wait(_exe: &str, _args: &str, _working_dir: Option<&Path>, _timeout_ms: u32) -> Result<u32, String> {
    Err("not supported".to_string())
}

/// Launch the official GCC delistaller found in the uninstall registry and
/// wait for it to finish (30 minute limit), then reset the GCC backup state.
pub fn uninstall_gcc(progress: &dyn Fn(&str)) -> Result<(), String> {
    let Some(uninstall) = find_uninstall_string() else {
        return Err("Официальный деинсталлятор GCC не найден.".to_string());
    };
    progress("Запуск официального деинсталлятора GCC…");
    let (exe, args) = split_command(&uninstall);
    let working = Path::new(&exe).parent().map(|p| p.to_path_buf());
    match shell_execute_wait(&exe, &args, working.as_deref(), 30 * 60 * 1000) {
        Ok(code) => log_uninstall("GCC uninstaller exit", &code.to_string()),
        Err(e) if e == "timeout" => {
            return Err("Деинсталлятор GCC не завершился за 30 минут.".to_string());
        }
        Err(e) => {
            log_uninstall("GCC uninstall error", &e);
            return Err(e);
        }
    }
    let mut state = load_state();
    state.gcc_cleanup_performed = false;
    state.gcc_user_preference.clear();
    state.gcc_blocked = false;
    state.status = "completed".to_string();
    state.services.clear();
    state.tasks.clear();
    state.run_entries.clear();
    state.shortcuts.clear();
    save_state(&state);
    progress("Официальный деинсталлятор GCC завершён.");
    Ok(())
}

const RUN_ONCE_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\RunOnce";
const POST_GCC_VALUE: &str = "GigabyteLitePostGcc";

pub fn register_post_gcc_cleanup(setup_exe: &str) {
    let command = format!("\"{setup_exe}\" /post-gcc-cleanup");
    if !reg::set_string(reg::hive("HKLM"), RUN_ONCE_KEY, POST_GCC_VALUE, &command) {
        log_install("runonce-error", "could not write RunOnce value");
        return;
    }
    log_install("runonce", &format!("{setup_exe} /post-gcc-cleanup"));
}

pub fn remove_post_gcc_cleanup() {
    let _ = reg::delete_value(reg::hive("HKLM"), RUN_ONCE_KEY, POST_GCC_VALUE);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn service_matching_rules() {
        assert!(is_gcc_service("GprocSrvc", "GIGABYTE GPROC SERVICE", ""));
        assert!(is_gcc_service("GigabyteControlCenter", "", ""));
        assert!(is_gcc_service("Anything", "GIGABYTE Control Center", ""));
        assert!(is_gcc_service("X", "", "C:\\Program Files\\GIGABYTE\\Control Center\\x.exe"));
        assert!(!is_gcc_service("GigabyteLite", "Gigabyte Lite", ""));
        assert!(!is_gcc_service("GDRV3", "", ""));
        assert!(!is_gcc_service("Spooler", "Print Spooler", "C:\\Windows\\System32\\spoolsv.exe"));
    }

    #[test]
    fn task_run_shortcut_rules() {
        assert!(is_gcc_task_name("\\GCC"));
        assert!(is_gcc_task_name("\\GIGABYTE Control Center"));
        assert!(!is_gcc_task_name("\\GigabyteLite"));
        assert!(is_gcc_run_value("GCC", "C:\\Program Files\\GIGABYTE\\Control Center\\GCC.exe"));
        assert!(!is_gcc_run_value("GigabyteLite", "C:\\Program Files\\GigabyteLite\\GigabyteLite.exe --tray"));
        assert!(is_gcc_shortcut_name("GIGABYTE Control Center"));
        assert!(!is_gcc_shortcut_name("Gigabyte Lite"));
    }

    #[test]
    fn process_matching_rules() {
        assert!(is_gcc_process("GCC", Some("C:\\Program Files\\GIGABYTE\\Control Center\\GCC.exe")));
        assert!(!is_gcc_process("GCC", Some("C:\\Program Files\\Intel\\Intel Graphics Command Center\\GCC.exe")));
        assert!(!is_gcc_process("GCC", None));
        assert!(is_gcc_process("GprocSrvc", None));
        assert!(!is_gcc_process_name("GigabyteLite"));
        assert!(is_gcc_process_name("gcupd"));
    }

    #[test]
    fn state_roundtrip_and_backup_flag() {
        let mut s = GccState::default();
        assert!(!s.has_backup());
        s.gcc_cleanup_performed = true;
        s.services.push(GccServiceBackup { name: "GprocSrvc".into(), start_mode: "Auto".into(), was_running: true, ..Default::default() });
        let json = serde_json::to_string(&s).unwrap();
        assert!(json.contains("\"gcc_cleanup_performed\":true"));
        assert!(json.contains("\"was_running\":true"));
        let back: GccState = serde_json::from_str(&json).unwrap();
        assert!(back.has_backup());
        assert_eq!(back.services[0].name, "GprocSrvc");
    }

    #[test]
    fn csv_parser_handles_quotes() {
        let fields = split_csv_line("\"\\GCC\",\"N/A\",\"Ready\",\"Running\"");
        assert_eq!(fields[0], "\\GCC");
        assert_eq!(fields.len(), 4);
    }

    #[test]
    fn task_xml_backup_keeps_utf16_bom() {
        let xml = "<?xml version=\"1.0\" encoding=\"UTF-16\"?><Task><RegistrationInfo><Description>Задача GCC</Description></RegistrationInfo></Task>";
        let bytes = encode_utf16le_with_bom(xml);
        assert_eq!(&bytes[..2], &[0xFF, 0xFE]);
        assert_eq!(crate::autostart::decode_console_output(&bytes), xml);
    }

    #[test]
    fn run_keys_cover_64_and_32_bit_views() {
        assert!(RUN_KEYS.contains(&"Software\\Microsoft\\Windows\\CurrentVersion\\Run"));
        assert!(RUN_KEYS.contains(&"Software\\Microsoft\\Windows\\CurrentVersion\\RunOnce"));
        assert!(RUN_KEYS.contains(&"Software\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Run"));
        assert!(RUN_KEYS.contains(&"Software\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\RunOnce"));
    }

    #[test]
    fn legacy_gccosd_run_value_is_detected() {
        let value = r"C:\Program Files\GIGABYTE\Control Center\Lib\GBT_Notebook\OSDwindow.exe";
        assert!(is_gcc_run_value("GCCOSD", value));
        assert!(!is_gcc_run_value("GigabyteLite", r"C:\Program Files\GigabyteLite\GigabyteLite.exe --tray"));
        assert!(is_gcc_process_name("OSDwindow"));
        assert!(is_gcc_process("OSDwindow", None));
    }
}
