//! Keyboard and light-bar RGB control over HID feature reports.
//! Direct port of V0.3 `KeyboardRgb` / `LightBarRgb` (VID 0414, PIDs 7A44/7A43).
//!
//! V0.4 fix: disabled lighting is explicitly switched off (`SetOff`) whenever
//! settings are applied, so "all lighting off" survives a reboot.

use std::ffi::c_void;
use std::sync::Mutex;

use crate::settings::Settings;

pub const KB_VID: u16 = 0x0414;
pub const KB_PID: u16 = 0x7A44;
pub const BAR_PID: u16 = 0x7A43;

pub const KB_EFFECT_STATIC: i32 = 1;
pub const KB_EFFECT_BREATHING: i32 = 2;
pub const KB_EFFECT_WAVE: i32 = 3;
pub const KB_EFFECT_NEON: i32 = 4;
pub const KB_EFFECT_SUNSET: i32 = 5;
pub const KB_EFFECT_SUNSET_BREATHING: i32 = 6;
pub const KB_EFFECT_SUNSET_NEON: i32 = 7;
pub const KB_EFFECT_CUSTOM: i32 = 9;

pub const BAR_EFFECT_STATIC: i32 = 1;
pub const BAR_EFFECT_BREATHING: i32 = 2;
pub const BAR_EFFECT_WAVE: i32 = 3;
pub const BAR_EFFECT_MARQUEE: i32 = 5;
pub const BAR_EFFECT_RIPPLE: i32 = 6;
pub const BAR_EFFECT_NEON: i32 = 8;
pub const BAR_EFFECT_RAINBOW: i32 = 9;
pub const BAR_EFFECT_ROTATE: i32 = 13;
pub const BAR_EFFECT_CUSTOM: i32 = 51;

pub const KB_EFFECTS: [i32; 8] = [1, 2, 3, 4, 5, 6, 7, 9];
pub const BAR_EFFECTS: [i32; 9] = [1, 2, 3, 5, 6, 8, 9, 13, 51];
pub const PALETTE: [i32; 8] = [1, 2, 3, 4, 5, 6, 7, 8];

pub fn checksum(buf: &mut [u8; 9]) {
    let mut sum: u32 = 0;
    for b in &buf[1..=7] {
        sum += *b as u32;
    }
    buf[8] = (255u32.wrapping_sub(sum & 0xFF)) as u8;
}

pub fn kb_speed_to_byte(percent: i32) -> u8 {
    let v = 11 - Settings::clamp(percent, 0, 100) / 10;
    Settings::clamp(v, 1, 11) as u8
}

pub fn bar_speed_to_byte(percent: i32) -> u8 {
    let v = 10 - Settings::clamp(percent, 0, 100) / 10;
    Settings::clamp(v, 1, 10) as u8
}

