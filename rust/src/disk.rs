//! Strictly read-only disk monitor (port of V0.3 `DiskMonitor.cs`).
//!
//! Opens physical drives and volumes with zero desired access, shares
//! read/write, and only sends storage query IOCTLs (descriptor, NVMe SMART /
//! health log, predict failure, volume disk extents). No admin-only tools and
//! no write IOCTLs are used. Failures degrade gracefully to "no data".

use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use wmi::{Variant, WMIConnection};

use crate::wmi_gb::{variant_to_i64, variant_to_string};

const IOCTL_STORAGE_QUERY_PROPERTY: u32 = 0x002D_1400;
const IOCTL_STORAGE_PREDICT_FAILURE: u32 = 0x002D_0440;
const IOCTL_VOLUME_GET_DISK_EXTENTS: u32 = 0x0056_0000;
// StorageDeviceProperty = 0, StorageDeviceProtocolSpecificProperty = 50,
// PropertyStandardQuery = 0, ProtocolTypeNvme = 3, NVMeDataTypeLogPage = 2.
const STORAGE_DEVICE_PROPERTY: u32 = 0;
const STORAGE_PROTOCOL_SPECIFIC_PROPERTY: u32 = 50;
const PROPERTY_STANDARD_QUERY: u32 = 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiskHealthLevel {
    Unknown = 0,
    Good = 1,
    Warning = 2,
    Critical = 3,
}

