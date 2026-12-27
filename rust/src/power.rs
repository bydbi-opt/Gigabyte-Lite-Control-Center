//! Windows power-mode overlay (Balanced / Performance / Power saving).
//! Port of V0.3 `PowerPlan` using the undocumented but stable
//! `powrprof.dll` overlay APIs through dynamic loading.

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;
    use std::sync::OnceLock;

    #[repr(C)]
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    impl Guid {
        pub const ZERO: Guid = Guid { data1: 0, data2: 0, data3: 0, data4: [0; 8] };
        pub const fn new(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Guid {
            Guid { data1, data2, data3, data4 }
        }
    }

    pub const BALANCED: Guid = Guid::ZERO;
    pub const BALANCED_1: Guid = Guid::new(0x381b4222, 0xf694, 0x41f0, [0x96, 0x85, 0xff, 0x5b, 0xb2, 0x60, 0xdf, 0x2e]);
    pub const PERFORMANCE: Guid = Guid::new(0xded574b5, 0x45a0, 0x4f42, [0x87, 0x37, 0x46, 0x34, 0x5c, 0x09, 0xc2, 0x38]);
    pub const SAVER: Guid = Guid::new(0x961cc777, 0x2547, 0x4f9d, [0x81, 0x74, 0x7d, 0x86, 0x18, 0x1b, 0x8a, 0x7a]);

    type SetOverlay = unsafe extern "system" fn(*const Guid) -> u32;
    type GetOverlay = unsafe extern "system" fn(*mut Guid) -> u32;

    struct Api {
        set: SetOverlay,
        get: GetOverlay,
    }
    unsafe impl Send for Api {}
    unsafe impl Sync for Api {}

    static API: OnceLock<Option<Api>> = OnceLock::new();

    fn api() -> Option<&'static Api> {
        API.get_or_init(|| unsafe {
            let module = windows_sys::Win32::System::LibraryLoader::LoadLibraryW(
                windows_sys::w!("powrprof.dll"),
            );
            if module.is_null() {
                return None;
            }
            let set = windows_sys::Win32::System::LibraryLoader::GetProcAddress(module, b"PowerSetActiveOverlayScheme\0".as_ptr());
            let get = windows_sys::Win32::System::LibraryLoader::GetProcAddress(module, b"PowerGetActualOverlayScheme\0".as_ptr());
            match (set, get) {
                (Some(s), Some(g)) => Some(Api {
                    set: std::mem::transmute::<unsafe extern "system" fn() -> isize, SetOverlay>(s),
                    get: std::mem::transmute::<unsafe extern "system" fn() -> isize, GetOverlay>(g),
                }),
                _ => None,
            }
        })
        .as_ref()
    }

    pub fn set_raw(mode: i32) -> bool {
        let Some(a) = api() else {
            crate::log::write("Power overlay API is unavailable");
            return false;
        };
        let g = match mode {
            1 => PERFORMANCE,
            2 => SAVER,
            _ => BALANCED,
        };
        let hr = unsafe { (a.set)(&g as *const Guid) };
        if hr != 0 {
            crate::log::write(&format!("PowerSetActiveOverlayScheme HRESULT=0x{hr:08X}"));
        }
        hr == 0
    }

    pub fn get_raw() -> i32 {
        let Some(a) = api() else { return 0 };
        let mut g = Guid::ZERO;
        let hr = unsafe { (a.get)(&mut g as *mut Guid) };
        if hr != 0 {
            return 0;
        }
        if g == PERFORMANCE {
            1
        } else if g == SAVER {
            2
        } else {
            0
        }
    }

    #[allow(dead_code)]
    fn _uses_c_void(_: *mut c_void) {}
}

pub fn set(mode: i32) -> bool {
    #[cfg(windows)]
    {
        imp::set_raw(mode)
    }
    #[cfg(not(windows))]
    {
        let _ = mode;
        false
    }
}

pub fn get() -> i32 {
    #[cfg(windows)]
    {
        imp::get_raw()
    }
    #[cfg(not(windows))]
    {
        0
    }
}

pub fn name_key(mode: i32) -> &'static str {
    match mode {
        1 => "performance",
        2 => "power_saving",
        _ => "balanced",
    }
}

pub fn desc_key(mode: i32) -> &'static str {
    match mode {
        1 => "power_perf_desc",
        2 => "power_saver_desc",
        _ => "power_balanced_desc",
    }
}
