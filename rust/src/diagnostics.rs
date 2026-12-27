//! V0.4 diagnostics bundle: a ZIP archive with logs, settings, hardware
//! snapshot, disk summary and telemetry. Uses a small built-in uncompressed
//! ZIP writer (no extra crates, no external tools).

use std::fs;
use std::path::PathBuf;

use crate::log;

pub struct DiagInput {
    pub app_info: String,
    pub hardware: String,
    pub disks: String,
    pub gcc: String,
    pub telemetry_csv: Option<String>,
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn dos_datetime() -> (u16, u16) {
    #[cfg(windows)]
    unsafe {
        let mut st: windows_sys::Win32::Foundation::SYSTEMTIME = std::mem::zeroed();
        windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut st);
        let time = ((st.wHour as u16) << 11) | ((st.wMinute as u16) << 5) | ((st.wSecond as u16) / 2);
        let date = (((st.wYear as u16).saturating_sub(1980)) << 9) | ((st.wMonth as u16) << 5) | (st.wDay as u16);
        return (time, date);
    }
    #[allow(unreachable_code)]
    (0, 0x21)
}

fn put_u16(out: &mut Vec<u8>, v: u16) {
    out.extend_from_slice(&v.to_le_bytes());
}
fn put_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

/// Build an uncompressed ZIP archive from (name, bytes) entries.
pub fn build_zip(entries: &[(String, Vec<u8>)]) -> Vec<u8> {
    let (time, date) = dos_datetime();
    let mut out: Vec<u8> = Vec::new();
    let mut central: Vec<u8> = Vec::new();
    for (name, data) in entries {
        let name_bytes = name.as_bytes();
        let crc = crc32(data);
        let offset = out.len() as u32;
        put_u32(&mut out, 0x0403_4b50);
        put_u16(&mut out, 20);
        put_u16(&mut out, 0x0800); // UTF-8 names
        put_u16(&mut out, 0); // stored
        put_u16(&mut out, time);
        put_u16(&mut out, date);
        put_u32(&mut out, crc);
        put_u32(&mut out, data.len() as u32);
        put_u32(&mut out, data.len() as u32);
        put_u16(&mut out, name_bytes.len() as u16);
        put_u16(&mut out, 0);
        out.extend_from_slice(name_bytes);
        out.extend_from_slice(data);

        put_u32(&mut central, 0x0201_4b50);
        put_u16(&mut central, 20);
        put_u16(&mut central, 20);
        put_u16(&mut central, 0x0800);
        put_u16(&mut central, 0);
        put_u16(&mut central, time);
        put_u16(&mut central, date);
        put_u32(&mut central, crc);
        put_u32(&mut central, data.len() as u32);
        put_u32(&mut central, data.len() as u32);
        put_u16(&mut central, name_bytes.len() as u16);
        put_u16(&mut central, 0);
        put_u16(&mut central, 0);
        put_u16(&mut central, 0);
        put_u16(&mut central, 0);
        put_u32(&mut central, 0);
        put_u32(&mut central, offset);
        central.extend_from_slice(name_bytes);
    }
    let cd_offset = out.len() as u32;
    let cd_size = central.len() as u32;
    out.extend_from_slice(&central);
    put_u32(&mut out, 0x0605_4b50);
    put_u16(&mut out, 0);
    put_u16(&mut out, 0);
    put_u16(&mut out, entries.len() as u16);
    put_u16(&mut out, entries.len() as u16);
    put_u32(&mut out, cd_size);
    put_u32(&mut out, cd_offset);
    put_u16(&mut out, 0);
    out
}

/// Create the diagnostics ZIP in the exports directory. Returns its path.
pub fn export(input: &DiagInput) -> Result<PathBuf, String> {
    let dir = log::exports_dir();
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("diagnostics-{}.zip", log::stamp_compact()));
    let mut entries: Vec<(String, Vec<u8>)> = Vec::new();
    entries.push((
        "README.txt".to_string(),
        format!(
            "Gigabyte Lite {} diagnostics bundle\r\nGenerated: {}\r\n\r\nContents: app-info.txt, hardware.txt, disks.txt, gcc.txt, logs and settings copies.\r\nNo personal files are included.\r\n",
            log::VERSION,
            log::timestamp()
        )
        .into_bytes(),
    ));
    entries.push(("app-info.txt".to_string(), input.app_info.as_bytes().to_vec()));
    entries.push(("hardware.txt".to_string(), input.hardware.as_bytes().to_vec()));
    entries.push(("disks.txt".to_string(), input.disks.as_bytes().to_vec()));
    entries.push(("gcc.txt".to_string(), input.gcc.as_bytes().to_vec()));
    if let Some(csv) = &input.telemetry_csv {
        entries.push(("telemetry.csv".to_string(), csv.as_bytes().to_vec()));
    }
    for (name, src) in [
        ("logs/GigabyteLite.log", log::log_path()),
        ("logs/runtime.log", log::data_dir().join("runtime.log")),
        ("logs/install.log", log::data_dir().join("install.log")),
        ("settings.json", log::settings_path()),
        ("state.json", log::data_dir().join("state.json")),
    ] {
        if let Ok(bytes) = fs::read(&src) {
            // Keep the bundle reasonably small: cap each file at 1 MB.
            let capped = if bytes.len() > 1_000_000 { bytes[bytes.len() - 1_000_000..].to_vec() } else { bytes };
            entries.push((name.to_string(), capped));
        }
    }
    let zip = build_zip(&entries);
    fs::write(&path, &zip).map_err(|e| e.to_string())?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32_known_vector() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
    }

    #[test]
    fn zip_structure_is_valid() {
        let entries = vec![
            ("hello.txt".to_string(), b"hello world".to_vec()),
            ("dir/data.bin".to_string(), vec![1u8, 2, 3, 4, 5]),
        ];
        let zip = build_zip(&entries);
        // Local header signature at start.
        assert_eq!(&zip[0..4], &[0x50, 0x4b, 0x03, 0x04]);
        // End of central directory signature present at the end.
        let eocd = zip.len() - 22;
        assert_eq!(&zip[eocd..eocd + 4], &[0x50, 0x4b, 0x05, 0x06]);
        let count = u16::from_le_bytes([zip[eocd + 10], zip[eocd + 11]]);
        assert_eq!(count, 2);
        // Stored data is present verbatim.
        assert!(zip.windows(11).any(|w| w == b"hello world"));
    }
}
