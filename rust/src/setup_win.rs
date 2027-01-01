//! Windows-specific helpers for the Rust installer: GUIDs, shortcuts, file
//! dialogs, shell notifications, launching/waiting for official installers and
//! process termination.

use std::path::Path;

#[cfg(windows)]
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn init_com() {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
        CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32);
    }
}

/// Generate a lowercase 32-hex-digit GUID (the `Guid.NewGuid().ToString("N")`
/// format used by the C# installer for temporary file names).
pub fn new_guid_n() -> String {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Com::CoCreateGuid;
        let mut g: windows_sys::core::GUID = std::mem::zeroed();
        if CoCreateGuid(&mut g) == 0 {
            return format!(
                "{:08x}{:04x}{:04x}{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
                g.data1, g.data2, g.data3, g.data4[0], g.data4[1], g.data4[2], g.data4[3],
                g.data4[4], g.data4[5], g.data4[6], g.data4[7]
            );
        }
    }
    // Fallback (never expected on Windows).
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    format!("{:016x}{:08x}{:08x}", t, std::process::id(), n as u32)
}

pub fn refresh_shell() {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
        SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, std::ptr::null(), std::ptr::null());
    }
}

/// Tell Explorer that a single shortcut file changed so its cached icon is
/// refreshed immediately (used after overwriting a .lnk).
pub fn notify_shortcut_changed(path: &Path) {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNE_UPDATEITEM, SHCNF_PATHW};
        if path.as_os_str().is_empty() {
            return;
        }
        let w = wide(&path.to_string_lossy());
        SHChangeNotify(
            SHCNE_UPDATEITEM as i32,
            SHCNF_PATHW,
            w.as_ptr() as *const std::ffi::c_void,
            std::ptr::null(),
        );
    }
    #[cfg(not(windows))]
    let _ = path;
}

pub fn delete_on_reboot(path: &str) {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_DELAY_UNTIL_REBOOT};
        let w = wide(path);
        MoveFileExW(w.as_ptr(), std::ptr::null(), MOVEFILE_DELAY_UNTIL_REBOOT);
    }
    #[cfg(not(windows))]
    let _ = path;
}

pub fn set_normal_attr(path: &Path) {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::Storage::FileSystem::{SetFileAttributesW, FILE_ATTRIBUTE_NORMAL};
        let w = wide(&path.to_string_lossy());
        SetFileAttributesW(w.as_ptr(), FILE_ATTRIBUTE_NORMAL);
    }
    #[cfg(not(windows))]
    let _ = path;
}

pub fn open_url(url: &str) {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let verb = wide("open");
        let target = wide(url);
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        );
    }
    #[cfg(not(windows))]
    let _ = url;
}

pub fn open_log() {
    let path = if crate::gcc::install_log_path().is_file() {
        crate::gcc::install_log_path()
    } else {
        crate::gcc::uninstall_log_path()
    };
    if path.is_file() {
        #[cfg(windows)]
        {
            let params = format!("\"{}\"", path.to_string_lossy());
            let _ = shell_execute_no_wait("notepad.exe", &params, None);
        }
        #[cfg(not(windows))]
        let _ = path;
    }
}

/// Launch via ShellExecuteW and do not wait for the process.
pub fn shell_execute_no_wait(exe: &str, args: &str, working_dir: Option<&Path>) -> Result<(), String> {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let verb = wide("open");
        let file = wide(exe);
        let params = if args.is_empty() { None } else { Some(wide(args)) };
        let dir = working_dir.map(|d| wide(&d.to_string_lossy()));
        let result = ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            params.as_ref().map_or(std::ptr::null(), |v| v.as_ptr()),
            dir.as_ref().map_or(std::ptr::null(), |v| v.as_ptr()),
            SW_SHOWNORMAL,
        );
        if result as isize > 32 {
            Ok(())
        } else {
            Err(format!("ShellExecuteW failed with code {}", result as isize))
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (exe, args, working_dir);
        Err("not supported".to_string())
    }
}

pub enum WaitOutcome {
    Exited(u32),
    Cancelled,
}

