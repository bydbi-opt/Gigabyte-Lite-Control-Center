//! Embedded-controller hardware manager: polling, fan presets, independent
//! CPU/GPU curves, GPU temperature fallback, charge limit and MUX.
//! Direct port of V0.3 `Hardware.cs` / `GpuTemperature.cs`, using thread-based
//! timers instead of WinForms timers and events.

use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::log;
use crate::model;
use crate::wmi_gb::GbWmi;

pub const DUTY_PERCENTS: [i32; 16] = [25, 30, 35, 40, 45, 50, 55, 60, 65, 70, 75, 80, 85, 90, 95, 100];
pub const DUTY_VALUES: [i32; 16] = [57, 68, 80, 91, 103, 114, 125, 137, 148, 160, 171, 183, 194, 206, 217, 229];

pub fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// Initializes COM in the multithreaded apartment on the calling thread.
/// Every worker that touches the shared WMI connection must join the MTA
/// before using it.
pub(crate) fn init_com_mta() {
    #[cfg(windows)]
    unsafe {
        windows_sys::Win32::System::Com::CoInitializeEx(
            std::ptr::null(),
            windows_sys::Win32::System::Com::COINIT_MULTITHREADED as u32,
        );
    }
}

/// Runs `f` on a dedicated multithreaded-apartment worker thread and waits for
/// its result.
///
/// The shared controller connection belongs to the MTA, while the UI thread is
/// a single-threaded apartment (winit calls `OleInitialize`). Calling an MTA
/// interface pointer from the UI thread fails with `RPC_E_WRONG_THREAD`
/// (0x8001010E), so every `HardwareManager` entry point reachable from the UI
/// that touches the controller hops to an MTA worker first.
pub(crate) fn run_on_mta<T: Send + 'static>(name: &str, f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    let handle = std::thread::Builder::new()
        .name(name.to_string())
        .spawn(move || {
            init_com_mta();
            f()
        })
        .map_err(|e| format!("Failed to start the hardware worker thread: {e}"))?;
    handle.join().map_err(|_| "The hardware worker thread panicked.".to_string())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FanPreset {
    Normal = 0,
    Quiet = 1,
    Gaming = 2,
    Turbo = 3,
    Fixed = 4,
    Curve = 5,
}

impl FanPreset {
    pub fn from_i32(v: i32) -> FanPreset {
        match v {
            1 => FanPreset::Quiet,
            2 => FanPreset::Gaming,
            3 => FanPreset::Turbo,
            4 => FanPreset::Fixed,
            5 => FanPreset::Curve,
            _ => FanPreset::Normal,
        }
    }
    pub fn name_key(self) -> &'static str {
        match self {
            FanPreset::Normal => "preset_normal",
            FanPreset::Quiet => "quiet",
            FanPreset::Gaming => "gaming",
            FanPreset::Turbo => "turbo",
            FanPreset::Fixed => "fan_fixed",
            FanPreset::Curve => "fan_curve",
        }
    }
}

pub fn is_valid_temperature(temp: i32) -> bool {
    temp > 0 && temp <= 125
}

pub fn decode_rpm(raw: i32) -> i32 {
    if raw <= 0 {
        return 0;
    }
    let v = (raw & 0xFFFF) as u16;
    (v & 0xFF) as i32 * 256 + ((v >> 8) & 0xFF) as i32
}

pub fn tach_channels_swapped() -> bool {
    model::current().map(|m| m.code.eq_ignore_ascii_case("X5LBVF")).unwrap_or(false)
}

#[derive(Debug, Clone)]
pub struct Snapshot {
    pub hardware_ok: bool,
    pub time_ms: u64,
    pub cpu_temp: i32,
    pub gpu_temp: i32,
    pub fan1_raw: i32,
    pub fan2_raw: i32,
    pub fan3_raw: i32,
    pub fan4_raw: i32,
    pub cpu_duty: i32,
    pub gpu_duty: i32,
    pub fan3_duty: i32,
    pub fan4_duty: i32,
    pub auto_fan: bool,
    pub fixed_fan: bool,
    pub step_fan: bool,
    pub quiet_mode: bool,
    pub fixed_speed: i32,
    pub charge_policy: i32,
    pub charge_stop: i32,
    pub mux: i32,
    pub battery_health: i32,
    pub battery_cycles: i32,
    pub battery_percent: i32,
    pub ac_online: bool,
}

impl Default for Snapshot {
    fn default() -> Self {
        Self {
            hardware_ok: false,
            time_ms: 0,
            cpu_temp: -1,
            gpu_temp: -1,
            fan1_raw: 0,
            fan2_raw: 0,
            fan3_raw: 0,
            fan4_raw: 0,
            cpu_duty: 0,
            gpu_duty: 0,
            fan3_duty: 0,
            fan4_duty: 0,
            auto_fan: false,
            fixed_fan: false,
            step_fan: false,
            quiet_mode: false,
            fixed_speed: 0,
            charge_policy: 0,
            charge_stop: 0,
            mux: 0,
            battery_health: 0,
            battery_cycles: 0,
            battery_percent: 0,
            ac_online: false,
        }
    }
}

impl Snapshot {
    pub fn new_ok() -> Self {
        Self { hardware_ok: true, time_ms: now_ms(), ..Default::default() }
    }
    pub fn fan1_rpm(&self) -> i32 { decode_rpm(self.fan1_raw) }
    pub fn fan2_rpm(&self) -> i32 { decode_rpm(self.fan2_raw) }
    pub fn fan3_rpm(&self) -> i32 { decode_rpm(self.fan3_raw) }
    pub fn fan4_rpm(&self) -> i32 { decode_rpm(self.fan4_raw) }
    pub fn cpu_fan_rpm(&self) -> i32 {
        if tach_channels_swapped() { self.fan2_rpm() } else { self.fan1_rpm() }
    }
    pub fn gpu_fan_rpm(&self) -> i32 {
        if tach_channels_swapped() { self.fan1_rpm() } else { self.fan2_rpm() }
    }
    pub fn detect_preset(&self) -> FanPreset {
        if self.fixed_fan && self.step_fan {
            if self.fixed_speed >= 225 { FanPreset::Turbo } else { FanPreset::Fixed }
        } else if self.step_fan {
            FanPreset::Curve
        } else if self.auto_fan {
            FanPreset::Gaming
        } else if self.quiet_mode {
            FanPreset::Quiet
        } else {
            FanPreset::Normal
        }
    }
    pub fn charge_limit(&self) -> i32 {
        if self.charge_policy == 0 && self.charge_stop >= 100 {
            return 100;
        }
        if self.charge_stop <= 60 {
            60
        } else if self.charge_stop <= 80 {
            80
        } else {
            100
        }
    }
}

#[derive(Debug, Clone)]
pub struct IndependentFanStatus {
    pub active: bool,
    pub updated_ms: u64,
    pub cpu_temp: i32,
    pub gpu_temp: i32,
    pub cpu_percent: i32,
    pub gpu_percent: i32,
    pub cpu_duty: i32,
    pub gpu_duty: i32,
    pub cpu_actual_duty: i32,
    pub gpu_actual_duty: i32,
    pub extra_duty: i32,
    pub cpu_rpm: i32,
    pub gpu_rpm: i32,
    pub extra_fans: bool,
    pub blocked: bool,
    pub error: String,
}

impl Default for IndependentFanStatus {
    fn default() -> Self {
        Self {
            active: false,
            updated_ms: 0,
            cpu_temp: -1,
            gpu_temp: -1,
            cpu_percent: 0,
            gpu_percent: 0,
            cpu_duty: 0,
            gpu_duty: 0,
            cpu_actual_duty: 0,
            gpu_actual_duty: 0,
            extra_duty: 0,
            cpu_rpm: 0,
            gpu_rpm: 0,
            extra_fans: false,
            blocked: false,
            error: String::new(),
        }
    }
}

// ---------------------------------------------------------------------------
// Duty conversion and curve maths
// ---------------------------------------------------------------------------

