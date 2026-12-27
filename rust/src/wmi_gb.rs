//! GIGABYTE ACPI-WMI transport (`root\WMI`, `GB_WMIACPI_Get` / `GB_WMIACPI_Set`).
//!
//! This is a direct port of the V0.3 `GbWmi` layer. Every EC access goes
//! through the official GIGABYTE WMI provider; no driver or port I/O is used.

use std::collections::HashSet;

use wmi::{IWbemClassWrapper, Variant, WMIError, WMIConnection};

use crate::log;

const PROVIDER_IGNORED_ERRORS: [u32; 2] = [0x8004_1002, 0x8004_100F];

#[derive(Debug, Clone)]
pub struct GbError {
    pub message: String,
    pub provider_ignored: bool,
}

impl GbError {
    fn msg(message: impl Into<String>) -> Self {
        Self { message: message.into(), provider_ignored: false }
    }
}

impl std::fmt::Display for GbError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl From<WMIError> for GbError {
    fn from(e: WMIError) -> Self {
        let provider_ignored = matches!(&e, WMIError::HResultError { hres } if PROVIDER_IGNORED_ERRORS.contains(&(*hres as u32)));
        Self { message: e.to_string(), provider_ignored }
    }
}

pub struct GbWmi {
    conn: Option<WMIConnection>,
    get_path: String,
    set_path: String,
    get_class: Option<IWbemClassWrapper>,
    set_class: Option<IWbemClassWrapper>,
    instance_name: String,
    reported_set_errors: HashSet<String>,
    unsupported_getters: HashSet<String>,
    unsupported_setters: HashSet<String>,
}

// The WMI connection is only ever accessed while holding the owning
// `HardwareManager` mutex, on threads that joined the multithreaded apartment
// (`hardware::init_com_mta` / `run_on_mta`). The UI thread is an STA and must
// never touch this pointer directly (MTA calls from it fail with
// RPC_E_WRONG_THREAD / 0x8001010E).
unsafe impl Send for GbWmi {}

impl GbWmi {
    pub fn new() -> Self {
        Self {
            conn: None,
            get_path: String::new(),
            set_path: String::new(),
            get_class: None,
            set_class: None,
            instance_name: String::new(),
            reported_set_errors: HashSet::new(),
            unsupported_getters: HashSet::new(),
            unsupported_setters: HashSet::new(),
        }
    }

    pub fn is_connected(&self) -> bool {
        self.conn.is_some()
    }

    pub fn instance_name(&self) -> &str {
        &self.instance_name
    }

    pub fn reset(&mut self) {
        self.conn = None;
        self.get_class = None;
        self.set_class = None;
        self.get_path.clear();
        self.set_path.clear();
    }

    pub fn try_connect(&mut self) -> Result<(), String> {
        self.reset();
        match self.connect_internal() {
            Ok(()) => Ok(()),
            Err(e) => {
                self.reset();
                Err(e.message)
            }
        }
    }

    fn connect_internal(&mut self) -> Result<(), GbError> {
        // Ensure COM is initialized in the multithreaded apartment on whichever
        // worker thread performs the connection. MTA interface pointers may be
        // used from any MTA thread, which is how the poll and independent-fan
        // threads share this connection under a mutex.
        #[cfg(windows)]
        unsafe {
            windows_sys::Win32::System::Com::CoInitializeEx(
                std::ptr::null(),
                windows_sys::Win32::System::Com::COINIT_MULTITHREADED as u32,
            );
        }
        let conn = WMIConnection::with_namespace_path("root\\WMI")
            .map_err(|e| GbError::msg(format!("WMI root\\WMI: {e}")))?;

        let (get_path, instance_name) = find_instance(&conn, "GB_WMIACPI_Get")?;
        let (set_path, _) = find_instance(&conn, "GB_WMIACPI_Set")?;
        let get_class = conn
            .get_object("GB_WMIACPI_Get")
            .map_err(|e| GbError::msg(format!("GB_WMIACPI_Get class: {e}")))?;
        let set_class = conn
            .get_object("GB_WMIACPI_Set")
            .map_err(|e| GbError::msg(format!("GB_WMIACPI_Set class: {e}")))?;

        self.conn = Some(conn);
        self.get_path = get_path;
        self.set_path = set_path;
        self.get_class = Some(get_class);
        self.set_class = Some(set_class);
        self.instance_name = instance_name;
        Ok(())
    }

    fn ensure_connected(&mut self) -> Result<(), GbError> {
        if self.conn.is_none() {
            self.connect_internal()?;
        }
        Ok(())
    }

