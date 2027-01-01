//! Installer/uninstaller engine for Gigabyte Lite (port of `SetupProgram.cs`).
//!
//! Keeps the file layout, scheduled task XML, shortcuts, uninstall registry
//! entry, logging and cleanup semantics of the C# installer.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::{gcc, log, setup_core, setup_win};

mod payload_generated {
    include!(concat!(env!("OUT_DIR"), "/payload_generated.rs"));
}

const DESCRIPTION: &str = "Gigabyte Lite — лёгкий центр управления ноутбуком";

// CSIDL values (shlobj.h). Using the constants directly avoids pulling the
// whole Win32_UI_Shell_Common feature just for a handful of folder IDs.
// Note: 0x0017 is CSIDL_COMMON_PROGRAMS, which already points at
// "...\Start Menu\Programs" (CSIDL_COMMON_STARTMENU is 0x0016).
const CSIDL_COMMON_PROGRAMS: i32 = 0x0017;
const CSIDL_COMMON_DESKTOPDIRECTORY: i32 = 0x0019;
const CSIDL_COMMON_APPDATA: i32 = 0x0023;
const CSIDL_PROGRAM_FILES: i32 = 0x0026;
const CSIDL_PROGRAM_FILESX86: i32 = 0x002A;

fn known_folder(csidl: i32) -> Option<String> {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::Shell::SHGetFolderPathW;
        let mut buf = [0u16; 260];
        let hr = SHGetFolderPathW(
            std::ptr::null_mut(),
            csidl,
            std::ptr::null_mut(),
            0,
            buf.as_mut_ptr(),
        );
        if hr >= 0 {
            let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            if end > 0 {
                return Some(String::from_utf16_lossy(&buf[..end]));
            }
        }
    }
    let _ = csidl;
    None
}

fn program_files_dir() -> String {
    known_folder(CSIDL_PROGRAM_FILES)
        .or_else(|| std::env::var("ProgramFiles").ok().filter(|s| !s.is_empty()))
        .unwrap_or_else(|| r"C:\Program Files".to_string())
}

fn program_files_x86_dir() -> String {
    known_folder(CSIDL_PROGRAM_FILESX86)
        .or_else(|| std::env::var("ProgramFiles(x86)").ok().filter(|s| !s.is_empty()))
        .unwrap_or_else(|| r"C:\Program Files (x86)".to_string())
}

fn resolve_start_menu_programs(found: Option<String>, program_data: Option<String>) -> String {
    // CSIDL_COMMON_PROGRAMS already includes the "Programs" folder; only the
    // ProgramData fallback needs to append it.
    found
        .filter(|p| !p.is_empty())
        .or_else(|| {
            program_data
                .filter(|p| !p.is_empty())
                .map(|p| format!(r"{p}\Microsoft\Windows\Start Menu\Programs"))
        })
        .unwrap_or_else(|| r"C:\ProgramData\Microsoft\Windows\Start Menu\Programs".to_string())
}

fn common_start_menu_programs() -> String {
    let found = known_folder(CSIDL_COMMON_PROGRAMS);
    let program_data = std::env::var("ProgramData").ok();
    resolve_start_menu_programs(found, program_data)
}

fn common_desktop_dir() -> String {
    known_folder(CSIDL_COMMON_DESKTOPDIRECTORY)
        .or_else(|| {
            std::env::var("PUBLIC")
                .ok()
                .filter(|s| !s.is_empty())
                .map(|p| Path::new(&p).join("Desktop").to_string_lossy().into_owned())
        })
        .unwrap_or_else(|| r"C:\Users\Public\Desktop".to_string())
}

fn common_application_data() -> String {
    known_folder(CSIDL_COMMON_APPDATA)
        .or_else(|| std::env::var("ProgramData").ok().filter(|s| !s.is_empty()))
        .unwrap_or_else(|| r"C:\ProgramData".to_string())
}

pub fn install_dir() -> PathBuf {
    Path::new(&program_files_dir()).join("GigabyteLite")
}