/// Launch an executable with ShellExecuteExW (same semantics as C#'s
/// ProcessStartInfo { UseShellExecute = true }) and poll until it exits.
pub fn shell_execute_wait_poll(
    exe: &str,
    args: &str,
    working_dir: Option<&Path>,
    cancel: &dyn Fn() -> bool,
    mut tick: impl FnMut(),
) -> Result<WaitOutcome, String> {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0, WAIT_TIMEOUT};
        use windows_sys::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
        use windows_sys::Win32::UI::Shell::{
            ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW,
        };
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

        let verb = wide("open");
        let file = wide(exe);
        let params = wide(args);
        let dir = working_dir.map(|d| wide(&d.to_string_lossy()));
        let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
        info.lpVerb = verb.as_ptr();
        info.lpFile = file.as_ptr();
        info.lpParameters = if args.is_empty() { std::ptr::null() } else { params.as_ptr() };
        info.lpDirectory = match &dir { Some(d) => d.as_ptr(), None => std::ptr::null() };
        info.nShow = SW_SHOWNORMAL as i32;
        if ShellExecuteExW(&mut info) == 0 {
            return Err(format!("ShellExecuteExW failed: {}", std::io::Error::last_os_error()));
        }
        if info.hProcess.is_null() {
            return Err("ShellExecuteExW returned no process handle".to_string());
        }
        loop {
            let wait = WaitForSingleObject(info.hProcess, 1000);
            if wait == WAIT_OBJECT_0 {
                let mut code: u32 = 0;
                let ok = GetExitCodeProcess(info.hProcess, &mut code);
                CloseHandle(info.hProcess);
                if ok == 0 {
                    return Err(format!("GetExitCodeProcess failed: {}", std::io::Error::last_os_error()));
                }
                return Ok(WaitOutcome::Exited(code));
            }
            if wait != WAIT_TIMEOUT {
                let err = std::io::Error::last_os_error();
                CloseHandle(info.hProcess);
                return Err(format!("WaitForSingleObject failed: {err}"));
            }
            if cancel() {
                CloseHandle(info.hProcess);
                return Ok(WaitOutcome::Cancelled);
            }
            tick();
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (exe, args, working_dir, cancel, tick);
        Err("not supported".to_string())
    }
}