pub fn percent_to_duty_f(percent: f64) -> i32 {
    if percent <= DUTY_PERCENTS[0] as f64 {
        return DUTY_VALUES[0];
    }
    let last = DUTY_PERCENTS.len() - 1;
    if percent >= DUTY_PERCENTS[last] as f64 {
        return DUTY_VALUES[last];
    }
    for i in 0..last {
        if percent <= DUTY_PERCENTS[i + 1] as f64 {
            let t = ((percent - DUTY_PERCENTS[i] as f64)
                / (DUTY_PERCENTS[i + 1] - DUTY_PERCENTS[i]) as f64)
                .clamp(0.0, 1.0);
            let v = DUTY_VALUES[i] as f64 + t * (DUTY_VALUES[i + 1] - DUTY_VALUES[i]) as f64;
            return v.round_ties_even() as i32;
        }
    }
    DUTY_VALUES[last]
}

pub fn percent_to_duty(percent: i32) -> i32 {
    percent_to_duty_f(percent as f64)
}

pub fn duty_to_percent(duty: i32) -> i32 {
    let last = DUTY_VALUES.len() - 1;
    if duty <= DUTY_VALUES[0] {
        return DUTY_PERCENTS[0];
    }
    if duty >= DUTY_VALUES[last] {
        return DUTY_PERCENTS[last];
    }
    for i in 0..last {
        if duty >= DUTY_VALUES[i] && duty <= DUTY_VALUES[i + 1] {
            let t = (duty - DUTY_VALUES[i]) as f64 / (DUTY_VALUES[i + 1] - DUTY_VALUES[i]) as f64;
            let v = DUTY_PERCENTS[i] as f64 + t * (DUTY_PERCENTS[i + 1] - DUTY_PERCENTS[i]) as f64;
            return v.round_ties_even() as i32;
        }
    }
    DUTY_PERCENTS[0]
}

pub fn validate_curve(temps: &[i32], duties: &[i32]) -> Result<(), String> {
    for i in 0..15 {
        if i > 0 && temps[i] < temps[i - 1] {
            return Err("Curve temperatures must increase.".to_string());
        }
        if i > 0 && duties[i] < duties[i - 1] {
            return Err("Fan speed must not decrease as temperature rises.".to_string());
        }
        if !(25..=100).contains(&duties[i]) {
            return Err("Fan speed must be between 25% and 100%.".to_string());
        }
    }
    Ok(())
}

pub fn validate_independent_curve(temps: &[i32], duties: &[i32]) -> Result<(), String> {
    if temps.len() != 15 || duties.len() != 15 {
        return Err("The curve must contain 15 points.".to_string());
    }
    validate_curve(temps, duties)?;
    for &t in temps {
        if !(30..=100).contains(&t) {
            return Err("Curve temperatures must be between 30 and 100 °C.".to_string());
        }
    }
    Ok(())
}

/// Linear interpolation at `temp`; returns a raw EC duty value.
pub fn curve_duty_at(temp: i32, temps: &[i32], duties: &[i32]) -> i32 {
    if temps.len() != 15 || duties.len() != 15 {
        return DUTY_VALUES[DUTY_VALUES.len() - 1];
    }
    if temp <= temps[0] {
        return percent_to_duty(duties[0]);
    }
    for i in 0..14 {
        if temp <= temps[i + 1] {
            let t0 = temps[i];
            let t1 = temps[i + 1];
            if t1 <= t0 {
                return percent_to_duty(duties[i + 1]);
            }
            let k = (temp - t0) as f64 / (t1 - t0) as f64;
            let percent = duties[i] as f64 + (duties[i + 1] - duties[i]) as f64 * k;
            return percent_to_duty_f(percent);
        }
    }
    percent_to_duty(duties[14])
}

// ---------------------------------------------------------------------------
// GPU temperature: EC sensor with 2-failure reconnect + NVIDIA NVML fallback
// ---------------------------------------------------------------------------

#[cfg(windows)]
mod nvml {
    use std::ffi::c_void;
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant};

    type NvmlInit = unsafe extern "C" fn() -> i32;
    type NvmlShutdown = unsafe extern "C" fn() -> i32;
    type NvmlGetCount = unsafe extern "C" fn(*mut u32) -> i32;
    type NvmlGetHandle = unsafe extern "C" fn(u32, *mut *mut c_void) -> i32;
    type NvmlGetTemp = unsafe extern "C" fn(*mut c_void, i32, *mut u32) -> i32;

    struct Api {
        init: NvmlInit,
        shutdown: NvmlShutdown,
        get_count: NvmlGetCount,
        get_handle: NvmlGetHandle,
        get_temp: NvmlGetTemp,
    }
    unsafe impl Send for Api {}
    unsafe impl Sync for Api {}

    static API: OnceLock<Option<Api>> = OnceLock::new();

    fn api() -> Option<&'static Api> {
        API.get_or_init(|| unsafe {
            let module = windows_sys::Win32::System::LibraryLoader::LoadLibraryW(windows_sys::w!("nvml.dll"));
            if module.is_null() {
                return None;
            }
            let p = |name: &[u8]| windows_sys::Win32::System::LibraryLoader::GetProcAddress(module, name.as_ptr());
            let init = p(b"nvmlInit_v2\0")?;
            let shutdown = p(b"nvmlShutdown\0")?;
            let get_count = p(b"nvmlDeviceGetCount_v2\0")?;
            let get_handle = p(b"nvmlDeviceGetHandleByIndex_v2\0")?;
            let get_temp = p(b"nvmlDeviceGetTemperature\0")?;
            Some(Api {
                init: std::mem::transmute::<unsafe extern "system" fn() -> isize, NvmlInit>(init),
                shutdown: std::mem::transmute::<unsafe extern "system" fn() -> isize, NvmlShutdown>(shutdown),
                get_count: std::mem::transmute::<unsafe extern "system" fn() -> isize, NvmlGetCount>(get_count),
                get_handle: std::mem::transmute::<unsafe extern "system" fn() -> isize, NvmlGetHandle>(get_handle),
                get_temp: std::mem::transmute::<unsafe extern "system" fn() -> isize, NvmlGetTemp>(get_temp),
            })
        })
        .as_ref()
    }

    struct State {
        initialized: bool,
        device: usize,
        next_init: Option<Instant>,
    }
    static STATE: OnceLock<Mutex<State>> = OnceLock::new();
    fn state() -> &'static Mutex<State> {
        STATE.get_or_init(|| Mutex::new(State { initialized: false, device: 0, next_init: None }))
    }

    fn ensure_init(st: &mut State) -> bool {
        if st.initialized {
            return true;
        }
        if let Some(t) = st.next_init {
            if Instant::now() < t {
                return false;
            }
        }
        let Some(a) = api() else {
            st.next_init = Some(Instant::now() + Duration::from_secs(30));
            return false;
        };
        let rc = unsafe { (a.init)() };
        if rc != 0 {
            st.next_init = Some(Instant::now() + Duration::from_secs(30));
            return false;
        }
        st.initialized = true;
        true
    }

    fn reset_all(st: &mut State) {
        if st.initialized {
            if let Some(a) = api() {
                unsafe { let _ = (a.shutdown)(); }
            }
        }
        st.initialized = false;
        st.device = 0;
    }

    fn read_device(a: &Api, handle: *mut c_void) -> Option<i32> {
        let mut raw: u32 = 0;
        // NVML_TEMPERATURE_GPU = 0
        let rc = unsafe { (a.get_temp)(handle, 0, &mut raw as *mut u32) };
        if rc != 0 {
            return None;
        }
        let t = raw as i32;
        if crate::hardware::is_valid_temperature(t) { Some(t) } else { None }
    }

    fn try_read_once(st: &mut State) -> Option<i32> {
        let a = api()?;
        if st.device != 0 {
            return read_device(a, st.device as *mut c_void);
        }
        let mut count: u32 = 0;
        if unsafe { (a.get_count)(&mut count as *mut u32) } != 0 || count == 0 {
            return None;
        }
        for i in 0..count {
            let mut handle: *mut c_void = std::ptr::null_mut();
            if unsafe { (a.get_handle)(i, &mut handle as *mut *mut c_void) } != 0 || handle.is_null() {
                continue;
            }
            if let Some(t) = read_device(a, handle) {
                st.device = handle as usize;
                return Some(t);
            }
        }
        None
    }

    pub fn try_temperature() -> Option<i32> {
        let mut st = state().lock().ok()?;
        for attempt in 0..2 {
            if !ensure_init(&mut st) {
                return None;
            }
            if let Some(t) = try_read_once(&mut st) {
                return Some(t);
            }
            reset_all(&mut st);
            if attempt == 0 {
                // First failure in a cycle: retry immediately once (driver may have restarted).
                st.next_init = None;
            }
        }
        st.next_init = Some(Instant::now() + Duration::from_secs(30));
        None
    }

    pub fn shutdown() {
        if let Some(lock) = STATE.get() {
            if let Ok(mut st) = lock.lock() {
                reset_all(&mut st);
                st.next_init = None;
            }
        }
    }
}

