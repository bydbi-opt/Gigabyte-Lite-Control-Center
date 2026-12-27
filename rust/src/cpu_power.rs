//! CPU power limits (PL1/PL2): Intel MSR 0x610 through the GIGABYTE
//! `YccDrvv3.dll` driver, AMD through WMI `SetApuParameter1/2/3`.
//! Port of V0.3 `CpuPowerLimit`.

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use crate::cpu_profiles::CpuLimit;
use crate::model;
use crate::settings::Settings;
use crate::wmi_gb::GbWmi;

const MSR_POWER_UNIT: u32 = 0x606;
const MSR_PACKAGE_POWER_LIMIT: u32 = 0x610;

#[cfg(windows)]
struct Driver {
    read_msr: unsafe extern "system" fn(u32, *mut u64) -> u32,
    write_msr: unsafe extern "system" fn(u32, *mut u64) -> u32,
    #[allow(dead_code)]
    path: PathBuf,
}
#[cfg(windows)]
unsafe impl Send for Driver {}
#[cfg(windows)]
unsafe impl Sync for Driver {}

#[cfg(windows)]
static DRIVER: OnceLock<Option<Driver>> = OnceLock::new();
static LAST_ERROR: Mutex<Option<String>> = Mutex::new(None);

fn set_last_error(err: Option<String>) {
    if let Ok(mut g) = LAST_ERROR.lock() {
        *g = err;
    }
}

pub fn last_error() -> Option<String> {
    LAST_ERROR.lock().ok().and_then(|g| g.clone())
}

#[cfg(windows)]
fn load_driver() -> Option<&'static Driver> {
    DRIVER
        .get_or_init(|| unsafe {
            let mut candidates: Vec<PathBuf> = Vec::new();
            if let Ok(exe) = std::env::current_exe() {
                if let Some(dir) = exe.parent() {
                    candidates.push(dir.join("YccDrvv3.dll"));
                    candidates.push(dir.join("powerdrv").join("YccDrvv3.dll"));
                }
            }
            for var in ["ProgramFiles", "ProgramFiles(x86)"] {
                if let Ok(pf) = std::env::var(var) {
                    candidates.push(PathBuf::from(pf).join("GIGABYTE").join("Control Center").join("YccDrvv3.dll"));
                }
            }
            for candidate in candidates {
                if !candidate.is_file() {
                    continue;
                }
                use std::os::windows::ffi::OsStrExt;
                let wide: Vec<u16> = candidate.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
                let module = windows_sys::Win32::System::LibraryLoader::LoadLibraryW(wide.as_ptr());
                if module.is_null() {
                    continue;
                }
                let read = windows_sys::Win32::System::LibraryLoader::GetProcAddress(module, b"ReadMSR\0".as_ptr());
                let write = windows_sys::Win32::System::LibraryLoader::GetProcAddress(module, b"WriteMSR\0".as_ptr());
                if let (Some(r), Some(w)) = (read, write) {
                    return Some(Driver {
                        read_msr: std::mem::transmute::<unsafe extern "system" fn() -> isize, unsafe extern "system" fn(u32, *mut u64) -> u32>(r),
                        write_msr: std::mem::transmute::<unsafe extern "system" fn() -> isize, unsafe extern "system" fn(u32, *mut u64) -> u32>(w),
                        path: candidate.clone(),
                    });
                }
            }
            crate::log::write("Power driver YccDrvv3.dll was not found");
            None
        })
        .as_ref()
}

#[cfg(windows)]
fn read_msr(index: u32, data: &mut u64) -> u32 {
    match load_driver() {
        Some(d) => unsafe { (d.read_msr)(index, data as *mut u64) },
        None => 1,
    }
}

#[cfg(windows)]
fn write_msr(index: u32, data: &mut u64) -> u32 {
    match load_driver() {
        Some(d) => unsafe { (d.write_msr)(index, data as *mut u64) },
        None => 1,
    }
}

