//! Logging, paths and application constants.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

pub const APP_NAME: &str = "Gigabyte Lite";
pub const VERSION: &str = "V1.1.1";
pub const VERSION_NUM: &str = "1.1.1.0";
pub const AUMID: &str = "GigabyteLite.V1.1.1";
pub const TASK_NAME: &str = "GigabyteLite";

static LOG_LOCK: Mutex<()> = Mutex::new(());

pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("ProgramData")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"));
    let dir = base.join("GigabyteLite");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn settings_path() -> PathBuf {
    data_dir().join("settings.json")
}

pub fn legacy_settings_path() -> PathBuf {
    let base = std::env::var_os("ProgramData")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"));
    base.join("AorusLite").join("settings.json")
}

pub fn log_path() -> PathBuf {
    data_dir().join("GigabyteLite.log")
}

pub fn test_snapshot_path() -> PathBuf {
    data_dir().join("test-snapshot.json")
}

pub fn exports_dir() -> PathBuf {
    let dir = data_dir().join("exports");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn timestamp() -> String {
    // Local time via SystemTime -> chrono is deliberately not a dependency;
    // Windows local time is obtained through GetLocalTime.
    #[cfg(windows)]
    unsafe {
        let mut st: windows_sys::Win32::Foundation::SYSTEMTIME = std::mem::zeroed();
        windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut st);
        return format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}",
            st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond, st.wMilliseconds
        );
    }
    #[allow(unreachable_code)]
    "0000-00-00 00:00:00.000".to_string()
}

pub fn stamp_compact() -> String {
    #[cfg(windows)]
    unsafe {
        let mut st: windows_sys::Win32::Foundation::SYSTEMTIME = std::mem::zeroed();
        windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut st);
        return format!(
            "{:04}{:02}{:02}-{:02}{:02}{:02}",
            st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond
        );
    }
    #[allow(unreachable_code)]
    "00000000-000000".to_string()
}

pub fn init() {
    let path = log_path();
    if let Ok(meta) = fs::metadata(&path) {
        if meta.len() > 2 * 1024 * 1024 {
            let old = path.with_extension("log.old");
            let _ = fs::remove_file(&old);
            let _ = fs::rename(&path, &old);
        }
    }
    write(&format!("=== {} {} started (Rust) ===", APP_NAME, VERSION));
}

pub fn write(message: &str) {
    let _guard = LOG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let path = log_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(file, "{}  {}", timestamp(), message);
    }
}

pub fn error(message: &str, err: impl std::fmt::Display) {
    write(&format!("ERROR: {} | {}", message, err));
}

pub fn log_file_tail(path: &std::path::Path, max_bytes: usize) -> String {
    match fs::read(path) {
        Ok(bytes) => {
            let start = bytes.len().saturating_sub(max_bytes);
            String::from_utf8_lossy(&bytes[start..]).into_owned()
        }
        Err(_) => String::new(),
    }
}