impl DiskHealthLevel {
    pub fn key(self) -> &'static str {
        match self {
            DiskHealthLevel::Unknown => "health_unknown",
            DiskHealthLevel::Good => "health_good",
            DiskHealthLevel::Warning => "health_warning",
            DiskHealthLevel::Critical => "health_critical",
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct WideCounter {
    pub low: u64,
    pub high: u64,
}

impl WideCounter {
    pub fn is_zero(&self) -> bool {
        self.low == 0 && self.high == 0
    }
    pub fn to_f64(&self) -> f64 {
        if self.high == 0 {
            self.low as f64
        } else {
            self.low as f64 + self.high as f64 * 18446744073709551616.0
        }
    }
    pub fn to_u128(&self) -> u128 {
        ((self.high as u128) << 64) | self.low as u128
    }
}

#[derive(Debug, Clone, Default)]
pub struct DiskSmartInfo {
    pub available: bool,
    pub critical_warning: u8,
    pub temperature_c: i32,
    pub sensor1_c: i32,
    pub sensor2_c: i32,
    pub available_spare: i32,
    pub available_spare_threshold: i32,
    pub percentage_used: i32,
    pub data_units_read: WideCounter,
    pub data_units_written: WideCounter,
    pub host_read_commands: WideCounter,
    pub host_write_commands: WideCounter,
    pub controller_busy_minutes: WideCounter,
    pub power_cycles: WideCounter,
    pub power_on_hours: WideCounter,
    pub unsafe_shutdowns: WideCounter,
    pub media_errors: WideCounter,
    pub error_log_entries: WideCounter,
    pub warning_temp_minutes: u32,
    pub critical_temp_minutes: u32,
}

impl DiskSmartInfo {
    pub fn data_read_bytes(&self) -> f64 {
        self.data_units_read.to_f64() * 512_000.0
    }
    pub fn data_written_bytes(&self) -> f64 {
        self.data_units_written.to_f64() * 512_000.0
    }
}

#[derive(Debug, Clone, Default)]
pub struct DiskPerfInfo {
    pub available: bool,
    pub read_bytes_per_sec: f64,
    pub write_bytes_per_sec: f64,
    pub busy_percent: f64,
    pub queue_length: f64,
    pub transfers_per_sec: f64,
}

#[derive(Debug, Clone, Default)]
pub struct VolumeInfo {
    pub root: String,
    pub letter: String,
    pub label: String,
    pub file_system: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub disk_index: i32,
}

impl VolumeInfo {
    pub fn used_bytes(&self) -> u64 {
        self.total_bytes.saturating_sub(self.free_bytes)
    }
    pub fn used_percent(&self) -> f64 {
        if self.total_bytes > 0 {
            self.used_bytes() as f64 * 100.0 / self.total_bytes as f64
        } else {
            0.0
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct DiskInfo {
    pub index: i32,
    pub model: String,
    pub serial: String,
    pub firmware: String,
    pub bus_type: String,
    pub windows_status: String,
    pub pnp_device_id: String,
    pub size_bytes: u64,
    pub native_descriptor_ok: bool,
    pub is_nvme: bool,
    pub predict_checked: bool,
    pub predict_failure: bool,
    pub smart: DiskSmartInfo,
    pub perf: DiskPerfInfo,
    pub volumes: Vec<VolumeInfo>,
}

impl DiskInfo {
    pub fn display_name(&self) -> String {
        if self.model.is_empty() {
            format!("Disk {}", self.index)
        } else {
            self.model.clone()
        }
    }

    pub fn health_level(&self) -> DiskHealthLevel {
        if self.smart.available {
            if self.smart.critical_warning != 0 {
                return DiskHealthLevel::Critical;
            }
            if self.smart.available_spare >= 0
                && self.smart.available_spare_threshold > 0
                && self.smart.available_spare <= self.smart.available_spare_threshold
            {
                return DiskHealthLevel::Warning;
            }
            if !self.smart.media_errors.is_zero() {
                return DiskHealthLevel::Warning;
            }
            if self.smart.percentage_used >= 95 {
                return DiskHealthLevel::Warning;
            }
            return DiskHealthLevel::Good;
        }
        if self.predict_failure {
            return DiskHealthLevel::Critical;
        }
        let status = self.windows_status.trim();
        if !status.is_empty() {
            if status.eq_ignore_ascii_case("OK") {
                DiskHealthLevel::Good
            } else {
                DiskHealthLevel::Warning
            }
        } else {
            DiskHealthLevel::Unknown
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct DiskSnapshot {
    pub time_ms: u64,
    pub disks: Vec<DiskInfo>,
    pub unassigned_volumes: Vec<VolumeInfo>,
    pub errors: Vec<String>,
}

impl DiskSnapshot {
    pub fn total_bytes(&self) -> u64 {
        self.disks.iter().map(|d| d.size_bytes).sum()
    }
    pub fn total_volumes_bytes(&self) -> u64 {
        let mut t = 0u64;
        for d in &self.disks {
            for v in &d.volumes {
                t = t.saturating_add(v.total_bytes);
            }
        }
        for v in &self.unassigned_volumes {
            t = t.saturating_add(v.total_bytes);
        }
        t
    }
    pub fn total_free_bytes(&self) -> u64 {
        let mut t = 0u64;
        for d in &self.disks {
            for v in &d.volumes {
                t = t.saturating_add(v.free_bytes);
            }
        }
        for v in &self.unassigned_volumes {
            t = t.saturating_add(v.free_bytes);
        }
        t
    }
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn write_u32(buf: &mut [u8], offset: usize, value: u32) {
    buf[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn read_u32(buf: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([buf[offset], buf[offset + 1], buf[offset + 2], buf[offset + 3]])
}

fn read_i32(buf: &[u8], offset: usize) -> i32 {
    i32::from_le_bytes([buf[offset], buf[offset + 1], buf[offset + 2], buf[offset + 3]])
}

fn read_u64_w(buf: &[u8], offset: usize) -> WideCounter {
    let low = u64::from_le_bytes(buf[offset..offset + 8].try_into().unwrap_or([0; 8]));
    let high = u64::from_le_bytes(buf[offset + 8..offset + 16].try_into().unwrap_or([0; 8]));
    WideCounter { low, high }
}

fn clean(value: &str) -> String {
    value.replace('\0', "").trim().to_string()
}

fn clean_serial(value: &str) -> String {
    clean(value).trim_end_matches(['.', ' ']).to_string()
}

fn read_ascii(buf: &[u8], length: usize, offset: usize) -> String {
    let limit = length.min(buf.len());
    if offset == 0 || offset >= limit {
        return String::new();
    }
    let mut end = offset;
    while end < limit && buf[end] != 0 {
        end += 1;
    }
    if end <= offset {
        return String::new();
    }
    clean(&String::from_utf8_lossy(&buf[offset..end]))
}

fn bus_type_name(bus_type: i32) -> String {
    match bus_type {
        1 => "SCSI",
        2 => "ATAPI",
        3 => "ATA",
        4 => "IEEE 1394",
        6 => "Fibre Channel",
        7 => "USB",
        8 => "RAID",
        9 => "iSCSI",
        10 => "SAS",
        11 => "SATA",
        12 => "SD",
        13 => "MMC",
        14 => "Virtual",
        15 => "File-backed Virtual",
        16 => "Storage Spaces",
        17 => "NVMe",
        18 => "SCM",
        19 => "UFS",
        n if n > 0 => return format!("Bus {n}"),
        _ => "",
    }
    .to_string()
}

#[cfg(windows)]
mod win {
    use super::*;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW, FILE_SHARE_READ,
        FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    use windows_sys::Win32::System::IO::DeviceIoControl;

    fn wide(s: &str) -> Vec<u16> {
        std::ffi::OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    }

    pub struct Handle(pub HANDLE);
    impl Drop for Handle {
        fn drop(&mut self) {
            if !self.0.is_null() && self.0 != INVALID_HANDLE_VALUE {
                unsafe { CloseHandle(self.0) };
            }
        }
    }

    /// Open a device with zero desired access (read-only metadata queries only).
    pub fn open_read_only(path: &str) -> Option<Handle> {
        let w = wide(path);
        let h = unsafe {
            CreateFileW(
                w.as_ptr(),
                0,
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
            Some(Handle(h))
        }
    }

    pub fn ioctl(handle: &Handle, code: u32, input: Option<&[u8]>, output: &mut [u8]) -> Option<u32> {
        let mut returned: u32 = 0;
        let (in_ptr, in_len) = match input {
            Some(b) => (b.as_ptr() as *const core::ffi::c_void, b.len() as u32),
            None => (std::ptr::null(), 0),
        };
        let ok = unsafe {
            DeviceIoControl(
                handle.0,
                code,
                in_ptr,
                in_len,
                output.as_mut_ptr() as *mut core::ffi::c_void,
                output.len() as u32,
                &mut returned,
                std::ptr::null_mut(),
            )
        };
        if ok != 0 { Some(returned) } else { None }
    }

    fn try_read_descriptor(handle: &Handle) -> Option<(i32, String, String, String, String)> {
        let mut input = [0u8; 12];
        write_u32(&mut input, 0, STORAGE_DEVICE_PROPERTY);
        write_u32(&mut input, 4, PROPERTY_STANDARD_QUERY);
        let mut output = [0u8; 1024];
        let ret = ioctl(handle, IOCTL_STORAGE_QUERY_PROPERTY, Some(&input), &mut output)? as usize;
        if ret < 36 {
            return None;
        }
        let vendor_off = read_i32(&output, 12).max(0) as usize;
        let product_off = read_i32(&output, 16).max(0) as usize;
        let rev_off = read_i32(&output, 20).max(0) as usize;
        let serial_off = read_i32(&output, 24).max(0) as usize;
        let bus_type = read_i32(&output, 28);
        let vendor = read_ascii(&output, ret, vendor_off);
        let product = read_ascii(&output, ret, product_off);
        let revision = read_ascii(&output, ret, rev_off);
        let serial = clean_serial(&read_ascii(&output, ret, serial_off));
        let mut model = product;
        if model.is_empty() {
            model = vendor;
        } else if !vendor.is_empty()
            && !vendor.eq_ignore_ascii_case("ATA")
            && !model.to_ascii_lowercase().starts_with(&vendor.to_ascii_lowercase())
        {
            model = format!("{vendor} {model}");
        }
        Some((bus_type, clean(&model), serial, clean(&revision), bus_type_name(bus_type)))
    }

    fn kelvin_to_celsius(kelvin: i32) -> i32 {
        if !(200..=450).contains(&kelvin) {
            return -1;
        }
        kelvin - 273
    }

    fn try_read_nvme_smart(handle: &Handle) -> Option<DiskSmartInfo> {
        let mut input = [0u8; 48];
        write_u32(&mut input, 0, STORAGE_PROTOCOL_SPECIFIC_PROPERTY);
        write_u32(&mut input, 4, PROPERTY_STANDARD_QUERY);
        let p = 8usize;
        write_u32(&mut input, p, 3); // ProtocolTypeNvme
        write_u32(&mut input, p + 4, 2); // NVMeDataTypeLogPage
        write_u32(&mut input, p + 8, 2); // Log Page 0x02: SMART / Health Information
        write_u32(&mut input, p + 12, 0); // subvalue
        write_u32(&mut input, p + 16, 40); // ProtocolDataOffset
        write_u32(&mut input, p + 20, 512); // ProtocolDataLength
        let mut output = [0u8; 4096];
        let ret = ioctl(handle, IOCTL_STORAGE_QUERY_PROPERTY, Some(&input), &mut output)? as usize;
        if ret < 48 + 512 {
            return None;
        }
        let protocol_offset = read_i32(&output, 24);
        let mut data_start = 8i64 + protocol_offset as i64;
        if data_start < 8 || data_start + 512 > ret as i64 || data_start + 512 > output.len() as i64 {
            data_start = 48;
        }
        if data_start < 0 || data_start + 512 > ret as i64 {
            return None;
        }
        let d = data_start as usize;
        let mut s = DiskSmartInfo {
            available: true,
            critical_warning: output[d],
            temperature_c: kelvin_to_celsius(output[d + 1] as i32 | (output[d + 2] as i32) << 8),
            available_spare: output[d + 3] as i32,
            available_spare_threshold: output[d + 4] as i32,
            percentage_used: output[d + 5] as i32,
            data_units_read: read_u64_w(&output, d + 32),
            data_units_written: read_u64_w(&output, d + 48),
            host_read_commands: read_u64_w(&output, d + 64),
            host_write_commands: read_u64_w(&output, d + 80),
            controller_busy_minutes: read_u64_w(&output, d + 96),
            power_cycles: read_u64_w(&output, d + 112),
            power_on_hours: read_u64_w(&output, d + 128),
            unsafe_shutdowns: read_u64_w(&output, d + 144),
            media_errors: read_u64_w(&output, d + 160),
            error_log_entries: read_u64_w(&output, d + 176),
            warning_temp_minutes: read_u32(&output, d + 192),
            critical_temp_minutes: read_u32(&output, d + 196),
            sensor1_c: kelvin_to_celsius(output[d + 200] as i32 | (output[d + 201] as i32) << 8),
            sensor2_c: kelvin_to_celsius(output[d + 202] as i32 | (output[d + 203] as i32) << 8),
        };
        // Reject implausible buffers that are not actually SMART data.
        if s.critical_warning > 0x3F && s.percentage_used > 100 {
            return None;
        }
        s.critical_warning &= 0x7F.min(u8::MAX);
        Some(s)
    }

    fn try_read_predict_failure(handle: &Handle) -> Option<bool> {
        let mut output = [0u8; 528];
        let ret = ioctl(handle, IOCTL_STORAGE_PREDICT_FAILURE, None, &mut output)?;
        if ret < 4 {
            return None;
        }
        Some(read_u32(&output, 0) != 0)
    }

    fn try_get_volume_disk_index(letter: &str) -> i32 {
        let path = format!("\\\\.\\{letter}");
        let Some(h) = open_read_only(&path) else { return -1 };
        let mut output = [0u8; 1024];
        let Some(ret) = ioctl(&h, IOCTL_VOLUME_GET_DISK_EXTENTS, None, &mut output) else { return -1 };
        if ret < 8 + 24 {
            return -1;
        }
        let count = read_i32(&output, 0);
        if count <= 0 {
            return -1;
        }
        read_i32(&output, 8)
    }

    fn query_wmi(query: &str) -> Result<Vec<HashMap<String, Variant>>, String> {
        let conn = WMIConnection::with_namespace_path("root\\CIMV2").map_err(|e| e.to_string())?;
        conn.raw_query::<HashMap<String, Variant>>(query).map_err(|e| e.to_string())
    }

    fn variant_f64(v: Option<&Variant>) -> f64 {
        match v {
            Some(Variant::String(s)) => s.trim().parse::<f64>().unwrap_or(0.0),
            Some(other) => variant_to_i64(other).map(|n| n as f64).unwrap_or(0.0),
            None => 0.0,
        }
    }

    fn variant_u64(v: Option<&Variant>) -> u64 {
        match v {
            Some(Variant::String(s)) => s.trim().parse::<u64>().unwrap_or(0),
            Some(Variant::UI8(x)) => *x,
            Some(Variant::I8(x)) => *x as u64,
            Some(other) => variant_to_i64(other).map(|n| n.max(0) as u64).unwrap_or(0),
            None => 0,
        }
    }

    fn read_wmi_disks(snapshot: &mut DiskSnapshot) -> HashMap<i32, DiskInfo> {
        let mut map: HashMap<i32, DiskInfo> = HashMap::new();
        let query = "SELECT Index, Model, SerialNumber, FirmwareRevision, Size, InterfaceType, Status, PNPDeviceID FROM Win32_DiskDrive";
        match query_wmi(query) {
            Ok(rows) => {
                for row in rows {
                    let Some(index) = row.get("Index").and_then(variant_to_i64) else { continue };
                    let mut d = DiskInfo { index: index as i32, ..Default::default() };
                    d.model = clean(row.get("Model").and_then(variant_to_string).as_deref().unwrap_or(""));
                    d.serial = clean_serial(row.get("SerialNumber").and_then(variant_to_string).as_deref().unwrap_or(""));
                    d.firmware = clean(row.get("FirmwareRevision").and_then(variant_to_string).as_deref().unwrap_or(""));
                    let iface = clean(row.get("InterfaceType").and_then(variant_to_string).as_deref().unwrap_or(""));
                    d.bus_type = iface;
                    d.size_bytes = variant_u64(row.get("Size"));
                    d.windows_status = clean(row.get("Status").and_then(variant_to_string).as_deref().unwrap_or(""));
                    d.pnp_device_id = clean(row.get("PNPDeviceID").and_then(variant_to_string).as_deref().unwrap_or(""));
                    map.insert(index as i32, d);
                }
            }
            Err(e) => snapshot.errors.push(format!("Win32_DiskDrive: {e}")),
        }
        map
    }

    fn read_performance() -> HashMap<i32, DiskPerfInfo> {
        let mut result = HashMap::new();
        let query = "SELECT Name, DiskReadBytesPersec, DiskWriteBytesPersec, PercentDiskTime, CurrentDiskQueueLength, DiskTransfersPersec FROM Win32_PerfFormattedData_PerfDisk_PhysicalDisk";
        let Ok(rows) = query_wmi(query) else { return result };
        for row in rows {
            let Some(name) = row.get("Name").and_then(variant_to_string) else { continue };
            let trimmed = name.trim();
            let first = trimmed.split(' ').next().unwrap_or("");
            let Ok(index) = first.parse::<i32>() else { continue };
            result.insert(
                index,
                DiskPerfInfo {
                    available: true,
                    read_bytes_per_sec: variant_f64(row.get("DiskReadBytesPersec")),
                    write_bytes_per_sec: variant_f64(row.get("DiskWriteBytesPersec")),
                    busy_percent: variant_f64(row.get("PercentDiskTime")),
                    queue_length: variant_f64(row.get("CurrentDiskQueueLength")),
                    transfers_per_sec: variant_f64(row.get("DiskTransfersPersec")),
                },
            );
        }
        result
    }

    fn read_volumes(snapshot: &mut DiskSnapshot) {
        let mut volumes: Vec<VolumeInfo> = Vec::new();
        let mask = unsafe { GetLogicalDrives() };
        for i in 0..26u32 {
            if mask & (1 << i) == 0 {
                continue;
            }
            let letter = format!("{}:", (b'A' + i as u8) as char);
            let root = format!("{letter}\\");
            let wroot = wide(&root);
            let dtype = unsafe { GetDriveTypeW(wroot.as_ptr()) };
            if dtype != 2 && dtype != 3 {
                // DRIVE_REMOVABLE = 2, DRIVE_FIXED = 3
                continue;
            }
            let mut free_avail: u64 = 0;
            let mut total: u64 = 0;
            let mut total_free: u64 = 0;
            let ok = unsafe {
                GetDiskFreeSpaceExW(wroot.as_ptr(), &mut free_avail, &mut total, &mut total_free)
            };
            if ok == 0 || total == 0 {
                continue;
            }
            let mut label_buf = [0u16; 261];
            let mut fs_buf = [0u16; 64];
            let mut serial: u32 = 0;
            let mut max_comp: u32 = 0;
            let mut flags: u32 = 0;
            let got_info = unsafe {
                GetVolumeInformationW(
                    wroot.as_ptr(),
                    label_buf.as_mut_ptr(),
                    label_buf.len() as u32,
                    &mut serial,
                    &mut max_comp,
                    &mut flags,
                    fs_buf.as_mut_ptr(),
                    fs_buf.len() as u32,
                )
            };
            let (label, fs) = if got_info != 0 {
                (clean(&wide_to_string(&label_buf)), clean(&wide_to_string(&fs_buf)))
            } else {
                (String::new(), String::new())
            };
            volumes.push(VolumeInfo {
                root: root.clone(),
                letter: letter.clone(),
                label,
                file_system: fs,
                total_bytes: total,
                free_bytes: total_free.max(0),
                disk_index: try_get_volume_disk_index(&letter),
            });
        }

        let single_index = if snapshot.disks.len() == 1 { snapshot.disks.first().map(|d| d.index) } else { None };
        for volume in volumes {
            let target_index = if volume.disk_index >= 0 {
                if snapshot.disks.iter().any(|d| d.index == volume.disk_index) {
                    Some(volume.disk_index)
                } else {
                    single_index
                }
            } else {
                single_index
            };
            if let Some(idx) = target_index {
                if let Some(disk) = snapshot.disks.iter_mut().find(|d| d.index == idx) {
                    disk.volumes.push(volume);
                    continue;
                }
            }
            snapshot.unassigned_volumes.push(volume);
        }
        for disk in &mut snapshot.disks {
            disk.volumes.sort_by(|a, b| a.letter.cmp(&b.letter));
        }
        snapshot.unassigned_volumes.sort_by(|a, b| a.letter.cmp(&b.letter));
    }

    fn wide_to_string(buf: &[u16]) -> String {
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..end])
    }

    pub fn read() -> DiskSnapshot {
        let mut snapshot = DiskSnapshot { time_ms: now_ms(), ..Default::default() };
        let mut disks: HashMap<i32, DiskInfo> = HashMap::new();

        for index in 0..16i32 {
            let path = format!("\\\\.\\PhysicalDrive{index}");
            let Some(handle) = open_read_only(&path) else { continue };
            let mut disk = DiskInfo { index, ..Default::default() };
            if let Some((bus_type, model, serial, revision, bus_name)) = try_read_descriptor(&handle) {
                disk.native_descriptor_ok = true;
                disk.model = model;
                disk.serial = serial;
                disk.firmware = revision;
                disk.bus_type = bus_name;
                disk.is_nvme = bus_type == 17;
            }
            if let Some(smart) = try_read_nvme_smart(&handle) {
                disk.smart = smart;
                disk.is_nvme = true;
                if disk.bus_type.is_empty() {
                    disk.bus_type = "NVMe".to_string();
                }
            } else if !disk.is_nvme {
                if let Some(predict) = try_read_predict_failure(&handle) {
                    disk.predict_checked = true;
                    disk.predict_failure = predict;
                }
            }
            disks.insert(index, disk);
        }

        let wmi_disks = read_wmi_disks(&mut snapshot);
        for (index, w) in wmi_disks {
            let disk = disks.entry(index).or_insert_with(|| DiskInfo { index, ..Default::default() });
            if disk.model.is_empty() { disk.model = w.model; }
            if disk.serial.is_empty() { disk.serial = w.serial; }
            if disk.firmware.is_empty() { disk.firmware = w.firmware; }
            if disk.bus_type.is_empty() { disk.bus_type = w.bus_type; }
            if disk.size_bytes == 0 { disk.size_bytes = w.size_bytes; }
            disk.windows_status = w.windows_status;
            disk.pnp_device_id = w.pnp_device_id;
        }

        let mut list: Vec<DiskInfo> = disks.into_values().collect();
        list.sort_by_key(|d| d.index);
        snapshot.disks = list;

        read_volumes(&mut snapshot);

        let perf = read_performance();
        for disk in &mut snapshot.disks {
            if let Some(p) = perf.get(&disk.index) {
                disk.perf = p.clone();
            }
        }
        snapshot
    }
}

/// Read a strictly read-only snapshot of all disks. Never panics; on
/// non-Windows it returns an empty snapshot.
pub fn read_snapshot() -> DiskSnapshot {
    #[cfg(windows)]
    {
        let result = std::panic::catch_unwind(win::read);
        match result {
            Ok(s) => s,
            Err(_) => {
                let mut s = DiskSnapshot { time_ms: now_ms(), ..Default::default() };
                s.errors.push("Disk reader failed unexpectedly".to_string());
                s
            }
        }
    }
    #[cfg(not(windows))]
    {
        DiskSnapshot { time_ms: now_ms(), ..Default::default() }
    }
}

/// Compact human-readable summary for logs and diagnostics.
pub fn summary(snapshot: &DiskSnapshot) -> String {
    if snapshot.disks.is_empty() {
        return "No disks found".to_string();
    }
    let mut out = String::new();
    for d in &snapshot.disks {
        out.push_str(&format!(
            "Disk {}: {} [{}] {} GB, health={:?}",
            d.index,
            d.display_name(),
            if d.bus_type.is_empty() { "?" } else { &d.bus_type },
            d.size_bytes / 1_000_000_000,
            d.health_level()
        ));
        if d.smart.available {
            out.push_str(&format!(
                ", SMART temp={}°C spare={}% used={}%",
                d.smart.temperature_c, d.smart.available_spare, d.smart.percentage_used
            ));
        } else {
            out.push_str(", SMART unavailable");
        }
        for v in &d.volumes {
            out.push_str(&format!(", {} {:.0}% used", v.letter, v.used_percent()));
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn health_level_rules() {
        let mut d = DiskInfo::default();
        assert_eq!(d.health_level(), DiskHealthLevel::Unknown);
        d.windows_status = "OK".into();
        assert_eq!(d.health_level(), DiskHealthLevel::Good);
        d.windows_status = "Degraded".into();
        assert_eq!(d.health_level(), DiskHealthLevel::Warning);
        d.windows_status.clear();
        d.predict_failure = true;
        assert_eq!(d.health_level(), DiskHealthLevel::Critical);

        let mut d = DiskInfo::default();
        d.smart.available = true;
        d.smart.available_spare = 100;
        d.smart.available_spare_threshold = 10;
        assert_eq!(d.health_level(), DiskHealthLevel::Good);
        d.smart.percentage_used = 95;
        assert_eq!(d.health_level(), DiskHealthLevel::Warning);
        d.smart.percentage_used = 10;
        d.smart.media_errors = WideCounter { low: 1, high: 0 };
        assert_eq!(d.health_level(), DiskHealthLevel::Warning);
        d.smart.media_errors = WideCounter::default();
        d.smart.available_spare = 10;
        assert_eq!(d.health_level(), DiskHealthLevel::Warning);
        d.smart.available_spare = 100;
        d.smart.critical_warning = 4;
        assert_eq!(d.health_level(), DiskHealthLevel::Critical);
    }

    #[test]
    fn wide_counter_math() {
        let w = WideCounter { low: 0, high: 1 };
        assert!((w.to_f64() - 18446744073709551616.0).abs() < 1.0);
        assert_eq!(w.to_u128(), 1u128 << 64);
        let mut s = DiskSmartInfo::default();
        s.data_units_read = WideCounter { low: 1000, high: 0 };
        assert_eq!(s.data_read_bytes(), 512_000_000.0);
    }

    #[test]
    fn snapshot_totals() {
        let mut s = DiskSnapshot::default();
        let mut d = DiskInfo::default();
        d.size_bytes = 1000;
        d.volumes.push(VolumeInfo { total_bytes: 900, free_bytes: 300, ..Default::default() });
        s.disks.push(d);
        s.unassigned_volumes.push(VolumeInfo { total_bytes: 100, free_bytes: 10, ..Default::default() });
        assert_eq!(s.total_bytes(), 1000);
        assert_eq!(s.total_volumes_bytes(), 1000);
        assert_eq!(s.total_free_bytes(), 310);
    }

    #[test]
    fn volume_used_percent() {
        let v = VolumeInfo { total_bytes: 200, free_bytes: 50, ..Default::default() };
        assert_eq!(v.used_bytes(), 150);
        assert_eq!(v.used_percent(), 75.0);
        let z = VolumeInfo::default();
        assert_eq!(z.used_percent(), 0.0);
    }
}