    pub fn probe(&mut self) -> Result<(), String> {
        self.try_connect()?;
        let mut value = 0;
        if self.try_get_int("getCpuTemp", &mut value) || self.try_get_int("getRpm1", &mut value) {
            return Ok(());
        }
        Err("The controller did not answer the read request.".to_string())
    }

    pub fn get_int(&mut self, method: &str) -> Result<i32, GbError> {
        self.ensure_connected()?;
        let conn = self.conn.as_ref().unwrap();
        let out = conn
            .exec_method(&self.get_path, method, None)
            .map_err(|e| GbError::from(e))?
            .ok_or_else(|| GbError::msg(format!("WMI method {method} returned no result.")))?;
        let value = out
            .get_property("Data")
            .map_err(|e| GbError::msg(format!("WMI method {method} returned no Data: {e}")))?;
        variant_to_i64(&value)
            .ok_or_else(|| GbError::msg(format!("WMI method {method} returned an empty value.")))
            .map(|v| v as i32)
    }

    pub fn try_get_int(&mut self, method: &str, value: &mut i32) -> bool {
        match self.get_int(method) {
            Ok(v) => {
                *value = v;
                true
            }
            Err(e) => {
                log::write(&format!("ERROR: Getter {method} | {}", e.message));
                false
            }
        }
    }

    pub fn try_get_int_quiet(&mut self, method: &str, value: &mut i32) -> bool {
        match self.get_int(method) {
            Ok(v) => {
                *value = v;
                true
            }
            Err(_) => false,
        }
    }

    pub fn try_get_int_optional(&mut self, method: &str, value: &mut i32) -> bool {
        if self.unsupported_getters.contains(method) {
            return false;
        }
        match self.get_int(method) {
            Ok(v) => {
                *value = v;
                true
            }
            Err(_) => {
                self.unsupported_getters.insert(method.to_string());
                false
            }
        }
    }

    pub fn get_fan_point(&mut self, index: i32) -> Result<(i32, i32), GbError> {
        self.ensure_connected()?;
        let get_class = self.get_class.as_ref().unwrap();
        let sig = get_class
            .get_method("GetFanIndexValue")
            .map_err(GbError::from)?
            .ok_or_else(|| GbError::msg("GetFanIndexValue is not available."))?;
        let input = sig.spawn_instance().map_err(GbError::from)?;
        input
            .put_property("Index", Variant::UI1((index & 0xFF) as u8))
            .map_err(GbError::from)?;
        let conn = self.conn.as_ref().unwrap();
        let out = conn
            .exec_method(&self.get_path, "GetFanIndexValue", Some(&input))
            .map_err(GbError::from)?
            .ok_or_else(|| GbError::msg("GetFanIndexValue returned no result."))?;
        let temperature = out
            .get_property("Temperture")
            .ok()
            .and_then(|v| variant_to_i64(&v))
            .ok_or_else(|| GbError::msg("GetFanIndexValue returned no temperature."))?;
        let value = out
            .get_property("Value")
            .ok()
            .and_then(|v| variant_to_i64(&v))
            .ok_or_else(|| GbError::msg("GetFanIndexValue returned no value."))?;
        Ok((temperature as i32, value as i32))
    }

    pub fn set_fan_point(&mut self, index: i32, temperature: i32, value: i32) -> Result<(), GbError> {
        self.set_fan_point_named("SetFanIndexValue", index, temperature, value)
    }

    pub fn try_set_fan_point(&mut self, method: &str, index: i32, temperature: i32, value: i32) -> bool {
        if self.unsupported_setters.contains(method) {
            return false;
        }
        match self.set_fan_point_named(method, index, temperature, value) {
            Ok(()) => true,
            Err(_) => {
                self.unsupported_setters.insert(method.to_string());
                false
            }
        }
    }

    fn set_fan_point_named(&mut self, method: &str, index: i32, temperature: i32, value: i32) -> Result<(), GbError> {
        self.ensure_connected()?;
        let set_class = self.set_class.as_ref().unwrap();
        let sig = match set_class.get_method(method).map_err(GbError::from)? {
            Some(s) => s,
            None => return Err(GbError::msg(format!("{method} is not available."))),
        };
        let input = sig.spawn_instance().map_err(GbError::from)?;
        input.put_property("Index", Variant::UI1((index & 0xFF) as u8)).map_err(GbError::from)?;
        input.put_property("Temperture", Variant::UI1((temperature & 0xFF) as u8)).map_err(GbError::from)?;
        input.put_property("Value", Variant::UI1((value & 0xFF) as u8)).map_err(GbError::from)?;
        self.invoke_set(method, &input)
    }