pub fn install_dir_string() -> String {
    install_dir().to_string_lossy().into_owned()
}

pub fn target_exe() -> PathBuf {
    install_dir().join("GigabyteLite.exe")
}

pub fn target_exe_string() -> String {
    target_exe().to_string_lossy().into_owned()
}

pub fn setup_exe() -> PathBuf {
    install_dir().join("GigabyteLiteSetup.exe")
}

pub fn setup_exe_string() -> String {
    setup_exe().to_string_lossy().into_owned()
}

pub fn is_installed() -> bool {
    target_exe().is_file()
}

pub fn is_elevated() -> bool {
    crate::winmsg::is_elevated()
}

fn current_exe_string() -> String {
    std::env::current_exe()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn normalize_path_text(path: &Path) -> String {
    let abs = std::fs::canonicalize(path).unwrap_or_else(|_| {
        if path.is_absolute() {
            path.to_path_buf()
        } else {
            std::env::current_dir().map(|d| d.join(path)).unwrap_or_else(|_| path.to_path_buf())
        }
    });
    abs.to_string_lossy().replace('/', "\\").to_ascii_lowercase()
}

fn same_path_ci(a: &Path, b: &Path) -> bool {
    normalize_path_text(a) == normalize_path_text(b)
}

// ---------------------------------------------------------------------------
// Tool execution
// ---------------------------------------------------------------------------

/// Run a console tool with captured output and a 60 second timeout. Mirrors
/// the C# `Installer.RunTool` helper (CREATE_NO_WINDOW, no console flash).
pub fn run_tool(file: &str, args: &[&str]) -> (i32, String) {
    #[cfg(windows)]
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let mut cmd = Command::new(file);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => return (-1, e.to_string()),
    };
    let start = Instant::now();
    let mut timed_out = false;
    let status_code: i32;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                status_code = status.code().unwrap_or(-1);
                break;
            }
            Ok(None) => {
                if start.elapsed() >= Duration::from_secs(60) {
                    let _ = child.kill();
                    timed_out = true;
                    status_code = -1;
                    break;
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(e) => {
                let _ = child.kill();
                return (-1, e.to_string());
            }
        }
    }
    let output = match child.wait_with_output() {
        Ok(o) => o,
        Err(e) => return (status_code, e.to_string()),
    };
    if timed_out {
        return (-1, "timeout".to_string());
    }
    let stdout = crate::autostart::decode_console_output(&output.stdout);
    let stderr = crate::autostart::decode_console_output(&output.stderr);
    let text = format!("{} {}", stdout, stderr).trim().to_string();
    (status_code, text)
}

pub fn launch_hidden_no_wait(exe: &str, args: &[&str]) -> Result<(), String> {
    #[cfg(windows)]
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut cmd = Command::new(exe);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.spawn().map(|_| ()).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------
// Scheduled task XML
// ---------------------------------------------------------------------------

pub fn xml_escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

pub fn current_user_name() -> String {
    let user = std::env::var("USERNAME").unwrap_or_default();
    let domain = std::env::var("USERDOMAIN").unwrap_or_default();
    if !domain.is_empty() && !user.is_empty() {
        format!("{domain}\\{user}")
    } else {
        user
    }
}

pub fn build_task_xml(user: &str, target: &str, install_dir: &str) -> String {
    let user = xml_escape(user);
    let target = xml_escape(target);
    let install_dir = xml_escape(install_dir);
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-16\"?>\r\n\
<Task version=\"1.4\" xmlns=\"http://schemas.microsoft.com/windows/2004/02/mit/task\">\r\n\
  <RegistrationInfo><Description>{DESCRIPTION}</Description></RegistrationInfo>\r\n\
  <Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{user}</UserId></LogonTrigger></Triggers>\r\n\
  <Principals><Principal id=\"Author\"><UserId>{user}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>HighestAvailable</RunLevel></Principal></Principals>\r\n\
  <Settings>\r\n\
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>\r\n\
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>\r\n\
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>\r\n\
    <AllowHardTerminate>true</AllowHardTerminate>\r\n\
    <StartWhenAvailable>true</StartWhenAvailable>\r\n\
    <RunOnlyIfNetworkAvailable>false</RunOnlyIfNetworkAvailable>\r\n\
    <IdleSettings><StopOnIdleEnd>false</StopOnIdleEnd><RestartOnIdle>false</RestartOnIdle></IdleSettings>\r\n\
    <AllowStartOnDemand>true</AllowStartOnDemand>\r\n\
    <Enabled>true</Enabled><Hidden>false</Hidden><RunOnlyIfIdle>false</RunOnlyIfIdle>\r\n\
    <WakeToRun>false</WakeToRun><ExecutionTimeLimit>PT0S</ExecutionTimeLimit><Priority>7</Priority>\r\n\
  </Settings>\r\n\
  <Actions Context=\"Author\"><Exec><Command>{target}</Command><Arguments>--tray</Arguments><WorkingDirectory>{install_dir}</WorkingDirectory></Exec></Actions>\r\n\
</Task>"
    )
}