#[cfg(not(windows))]
mod nvml {
    pub fn try_temperature() -> Option<i32> { None }
    pub fn shutdown() {}
}

const RECONNECT_AFTER_FAILURES: u32 = 2;
const RECONNECT_COOLDOWN: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GpuSource {
    Unknown,
    Ec,
    Nvml,
    None,
}

struct GpuTempReader {
    primary_failures: u32,
    last_reconnect: Option<Instant>,
    last_source: GpuSource,
}

impl GpuTempReader {
    fn new() -> Self {
        Self { primary_failures: 0, last_reconnect: None, last_source: GpuSource::Unknown }
    }
}

fn read_gpu_temp(wmi: &mut GbWmi, reader: &mut GpuTempReader, allow_reconnect: bool) -> Option<i32> {
    let mut raw = 0;
    let mut primary_read = wmi.try_get_int_quiet("getGpuTemp1", &mut raw);
    let mut primary_ok = primary_read && is_valid_temperature(raw);

    if !primary_ok {
        reader.primary_failures = reader.primary_failures.saturating_add(1);
        // The poll path (allow_reconnect=true) reconnects after two failures
        // with a 15 s cooldown. The independent loop never reconnects.
        let cooldown_ok = reader
            .last_reconnect
            .map(|t| t.elapsed() >= RECONNECT_COOLDOWN)
            .unwrap_or(true);
        if allow_reconnect && reader.primary_failures >= RECONNECT_AFTER_FAILURES && cooldown_ok {
            reader.last_reconnect = Some(Instant::now());
            if wmi.try_connect().is_ok() {
                let mut retry = 0;
                if wmi.try_get_int_quiet("getGpuTemp1", &mut retry) && is_valid_temperature(retry) {
                    raw = retry;
                    primary_read = true;
                    primary_ok = true;
                }
            }
        }
    }

    if primary_ok {
        reader.primary_failures = 0;
        note_gpu_source(reader, GpuSource::Ec, primary_read, raw, -1);
        return Some(raw);
    }

    if let Some(fallback) = nvml::try_temperature() {
        if is_valid_temperature(fallback) {
            note_gpu_source(reader, GpuSource::Nvml, primary_read, raw, fallback);
            return Some(fallback);
        }
    }
    note_gpu_source(reader, GpuSource::None, primary_read, raw, -1);
    None
}

fn note_gpu_source(reader: &mut GpuTempReader, source: GpuSource, primary_read: bool, raw: i32, fallback: i32) {
    if source == reader.last_source {
        return;
    }
    let previous = reader.last_source;
    reader.last_source = source;
    let primary_text = if primary_read { raw.to_string() } else { "read error".to_string() };
    match source {
        GpuSource::Nvml => {
            if previous == GpuSource::Ec || previous == GpuSource::Unknown {
                log::write(&format!(
                    "GPU temperature: getGpuTemp1 {}; using NVIDIA NVML fallback ({} °C).",
                    if primary_read { format!("returned {primary_text}") } else { primary_text },
                    fallback
                ));
            } else {
                log::write(&format!("GPU temperature: using NVIDIA NVML fallback ({fallback} °C)."));
            }
        }
        GpuSource::Ec => {
            if previous != GpuSource::Unknown {
                log::write(&format!("GPU temperature: EC sensor recovered ({raw} °C)."));
            }
        }
        GpuSource::None => {
            log::write(&format!(
                "GPU temperature: getGpuTemp1 {} and NVIDIA fallback is unavailable; GPU fan runs at 100% for safety.",
                if primary_read { format!("returned {primary_text}") } else { primary_text }
            ));
        }
        GpuSource::Unknown => {}
    }
}

// ---------------------------------------------------------------------------
// Hardware manager
// ---------------------------------------------------------------------------

struct HwCore {
    wmi: GbWmi,
    gpu: GpuTempReader,
}

impl HwCore {
    fn new() -> Self {
        Self { wmi: GbWmi::new(), gpu: GpuTempReader::new() }
    }

    fn ensure_connected(&mut self) -> Result<(), String> {
        if self.wmi.is_connected() {
            return Ok(());
        }
        self.wmi.try_connect()
    }

    fn read_snapshot(&mut self, full: bool, last: &Snapshot) -> Result<Snapshot, String> {
        self.ensure_connected()?;
        let mut s = Snapshot::new_ok();
        let mut v = 0;

        if self.wmi.try_get_int("getCpuTemp", &mut v) && is_valid_temperature(v) {
            s.cpu_temp = v;
        }
        if let Some(g) = read_gpu_temp(&mut self.wmi, &mut self.gpu, true) {
            s.gpu_temp = g;
        }
        if self.wmi.try_get_int("getRpm1", &mut v) { s.fan1_raw = v; }
        if self.wmi.try_get_int("getRpm2", &mut v) { s.fan2_raw = v; }
        if self.wmi.try_get_int_optional("getRpm3", &mut v) { s.fan3_raw = v; }
        if self.wmi.try_get_int_optional("getRpm4", &mut v) { s.fan4_raw = v; }
        if self.wmi.try_get_int("GetCPUFanDuty", &mut v) { s.cpu_duty = v; }
        if self.wmi.try_get_int("GetGPUFanDuty", &mut v) { s.gpu_duty = v; }
        if self.wmi.try_get_int_optional("GetFan3Duty", &mut v) { s.fan3_duty = v; }
        if self.wmi.try_get_int_optional("GetFan4Duty", &mut v) { s.fan4_duty = v; }

        if self.wmi.try_get_int("GetAutoFanStatus", &mut v) { s.auto_fan = v != 0; }
        if self.wmi.try_get_int("GetFixedFanStatus", &mut v) { s.fixed_fan = v != 0; }
        if self.wmi.try_get_int("GetStepFanStatus", &mut v) { s.step_fan = v != 0; }
        if self.wmi.try_get_int("GetNvThermalTarget", &mut v) { s.quiet_mode = v != 0; }
        if self.wmi.try_get_int("GetFixedFanSpeed", &mut v) { s.fixed_speed = v; }

        if full {
            if self.wmi.try_get_int("GetChargePolicy", &mut v) { s.charge_policy = v; }
            if self.wmi.try_get_int("GetChargeStop", &mut v) { s.charge_stop = v; }
            if self.wmi.try_get_int("GetPEG2orSG2", &mut v) { s.mux = v; }
            if self.wmi.try_get_int("GetBatteryHealth", &mut v) { s.battery_health = v; }
            if self.wmi.try_get_int("getBattCyc1", &mut v) { s.battery_cycles = v; }
        } else if last.hardware_ok {
            s.charge_policy = last.charge_policy;
            s.charge_stop = last.charge_stop;
            s.mux = last.mux;
            s.battery_health = last.battery_health;
            s.battery_cycles = last.battery_cycles;
        }

        #[cfg(windows)]
        unsafe {
            let mut ps: windows_sys::Win32::System::Power::SYSTEM_POWER_STATUS = std::mem::zeroed();
            if windows_sys::Win32::System::Power::GetSystemPowerStatus(&mut ps) != 0 {
                if ps.BatteryLifePercent <= 100 {
                    s.battery_percent = ps.BatteryLifePercent as i32;
                }
                s.ac_online = ps.ACLineStatus == 1;
            }
        }
        Ok(s)
    }