#[cfg(windows)]
mod hid {
    use super::*;
    use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
        SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW,
        SetupDiGetDeviceInterfaceDetailW, DIGCF_DEVICEINTERFACE, DIGCF_PRESENT, HDEVINFO,
        SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W, SP_DEVINFO_DATA,
    };
    use windows_sys::Win32::Devices::HumanInterfaceDevice::{
        HidD_FreePreparsedData, HidD_GetAttributes, HidD_GetFeature, HidD_GetHidGuid,
        HidD_GetPreparsedData, HidD_SetFeature, HidP_GetCaps, HIDD_ATTRIBUTES, HIDP_CAPS,
    };
    use windows_sys::Win32::Foundation::{
        CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };

    pub struct HidHandle(pub HANDLE);
    unsafe impl Send for HidHandle {}
    impl Drop for HidHandle {
        fn drop(&mut self) {
            if !self.0.is_null() && self.0 != INVALID_HANDLE_VALUE {
                unsafe { CloseHandle(self.0) };
            }
        }
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn open_path(path: &str) -> Option<HidHandle> {
        let w = wide(path);
        let h = unsafe {
            CreateFileW(
                w.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                std::ptr::null(),
                OPEN_EXISTING,
                0,
                std::ptr::null_mut(),
            )
        };
        if h.is_null() || h == INVALID_HANDLE_VALUE {
            None
        } else {
            Some(HidHandle(h))
        }
    }

    fn feature_length(h: &HidHandle) -> u16 {
        unsafe {
            let mut pp: isize = 0;
            if HidD_GetPreparsedData(h.0, &mut pp) == 0 || pp == 0 {
                return 0;
            }
            let mut caps: HIDP_CAPS = std::mem::zeroed();
            let status = HidP_GetCaps(pp, &mut caps);
            HidD_FreePreparsedData(pp);
            if status == 0x0011_0000 {
                caps.FeatureReportByteLength
            } else {
                0
            }
        }
    }

    /// Enumerate HID interfaces matching VID/PID with a 9-byte feature report.
    /// Prefers the `mi_03` collection, like V0.3.
    pub fn find_device(vid: u16, pid: u16) -> Option<String> {
        unsafe {
            let mut guid = windows_sys::core::GUID::from_u128(0);
            HidD_GetHidGuid(&mut guid);
            let dev_info: HDEVINFO = SetupDiGetClassDevsW(
                &guid,
                std::ptr::null(),
                std::ptr::null_mut(),
                DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
            );
            if dev_info == 0 || dev_info == -1isize {
                return None;
            }
            let mut best: Option<String> = None;
            let mut index: u32 = 0;
            loop {
                let mut ifd: SP_DEVICE_INTERFACE_DATA = std::mem::zeroed();
                ifd.cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32;
                if SetupDiEnumDeviceInterfaces(
                    dev_info,
                    std::ptr::null(),
                    &guid,
                    index,
                    &mut ifd,
                ) == 0
                {
                    break;
                }
                index += 1;
                // Buffer large enough for SP_DEVICE_INTERFACE_DETAIL_DATA_W + path.
                let mut raw = [0u64; 160];
                let detail = raw.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
                (*detail).cbSize = if cfg!(target_pointer_width = "64") { 8 } else { 6 };
                let mut did: SP_DEVINFO_DATA = std::mem::zeroed();
                did.cbSize = std::mem::size_of::<SP_DEVINFO_DATA>() as u32;
                let mut required: u32 = 0;
                if SetupDiGetDeviceInterfaceDetailW(
                    dev_info,
                    &ifd,
                    detail,
                    (raw.len() * 8) as u32,
                    &mut required,
                    &mut did,
                ) == 0
                {
                    continue;
                }
                let path_ptr = std::ptr::addr_of!((*detail).DevicePath) as *const u16;
                let mut len = 0usize;
                while len < 1024 && *path_ptr.add(len) != 0 {
                    len += 1;
                }
                let path = String::from_utf16_lossy(std::slice::from_raw_parts(path_ptr, len));
                let low = path.to_ascii_lowercase();
                if !low.contains(&format!("vid_{vid:04x}")) || !low.contains(&format!("pid_{pid:04x}")) {
                    continue;
                }
                let Some(h) = open_path(&path) else { continue };
                let mut attr: HIDD_ATTRIBUTES = std::mem::zeroed();
                attr.Size = std::mem::size_of::<HIDD_ATTRIBUTES>() as u32;
                if HidD_GetAttributes(h.0, &mut attr) == 0
                    || attr.VendorID != vid
                    || attr.ProductID != pid
                {
                    continue;
                }
                if feature_length(&h) != 9 {
                    continue;
                }
                if low.contains("mi_03") {
                    best = Some(path);
                    break;
                }
                if best.is_none() {
                    best = Some(path);
                }
            }
            SetupDiDestroyDeviceInfoList(dev_info);
            best
        }
    }

    pub fn set_feature(h: &HidHandle, buf: &mut [u8; 9]) -> bool {
        checksum(buf);
        unsafe { HidD_SetFeature(h.0, buf.as_ptr() as *const c_void, 9) != 0 }
    }

    pub fn get_feature(h: &HidHandle, buf: &mut [u8; 9]) -> bool {
        unsafe { HidD_GetFeature(h.0, buf.as_mut_ptr() as *mut c_void, 9) != 0 }
    }
}

#[cfg(not(windows))]
mod hid {
    pub struct HidHandle(pub isize);
    pub fn find_device(_vid: u16, _pid: u16) -> Option<String> { None }
    pub fn set_feature(_h: &HidHandle, _buf: &mut [u8; 9]) -> bool { false }
    pub fn get_feature(_h: &HidHandle, _buf: &mut [u8; 9]) -> bool { false }
}

struct HidDevice {
    vid: u16,
    pid: u16,
    handle: Option<hid::HidHandle>,
    path: String,
    last_error: String,
}

impl HidDevice {
    fn new(vid: u16, pid: u16) -> Self {
        Self { vid, pid, handle: None, path: String::new(), last_error: String::new() }
    }