    pub fn set(&mut self, method: &str, data: i32) -> Result<(), GbError> {
        self.ensure_connected()?;
        let set_class = self.set_class.as_ref().unwrap();
        let sig = match set_class.get_method(method).map_err(GbError::from)? {
            Some(s) => s,
            None => return Err(GbError::msg(format!("WMI method {method} is not available."))),
        };
        let input = sig.spawn_instance().map_err(GbError::from)?;
        let variant = data_variant_for(method, data);
        input.put_property("Data", variant).map_err(GbError::from)?;
        self.invoke_set(method, &input)
    }

    pub fn try_set(&mut self, method: &str, data: i32) -> Result<(), String> {
        match self.set(method, data) {
            Ok(()) => Ok(()),
            Err(e) => {
                log::write(&format!("ERROR: Setter {method} | {}", e.message));
                Err(e.message)
            }
        }
    }

    pub fn try_set_optional(&mut self, method: &str, data: i32) -> bool {
        if self.unsupported_setters.contains(method) {
            return false;
        }
        match self.set(method, data) {
            Ok(()) => true,
            Err(_) => {
                self.unsupported_setters.insert(method.to_string());
                false
            }
        }
    }

    fn invoke_set(&mut self, method: &str, input: &IWbemClassWrapper) -> Result<(), GbError> {
        let conn = self.conn.as_ref().unwrap();
        let result = conn.exec_method(&self.set_path, method, Some(input));
        match result {
            Ok(Some(out)) => {
                if let Ok(Variant::Bool(false)) = out.get_property("ReturnValue") {
                    return Err(GbError::msg(format!("WMI method {method} returned False.")));
                }
                Ok(())
            }
            Ok(None) => Ok(()),
            Err(e) => {
                let err = GbError::from(e);
                if err.provider_ignored {
                    let key = format!("{method}/{:08X}", PROVIDER_IGNORED_ERRORS[0]);
                    if self.reported_set_errors.insert(key) {
                        log::write(&format!(
                            "WMI {method}: provider returned 0x80041002/0x8004100F (command applied)"
                        ));
                    }
                    Ok(())
                } else {
                    Err(err)
                }
            }
        }
    }
}

fn data_variant_for(method: &str, data: i32) -> Variant {
    match method {
        "SetPfmParameter1" | "SetPfmParameter2" | "SetPfmParameter3" | "SetApuParameter1"
        | "SetApuParameter2" | "SetApuParameter3" => Variant::UI4(data as u32),
        "SetBatteryNCM" => Variant::UI2(data as u16),
        _ => Variant::UI1((data & 0xFF) as u8),
    }
}

fn find_instance(conn: &WMIConnection, class: &str) -> Result<(String, String), GbError> {
    let query = format!("SELECT * FROM {class}");
    let items = conn.exec_query(&query).map_err(GbError::from)?;
    let mut fallback: Option<(String, String)> = None;
    for item in items {
        let obj = item.map_err(GbError::from)?;
        let name = obj
            .get_property("InstanceName")
            .ok()
            .and_then(|v| variant_to_string(&v))
            .unwrap_or_default();
        let path = obj.path().unwrap_or_else(|_| class.to_string());
        if name.to_ascii_uppercase().contains("DCK_0") {
            return Ok((path, name));
        }
        if fallback.is_none() {
            fallback = Some((path, name));
        }
    }
    fallback.ok_or_else(|| {
        GbError::msg(format!(
            "The GIGABYTE WMI interface was not found ({class}). Install the ACPI MOF component (acpimof) or run the Gigabyte Lite installer."
        ))
    })
}

pub fn variant_to_i64(v: &Variant) -> Option<i64> {
    match v {
        Variant::I1(x) => Some(*x as i64),
        Variant::I2(x) => Some(*x as i64),
        Variant::I4(x) => Some(*x as i64),
        Variant::I8(x) => Some(*x),
        Variant::UI1(x) => Some(*x as i64),
        Variant::UI2(x) => Some(*x as i64),
        Variant::UI4(x) => Some(*x as i64),
        Variant::UI8(x) => Some(*x as i64),
        Variant::Bool(b) => Some(if *b { 1 } else { 0 }),
        Variant::String(s) => s.trim().parse::<i64>().ok(),
        Variant::R4(x) => Some(*x as i64),
        Variant::R8(x) => Some(*x as i64),
        _ => None,
    }
}

pub fn variant_to_string(v: &Variant) -> Option<String> {
    match v {
        Variant::String(s) => Some(s.clone()),
        Variant::Empty | Variant::Null => None,
        other => variant_to_i64(other).map(|n| n.to_string()),
    }
}