fn create_scheduled_task() -> Result<(), String> {
    run_tool("schtasks.exe", &["/End", "/TN", setup_core::TASK_NAME]);
    run_tool("schtasks.exe", &["/Delete", "/TN", setup_core::TASK_NAME, "/F"]);

    let user = current_user_name();
    let target = target_exe_string();
    let dir = install_dir_string();
    let xml = build_task_xml(&user, &target, &dir);
    let xml_path = std::env::temp_dir().join(format!(
        "GigabyteLiteTask_{}.xml",
        setup_win::new_guid_n()
    ));
    let result = (|| -> Result<(), String> {
        let mut bytes = Vec::with_capacity(2 + xml.len() * 2);
        bytes.extend_from_slice(&[0xFF, 0xFE]);
        for unit in xml.encode_utf16() {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
        fs::write(&xml_path, &bytes).map_err(|e| e.to_string())?;
        let xml_path_text = xml_path.to_string_lossy().into_owned();
        let (code, output) = run_tool(
            "schtasks.exe",
            &["/Create", "/TN", setup_core::TASK_NAME, "/XML", &xml_path_text, "/F"],
        );
        let (mut final_code, mut final_output) = (code, output);
        if final_code != 0 {
            let tr = format!("\"{target}\" --tray");
            let (c, o) = run_tool(
                "schtasks.exe",
                &[
                    "/Create",
                    "/TN",
                    setup_core::TASK_NAME,
                    "/SC",
                    "ONLOGON",
                    "/RL",
                    "HIGHEST",
                    "/IT",
                    "/TR",
                    &tr,
                    "/F",
                ],
            );
            final_code = c;
            final_output = o;
        }
        if final_code != 0 {
            return Err(format!("Не удалось создать задачу автозапуска: {final_output}"));
        }
        Ok(())
    })();
    let _ = fs::remove_file(&xml_path);
    result
}

// ---------------------------------------------------------------------------
// Shortcuts and registry
// ---------------------------------------------------------------------------

fn shortcut_description() -> &'static str {
    DESCRIPTION
}

/// `IShellLinkW::SetIconLocation` receives the icon file path and the icon
/// index as two separate arguments. The path must therefore be a plain file
/// path: appending ",0" here produced "GigabyteLite.exe,0,0" in the .lnk file
/// and Windows displayed a generic white-sheet icon.
fn shortcut_icon_path(target_exe: &str) -> String {
    target_exe.to_string()
}

/// Path of the duplicate shortcut created by builds whose Start Menu helper
/// appended "Programs" to CSIDL_COMMON_PROGRAMS (yielding
/// "...\Start Menu\Programs\Programs\Gigabyte Lite.lnk").
fn stray_start_menu_shortcut(start_menu_programs: &Path) -> PathBuf {
    start_menu_programs.join("Programs").join("Gigabyte Lite.lnk")
}