pub fn driver_available() -> bool {
    #[cfg(windows)]
    {
        load_driver().is_some()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

fn decode_tau(data: u64, unit: f64) -> i32 {
    let multiplier = ((data >> 17) & 0x60) >> 5;
    let exponent = ((data >> 17) & 0x7F) as i32;
    let value = unit * (1.0 + 0.25 * multiplier as f64) * 2f64.powi(exponent);
    if !(1.0..=300.0).contains(&value) {
        return 56;
    }
    value.round() as i32
}

fn encode_tau(tau: i32, unit: f64) -> u64 {
    let mut tau = if tau <= 0 { 56 } else { tau };
    if unit > 0.0 {
        // Keep the heuristic from V0.3, but guard against non-positive log input.
        let mut multiplier: u64 = 0;
        let mut factor = 0.0;
        if tau & (tau - 1) == 0 {
            multiplier = 0;
            factor = 0.0;
        } else if tau % 5 == 0 {
            multiplier = 32;
            factor = 1.0;
        } else if tau % 3 == 0 {
            multiplier = 64;
            factor = 2.0;
        } else if tau % 7 == 0 {
            multiplier = 96;
            factor = 3.0;
        }
        let ratio = tau as f64 / unit / (1.0 + 0.25 * factor);
        let logv = if ratio > 0.0 { ratio.log2() } else { 0.0 };
        let exponent = (logv.max(0.0) as u64) & 0x7F;
        return (multiplier | exponent) << 17;
    }
    tau = tau.max(1);
    ((tau as u64) & 0x7F) << 17
}

/// Read the current PL1/PL2/tau from MSR 0x610 (Intel only).
pub fn try_read() -> Option<(i32, i32, i32)> {
    #[cfg(windows)]
    {
        if model::is_amd() || !driver_available() {
            return None;
        }
        let mut unit_msr: u64 = 0;
        if read_msr(MSR_POWER_UNIT, &mut unit_msr) != 0 {
            return None;
        }
        let power_unit = 0.5f64.powi((unit_msr & 0xF) as i32);
        let time_unit = 0.5f64.powi(((unit_msr >> 16) & 0xF) as i32);
        if power_unit <= 0.0 {
            return None;
        }
        let mut data: u64 = 0;
        if read_msr(MSR_PACKAGE_POWER_LIMIT, &mut data) != 0 {
            return None;
        }
        let pl1 = ((data & 0x7FFF) as f64 * power_unit).round() as i32;
        let pl2 = (((data >> 32) & 0x7FFF) as f64 * power_unit).round() as i32;
        let tau = decode_tau(data, time_unit);
        if pl1 > 0 && pl2 > 0 {
            Some((pl1, pl2, tau))
        } else {
            None
        }
    }
    #[cfg(not(windows))]
    {
        None
    }
}

fn apply_amd(limit: &CpuLimit) -> Result<(), String> {
    let limit = limit.clone();
    // Called from the UI thread (an STA), so the WMI connection is created and
    // used on a short-lived MTA thread just like the shared controller calls.
    crate::hardware::run_on_mta("cpu-amd-apply", move || {
        let fppt = if limit.amd_fppt > 0 { limit.amd_fppt } else { limit.pl2 };
        let sppt = if limit.amd_sppt > 0 { limit.amd_sppt } else { limit.pl1 };
        let spl = if limit.amd_spl > 0 { limit.amd_spl } else { limit.pl1 };
        let mut wmi = GbWmi::new();
        wmi.try_connect()?;
        wmi.set("SetApuParameter1", fppt).map_err(|e| e.to_string())?;
        wmi.set("SetApuParameter2", sppt).map_err(|e| e.to_string())?;
        wmi.set("SetApuParameter3", spl).map_err(|e| e.to_string())?;
        Ok(())
    })?
}

/// Apply PL1/PL2/tau. Returns Err with an English message on failure; fan and
/// Windows power mode remain applied independently (same contract as V0.3).
pub fn try_apply(limit: &CpuLimit) -> Result<(), String> {
    if model::is_amd() {
        let r = apply_amd(limit);
        set_last_error(r.as_ref().err().cloned());
        return r;
    }

    #[cfg(windows)]
    {
        if !driver_available() {
            let error = "PL1/PL2 are not applied: the GIGABYTE power driver (YccDrvv3) is not installed. Fan and Windows power mode were applied.".to_string();
            set_last_error(Some(error.clone()));
            return Err(error);
        }
        let result = (|| -> Result<(), String> {
            let mut unit_msr: u64 = 0;
            if read_msr(MSR_POWER_UNIT, &mut unit_msr) != 0 {
                return Err("Failed to read the CPU power unit.".to_string());
            }
            let mut power_unit = 0.5f64.powi((unit_msr & 0xF) as i32);
            let time_unit = 0.5f64.powi(((unit_msr >> 16) & 0xF) as i32);
            if power_unit <= 0.0 {
                power_unit = 0.125;
            }
            let mut current: u64 = 0;
            if read_msr(MSR_PACKAGE_POWER_LIMIT, &mut current) != 0 {
                return Err("Failed to read MSR 0x610.".to_string());
            }
            let pl1_clamped = Settings::clamp(limit.pl1, 1, 4095);
            let pl2_clamped = Settings::clamp(limit.pl2, limit.pl1, 4095);
            let pl1_bits = ((pl1_clamped as f64 / power_unit).round() as u64) & 0x7FFF;
            let pl2_bits = ((pl2_clamped as f64 / power_unit).round() as u64) & 0x7FFF;
            let tau_bits = encode_tau(if limit.tau <= 0 { 56 } else { limit.tau }, time_unit);
            let mut value = (current & 0xFFFF_8000_FF01_8000) | pl1_bits | (pl2_bits << 32) | tau_bits;
            if write_msr(MSR_PACKAGE_POWER_LIMIT, &mut value) != 0 {
                return Err("The GIGABYTE driver rejected the PL1/PL2 command.".to_string());
            }
            if let Some((r1, r2, _)) = try_read() {
                if (r1 - limit.pl1).abs() <= 3 && (r2 - limit.pl2).abs() <= 3 {
                    return Ok(());
                }
            }
            Err("PL1/PL2 did not change after the write.".to_string())
        })();
        set_last_error(result.clone().err());
        result
    }
    #[cfg(not(windows))]
    {
        let _ = limit;
        Err("CPU power limits are only supported on Windows.".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tau_roundtrip_typical() {
        // Time unit 0.5 s: 56 s is a multiple of 7 -> multiplier 96, factor 3.
        let bits = encode_tau(56, 0.5);
        let value = decode_tau(bits, 0.5);
        assert!((value - 56).abs() <= 2, "value={value}");
    }

    #[test]
    fn tau_power_of_two() {
        let bits = encode_tau(32, 1.0);
        let value = decode_tau(bits, 1.0);
        assert_eq!(value, 32);
    }
}