    fn open(&mut self) {
        self.handle = None;
        self.path.clear();
        match hid::find_device(self.vid, self.pid) {
            Some(path) => {
                let w: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
                use windows_sys::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE};
                use windows_sys::Win32::Storage::FileSystem::{
                    CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
                };
                let h = unsafe {
                    CreateFileW(
                        w.as_ptr(),
                        GENERIC_READ | GENERIC_WRITE,
                        FILE_SHARE_READ | FILE_SHARE_WRITE,
                        std::ptr::null(),
                        OPEN_EXISTING,
                        0,
                        std::ptr::null_mut(),
                    )
                };
                if h.is_null() || h == (-1isize) as _ {
                    self.last_error = "hid_open_failed".to_string();
                    return;
                }
                self.handle = Some(hid::HidHandle(h));
                self.path = path;
            }
            None => {
                self.last_error = "hid_not_found".to_string();
            }
        }
    }

    fn is_available(&self) -> bool {
        hid::find_device(self.vid, self.pid).is_some()
    }

    fn send(&mut self, mut buf: [u8; 9]) -> bool {
        if self.handle.is_none() {
            self.open();
        }
        let Some(h) = self.handle.as_ref() else { return false };
        if !hid::set_feature(h, &mut buf) {
            self.last_error = "hid_set_feature_failed".to_string();
            self.handle = None;
            return false;
        }
        true
    }

    fn query(&mut self, mut request: [u8; 9]) -> Option<[u8; 9]> {
        if self.handle.is_none() {
            self.open();
        }
        let h = self.handle.as_ref()?;
        if !hid::set_feature(h, &mut request) {
            return None;
        }
        let mut resp = [0u8; 9];
        if !hid::get_feature(h, &mut resp) {
            return None;
        }
        Some(resp)
    }
}

pub struct KeyboardRgb {
    dev: HidDevice,
}

impl KeyboardRgb {
    pub fn new() -> Self {
        Self { dev: HidDevice::new(KB_VID, KB_PID) }
    }
    pub fn is_available(&self) -> bool {
        self.dev.is_available()
    }
    pub fn last_error(&self) -> &str {
        &self.dev.last_error
    }
    pub fn set_effect(&mut self, effect: i32, speed: i32, brightness: i32, color: i32, direction: i32) -> bool {
        let mut buf = [0u8; 9];
        buf[1] = 8;
        buf[2] = 0;
        buf[3] = Settings::clamp(effect, 1, 9) as u8;
        buf[4] = kb_speed_to_byte(speed);
        buf[5] = (Settings::clamp(brightness, 0, 100) / 2) as u8;
        buf[6] = Settings::clamp(color, 1, 8) as u8;
        buf[7] = Settings::clamp(direction, 1, 4) as u8;
        self.dev.send(buf)
    }
    fn set_zone(&mut self, zone: u8, r: i32, g: i32, b: i32, brightness: u8) -> bool {
        let mut buf = [0u8; 9];
        buf[1] = 8;
        buf[2] = zone;
        buf[3] = Settings::clamp(r, 0, 255) as u8;
        buf[4] = Settings::clamp(g, 0, 255) as u8;
        buf[5] = Settings::clamp(b, 0, 255) as u8;
        buf[6] = brightness.min(50);
        self.dev.send(buf)
    }
    pub fn set_zones(&mut self, left: (i32, i32, i32), center: (i32, i32, i32), right: (i32, i32, i32), brightness: i32) -> bool {
        let b = (Settings::clamp(brightness, 0, 100) / 2) as u8;
        let a = self.set_zone(3, left.0, left.1, left.2, b);
        let c = self.set_zone(4, center.0, center.1, center.2, b);
        let d = self.set_zone(5, right.0, right.1, right.2, b);
        a && c && d
    }
    pub fn read_effect(&mut self) -> Option<(i32, i32, i32, i32, i32)> {
        let mut req = [0u8; 9];
        req[1] = 136;
        req[2] = 2;
        let resp = self.dev.query(req)?;
        if resp[1] != 0x88 {
            return None;
        }
        let e = resp[3] as i32;
        if !(1..=9).contains(&e) {
            return None;
        }
        let brightness = Settings::clamp(resp[5] as i32 * 2, 0, 100);
        let speed = Settings::clamp((11 - resp[4] as i32) * 10, 0, 100);
        let color = if (1..=8).contains(&resp[6]) { resp[6] as i32 } else { 7 };
        let direction = if (1..=4).contains(&resp[7]) { resp[7] as i32 } else { 1 };
        Some((e, speed, brightness, color, direction))
    }
    /// Explicitly switch the keyboard backlight off (Static, brightness 0).
    pub fn set_off(&mut self) -> bool {
        self.set_effect(KB_EFFECT_STATIC, 50, 0, 0, 1)
    }
    /// Apply settings; when keyboard lighting is disabled, explicitly turn it off.
    pub fn apply_from_settings(&mut self, s: &Settings) -> bool {
        match keyboard_plan(s) {
            KbPlan::Off => self.set_off(),
            KbPlan::Effect { effect, speed, brightness, color, direction } => {
                self.set_effect(effect, speed, brightness, color, direction)
            }
            KbPlan::Zones { left, center, right, brightness, speed, effect_brightness, direction } => {
                if !self.set_zones(left, center, right, brightness) {
                    return false;
                }
                self.set_effect(KB_EFFECT_CUSTOM, speed, effect_brightness, 7, direction)
            }
        }
    }
}