fn remove_stray_start_menu_shortcut() {
    let start_menu = PathBuf::from(common_start_menu_programs());
    let stray_dir = start_menu.join("Programs");
    let stray_lnk = stray_start_menu_shortcut(&start_menu);
    if stray_lnk.is_file() {
        let _ = fs::remove_file(&stray_lnk);
        setup_win::notify_shortcut_changed(&stray_lnk);
    }
    // Only removes the folder when it is empty.
    let _ = fs::remove_dir(&stray_dir);
}

fn create_start_menu_and_desktop_shortcuts() {
    remove_stray_start_menu_shortcut();
    let start_menu = PathBuf::from(common_start_menu_programs());
    let _ = fs::create_dir_all(&start_menu);
    let target = target_exe_string();
    let dir = install_dir_string();
    let icon = shortcut_icon_path(&target);
    let start_lnk = start_menu.join("Gigabyte Lite.lnk");
    setup_win::create_shortcut(&start_lnk, &target, &dir, shortcut_description(), &icon);
    setup_win::notify_shortcut_changed(&start_lnk);

    let desktop = common_desktop_dir();
    if !desktop.is_empty() {
        let desktop_lnk = Path::new(&desktop).join("Gigabyte Lite.lnk");
        // Desktop shortcuts are best-effort, like in the C# installer.
        let _ = setup_win::create_shortcut(&desktop_lnk, &target, &dir, shortcut_description(), &icon);
        setup_win::notify_shortcut_changed(&desktop_lnk);
    }
}

fn remove_if_exists(path: &Path) {
    if path.is_file() {
        let _ = fs::remove_file(path);
    }
}

fn remove_shortcuts() {
    let start = PathBuf::from(common_start_menu_programs());
    let desktop = PathBuf::from(common_desktop_dir());
    for path in [
        start.join("Gigabyte Lite.lnk"),
        desktop.join("Gigabyte Lite.lnk"),
        start.join("AORUS Lite.lnk"),
        desktop.join("AORUS Lite.lnk"),
    ] {
        remove_if_exists(&path);
    }
    remove_stray_start_menu_shortcut();
}

fn remove_legacy() {
    run_tool("schtasks.exe", &["/End", "/TN", setup_core::LEGACY_TASK_NAME]);
    run_tool("schtasks.exe", &["/Delete", "/TN", setup_core::LEGACY_TASK_NAME, "/F"]);

    let legacy_dir = Path::new(&program_files_dir()).join("AorusLite");
    if legacy_dir.is_dir() {
        let _ = fs::remove_dir_all(&legacy_dir);
    }
    remove_if_exists(&PathBuf::from(common_start_menu_programs()).join("AORUS Lite.lnk"));
    remove_if_exists(&PathBuf::from(common_desktop_dir()).join("AORUS Lite.lnk"));
}

fn install_date() -> String {
    #[cfg(windows)]
    unsafe {
        let mut st: windows_sys::Win32::Foundation::SYSTEMTIME = std::mem::zeroed();
        windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut st);
        return format!("{:04}{:02}{:02}", st.wYear, st.wMonth, st.wDay);
    }
    #[allow(unreachable_code)]
    "00000000".to_string()
}

fn register_uninstall() {
    let key = setup_core::UNINSTALL_KEY;
    let target = target_exe_string();
    let dir = install_dir_string();
    let setup = setup_exe_string();
    // Best-effort: ignore individual failures like the C# code (which only
    // checks CreateSubKey for null).
    let _ = gcc::registry_set_string("HKLM", key, "DisplayName", setup_core::PRODUCT);
    let _ = gcc::registry_set_string("HKLM", key, "DisplayVersion", log::VERSION);
    let _ = gcc::registry_set_string("HKLM", key, "Publisher", setup_core::PRODUCT);
    let _ = gcc::registry_set_string("HKLM", key, "InstallLocation", &dir);
    let _ = gcc::registry_set_string("HKLM", key, "DisplayIcon", &format!("{target},0"));
    let _ = gcc::registry_set_string(
        "HKLM",
        key,
        "UninstallString",
        &format!("\"{setup}\" /uninstall"),
    );
    let _ = gcc::registry_set_dword("HKLM", key, "NoModify", 1);
    let _ = gcc::registry_set_dword("HKLM", key, "NoRepair", 1);
    let _ = gcc::registry_set_string("HKLM", key, "InstallDate", &install_date());
}