    fn read_curve(&mut self) -> Result<(Vec<i32>, Vec<i32>), String> {
        self.ensure_connected()?;
        let mut temps = vec![0; 15];
        let mut duties = vec![0; 15];
        for i in 0..15 {
            let (t, v) = self.wmi.get_fan_point(i as i32).map_err(|e| e.to_string())?;
            temps[i] = t;
            duties[i] = duty_to_percent(v);
        }
        Ok((temps, duties))
    }

    fn try_read_mux(&mut self) -> Option<i32> {
        let mut v = 0;
        if self.wmi.try_get_int("GetPEG2orSG2", &mut v) {
            return Some(v);
        }
        if self.wmi.try_get_int("GetPEGorSG", &mut v) {
            return Some(v);
        }
        None
    }

    fn try_read_fan_rpm(&mut self) -> Option<(i32, i32, i32, i32)> {
        let mut fan1 = 0;
        let mut fan2 = 0;
        let mut fan3 = 0;
        let mut fan4 = 0;
        let mut raw = 0;
        let a = self.wmi.try_get_int("getRpm1", &mut raw);
        if a { fan1 = decode_rpm(raw); }
        let b = self.wmi.try_get_int("getRpm2", &mut raw);
        if b { fan2 = decode_rpm(raw); }
        let c = self.wmi.try_get_int_optional("getRpm3", &mut raw);
        if c { fan3 = decode_rpm(raw); }
        let d = self.wmi.try_get_int_optional("getRpm4", &mut raw);
        if d { fan4 = decode_rpm(raw); }
        if a || b || c || d { Some((fan1, fan2, fan3, fan4)) } else { None }
    }

    fn stop_independent_flags(&mut self) {
        let _ = self.wmi.set("SetFixedFanStatus", 0);
        let _ = self.wmi.set("SetStepFanStatus", 0);
        let _ = self.wmi.set("SetAutoFanStatus", 1);
        let _ = self.wmi.set("SetNvThermalTarget", 0);
    }

    fn enter_independent_flags(&mut self) -> Result<(), String> {
        self.wmi.set("SetFixedFanStatus", 1).map_err(|e| e.to_string())?;
        self.wmi.set("SetStepFanStatus", 1).map_err(|e| e.to_string())?;
        self.wmi.set("SetAutoFanStatus", 0).map_err(|e| e.to_string())?;
        self.wmi.set("SetNvThermalTarget", 0).map_err(|e| e.to_string())?;
        Ok(())
    }

    fn apply_fan_preset_internal(&mut self, preset: FanPreset, fixed_percent: i32, temps: Option<&[i32]>, duties: Option<&[i32]>) -> Result<(), String> {
        self.ensure_connected()?;
        let result = (|| -> Result<(), String> {
            match preset {
                FanPreset::Normal => {
                    let _ = self.wmi.set("SetFixedFanStatus", 0);
                    let _ = self.wmi.set("SetStepFanStatus", 0);
                    let _ = self.wmi.set("SetAutoFanStatus", 0);
                    let _ = self.wmi.set("SetNvThermalTarget", 0);
                }
                FanPreset::Quiet => {
                    let _ = self.wmi.set("SetFixedFanStatus", 0);
                    let _ = self.wmi.set("SetStepFanStatus", 0);
                    let _ = self.wmi.set("SetAutoFanStatus", 0);
                    self.wmi.set("SetNvThermalTarget", 1).map_err(|e| e.to_string())?;
                }
                FanPreset::Gaming => {
                    let _ = self.wmi.set("SetFixedFanStatus", 0);
                    let _ = self.wmi.set("SetStepFanStatus", 0);
                    self.wmi.set("SetAutoFanStatus", 1).map_err(|e| e.to_string())?;
                    let _ = self.wmi.set("SetNvThermalTarget", 0);
                }
                FanPreset::Turbo => {
                    self.wmi.set("SetAutoFanStatus", 0).map_err(|e| e.to_string())?;
                    let _ = self.wmi.set("SetNvThermalTarget", 0);
                    self.wmi.set("SetFixedFanSpeed", 229).map_err(|e| e.to_string())?;
                    self.wmi.set("SetGPUFanDuty", 229).map_err(|e| e.to_string())?;
                    self.wmi.try_set_optional("SetFixedFan3Duty", 229);
                    self.wmi.try_set_optional("SetFixedFan4Duty", 229);
                    self.wmi.set("SetStepFanStatus", 1).map_err(|e| e.to_string())?;
                    self.wmi.set("SetFixedFanStatus", 1).map_err(|e| e.to_string())?;
                }
                FanPreset::Fixed => {
                    let duty = percent_to_duty(fixed_percent);
                    self.wmi.set("SetFixedFanStatus", 1).map_err(|e| e.to_string())?;
                    self.wmi.set("SetStepFanStatus", 1).map_err(|e| e.to_string())?;
                    let _ = self.wmi.set("SetAutoFanStatus", 0);
                    let _ = self.wmi.set("SetNvThermalTarget", 0);
                    self.wmi.set("SetFixedFanSpeed", duty).map_err(|e| e.to_string())?;
                    self.wmi.set("SetGPUFanDuty", duty).map_err(|e| e.to_string())?;
                    self.wmi.try_set_optional("SetFixedFan3Duty", duty);
                    self.wmi.try_set_optional("SetFixedFan4Duty", duty);
                }
                FanPreset::Curve => {
                    let temps = temps.ok_or_else(|| "The curve must contain 15 points.".to_string())?;
                    let duties = duties.ok_or_else(|| "The curve must contain 15 points.".to_string())?;
                    validate_curve(temps, duties)?;
                    let _ = self.wmi.set("SetNvThermalTarget", 0);
                    self.wmi.set("SetAutoFanStatus", 0).map_err(|e| e.to_string())?;
                    let _ = self.wmi.set("SetFixedFanStatus", 0);
                    self.wmi.set("SetStepFanStatus", 1).map_err(|e| e.to_string())?;
                    for i in 0..15 {
                        let t = temps[i].clamp(0, 100);
                        let d = percent_to_duty(duties[i]);
                        self.wmi.set_fan_point(i as i32, t, d).map_err(|e| e.to_string())?;
                        self.wmi.try_set_fan_point("SetFan2IndexValue", i as i32, t, d);
                        self.wmi.try_set_fan_point("SetFan3IndexValue", i as i32, t, d);
                        self.wmi.try_set_fan_point("SetFan4IndexValue", i as i32, t, d);
                    }
                }
            }
            Ok(())
        })();

        if let Err(e) = &result {
            // Best-effort return to automatic fan mode on any failure.
            if self.ensure_connected().is_ok() {
                self.stop_independent_flags();
                log::write(&format!("Classic fan preset failed; EC returned to automatic fan mode: {e}"));
            }
        }
        result
    }

    fn set_charge_limit(&mut self, limit: i32) -> Result<(), String> {
        self.ensure_connected()?;
        match limit {
            100 => {
                let _ = self.wmi.set("SetChargePolicy", 0);
                self.wmi.set("SetChargeStop", 100).map_err(|e| e.to_string())?;
            }
            80 => {
                self.wmi.set("SetChargePolicy", 4).map_err(|e| e.to_string())?;
                self.wmi.set("SetChargeStop", 80).map_err(|e| e.to_string())?;
            }
            60 => {
                self.wmi.set("SetChargePolicy", 4).map_err(|e| e.to_string())?;
                self.wmi.set("SetChargeStop", 60).map_err(|e| e.to_string())?;
            }
            other => return Err(format!("Invalid charge limit: {other}")),
        }
        Ok(())
    }

    fn set_mux(&mut self, discrete: bool) -> Result<(), String> {
        self.ensure_connected()?;
        let v = if discrete { 1 } else { 0 };
        let first = self.wmi.try_set("SetPEG2orSG2", v);
        if first.is_ok() {
            return Ok(());
        }
        let second = self.wmi.try_set("SetPEGorSG", v);
        match second {
            Ok(()) => Ok(()),
            Err(e2) => Err(first.err().unwrap_or(e2)),
        }
    }
}

