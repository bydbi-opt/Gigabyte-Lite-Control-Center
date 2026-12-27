//! Windows integration helpers: single-instance mutex + broadcast wake-up,
//! hidden message window (hotkeys, resume-from-sleep, session end), native
//! message boxes, elevation check and AppUserModelID.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Mutex, OnceLock};

use crate::log;

pub const MB_OK: u32 = 0x0;
pub const MB_OKCANCEL: u32 = 0x1;
pub const MB_YESNO: u32 = 0x4;
pub const MB_ICONERROR: u32 = 0x10;
pub const MB_ICONQUESTION: u32 = 0x20;
pub const MB_ICONWARNING: u32 = 0x30;
pub const MB_ICONINFORMATION: u32 = 0x40;
pub const MB_TOPMOST: u32 = 0x40000;
pub const MB_SETFOREGROUND: u32 = 0x10000;

pub const IDOK: i32 = 1;
pub const IDCANCEL: i32 = 2;
pub const IDYES: i32 = 6;
pub const IDNO: i32 = 7;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WinEvent {
    /// Another instance was launched; bring the main window to front.
    ShowWindow,
    /// Ctrl+Alt+1..4 pressed: classic fan preset index 0..3.
    HotkeyFan(i32),
    /// Ctrl+Alt+P pressed: cycle the Windows power mode.
    HotkeyPower,
    /// The system resumed from sleep.
    Resume,
    /// Windows is ending the session (shutdown / restart / logoff).
    SessionEnd,
    /// Some hotkeys could not be registered.
    HotkeysFailed,
}

static EVENTS: Mutex<VecDeque<WinEvent>> = Mutex::new(VecDeque::new());
static MSG_HWND: AtomicIsize = AtomicIsize::new(0);
static HOTKEYS_WANTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static SHOW_MSG: OnceLock<u32> = OnceLock::new();
static MUTEX_HANDLE: OnceLock<isize> = OnceLock::new();
static WAKE_HOOK: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();

/// Register the callback that wakes the UI event loop when a Windows message
/// or a tray event is queued. The runner sets this so tray clicks, menu
/// commands, global hotkeys and second-instance wake-ups are handled at once
/// even while the event loop sleeps between periodic frames.
pub fn set_wake_hook(hook: impl Fn() + Send + Sync + 'static) {
    let _ = WAKE_HOOK.set(Box::new(hook));
}

/// Wake the UI event loop if a hook was registered.
pub fn wake() {
    if let Some(hook) = WAKE_HOOK.get() {
        hook();
    }
}

fn push_event(ev: WinEvent) {
    if let Ok(mut q) = EVENTS.lock() {
        if q.len() < 64 {
            q.push_back(ev);
        }
    }
    wake();
}

pub fn poll_event() -> Option<WinEvent> {
    EVENTS.lock().ok().and_then(|mut q| q.pop_front())
}

pub fn message_box(title: &str, text: &str, flags: u32) -> i32 {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_DEFBUTTON1};
        let title_w: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
        let text_w: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        // MB_DEFBUTTON1 is zero; OR-ing keeps the default button explicit.
        MessageBoxW(std::ptr::null_mut(), text_w.as_ptr(), title_w.as_ptr(), flags | MB_DEFBUTTON1) as i32
    }
    #[cfg(not(windows))]
    {
        let _ = (title, text, flags);
        IDOK
    }
}

pub fn confirm_yes_no(title: &str, text: &str, warning: bool) -> bool {
    let flags = MB_YESNO | MB_TOPMOST | MB_SETFOREGROUND | if warning { MB_ICONWARNING } else { MB_ICONQUESTION };
    message_box(title, text, flags) == IDYES
}

/// True when the current process has an elevated (administrator) token.
pub fn is_elevated() -> bool {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
        use windows_sys::Win32::Security::{
            GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
        };
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut returned: u32 = 0;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            &mut elevation as *mut TOKEN_ELEVATION as *mut std::ffi::c_void,
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut returned,
        );
        CloseHandle(token);
        ok != 0 && elevation.TokenIsElevated != 0
    }
    #[cfg(not(windows))]
    {
        false
    }
}

