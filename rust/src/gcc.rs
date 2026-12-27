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

pub const KNOWN_PROCESS_NAMES: [&str; 11] = [
    "GCC", "ControlCenter", "GigabyteControlCenter", "GBTService", "GNS", "GprocSrvc",
    "AiPowerGearService", "ApCent", "gcupd", "DrvUpd", "OSDwindow",
];

const KNOWN_SERVICES: [&str; 9] = [
    "GprocSrvc", "GBTService", "GNS", "ApCent", "AiPowerGearService", "GCUpd", "DrvUpd",
    "GigabyteControlCenter", "GigabyteControlCenterService",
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

// ---------------------------------------------------------------------------
// Registry helpers
// ---------------------------------------------------------------------------

#[cfg(windows)]
mod reg {
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegEnumValueW, RegOpenKeyExW,
        RegQueryValueExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ,
        KEY_SET_VALUE, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ,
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

    pub fn set_string(h: HKEY, subkey: &str, value: &str, data: &str) -> bool {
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
        if rc != ERROR_SUCCESS {
            return false;
        }
        let key = Key(out);
        let wv = wide(value);
        let wd = wide(data);
        let bytes = (wd.len() * 2) as u32;
        let rc = unsafe {
            RegSetValueExW(key.0, wv.as_ptr(), 0, REG_SZ, wd.as_ptr() as *const u8, bytes)
        };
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
    matches!(
        n.as_str(),
        "GBTSERVICE" | "GNS" | "GPROCSRVC" | "AIPOWERGEARSERVICE" | "APCENT" | "GCUPD" | "DRVUPD"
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
    true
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

pub fn find_run_entries() -> Vec<GccRunBackup> {
    let mut out = Vec::new();
    for hive in ["HKLM", "HKCU"] {
        for key in [
            "Software\\Microsoft\\Windows\\CurrentVersion\\Run",
            "Software\\Microsoft\\Windows\\CurrentVersion\\RunOnce",
        ] {
            for (name, value) in reg::enum_values(reg::hive(hive), key) {
                if !value.is_empty() && is_gcc_run_value(&name, &value) {
                    out.push(GccRunBackup {
                        hive: hive.to_string(),
                        key: key.to_string(),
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
    let mut out = Vec::new();
    let my_pid = std::process::id();
    for (pid, name) in list_processes() {
        if pid == my_pid || !is_gcc_process_name(&name) {
            continue;
        }
        let upper = name.to_ascii_uppercase();
        let path = if upper == "GCC" || upper == "CONTROLCENTER" { process_path(pid) } else { None };
        if !is_gcc_process(&name, path.as_deref()) {
            continue;
        }
        out.push(GccEvidence { kind: "process", name, detail: format!("PID {pid}") });
    }
    out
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

/// Fast guard used by the independent fan loop (cached for 2 seconds).
pub fn detect_active_light() -> bool {
    if let Ok(mut cache) = LIGHT_CACHE.lock() {
        if let Some((t, v)) = *cache {
            if t.elapsed() < Duration::from_secs(2) {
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
    let my_pid = std::process::id();
    for (pid, name) in list_processes() {
        if pid == my_pid || !is_gcc_process_name(&name) {
            continue;
        }
        let upper = name.to_ascii_uppercase();
        let path = if upper == "GCC" || upper == "CONTROLCENTER" { process_path(pid) } else { None };
        if is_gcc_process(&name, path.as_deref()) {
            return true;
        }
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
            let mut xml_file = None;
            if !xml.trim().is_empty() && !xml.contains("ERROR") {
                let dir = bdir.join("tasks");
                let _ = fs::create_dir_all(&dir);
                let file = dir.join(format!("{}.xml", safe_name(&task)));
                if fs::write(&file, xml.as_bytes()).is_ok() {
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

    state.gcc_cleanup_performed = true;
    state.gcc_user_preference = "disabled".to_string();
    state.gcc_blocked = false;
    state.status = "completed".to_string();
    save_state(&state);

    if !critical.is_empty() {
        return Err(critical.join("\r\n"));
    }
    let remaining = detect_active();
    if !remaining.is_empty() {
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
        progress("GCC services and autostart restored.");
        Ok(())
    } else {
        Err(errors.join("\r\n"))
    }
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
}