#[derive(Default)]
struct IndependentCfg {
    cpu_temps: Vec<i32>,
    cpu_duties: Vec<i32>,
    gpu_temps: Vec<i32>,
    gpu_duties: Vec<i32>,
    cpu_duty: i32,
    gpu_duty: i32,
    extra_duty: i32,
    blocked_raised: bool,
    reassert: bool,
    last_error: Option<String>,
}

struct Shared {
    core: Mutex<HwCore>,
    last: Mutex<Snapshot>,
    running: AtomicBool,
    paused: AtomicBool,
    force_full: AtomicI32,
    independent_active: AtomicBool,
    independent_gen: AtomicU64,
    independent_busy: AtomicBool,
    cfg: Mutex<IndependentCfg>,
    status: Mutex<IndependentFanStatus>,
    guard: Mutex<Option<Arc<dyn Fn() -> bool + Send + Sync>>>,
    last_poll_error: Mutex<Option<String>>,
}

#[derive(Clone)]
pub struct HardwareManager {
    shared: Arc<Shared>,
}

impl HardwareManager {
    pub fn new() -> Self {
        let shared = Arc::new(Shared {
            core: Mutex::new(HwCore::new()),
            last: Mutex::new(Snapshot::default()),
            running: AtomicBool::new(false),
            paused: AtomicBool::new(false),
            force_full: AtomicI32::new(0),
            independent_active: AtomicBool::new(false),
            independent_gen: AtomicU64::new(0),
            independent_busy: AtomicBool::new(false),
            cfg: Mutex::new(IndependentCfg::default()),
            status: Mutex::new(IndependentFanStatus::default()),
            guard: Mutex::new(None),
            last_poll_error: Mutex::new(None),
        });
        Self { shared }
    }

    pub fn set_independent_guard(&self, guard: Option<Arc<dyn Fn() -> bool + Send + Sync>>) {
        if let Ok(mut g) = self.shared.guard.lock() {
            *g = guard;
        }
    }

    fn guard_allows(&self) -> bool {
        let g = self.shared.guard.lock().ok().and_then(|x| x.clone());
        match g {
            Some(f) => f(),
            None => true,
        }
    }

    pub fn last(&self) -> Snapshot {
        self.shared.last.lock().map(|s| s.clone()).unwrap_or_default()
    }

    pub fn independent_state(&self) -> IndependentFanStatus {
        self.shared.status.lock().map(|s| s.clone()).unwrap_or_default()
    }

    pub fn independent_running(&self) -> bool {
        self.shared.independent_active.load(Ordering::SeqCst)
    }

    pub fn fan_count(&self) -> i32 {
        model::current().map(|m| m.fan_count).unwrap_or(2)
    }

    pub fn has_hardware(&self) -> bool {
        self.shared.core.lock().map(|c| c.wmi.is_connected()).unwrap_or(false)
    }

    pub fn probe(&self) -> Result<(), String> {
        let shared = self.shared.clone();
        run_on_mta("hw-probe", move || {
            let mut core = shared.core.lock().map_err(|_| "hardware lock poisoned".to_string())?;
            core.wmi.probe()
        })?
    }