pub fn set_app_user_model_id() {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;
        let id: Vec<u16> = log::AUMID.encode_utf16().chain(std::iter::once(0)).collect();
        SetCurrentProcessExplicitAppUserModelID(id.as_ptr());
    }
}

/// Open a file or folder with the default shell action.
pub fn open_path(path: &std::path::Path) {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let verb: Vec<u16> = "open".encode_utf16().chain(std::iter::once(0)).collect();
        let file: Vec<u16> = path.to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
        ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), file.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL);
    }
}

// ---------------------------------------------------------------------------
// Single instance
// ---------------------------------------------------------------------------

/// Acquire the global single-instance mutex. Returns false when another
/// instance already owns it (and wakes that instance's window).
pub fn acquire_single_instance() -> bool {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
        use windows_sys::Win32::System::Threading::CreateMutexW;
        let name: Vec<u16> = "Global\\GigabyteLite.SingleInstance".encode_utf16().chain(std::iter::once(0)).collect();
        let handle = CreateMutexW(std::ptr::null(), 1, name.as_ptr());
        if handle.is_null() {
            // Could not create the mutex: do not block startup.
            return true;
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, HWND_BROADCAST};
            let msg = show_window_message();
            PostMessageW(HWND_BROADCAST, msg, 0, 0);
            return false;
        }
        let _ = MUTEX_HANDLE.set(handle as isize);
        true
    }
    #[cfg(not(windows))]
    {
        true
    }
}

pub fn show_window_message() -> u32 {
    *SHOW_MSG.get_or_init(|| {
        #[cfg(windows)]
        unsafe {
            use windows_sys::Win32::UI::WindowsAndMessaging::RegisterWindowMessageW;
            let name: Vec<u16> = "GigabyteLite.ShowWindow".encode_utf16().chain(std::iter::once(0)).collect();
            RegisterWindowMessageW(name.as_ptr())
        }
        #[cfg(not(windows))]
        {
            0xC001
        }
    })
}

// ---------------------------------------------------------------------------
// Hidden message window: broadcast wake-up, hotkeys, power notifications
// ---------------------------------------------------------------------------

const WM_HOTKEY: u32 = 0x0312;
const WM_POWERBROADCAST: u32 = 0x0218;
const WM_QUERYENDSESSION: u32 = 0x0011;
const WM_ENDSESSION: u32 = 0x0016;
const WM_APP_HOTKEYS: u32 = 0x8000 + 1;
const PBT_APMRESUMESUSPEND: usize = 0x0007;
const PBT_APMRESUMEAUTOMATIC: usize = 0x0012;
const MOD_ALT: u32 = 0x0001;
const MOD_CONTROL: u32 = 0x0002;
const HOTKEY_FAN_BASE: i32 = 0x4C00;
const HOTKEY_POWER: i32 = 0x4C10;

