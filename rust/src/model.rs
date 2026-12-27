//! Supported laptop model catalog (port of V0.3 `ModelCatalog`).

use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

use wmi::{Variant, WMIConnection};

use crate::models_generated::MODELS;
use crate::wmi_gb::variant_to_string;

pub const LIGHT_KEYBOARD: u8 = 1;
pub const LIGHT_BAR: u8 = 2;
pub const LIGHT_PROJECTION: u8 = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelInfo {
    pub name: String,
    pub code: String,
    pub fan_count: i32,
    pub lighting: u8,
    pub max_fans: i32,
}

impl ModelInfo {
    pub fn has_light_bar(&self) -> bool {
        self.lighting & LIGHT_BAR != 0
    }
    pub fn has_projection_light(&self) -> bool {
        self.lighting & LIGHT_PROJECTION != 0
    }
    pub fn is_light_bar_model(&self) -> bool {
        self.has_light_bar() || self.has_projection_light()
    }
    pub fn has_keyboard(&self) -> bool {
        self.lighting & LIGHT_KEYBOARD != 0
    }
}

static CURRENT: OnceLock<RwLock<Option<ModelInfo>>> = OnceLock::new();
static DETECTED_NAME: OnceLock<RwLock<String>> = OnceLock::new();

fn current_cell() -> &'static RwLock<Option<ModelInfo>> {
    CURRENT.get_or_init(|| RwLock::new(None))
}
fn detected_cell() -> &'static RwLock<String> {
    DETECTED_NAME.get_or_init(|| RwLock::new(String::new()))
}

pub fn current() -> Option<ModelInfo> {
    current_cell().read().ok().and_then(|g| g.clone())
}

pub fn detected_name() -> String {
    detected_cell().read().map(|g| g.clone()).unwrap_or_default()
}

fn normalize(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut space = false;
    for ch in value.trim().chars() {
        if ch.is_whitespace() {
            if !space {
                out.push(' ');
            }
            space = true;
        } else {
            for u in ch.to_uppercase() {
                out.push(u);
            }
            space = false;
        }
    }
    out
}

fn build_info(name: &str, code: &str) -> ModelInfo {
    let mut info = ModelInfo {
        name: name.to_string(),
        code: code.to_string(),
        fan_count: 2,
        max_fans: 4,
        lighting: LIGHT_KEYBOARD,
    };
    let n = normalize(name);
    let starts = |p: &str| n.starts_with(p);

    if starts("AORUS 17X AZ")
        || starts("AORUS 17X AX")
        || starts("AORUS 16 BSF")
        || starts("AORUS 16 BKF")
        || starts("AORUS 17 B")
        || starts("AORUS 17 9")
    {
        info.fan_count = 3;
    }

    if starts("AORUS 17X AZ")
        || starts("AORUS 17X AX")
        || starts("AORUS 15X A")
        || starts("AORUS 17 B")
        || starts("AORUS 17 9")
        || starts("AORUS 15 B")
        || starts("AORUS 15 9")
        || starts("AORUS 16 B")
    {
        info.lighting |= LIGHT_BAR;
    }

    if starts("AORUS 16X ") {
        info.lighting = LIGHT_KEYBOARD | LIGHT_PROJECTION;
    }
    info
}

pub fn find(model: &str) -> Option<ModelInfo> {
    if model.trim().is_empty() {
        return None;
    }
    let normalized = normalize(model);
    let mut best: Option<ModelInfo> = None;
    let mut best_len = 0usize;
    for (name, code) in MODELS {
        let candidate = normalize(name);
        if candidate == normalized {
            return Some(build_info(name, code));
        }
        if normalized.starts_with(&format!("{candidate} ")) || normalized.starts_with(&format!("{candidate}-")) {
            if candidate.len() > best_len {
                best_len = candidate.len();
                best = Some(build_info(name, code));
            }
        }
    }
    best
}