/// Request filename from the user with the standard Windows open dialog.
pub fn pick_zip_file() -> Option<String> {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::Controls::Dialogs::{
            GetOpenFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY, OFN_PATHMUSTEXIST,
            OPENFILENAMEW,
        };
        let filter: Vec<u16> = "Архив GCC (*.zip)\0*.zip\0Все файлы (*.*)\0*.*\0\0"
            .encode_utf16()
            .collect();
        let title: Vec<u16> = "Выберите архив GCC\0".encode_utf16().collect();
        let mut buffer = vec![0u16; 1024];
        let mut ofn: OPENFILENAMEW = std::mem::zeroed();
        ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
        ofn.hwndOwner = std::ptr::null_mut();
        ofn.lpstrFilter = filter.as_ptr();
        ofn.nFilterIndex = 1;
        ofn.lpstrFile = buffer.as_mut_ptr();
        ofn.nMaxFile = buffer.len() as u32;
        ofn.lpstrTitle = title.as_ptr();
        ofn.Flags = OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_HIDEREADONLY;
        if GetOpenFileNameW(&mut ofn) == 0 {
            return None;
        }
        let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
        Some(String::from_utf16_lossy(&buffer[..end]))
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Kill all processes with the given image names (without `.exe`), waiting up
/// to 3 seconds for each to exit. Mirrors C# `Installer.KillApp`.
pub fn kill_processes_by_name(names: &[&str], wait_ms: u32) -> bool {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE, WAIT_OBJECT_0};
        use windows_sys::Win32::System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
            TH32CS_SNAPPROCESS,
        };
        use windows_sys::Win32::System::Threading::{
            OpenProcess, TerminateProcess, WaitForSingleObject, PROCESS_QUERY_LIMITED_INFORMATION,
            PROCESS_TERMINATE,
        };
        let mut matched = false;
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap.is_null() || snap == INVALID_HANDLE_VALUE {
            return false;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        if Process32FirstW(snap, &mut entry) != 0 {
            loop {
                let end = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
                let exe = String::from_utf16_lossy(&entry.szExeFile[..end]);
                let stem = exe.strip_suffix(".exe").or_else(|| exe.strip_suffix(".EXE")).unwrap_or(&exe);
                let wanted = names.iter().any(|n| n.eq_ignore_ascii_case(stem));
                if wanted && entry.th32ProcessID != std::process::id() {
                    matched = true;
                    let h = OpenProcess(PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION, 0, entry.th32ProcessID);
                    if !h.is_null() {
                        TerminateProcess(h, 1);
                        WaitForSingleObject(h, wait_ms);
                        CloseHandle(h);
                    }
                }
                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
        let _ = WAIT_OBJECT_0;
        matched
    }
    #[cfg(not(windows))]
    {
        let _ = (names, wait_ms);
        false
    }
}

/// Create a Windows shortcut using the IShellLinkW + IPersistFile COM
/// interfaces (equivalent to the WScript.Shell CreateShortcut used by C#).
///
/// `icon_path` is a plain executable/icon file path; the icon index is always
/// written as 0 via `SetIconLocation(path, 0)`. Do not append ",0" to the path.
pub fn create_shortcut(
    path: &Path,
    target: &str,
    working_directory: &str,
    description: &str,
    icon_path: &str,
) -> bool {
    #[cfg(windows)]
    unsafe {
        use std::ffi::c_void;
        use windows_sys::core::GUID;
        use windows_sys::Win32::System::Com::{
            CoCreateInstance, CLSCTX_INPROC_SERVER,
        };
        use windows_sys::Win32::UI::Shell::ShellLink;

        type HResult = i32;
        let iid_ishelllinkw = GUID::from_u128(0x000214F9_0000_0000_C000_000000000046);
        let iid_ipersistfile = GUID::from_u128(0x0000010B_0000_0000_C000_000000000046);

        unsafe fn release(obj: *mut c_void) {
            if obj.is_null() {
                return;
            }
            let vtable = *(obj as *mut *const usize);
            let func: extern "system" fn(*mut c_void) -> u32 = std::mem::transmute(*vtable.add(2));
            func(obj);
        }
        unsafe fn query_interface(obj: *mut c_void, iid: &GUID) -> *mut c_void {
            let vtable = *(obj as *mut *const usize);
            let func: extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HResult =
                std::mem::transmute(*vtable);
            let mut out: *mut c_void = std::ptr::null_mut();
            if func(obj, iid, &mut out) >= 0 { out } else { std::ptr::null_mut() }
        }
        unsafe fn call1(obj: *mut c_void, slot: usize, arg: *const u16) -> HResult {
            let vtable = *(obj as *mut *const usize);
            let func: extern "system" fn(*mut c_void, *const u16) -> HResult =
                std::mem::transmute(*vtable.add(slot));
            func(obj, arg)
        }
        unsafe fn call_icon(obj: *mut c_void, slot: usize, arg: *const u16, index: i32) -> HResult {
            let vtable = *(obj as *mut *const usize);
            let func: extern "system" fn(*mut c_void, *const u16, i32) -> HResult =
                std::mem::transmute(*vtable.add(slot));
            func(obj, arg, index)
        }

        let mut link: *mut c_void = std::ptr::null_mut();
        let hr = CoCreateInstance(
            &ShellLink,
            std::ptr::null_mut(),
            CLSCTX_INPROC_SERVER,
            &iid_ishelllinkw,
            &mut link,
        );
        if hr < 0 || link.is_null() {
            return false;
        }
        let w_target = wide(target);
        let w_work = wide(working_directory);
        let w_desc = wide(description);
        let w_icon = wide(icon_path);
        // IShellLinkW vtable slots: SetDescription=7, SetWorkingDirectory=9,
        // SetIconLocation=17, SetPath=20; IPersistFile::Save=6.
        let r1 = call1(link, 20, w_target.as_ptr());
        let r2 = call1(link, 9, w_work.as_ptr());
        let r3 = call_icon(link, 17, w_icon.as_ptr(), 0);
        let r4 = call1(link, 7, w_desc.as_ptr());
        let mut ok = r1 >= 0 && r2 >= 0 && r3 >= 0 && r4 >= 0;
        let persist = query_interface(link, &iid_ipersistfile);
        if !persist.is_null() {
            let w_path = wide(&path.to_string_lossy());
            let vtable = *(persist as *mut *const usize);
            let save: extern "system" fn(*mut c_void, *const u16, i32) -> HResult =
                std::mem::transmute(*vtable.add(6));
            let hr_save = save(persist, w_path.as_ptr(), 1);
            ok &= hr_save >= 0;
            release(persist);
        } else {
            ok = false;
        }
        release(link);
        ok
    }
    #[cfg(not(windows))]
    {
        let _ = (path, target, working_directory, description, icon_path);
        false
    }
}

/// True when `path` is inside `dir` (case-insensitive, both normalized).
pub fn path_is_inside(path: &Path, dir: &Path) -> bool {
    let Ok(p) = path.canonicalize().or_else(|_| std::path::absolute(path)) else { return false };
    let Ok(d) = dir.canonicalize().or_else(|_| std::path::absolute(dir)) else { return false };
    let p = p.to_string_lossy().replace('/', "\\").to_ascii_lowercase();
    let mut d = d.to_string_lossy().replace('/', "\\").to_ascii_lowercase();
    while d.ends_with('\\') {
        d.pop();
    }
    if d.is_empty() {
        return false;
    }
    p.starts_with(&format!("{d}\\"))
}