/// Pure description of what applying keyboard settings must send to the device.
/// Kept separate from the HID layer so it can be unit-tested without hardware.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KbPlan {
    Off,
    Effect { effect: i32, speed: i32, brightness: i32, color: i32, direction: i32 },
    Zones {
        left: (i32, i32, i32),
        center: (i32, i32, i32),
        right: (i32, i32, i32),
        brightness: i32,
        speed: i32,
        effect_brightness: i32,
        direction: i32,
    },
}

pub fn keyboard_plan(s: &Settings) -> KbPlan {
    if !s.keyboard_rgb_enabled {
        return KbPlan::Off;
    }
    if s.rgb_effect == KB_EFFECT_CUSTOM {
        return KbPlan::Zones {
            left: (s.zone_left_r, s.zone_left_g, s.zone_left_b),
            center: (s.zone_center_r, s.zone_center_g, s.zone_center_b),
            right: (s.zone_right_r, s.zone_right_g, s.zone_right_b),
            brightness: s.zone_brightness,
            speed: s.rgb_speed,
            effect_brightness: s.rgb_brightness,
            direction: s.rgb_direction,
        };
    }
    KbPlan::Effect {
        effect: s.rgb_effect,
        speed: s.rgb_speed,
        brightness: s.rgb_brightness,
        color: s.rgb_color,
        direction: s.rgb_direction,
    }
}

pub struct LightBarRgb {
    dev: HidDevice,
}

impl LightBarRgb {
    pub fn new() -> Self {
        Self { dev: HidDevice::new(KB_VID, BAR_PID) }
    }
    pub fn is_available(&self) -> bool {
        self.dev.is_available()
    }
    pub fn last_error(&self) -> &str {
        &self.dev.last_error
    }
    pub fn set_effect(&mut self, effect: i32, speed: i32, brightness: i32, color: i32, direction: i32) -> bool {
        let mut buf = [0u8; 9];
        buf[1] = 8;
        buf[2] = 0;
        buf[3] = Settings::clamp(effect, 1, 67) as u8;
        buf[4] = bar_speed_to_byte(speed);
        buf[5] = (Settings::clamp(brightness, 0, 100) / 2) as u8;
        buf[6] = Settings::clamp(color, 1, 8) as u8;
        buf[7] = Settings::clamp(direction, 1, 4) as u8;
        self.dev.send(buf)
    }
    pub fn set_custom_color(&mut self, r: i32, g: i32, b: i32) -> bool {
        let mut buf = [0u8; 9];
        buf[1] = 20;
        buf[2] = 0;
        buf[3] = Settings::clamp(r, 0, 255) as u8;
        buf[4] = Settings::clamp(g, 0, 255) as u8;
        buf[5] = Settings::clamp(b, 0, 255) as u8;
        self.dev.send(buf)
    }
    pub fn read_effect(&mut self) -> Option<(i32, i32, i32, i32, i32)> {
        let mut req = [0u8; 9];
        req[1] = 136;
        req[2] = 0;
        let resp = self.dev.query(req)?;
        if resp[1] != 0x88 {
            return None;
        }
        let e = resp[3] as i32;
        if !(1..=67).contains(&e) {
            return None;
        }
        let brightness = Settings::clamp(resp[5] as i32 * 2, 0, 100);
        let speed = Settings::clamp((10 - resp[4] as i32) * 10, 0, 100);
        let color = if (1..=8).contains(&resp[6]) { resp[6] as i32 } else { 7 };
        let direction = if (1..=4).contains(&resp[7]) { resp[7] as i32 } else { 1 };
        Some((e, speed, brightness, color, direction))
    }
    /// Explicitly switch the light bar off: Static at brightness 0 + black custom colour.
    pub fn set_off(&mut self) -> bool {
        let a = self.set_effect(BAR_EFFECT_STATIC, 50, 0, 7, 1);
        let b = self.set_custom_color(0, 0, 0);
        a || b
    }
    /// Apply settings; when the light bar is disabled, explicitly turn it off.
    pub fn apply_from_settings(&mut self, s: &Settings) -> bool {
        match light_bar_plan(s) {
            BarPlan::Off => self.set_off(),
            BarPlan::Effect { effect, speed, brightness, color } => {
                self.set_effect(effect, speed, brightness, color, 1)
            }
            BarPlan::Custom { r, g, b, speed, brightness } => {
                if !self.set_custom_color(r, g, b) {
                    return false;
                }
                self.set_effect(BAR_EFFECT_CUSTOM, speed, brightness, 7, 1)
            }
        }
    }
}