// ---------------------------------------------------------------------------
// Install
// ---------------------------------------------------------------------------

fn kill_app() {
    setup_win::kill_processes_by_name(&["GigabyteLite", "AorusLite"], 3000);
    std::thread::sleep(Duration::from_millis(500));
}

fn payload_bytes() -> Result<&'static [u8], String> {
    payload_generated::PAYLOAD
        .ok_or_else(|| "В установщик не встроен GigabyteLite.exe.".to_string())
}

/// Install/update Gigabyte Lite. `progress` mirrors the C# `Action<string>`.
pub fn install(progress: &dyn Fn(&str)) -> Result<(), String> {
    progress("Остановка запущенных копий…");
    kill_app();

    progress("Удаление прежних версий AORUS Lite…");
    remove_legacy();

    progress("Создание папки программы…");
    let dir = install_dir();
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

    progress("Запись GigabyteLite.exe…");
    let temp_payload = std::env::temp_dir().join(format!(
        "GigabyteLite_payload_{}.exe",
        setup_win::new_guid_n()
    ));
    let write_result = (|| -> Result<(), String> {
        let payload = payload_bytes()?;
        fs::write(&temp_payload, payload).map_err(|e| e.to_string())?;
        let target = target_exe();
        if target.is_file() {
            setup_win::set_normal_attr(&target);
            if fs::remove_file(&target).is_err() {
                let old = PathBuf::from(format!("{}.old", target.to_string_lossy()));
                let _ = fs::remove_file(&old);
                let _ = fs::rename(&target, &old);
            }
        }
        fs::copy(&temp_payload, &target).map_err(|e| e.to_string())?;
        setup_win::set_normal_attr(&target);
        Ok(())
    })();
    let _ = fs::remove_file(&temp_payload);
    write_result?;

    progress("Запись средства удаления…");
    let current = PathBuf::from(current_exe_string());
    let installed_setup = setup_exe();
    if !current.as_os_str().is_empty() && !same_path_ci(&current, &installed_setup) {
        let _ = fs::copy(&current, &installed_setup);
    }

    progress("Создание точки восстановления задачи автозапуска…");
    create_scheduled_task()?;

    progress("Создание ярлыков…");
    create_start_menu_and_desktop_shortcuts();

    progress("Регистрация в списке программ…");
    register_uninstall();

    let _ = fs::create_dir_all(Path::new(&common_application_data()).join("GigabyteLite"));

    setup_win::refresh_shell();
    progress("Установка завершена.");
    Ok(())
}

// ---------------------------------------------------------------------------
// Uninstall
// ---------------------------------------------------------------------------

fn try_move_self_out_of_install_dir() {
    let exe = PathBuf::from(current_exe_string());
    let dir = install_dir();
    if !setup_win::path_is_inside(&exe, &dir) {
        return;
    }
    let moved = std::env::temp_dir().join(format!(
        "GigabyteLiteSetup_removed_{}.exe",
        setup_win::new_guid_n()
    ));
    match fs::rename(&exe, &moved) {
        Ok(()) => {
            setup_win::delete_on_reboot(&moved.to_string_lossy());
            gcc::log_uninstall("self-move", &moved.to_string_lossy());
        }
        Err(e) => {
            gcc::log_uninstall("self-move-failed", &e.to_string());
        }
    }
}