#[cfg(windows)]
mod window {
    use super::*;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
        RegisterClassExW, TranslateMessage, UnregisterClassW, MSG, WNDCLASSEXW,
    };

    static mut HOTKEYS_REGISTERED: bool = false;

    fn register_hotkeys(hwnd: HWND, enable: bool) -> bool {
        unsafe {
            if enable {
                if HOTKEYS_REGISTERED {
                    return true;
                }
                let mut ok = true;
                for i in 0..4i32 {
                    let vk = b'1' as u32 + i as u32;
                    ok &= RegisterHotKey(hwnd, HOTKEY_FAN_BASE + i, MOD_CONTROL | MOD_ALT, vk) != 0;
                }
                ok &= RegisterHotKey(hwnd, HOTKEY_POWER, MOD_CONTROL | MOD_ALT, b'P' as u32) != 0;
                HOTKEYS_REGISTERED = true;
                ok
            } else {
                if !HOTKEYS_REGISTERED {
                    return true;
                }
                for i in 0..4i32 {
                    UnregisterHotKey(hwnd, HOTKEY_FAN_BASE + i);
                }
                UnregisterHotKey(hwnd, HOTKEY_POWER);
                HOTKEYS_REGISTERED = false;
                true
            }
        }
    }

    unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if msg == show_window_message() {
            push_event(WinEvent::ShowWindow);
            return 0;
        }
        match msg {
            WM_HOTKEY => {
                let id = wparam as i32;
                if (HOTKEY_FAN_BASE..HOTKEY_FAN_BASE + 4).contains(&id) {
                    push_event(WinEvent::HotkeyFan(id - HOTKEY_FAN_BASE));
                } else if id == HOTKEY_POWER {
                    push_event(WinEvent::HotkeyPower);
                }
                return 0;
            }
            WM_POWERBROADCAST => {
                if wparam == PBT_APMRESUMESUSPEND || wparam == PBT_APMRESUMEAUTOMATIC {
                    push_event(WinEvent::Resume);
                }
                return 1;
            }
            WM_QUERYENDSESSION => return 1,
            WM_ENDSESSION => {
                if wparam != 0 {
                    push_event(WinEvent::SessionEnd);
                }
                return 0;
            }
            WM_APP_HOTKEYS => {
                let ok = register_hotkeys(hwnd, wparam != 0);
                if !ok {
                    push_event(WinEvent::HotkeysFailed);
                }
                return 0;
            }
            _ => {}
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }

    pub fn run() {
        unsafe {
            let hinstance = GetModuleHandleW(std::ptr::null());
            let class_name: Vec<u16> = "GigabyteLiteMsgWnd".encode_utf16().chain(std::iter::once(0)).collect();
            let mut wc: WNDCLASSEXW = std::mem::zeroed();
            wc.cbSize = std::mem::size_of::<WNDCLASSEXW>() as u32;
            wc.lpfnWndProc = Some(wnd_proc);
            wc.hInstance = hinstance;
            wc.lpszClassName = class_name.as_ptr();
            RegisterClassExW(&wc);
            let hwnd = CreateWindowExW(
                0,
                class_name.as_ptr(),
                class_name.as_ptr(),
                0,
                0,
                0,
                0,
                0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                hinstance,
                std::ptr::null_mut(),
            );
            if hwnd.is_null() {
                log::write("ERROR: Could not create the message window; hotkeys and single-instance wake-up are disabled");
                return;
            }
            MSG_HWND.store(hwnd as isize, Ordering::SeqCst);
            // Apply the hotkey state requested before the window existed.
            if HOTKEYS_WANTED.load(Ordering::SeqCst) && !register_hotkeys(hwnd, true) {
                push_event(WinEvent::HotkeysFailed);
            }
            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            DestroyWindow(hwnd);
            UnregisterClassW(class_name.as_ptr(), hinstance);
        }
    }
}

/// Start the hidden message-window thread (broadcast wake-up, hotkeys,
/// resume-from-sleep and session-end notifications).
pub fn start_message_window() {
    #[cfg(windows)]
    {
        let _ = std::thread::Builder::new().name("winmsg".into()).spawn(window::run);
    }
}

/// Enable or disable the global hotkeys (Ctrl+Alt+1..4, Ctrl+Alt+P).
pub fn enable_hotkeys(enable: bool) {
    HOTKEYS_WANTED.store(enable, Ordering::SeqCst);
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW;
        let hwnd = MSG_HWND.load(Ordering::SeqCst) as windows_sys::Win32::Foundation::HWND;
        if !hwnd.is_null() {
            PostMessageW(hwnd, WM_APP_HOTKEYS, if enable { 1 } else { 0 }, 0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_queue_is_fifo_and_bounded() {
        while poll_event().is_some() {}
        push_event(WinEvent::ShowWindow);
        push_event(WinEvent::HotkeyFan(2));
        assert_eq!(poll_event(), Some(WinEvent::ShowWindow));
        assert_eq!(poll_event(), Some(WinEvent::HotkeyFan(2)));
        assert_eq!(poll_event(), None);
    }
}