/// Pure description of what applying light-bar settings must send to the device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarPlan {
    Off,
    Effect { effect: i32, speed: i32, brightness: i32, color: i32 },
    Custom { r: i32, g: i32, b: i32, speed: i32, brightness: i32 },
}

pub fn light_bar_plan(s: &Settings) -> BarPlan {
    if !s.light_bar_enabled {
        return BarPlan::Off;
    }
    if s.light_bar_effect == BAR_EFFECT_CUSTOM {
        return BarPlan::Custom {
            r: s.light_bar_custom_r,
            g: s.light_bar_custom_g,
            b: s.light_bar_custom_b,
            speed: s.light_bar_speed,
            brightness: s.light_bar_brightness,
        };
    }
    BarPlan::Effect {
        effect: s.light_bar_effect,
        speed: s.light_bar_speed,
        brightness: s.light_bar_brightness,
        color: s.light_bar_color,
    }
}

/// Shared RGB controller used by the app and background threads.
pub struct RgbManager {
    pub keyboard: Mutex<KeyboardRgb>,
    pub light_bar: Mutex<LightBarRgb>,
}

impl RgbManager {
    pub fn new() -> Self {
        Self { keyboard: Mutex::new(KeyboardRgb::new()), light_bar: Mutex::new(LightBarRgb::new()) }
    }
    pub fn keyboard_available(&self) -> bool {
        self.keyboard.lock().map(|k| k.is_available()).unwrap_or(false)
    }
    pub fn light_bar_available(&self) -> bool {
        self.light_bar.lock().map(|b| b.is_available()).unwrap_or(false)
    }
    pub fn apply_keyboard(&self, s: &Settings) -> Result<(), String> {
        let mut kb = self.keyboard.lock().map_err(|_| "rgb lock poisoned".to_string())?;
        if kb.apply_from_settings(s) {
            Ok(())
        } else {
            Err(kb.last_error().to_string())
        }
    }
    pub fn apply_light_bar(&self, s: &Settings) -> Result<(), String> {
        let mut bar = self.light_bar.lock().map_err(|_| "rgb lock poisoned".to_string())?;
        if bar.apply_from_settings(s) {
            Ok(())
        } else {
            Err(bar.last_error().to_string())
        }
    }
    pub fn off_keyboard(&self) -> Result<(), String> {
        let mut kb = self.keyboard.lock().map_err(|_| "rgb lock poisoned".to_string())?;
        if kb.set_off() { Ok(()) } else { Err(kb.last_error().to_string()) }
    }
    pub fn off_light_bar(&self) -> Result<(), String> {
        let mut bar = self.light_bar.lock().map_err(|_| "rgb lock poisoned".to_string())?;
        if bar.set_off() { Ok(()) } else { Err(bar.last_error().to_string()) }
    }
    pub fn off_all(&self) -> (Result<(), String>, Result<(), String>) {
        (self.off_keyboard(), self.off_light_bar())
    }
}

pub fn kb_effect_name_key(effect: i32) -> &'static str {
    match effect {
        1 => "effect_static",
        2 => "effect_breathing",
        3 => "effect_wave",
        4 => "effect_neon",
        5 => "effect_sunset",
        6 => "effect_sunset_b",
        7 => "effect_sunset_n",
        9 => "effect_custom",
        _ => "unknown",
    }
}