fn cleanup_data_dir() {
    let data_dir = gcc::install_log_path()
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| Path::new(&common_application_data()).join("GigabyteLite"));
    if !data_dir.is_dir() {
        return;
    }
    let uninstall_log = data_dir.join("uninstall.log");
    if uninstall_log.is_file() {
        let _ = fs::copy(
            &uninstall_log,
            std::env::temp_dir().join("GigabyteLite-uninstall.log"),
        );
    }
    if let Ok(entries) = fs::read_dir(&data_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let _ = fs::remove_dir_all(&path);
            } else {
                let _ = fs::remove_file(&path);
            }
        }
    }
    let _ = fs::remove_dir(&data_dir);
}

/// Uninstall Gigabyte Lite, preserving the uninstall log in `%TEMP%`.
pub fn uninstall(progress: &dyn Fn(&str)) -> Result<(), String> {
    gcc::log_uninstall("uninstall", "started");
    progress("Остановка Gigabyte Lite…");
    kill_app();

    progress("Удаление задачи автозапуска…");
    run_tool("schtasks.exe", &["/End", "/TN", setup_core::TASK_NAME]);
    run_tool("schtasks.exe", &["/Delete", "/TN", setup_core::TASK_NAME, "/F"]);
    run_tool("schtasks.exe", &["/End", "/TN", setup_core::LEGACY_TASK_NAME]);
    run_tool("schtasks.exe", &["/Delete", "/TN", setup_core::LEGACY_TASK_NAME, "/F"]);
    gcc::log_uninstall("uninstall", "scheduled task removed");

    progress("Удаление ярлыков…");
    remove_shortcuts();

    progress("Удаление записи из списка программ…");
    let _ = gcc::registry_delete_tree("HKLM", setup_core::UNINSTALL_KEY);
    gcc::log_uninstall("uninstall", "shortcuts and registry entry removed");

    progress("Удаление файлов программы…");
    try_move_self_out_of_install_dir();
    let dir = install_dir();
    if dir.exists() {
        if let Err(e) = fs::remove_dir_all(&dir) {
            gcc::log_uninstall("uninstall", &format!("files delete failed: {e}"));
            return Err(format!(
                "Не удалось удалить папку программы. Закройте Gigabyte Lite и повторите удаление.\r\n{e}"
            ));
        }
    }
    gcc::log_uninstall("uninstall", "program files removed");

    progress("Очистка данных Gigabyte Lite…");
    gcc::log_uninstall("uninstall", "completed");
    let data_dir = gcc::install_log_path()
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| Path::new(&common_application_data()).join("GigabyteLite"));
    let uninstall_log = data_dir.join("uninstall.log");
    if data_dir.is_dir() {
        if uninstall_log.is_file() {
            let _ = fs::copy(
                &uninstall_log,
                std::env::temp_dir().join("GigabyteLite-uninstall.log"),
            );
        }
        if let Ok(entries) = fs::read_dir(&data_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    let _ = fs::remove_dir_all(&path);
                } else {
                    let _ = fs::remove_file(&path);
                }
            }
        }
        let _ = fs::remove_dir(&data_dir);
    }

    setup_win::refresh_shell();
    progress("Удаление завершено. Журнал удаления сохранён в %TEMP%.");
    Ok(())
}

/// Launch the installed application via ShellExecute (same semantics as
/// `Process.Start(new ProcessStartInfo(TargetExe) { UseShellExecute = true })`).
pub fn launch() -> Result<(), String> {
    let exe = target_exe_string();
    let dir = install_dir();
    setup_win::shell_execute_no_wait(&exe, "", Some(&dir))
}

/// Schedule a file for deletion at the next reboot (MoveFileEx + delay flag).
pub fn delete_on_reboot(path: &str) {
    setup_win::delete_on_reboot(path);
}