fn read_wmi_string(namespace: &str, query: &str, property: &str) -> Option<String> {
    let conn = WMIConnection::with_namespace_path(namespace).ok()?;
    let rows: Vec<HashMap<String, Variant>> = conn.raw_query(query).ok()?;
    for row in rows {
        if let Some(v) = row.get(property) {
            if let Some(s) = variant_to_string(v) {
                let t = s.trim().to_string();
                if !t.is_empty() {
                    return Some(t);
                }
            }
        }
    }
    None
}

pub fn read_model_wmi() -> Option<String> {
    if let Some(m) = read_wmi_string("root\\CIMV2", "SELECT Model FROM Win32_ComputerSystem", "Model") {
        return Some(m);
    }
    if let Some(m) = read_wmi_string("root\\CIMV2", "SELECT Name FROM Win32_ComputerSystemProduct", "Name") {
        return Some(m);
    }
    read_wmi_string("root\\CIMV2", "SELECT Product FROM Win32_BaseBoard", "Product")
}

/// Detect the model using the same WMI queries as V0.3. Returns the raw
/// detected name and detected model info (or an error string).
pub fn detect() -> Result<ModelInfo, (String, String)> {
    let raw = read_model_wmi().unwrap_or_default();
    if let Ok(mut g) = detected_cell().write() {
        *g = raw.clone();
    }
    if raw.trim().is_empty() {
        if let Ok(mut c) = current_cell().write() {
            *c = None;
        }
        return Err((raw, "model_not_detected".to_string()));
    }
    match find(&raw) {
        Some(info) => {
            crate::log::write(&format!("Detected model: {} ({})", info.name, info.code));
            if let Ok(mut c) = current_cell().write() {
                *c = Some(info.clone());
            }
            Ok(info)
        }
        None => {
            if let Ok(mut c) = current_cell().write() {
                *c = None;
            }
            Err((raw, "unsupported_model".to_string()))
        }
    }
}

pub fn display_name() -> String {
    if let Some(c) = current() {
        return c.name;
    }
    let d = detected_name();
    if d.is_empty() { "Unsupported model".to_string() } else { d }
}

pub fn cpu_name() -> String {
    static CPU: OnceLock<String> = OnceLock::new();
    CPU.get_or_init(|| {
        read_wmi_string("root\\CIMV2", "SELECT Name FROM Win32_Processor", "Name").unwrap_or_default()
    })
    .clone()
}

pub fn is_intel() -> bool {
    cpu_name().to_ascii_lowercase().contains("intel")
}

pub fn is_amd() -> bool {
    let n = cpu_name().to_ascii_lowercase();
    n.contains("amd") || n.contains("ryzen")
}

/// Parse a WMI model string into a synthetic model for tests.
pub fn catalog_count() -> usize {
    MODELS.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_known_capabilities() {
        let m = find("AORUS 15 9KF").unwrap();
        assert_eq!(m.code, "X5LBVF");
        assert_eq!(m.fan_count, 2);
        assert!(m.has_light_bar());
        let m = find("AORUS 17X AZG 2024").unwrap();
        assert_eq!(m.code, "X7XAVG");
        assert_eq!(m.fan_count, 3);
        assert!(m.has_light_bar());
        let m = find("AORUS 16X ASG 2024").unwrap();
        assert_eq!(m.lighting, LIGHT_KEYBOARD | LIGHT_PROJECTION);
        assert!(!m.has_light_bar());
        let m = find("AERO 16 OLED BSF").unwrap();
        assert_eq!(m.code, "P6PBVF");
        assert_eq!(m.fan_count, 2);
        assert!(!m.has_light_bar());
    }

    #[test]
    fn rejects_unknown_and_matches_suffix() {
        assert!(find("AORUS 15").is_none());
        assert!(find("Some Other Laptop").is_none());
        assert_eq!(find("AORUS 15 9KF-PRO").unwrap().code, "X5LBVF");
        assert_eq!(find("aorus   15 9kf").unwrap().name, "AORUS 15 9KF");
    }
}