pub fn bar_effect_name_key(effect: i32) -> &'static str {
    match effect {
        1 => "effect_static",
        2 => "effect_breathing",
        3 => "effect_wave",
        5 => "bar_marquee",
        6 => "bar_ripple",
        8 => "effect_neon",
        9 => "bar_rainbow",
        13 => "bar_rotate",
        51 => "bar_custom",
        _ => "unknown",
    }
}

pub fn color_name_key(color: i32) -> &'static str {
    match color {
        1 => "color_red",
        2 => "color_green",
        3 => "color_yellow",
        4 => "color_blue",
        5 => "color_orange",
        6 => "color_purple",
        7 => "color_white",
        8 => "color_random",
        _ => "unknown",
    }
}

pub fn color_value(color: i32) -> (u8, u8, u8) {
    match color {
        1 => (255, 60, 60),
        2 => (60, 220, 100),
        3 => (255, 210, 60),
        4 => (70, 140, 255),
        5 => (255, 140, 40),
        6 => (180, 90, 255),
        7 => (240, 240, 240),
        8 => (120, 200, 220),
        _ => (128, 128, 128),
    }
}

pub fn direction_name_key(direction: i32) -> &'static str {
    match direction {
        1 => "dir_ltr",
        2 => "dir_rtl",
        3 => "dir_ttb",
        4 => "dir_btt",
        _ => "unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checksum_matches_protocol() {
        let mut buf = [0u8; 9];
        buf[1] = 8;
        buf[2] = 0;
        buf[3] = 1;
        buf[4] = 6;
        buf[5] = 30;
        buf[6] = 7;
        buf[7] = 1;
        checksum(&mut buf);
        let sum: u32 = buf[1..=8].iter().map(|b| *b as u32).sum();
        assert_eq!(sum & 0xFF, 0xFF);
    }

    #[test]
    fn speed_encoding() {
        assert_eq!(kb_speed_to_byte(0), 11);
        assert_eq!(kb_speed_to_byte(100), 1);
        assert_eq!(kb_speed_to_byte(50), 6);
        assert_eq!(bar_speed_to_byte(0), 10);
        assert_eq!(bar_speed_to_byte(100), 1);
        assert_eq!(bar_speed_to_byte(50), 5);
    }

    #[test]
    fn effect_lists_are_stable() {
        assert_eq!(KB_EFFECTS.len(), 8);
        assert_eq!(BAR_EFFECTS.len(), 9);
        for e in KB_EFFECTS {
            assert_ne!(kb_effect_name_key(e), "unknown");
        }
        for e in BAR_EFFECTS {
            assert_ne!(bar_effect_name_key(e), "unknown");
        }
        for c in PALETTE {
            assert_ne!(color_name_key(c), "unknown");
        }
        for d in 1..=4 {
            assert_ne!(direction_name_key(d), "unknown");
        }
    }

    #[test]
    fn disabled_lighting_is_explicitly_off() {
        // Pure planning check (never touches real HID hardware): disabled
        // keyboard/bar must map to the explicit Off command, unlike V0.3's
        // ApplyFromSettings which silently returned success without a write.
        let mut s = Settings::default();
        s.keyboard_rgb_enabled = false;
        s.light_bar_enabled = false;
        assert_eq!(keyboard_plan(&s), KbPlan::Off);
        assert_eq!(light_bar_plan(&s), BarPlan::Off);

        s.keyboard_rgb_enabled = true;
        s.rgb_effect = KB_EFFECT_BREATHING;
        s.rgb_brightness = 40;
        assert_eq!(
            keyboard_plan(&s),
            KbPlan::Effect { effect: 2, speed: s.rgb_speed, brightness: 40, color: s.rgb_color, direction: s.rgb_direction }
        );
        s.rgb_effect = KB_EFFECT_CUSTOM;
        assert!(matches!(keyboard_plan(&s), KbPlan::Zones { .. }));

        s.light_bar_enabled = true;
        s.light_bar_effect = BAR_EFFECT_WAVE;
        assert!(matches!(light_bar_plan(&s), BarPlan::Effect { effect: 3, .. }));
        s.light_bar_effect = BAR_EFFECT_CUSTOM;
        assert!(matches!(light_bar_plan(&s), BarPlan::Custom { .. }));
    }
}