/// Copy this installer to TEMP and start it elevated via its manifest for
/// `/uninstall`. Returns true when the copy+launch succeeded.
pub fn relaunch_for_uninstall() -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let temp = std::env::temp_dir().join(format!(
        "GigabyteLiteUninstall_{}.exe",
        setup_win::new_guid_n()
    ));
    fs::copy(&exe, &temp).map_err(|e| e.to_string())?;
    let temp_text = temp.to_string_lossy().into_owned();
    setup_win::shell_execute_no_wait(&temp_text, "/uninstall-run", None)?;
    Ok(temp_text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::setup_core;

    #[test]
    fn xml_escape_matches_security_element_escape() {
        assert_eq!(xml_escape("a&b<c>d\"e'f"), "a&amp;b&lt;c&gt;d&quot;e&apos;f");
    }

    #[test]
    fn task_xml_contains_expected_fields() {
        let xml = build_task_xml("PC\\User & Co", r"C:\Program Files\GigabyteLite\GigabyteLite.exe", r"C:\Program Files\GigabyteLite");
        assert!(xml.starts_with("<?xml version=\"1.0\" encoding=\"UTF-16\"?>"));
        assert!(xml.contains("<UserId>PC\\User &amp; Co</UserId>"));
        assert!(xml.contains("<Command>C:\\Program Files\\GigabyteLite\\GigabyteLite.exe</Command>"));
        assert!(xml.contains("<Arguments>--tray</Arguments>"));
        assert!(xml.contains("<RunLevel>HighestAvailable</RunLevel>"));
        assert!(xml.contains("<WorkingDirectory>C:\\Program Files\\GigabyteLite</WorkingDirectory>"));
    }

    #[test]
    fn install_paths_are_under_program_files() {
        let dir = install_dir_string().to_ascii_lowercase();
        assert!(dir.ends_with("\\gigabytelite"));
        assert!(target_exe_string().to_ascii_lowercase().ends_with("\\gigabytelite\\gigabytelite.exe"));
        assert!(setup_exe_string().to_ascii_lowercase().ends_with("\\gigabytelite\\gigabytelitesetup.exe"));
        assert_eq!(setup_core::TASK_NAME, "GigabyteLite");
        assert_eq!(setup_core::LEGACY_TASK_NAME, "AorusLite");
    }

    #[test]
    fn same_path_is_case_insensitive() {
        let a = Path::new(r"C:\Program Files\GigabyteLite\GigabyteLite.exe");
        let b = Path::new(r"c:\program files\gigabytelite\gigabytelite.exe");
        assert!(same_path_ci(a, b));
    }

    #[test]
    fn shortcut_icon_path_has_no_index_suffix() {
        let target = r"C:\Program Files\GigabyteLite\GigabyteLite.exe";
        let icon = shortcut_icon_path(target);
        assert_eq!(icon, target);
        assert!(!icon.ends_with(",0"));
    }

    #[test]
    fn start_menu_programs_path_is_not_duplicated() {
        let known = r"C:\ProgramData\Microsoft\Windows\Start Menu\Programs".to_string();
        let resolved = resolve_start_menu_programs(Some(known.clone()), None);
        assert_eq!(resolved, known);
        assert!(!resolved.to_ascii_lowercase().contains("\\programs\\programs"));

        let fallback = resolve_start_menu_programs(None, Some(r"C:\ProgramData".to_string()));
        assert_eq!(fallback, known);
    }

    #[test]
    fn start_menu_programs_live_path_ends_with_single_programs() {
        let path = common_start_menu_programs().replace('/', "\\").to_ascii_lowercase();
        assert!(path.ends_with("\\start menu\\programs"), "unexpected path: {path}");
        assert!(!path.contains("\\programs\\programs"), "duplicated Programs: {path}");
    }

    #[test]
    fn stray_start_menu_shortcut_path() {
        let base = Path::new(r"C:\ProgramData\Microsoft\Windows\Start Menu\Programs");
        let stray = stray_start_menu_shortcut(base);
        assert_eq!(
            stray,
            PathBuf::from(r"C:\ProgramData\Microsoft\Windows\Start Menu\Programs\Programs\Gigabyte Lite.lnk")
        );
        assert_eq!(base.join("Gigabyte Lite.lnk").file_name().unwrap(), "Gigabyte Lite.lnk");
    }
}