    pub fn start(&self) {
        if self.shared.running.swap(true, Ordering::SeqCst) {
            return;
        }
        let shared = self.shared.clone();
        let _ = std::thread::Builder::new().name("hw-poll".into()).spawn(move || {
            init_com_mta();
            std::thread::sleep(Duration::from_millis(150));
            let mut tick: u64 = 0;
            while shared.running.load(Ordering::SeqCst) {
                poll_once(&shared, &mut tick);
                for _ in 0..20 {
                    if !shared.running.load(Ordering::SeqCst) {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
        });
    }

    pub fn stop(&self) {
        self.shared.running.store(false, Ordering::SeqCst);
    }

    pub fn refresh_now(&self) {
        self.shared.force_full.store(3, Ordering::SeqCst);
    }

    pub fn pause(&self) {
        self.shared.paused.store(true, Ordering::SeqCst);
        // Wait for any in-flight EC operation to finish.
        let guard = self.shared.core.lock();
        drop(guard);
    }

    pub fn resume(&self) {
        self.shared.paused.store(false, Ordering::SeqCst);
        if let Ok(mut cfg) = self.shared.cfg.lock() {
            cfg.reassert = true;
        }
        self.refresh_now();
    }

    pub fn capture(&self, full: bool) -> Result<Snapshot, String> {
        let shared = self.shared.clone();
        run_on_mta("hw-capture", move || {
            let mut core = shared.core.lock().map_err(|_| "hardware lock poisoned".to_string())?;
            let last = shared.last.lock().map(|s| s.clone()).unwrap_or_default();
            core.read_snapshot(full, &last)
        })?
    }

    /// Capture without disturbing anything; used by the read-only diagnostics
    /// path and tests. Returns hardware_ok=false snapshots as Err.
    pub fn try_read_fan_rpm(&self) -> Option<(i32, i32, i32, i32)> {
        let shared = self.shared.clone();
        run_on_mta("hw-rpm", move || {
            let mut core = shared.core.lock().ok()?;
            core.try_read_fan_rpm()
        })
        .ok()
        .flatten()
    }

    pub fn try_read_mux(&self) -> Option<i32> {
        let shared = self.shared.clone();
        run_on_mta("hw-mux-read", move || {
            let mut core = shared.core.lock().ok()?;
            core.try_read_mux()
        })
        .ok()
        .flatten()
    }

    pub fn read_curve(&self) -> Result<(Vec<i32>, Vec<i32>), String> {
        let shared = self.shared.clone();
        run_on_mta("hw-curve-read", move || {
            let mut core = shared.core.lock().map_err(|_| "hardware lock poisoned".to_string())?;
            core.read_curve()
        })?
    }

    pub fn stop_independent_fans(&self) {
        if let Ok(mut core) = self.shared.core.lock() {
            stop_independent_internal(&self.shared, &mut core);
        }
    }

    /// Called on exit: stop independent control and return the EC to automatic
    /// fan mode. Returns true when automatic mode was restored.
    ///
    /// The UI thread is a single-threaded COM apartment (winit calls
    /// `OleInitialize`), while WMI interfaces live in the multithreaded
    /// apartment used by the hardware worker threads. Calling a WMI object owned
    /// by the hardware thread from the UI thread fails with
    /// `RPC_E_WRONG_THREAD` (0x8001010E), so the restore runs on a short-lived
    /// MTA thread with its own WMI connection and the UI thread only joins it.
    pub fn restore_classic_auto_on_exit(&self, gcc_blocked: bool) -> bool {
        let hw = self.clone();
        match std::thread::Builder::new()
            .name("exit-fan-restore".into())
            .spawn(move || hw.restore_classic_auto_on_exit_mta(gcc_blocked))
        {
            Ok(handle) => handle.join().unwrap_or(false),
            Err(e) => {
                log::error("Exit fan restore", format!("could not start restore thread: {e}"));
                false
            }
        }
    }

    fn restore_classic_auto_on_exit_mta(&self, gcc_blocked: bool) -> bool {
        init_com_mta();
        let was_active = self.shared.independent_active.load(Ordering::SeqCst);
        if let Ok(mut core) = self.shared.core.lock() {
            stop_independent_internal(&self.shared, &mut core);
        }
        if !was_active {
            // Classic fan presets (Normal/Quiet/Gaming/Turbo/Fixed/Curve) are
            // persistent user choices and are intentionally left untouched.
            return false;
        }
        if gcc_blocked {
            log::write("Exit: automatic fan restore skipped because GCC is active");
            return false;
        }
        // A dedicated connection on this MTA thread avoids any COM apartment
        // mismatch with the hardware worker threads.
        let mut wmi = GbWmi::new();
        if wmi.try_connect().is_err() {
            log::write("Exit: could not restore automatic fans");
            return false;
        }
        let r = (|| -> Result<(), String> {
            wmi.set("SetFixedFanStatus", 0).map_err(|e| e.to_string())?;
            wmi.set("SetStepFanStatus", 0).map_err(|e| e.to_string())?;
            wmi.set("SetAutoFanStatus", 1).map_err(|e| e.to_string())?;
            wmi.set("SetNvThermalTarget", 0).map_err(|e| e.to_string())?;
            Ok(())
        })();
        match r {
            Ok(()) => {
                log::write("Fans returned to automatic EC control before exit");
                true
            }
            Err(e) => {
                log::error("Exit fan restore", e);
                false
            }
        }
    }

    pub fn start_independent_fans(
        &self,
        cpu_temps: &[i32],
        cpu_duties: &[i32],
        gpu_temps: &[i32],
        gpu_duties: &[i32],
    ) -> Result<(), String> {
        validate_independent_curve(cpu_temps, cpu_duties)?;
        validate_independent_curve(gpu_temps, gpu_duties)?;
        let cpu_t = cpu_temps.to_vec();
        let cpu_d = cpu_duties.to_vec();
        let gpu_t = gpu_temps.to_vec();
        let gpu_d = gpu_duties.to_vec();

        if !self.guard_allows() {
            return Err("GCC is active or control is locked. Independent fan control is blocked.".to_string());
        }

        let shared = self.shared.clone();
        run_on_mta("hw-independent-start", move || {
            let mut core = shared.core.lock().map_err(|_| "hardware lock poisoned".to_string())?;
            core.ensure_connected()?;
            stop_independent_internal(&shared, &mut core);

            let started = (|| -> Result<IndependentFanStatus, String> {
                let mut cpu_temp = 0;
                let mut gpu_temp = -1;
                let cpu_ok = core.wmi.try_get_int_quiet("getCpuTemp", &mut cpu_temp) && is_valid_temperature(cpu_temp);
                let gpu_ok = {
                    let HwCore { wmi, gpu } = &mut *core;
                    match read_gpu_temp(wmi, gpu, false) {
                        Some(t) => { gpu_temp = t; true }
                        None => false,
                    }
                };
                let mut error = String::new();
                if !cpu_ok {
                    error.push_str("CPU temperature is unavailable; the CPU fan runs at 100% for safety.");
                }
                if !gpu_ok {
                    if !error.is_empty() {
                        error.push(' ');
                    }
                    error.push_str("GPU temperature is unavailable; the GPU fan runs at 100% for safety.");
                }
                let cpu_duty = if cpu_ok { curve_duty_at(cpu_temp, &cpu_t, &cpu_d) } else { percent_to_duty(100) };
                let gpu_duty = if gpu_ok { curve_duty_at(gpu_temp, &gpu_t, &gpu_d) } else { percent_to_duty(100) };
                let extra_duty = cpu_duty.max(gpu_duty);

                core.enter_independent_flags()?;
                core.wmi.set("SetFixedFanSpeed", cpu_duty).map_err(|e| e.to_string())?;
                core.wmi.set("SetGPUFanDuty", gpu_duty).map_err(|e| e.to_string())?;
                core.wmi.try_set_optional("SetFixedFan3Duty", extra_duty);
                core.wmi.try_set_optional("SetFixedFan4Duty", extra_duty);

                {
                    let mut cfg = shared.cfg.lock().map_err(|_| "cfg lock poisoned".to_string())?;
                    cfg.cpu_temps = cpu_t;
                    cfg.cpu_duties = cpu_d;
                    cfg.gpu_temps = gpu_t;
                    cfg.gpu_duties = gpu_d;
                    cfg.cpu_duty = cpu_duty;
                    cfg.gpu_duty = gpu_duty;
                    cfg.extra_duty = extra_duty;
                    cfg.last_error = if error.is_empty() { None } else { Some(error.clone()) };
                    cfg.blocked_raised = false;
                    cfg.reassert = false;
                }

                let status = build_independent_status(&shared, &mut core, cpu_ok, cpu_temp, gpu_ok, gpu_temp, cpu_duty, gpu_duty, extra_duty, &error);
                if let Ok(mut st) = shared.status.lock() {
                    *st = status.clone();
                }
                shared.independent_active.store(true, Ordering::SeqCst);
                let generation = shared.independent_gen.fetch_add(1, Ordering::SeqCst) + 1;
                log::write(&format!(
                    "Independent fan control enabled. CPU duty {}{}, GPU duty {}{}",
                    cpu_duty,
                    if cpu_ok { format!(" ({cpu_temp} °C)") } else { String::new() },
                    gpu_duty,
                    if gpu_ok { format!(" ({gpu_temp} °C)") } else { String::new() },
                ));
                spawn_independent_loop(shared.clone(), generation);
                Ok(status)
            })();

            match started {
                Ok(_) => {
                    drop(core);
                    shared.force_full.store(3, Ordering::SeqCst);
                    Ok(())
                }
                Err(e) => {
                    shared.independent_active.store(false, Ordering::SeqCst);
                    shared.independent_gen.fetch_add(1, Ordering::SeqCst);
                    let _ = core.ensure_connected();
                    core.stop_independent_flags();
                    Err(e)
                }
            }
        })?
    }

    pub fn apply_fan_preset(
        &self,
        preset: FanPreset,
        fixed_percent: i32,
        temps: Option<&[i32]>,
        duties: Option<&[i32]>,
    ) -> Result<(), String> {
        if preset == FanPreset::Curve {
            match (temps, duties) {
                (Some(t), Some(d)) => {
                    if t.len() != 15 || d.len() != 15 {
                        return Err("The curve must contain 15 points.".to_string());
                    }
                    validate_curve(t, d)?;
                }
                _ => return Err("The curve must contain 15 points.".to_string()),
            }
        }
        let temps = temps.map(|t| t.to_vec());
        let duties = duties.map(|d| d.to_vec());
        let shared = self.shared.clone();
        run_on_mta("hw-fan-preset", move || {
            let mut core = shared.core.lock().map_err(|_| "hardware lock poisoned".to_string())?;
            stop_independent_internal(&shared, &mut core);
            let result = core.apply_fan_preset_internal(preset, fixed_percent, temps.as_deref(), duties.as_deref());
            drop(core);
            if result.is_ok() {
                shared.force_full.store(3, Ordering::SeqCst);
            }
            result
        })?
    }

    pub fn set_charge_limit(&self, limit: i32) -> Result<(), String> {
        let shared = self.shared.clone();
        run_on_mta("hw-charge-limit", move || {
            let mut core = shared.core.lock().map_err(|_| "hardware lock poisoned".to_string())?;
            let r = core.set_charge_limit(limit);
            drop(core);
            if r.is_ok() {
                shared.force_full.store(3, Ordering::SeqCst);
            }
            r
        })?
    }

    pub fn set_mux(&self, discrete: bool) -> Result<(), String> {
        let shared = self.shared.clone();
        run_on_mta("hw-mux", move || {
            let mut core = shared.core.lock().map_err(|_| "hardware lock poisoned".to_string())?;
            let r = core.set_mux(discrete);
            drop(core);
            if r.is_ok() {
                shared.force_full.store(3, Ordering::SeqCst);
            }
            r
        })?
    }

    pub fn shutdown(&self) {
        self.stop();
        self.stop_independent_fans();
        nvml::shutdown();
    }
}

fn spawn_independent_loop(shared: Arc<Shared>, generation: u64) {
    let _ = std::thread::Builder::new().name("independent-fans".into()).spawn(move || {
        init_com_mta();
        loop {
            std::thread::sleep(Duration::from_millis(500));
            if !shared.independent_active.load(Ordering::SeqCst)
                || shared.independent_gen.load(Ordering::SeqCst) != generation
            {
                break;
            }
            independent_tick(&shared, generation);
        }
    });
}

fn stop_independent_internal(shared: &Shared, _core: &mut HwCore) {
    let was_active = shared.independent_active.swap(false, Ordering::SeqCst);
    shared.independent_gen.fetch_add(1, Ordering::SeqCst);
    if let Ok(mut cfg) = shared.cfg.lock() {
        cfg.reassert = false;
        cfg.blocked_raised = false;
    }
    if was_active {
        if let Ok(mut st) = shared.status.lock() {
            st.active = false;
            st.blocked = false;
        }
        log::write("Independent fan control stopped");
    }
}

fn poll_once(shared: &Arc<Shared>, tick: &mut u64) {
    if shared.paused.load(Ordering::SeqCst) {
        return;
    }
    let mut full = (*tick % 5) == 0;
    *tick = tick.wrapping_add(1);
    if shared.force_full.load(Ordering::SeqCst) > 0 {
        full = true;
        shared.force_full.fetch_sub(1, Ordering::SeqCst);
    }
    let last = shared.last.lock().map(|s| s.clone()).unwrap_or_default();
    let result = {
        let mut core = match shared.core.lock() {
            Ok(c) => c,
            Err(_) => return,
        };
        core.read_snapshot(full, &last)
    };
    match result {
        Ok(s) => {
            if let Ok(mut l) = shared.last.lock() {
                *l = s;
            }
            let had_error = shared.last_poll_error.lock().ok().and_then(|mut g| g.take()).is_some();
            if had_error {
                log::write("Controller polling recovered");
            }
        }
        Err(e) => {
            let mut should_log = false;
            if let Ok(mut le) = shared.last_poll_error.lock() {
                if le.as_deref() != Some(e.as_str()) {
                    *le = Some(e.clone());
                    should_log = true;
                }
            }
            if should_log {
                log::error("Equipment polling", &e);
            }
            if let Ok(mut c) = shared.core.lock() {
                c.wmi.reset();
            }
            if let Ok(mut l) = shared.last.lock() {
                *l = Snapshot { hardware_ok: false, time_ms: now_ms(), ..Default::default() };
            }
        }
    }
}

fn build_independent_status(
    _shared: &Shared,
    core: &mut HwCore,
    cpu_ok: bool,
    cpu_temp: i32,
    gpu_ok: bool,
    gpu_temp: i32,
    cpu_duty: i32,
    gpu_duty: i32,
    extra_duty: i32,
    error: &str,
) -> IndependentFanStatus {
    let mut rpm1 = 0;
    let mut rpm2 = 0;
    let mut raw = 0;
    if core.wmi.try_get_int_quiet("getRpm1", &mut raw) {
        rpm1 = decode_rpm(raw);
    }
    if core.wmi.try_get_int_quiet("getRpm2", &mut raw) {
        rpm2 = decode_rpm(raw);
    }
    let (cpu_rpm, gpu_rpm) = if tach_channels_swapped() { (rpm2, rpm1) } else { (rpm1, rpm2) };
    let mut actual_cpu = 0;
    let mut actual_gpu = 0;
    if core.wmi.try_get_int_quiet("GetCPUFanDuty", &mut raw) {
        actual_cpu = raw;
    }
    if core.wmi.try_get_int_quiet("GetGPUFanDuty", &mut raw) {
        actual_gpu = raw;
    }
    IndependentFanStatus {
        active: true,
        updated_ms: now_ms(),
        cpu_temp: if cpu_ok { cpu_temp } else { -1 },
        gpu_temp: if gpu_ok { gpu_temp } else { -1 },
        cpu_percent: duty_to_percent(cpu_duty),
        gpu_percent: duty_to_percent(gpu_duty),
        cpu_duty,
        gpu_duty,
        cpu_actual_duty: if actual_cpu > 0 { actual_cpu } else { cpu_duty },
        gpu_actual_duty: if actual_gpu > 0 { actual_gpu } else { gpu_duty },
        extra_duty,
        extra_fans: shared_fan_count() > 2,
        cpu_rpm,
        gpu_rpm,
        blocked: false,
        error: error.to_string(),
    }
}

fn shared_fan_count() -> i32 {
    model::current().map(|m| m.fan_count).unwrap_or(2)
}

fn publish_independent_blocked(shared: &Arc<Shared>) -> bool {
    let status_copy;
    {
        let Ok(_core) = shared.core.lock() else { return false };
        if !shared.independent_active.load(Ordering::SeqCst) || shared.paused.load(Ordering::SeqCst) {
            return false;
        }
        let Ok(mut cfg) = shared.cfg.lock() else { return false };
        if cfg.blocked_raised {
            return false;
        }
        cfg.blocked_raised = true;
        drop(cfg);
        if let Ok(mut st) = shared.status.lock() {
            st.active = true;
            st.blocked = true;
            st.updated_ms = now_ms();
            st.error = "GCC is active. Independent fan control is paused.".to_string();
            status_copy = st.clone();
        } else {
            return false;
        }
    }
    let _ = status_copy;
    log::write("Independent fan control paused: GCC is active or control is locked");
    true
}

fn independent_tick(shared: &Arc<Shared>, generation: u64) {
    if shared.paused.load(Ordering::SeqCst) || !shared.independent_active.load(Ordering::SeqCst) {
        return;
    }
    if shared.independent_busy.swap(true, Ordering::SeqCst) {
        return;
    }
    // Guard is evaluated outside the core lock to avoid recursive locking.
    let guard = shared.guard.lock().ok().and_then(|g| g.clone());
    let allowed = match guard {
        Some(f) => f(),
        None => true,
    };
    if !allowed {
        publish_independent_blocked(shared);
        shared.independent_busy.store(false, Ordering::SeqCst);
        return;
    }

    let mut publish: Option<IndependentFanStatus> = None;
    let mut fatal_error: Option<String> = None;
    let mut resumed = false;
    let mut reassert_log: Option<&'static str> = None;

    {
        let Ok(mut core) = shared.core.lock() else {
            shared.independent_busy.store(false, Ordering::SeqCst);
            return;
        };
        if !shared.independent_active.load(Ordering::SeqCst) || shared.paused.load(Ordering::SeqCst) {
            shared.independent_busy.store(false, Ordering::SeqCst);
            return;
        }

        let need_reassert = {
            let cfg = shared.cfg.lock().ok();
            cfg.map(|c| c.blocked_raised || c.reassert).unwrap_or(false)
        };
        if need_reassert {
            if let Ok(mut cfg) = shared.cfg.lock() {
                resumed = cfg.blocked_raised;
                cfg.blocked_raised = false;
                cfg.reassert = false;
                cfg.cpu_duty = -1;
                cfg.gpu_duty = -1;
                cfg.extra_duty = -1;
            }
            match core.enter_independent_flags() {
                Ok(()) => {
                    reassert_log = Some(if resumed {
                        "Independent fan control resumed"
                    } else {
                        "Independent fan control re-applied after pause"
                    });
                }
                Err(e) => {
                    fatal_error = Some(format!("EC write failed: {e}"));
                    if let Ok(mut cfg) = shared.cfg.lock() {
                        cfg.reassert = true;
                    }
                }
            }
        }

        if fatal_error.is_none() {
            let mut cpu_temp = 0;
            let mut gpu_temp = -1;
            let cpu_ok = core.wmi.try_get_int_quiet("getCpuTemp", &mut cpu_temp) && is_valid_temperature(cpu_temp);
            let gpu_ok = {
                let HwCore { wmi, gpu } = &mut *core;
                match read_gpu_temp(wmi, gpu, false) {
                    Some(t) => { gpu_temp = t; true }
                    None => false,
                }
            };
            let mut warning = String::new();
            if !cpu_ok {
                warning.push_str("CPU temperature is unavailable; the CPU fan runs at 100% for safety.");
            }
            if !gpu_ok {
                if !warning.is_empty() {
                    warning.push(' ');
                }
                warning.push_str("GPU temperature is unavailable; the GPU fan runs at 100% for safety.");
            }

            let curves = shared.cfg.lock().ok().map(|c| {
                (c.cpu_temps.clone(), c.cpu_duties.clone(), c.gpu_temps.clone(), c.gpu_duties.clone())
            });
            let (cpu_t, cpu_d, gpu_t, gpu_d) = curves.unwrap_or_default();
            let cpu_duty = if cpu_ok && cpu_t.len() == 15 { curve_duty_at(cpu_temp, &cpu_t, &cpu_d) } else { percent_to_duty(100) };
            let gpu_duty = if gpu_ok && gpu_t.len() == 15 { curve_duty_at(gpu_temp, &gpu_t, &gpu_d) } else { percent_to_duty(100) };
            let extra_duty = cpu_duty.max(gpu_duty);
            let mut error = warning.clone();

            let mut write_err: Option<String> = None;
            {
                let mut cfg = match shared.cfg.lock() {
                    Ok(c) => c,
                    Err(_) => {
                        shared.independent_busy.store(false, Ordering::SeqCst);
                        return;
                    }
                };
                let wr = (|| -> Result<(), String> {
                    if cpu_duty != cfg.cpu_duty {
                        core.wmi.set("SetFixedFanSpeed", cpu_duty).map_err(|e| e.to_string())?;
                        cfg.cpu_duty = cpu_duty;
                    }
                    if gpu_duty != cfg.gpu_duty {
                        core.wmi.set("SetGPUFanDuty", gpu_duty).map_err(|e| e.to_string())?;
                        cfg.gpu_duty = gpu_duty;
                    }
                    if extra_duty != cfg.extra_duty {
                        core.wmi.try_set_optional("SetFixedFan3Duty", extra_duty);
                        core.wmi.try_set_optional("SetFixedFan4Duty", extra_duty);
                        cfg.extra_duty = extra_duty;
                    }
                    Ok(())
                })();
                if let Err(e) = wr {
                    let fatal = format!("EC write failed: {e}");
                    error = if warning.is_empty() { fatal.clone() } else { format!("{warning} {fatal}") };
                    write_err = Some(fatal);
                }
            }
            if write_err.is_some() {
                fatal_error = write_err;
            }
            let status = build_independent_status(shared, &mut core, cpu_ok, cpu_temp, gpu_ok, gpu_temp, cpu_duty, gpu_duty, extra_duty, &error);
            if let Ok(mut st) = shared.status.lock() {
                *st = status.clone();
            }
            publish = Some(status);
        } else {
            if let Ok(mut st) = shared.status.lock() {
                st.active = true;
                st.blocked = false;
                st.updated_ms = now_ms();
                st.error = fatal_error.clone().unwrap_or_default();
                publish = Some(st.clone());
            }
        }
    }

    if shared.independent_gen.load(Ordering::SeqCst) != generation {
        shared.independent_busy.store(false, Ordering::SeqCst);
        return;
    }

    if let Some(msg) = reassert_log {
        if !resumed {
            log::write(msg);
        } else {
            log::write(msg);
        }
    }
    if let Some(status) = publish {
        let error_to_report = fatal_error.clone().unwrap_or_else(|| status.error.clone());
        if !error_to_report.is_empty() {
            let mut should_report = false;
            if let Ok(mut cfg) = shared.cfg.lock() {
                if cfg.last_error.as_deref() != Some(error_to_report.as_str()) {
                    cfg.last_error = Some(error_to_report.clone());
                    should_report = true;
                }
            }
            if should_report {
                log::write(&format!("Independent fan loop: {error_to_report}"));
            }
        } else if let Ok(mut cfg) = shared.cfg.lock() {
            cfg.last_error = None;
        }
    }
    shared.independent_busy.store(false, Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duty_tables_match_v03() {
        assert_eq!(percent_to_duty(25), 57);
        assert_eq!(percent_to_duty(60), 137);
        assert_eq!(percent_to_duty(80), 183);
        assert_eq!(percent_to_duty(100), 229);
        assert_eq!(percent_to_duty(0), 57);
        assert_eq!(duty_to_percent(57), 25);
        assert_eq!(duty_to_percent(137), 60);
        assert_eq!(duty_to_percent(229), 100);
        assert_eq!(duty_to_percent(0), 25);
        assert_eq!(duty_to_percent(250), 100);
    }

    #[test]
    fn rpm_decoding() {
        assert_eq!(decode_rpm(0), 0);
        // raw 0x0BB8 -> low 0xB8 (184)*256 + high 0x0B (11) = 47115
        assert_eq!(decode_rpm(0x0BB8), 184 * 256 + 11);
        assert_eq!(decode_rpm(0x1000), 16);
    }

    #[test]
    fn curve_interpolation_and_validation() {
        let t: Vec<i32> = (0..15).map(|i| 40 + i * 4).collect();
        let d: Vec<i32> = (0..15).map(|i| 25 + i * 5).collect();
        assert!(validate_independent_curve(&t, &d).is_ok());
        assert_eq!(curve_duty_at(40, &t, &d), percent_to_duty(25));
        assert_eq!(curve_duty_at(44, &t, &d), percent_to_duty(30));
        assert_eq!(curve_duty_at(96, &t, &d), percent_to_duty(95));
        assert_eq!(curve_duty_at(120, &t, &d), percent_to_duty(95));
        let mut bad_t = t.clone();
        bad_t[3] = 10;
        assert!(validate_independent_curve(&bad_t, &d).is_err());
        let mut bad_d = d.clone();
        bad_d[5] = 10;
        assert!(validate_independent_curve(&t, &bad_d).is_err());
        let mut bad_t2 = t.clone();
        bad_t2[14] = 99;
        bad_t2[0] = 29;
        assert!(validate_independent_curve(&bad_t2, &d).is_err());
    }

    #[test]
    fn snapshot_preset_and_charge() {
        let mut s = Snapshot::default();
        assert_eq!(s.detect_preset(), FanPreset::Normal);
        s.quiet_mode = true;
        assert_eq!(s.detect_preset(), FanPreset::Quiet);
        s.quiet_mode = false;
        s.auto_fan = true;
        assert_eq!(s.detect_preset(), FanPreset::Gaming);
        s.auto_fan = false;
        s.step_fan = true;
        assert_eq!(s.detect_preset(), FanPreset::Curve);
        s.fixed_fan = true;
        s.fixed_speed = 200;
        assert_eq!(s.detect_preset(), FanPreset::Fixed);
        s.fixed_speed = 229;
        assert_eq!(s.detect_preset(), FanPreset::Turbo);

        s.charge_policy = 0;
        s.charge_stop = 100;
        assert_eq!(s.charge_limit(), 100);
        s.charge_stop = 60;
        assert_eq!(s.charge_limit(), 60);
        s.charge_stop = 75;
        assert_eq!(s.charge_limit(), 80);
        s.charge_stop = 95;
        assert_eq!(s.charge_limit(), 100);
    }

    #[test]
    fn independent_curve_is_never_decreasing() {
        let t: Vec<i32> = vec![40, 44, 48, 52, 56, 60, 64, 68, 72, 76, 80, 84, 88, 92, 96];
        let d: Vec<i32> = vec![25, 25, 27, 30, 35, 42, 51, 61, 71, 80, 88, 94, 97, 99, 100];
        let mut prev = 0;
        for temp in 20..=110 {
            let duty = curve_duty_at(temp, &t, &d);
            assert!(duty >= prev, "duty dropped at {temp}");
            prev = duty;
        }
        assert_eq!(curve_duty_at(10, &t, &d), percent_to_duty(25));
        assert_eq!(curve_duty_at(110, &t, &d), percent_to_duty(100));
    }

    #[test]
    fn mta_worker_runs_off_the_calling_thread() {
        let caller = std::thread::current().id();
        let worker = run_on_mta("test-mta-thread", move || std::thread::current().id()).expect("worker");
        assert_ne!(caller, worker);
    }

    #[cfg(windows)]
    #[test]
    fn mta_worker_initializes_com_in_multithreaded_apartment() {
        let (hr, kind, _qualifier) = run_on_mta("test-mta-apartment", || unsafe {
            let mut kind: windows_sys::Win32::System::Com::APTTYPE = 0;
            let mut qualifier: windows_sys::Win32::System::Com::APTTYPEQUALIFIER = 0;
            let hr = windows_sys::Win32::System::Com::CoGetApartmentType(&mut kind, &mut qualifier);
            (hr, kind, qualifier)
        })
        .expect("worker");
        assert!(hr >= 0, "CoGetApartmentType failed: 0x{hr:08X}");
        assert_eq!(kind, windows_sys::Win32::System::Com::APTTYPE_MTA);
    }
}
