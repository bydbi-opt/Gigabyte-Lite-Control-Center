//! Persistent settings (schema v7), compatible with V0.3 schema v5 and V1.0
//! schema v6 files.

use serde::{Deserialize, Deserializer, Serialize};
use std::fs;
use std::path::Path;
use std::sync::Mutex;

use crate::i18n;
use crate::log;

pub const SETTINGS_VERSION: i32 = 7;
pub const MAX_PAGE: i32 = 8;
pub const MAX_CURVE_PRESETS: usize = 8;
pub const MAX_APP_RULES: usize = 16;
pub const MAX_SCHEDULE_RULES: usize = 8;
/// Bits 0..6 select Monday..Sunday in `ScheduleRule::days_mask`.
pub const ALL_DAYS_MASK: i32 = 0x7F;

pub static SAVE_LOCK: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Feature {
    EcRead,
    Fans,
    Mux,
    Lighting,
    Battery,
}

impl Feature {
    pub const ALL: [Feature; 5] = [Feature::EcRead, Feature::Fans, Feature::Mux, Feature::Lighting, Feature::Battery];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeatureState {
    Unknown = 0,
    Passed = 1,
    Failed = 2,
}

impl FeatureState {
    pub fn from_i32(v: i32) -> Self {
        match v { 1 => Self::Passed, 2 => Self::Failed, _ => Self::Unknown }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct CurvePreset {
    pub name: String,
    pub cpu_temps: Vec<i32>,
    pub cpu_duties: Vec<i32>,
    pub gpu_temps: Vec<i32>,
    pub gpu_duties: Vec<i32>,
}

impl Default for CurvePreset {
    fn default() -> Self {
        Self { name: String::new(), cpu_temps: Vec::new(), cpu_duties: Vec::new(), gpu_temps: Vec::new(), gpu_duties: Vec::new() }
    }
}

/// V1.1: bind a profile to an executable name. Rules are checked in list
/// order and the first enabled matching rule wins.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct AppProfileRule {
    pub enabled: bool,
    pub exe: String,
    pub profile: i32,
}

impl Default for AppProfileRule {
    fn default() -> Self {
        Self { enabled: true, exe: String::new(), profile: 3 }
    }
}

/// V1.1: apply a profile during selected weekdays and a local time range.
/// `days_mask` bits 0..6 = Monday..Sunday and refer to the day the range
/// starts, so an overnight range (start > end) belongs to its start day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct ScheduleRule {
    pub enabled: bool,
    pub days_mask: i32,
    pub start_min: i32,
    pub end_min: i32,
    pub profile: i32,
}

impl Default for ScheduleRule {
    fn default() -> Self {
        // 23:00-08:00 every day with the Quiet profile.
        Self { enabled: true, days_mask: ALL_DAYS_MASK, start_min: 23 * 60, end_min: 8 * 60, profile: 1 }
    }
}

fn de_version<'de, D: Deserializer<'de>>(d: D) -> Result<i32, D::Error> {
    Ok(Option::<i32>::deserialize(d).unwrap_or(None).unwrap_or(0))
}

fn de_any_string<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(match v {
        serde_json::Value::String(s) => s,
        serde_json::Value::Null => String::new(),
        other => other.to_string(),
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct Settings {
    #[serde(deserialize_with = "de_version")]
    pub settings_version: i32,
    pub language: String,
    pub language_selected: bool,
    pub test_offer_answered: bool,
    pub test_ec_read: i32,
    pub test_fans: i32,
    pub test_mux: i32,
    pub test_lighting: i32,
    pub test_battery: i32,

    pub fan_mode: i32,
    pub fan_fixed_percent: i32,
    pub curve_temps: Vec<i32>,
    pub curve_duties: Vec<i32>,
    pub fan_control_type: i32,
    pub independent_cpu_temps: Vec<i32>,
    pub independent_cpu_duties: Vec<i32>,
    pub independent_gpu_temps: Vec<i32>,
    pub independent_gpu_duties: Vec<i32>,

    pub power_mode: i32,
    pub charge_limit: i32,

    pub rgb_effect: i32,
    pub rgb_color: i32,
    pub rgb_brightness: i32,
    pub rgb_speed: i32,
    pub rgb_direction: i32,
    pub zone_left_r: i32,
    pub zone_left_g: i32,
    pub zone_left_b: i32,
    pub zone_center_r: i32,
    pub zone_center_g: i32,
    pub zone_center_b: i32,
    pub zone_right_r: i32,
    pub zone_right_g: i32,
    pub zone_right_b: i32,
    pub zone_brightness: i32,

    pub light_bar_enabled: bool,
    pub light_bar_effect: i32,
    pub light_bar_color: i32,
    pub light_bar_brightness: i32,
    pub light_bar_speed: i32,
    pub light_bar_direction: i32,
    pub light_bar_custom_r: i32,
    pub light_bar_custom_g: i32,
    pub light_bar_custom_b: i32,
    pub keyboard_rgb_enabled: bool,

    pub active_profile: i32,
    pub pl1_target: i32,
    pub pl2_target: i32,

    pub minimize_to_tray: bool,
    pub apply_rgb_on_start: bool,
    pub restore_fan_on_start: bool,
    pub show_temps_in_tray: bool,
    pub hotkeys_enabled: bool,
    pub auto_check_updates: bool,
    #[serde(deserialize_with = "de_any_string")]
    pub last_update_check_utc: String,
    pub skipped_update_version: String,
    pub last_page: i32,

    // --- V0.4 additions ---
    pub thermal_alert_enabled: bool,
    pub thermal_alert_temp: i32,
    pub emergency_fan_override: bool,
    pub custom_curve_presets: Vec<CurvePreset>,

    // --- V1.1 additions ---
    /// Master switch for V1.1 automation. All individual rules default to
    /// off/empty, so existing settings produce no behaviour change.
    pub automation_enabled: bool,
    pub auto_ac_enabled: bool,
    pub auto_ac_profile: i32,
    pub auto_battery_profile: i32,
    pub app_profile_rules: Vec<AppProfileRule>,
    pub schedule_rules: Vec<ScheduleRule>,
}

impl Default for Settings {
    fn default() -> Self {
        let mut s = Self {
            settings_version: SETTINGS_VERSION,
            language: "en".into(),
            language_selected: false,
            test_offer_answered: false,
            test_ec_read: 0,
            test_fans: 0,
            test_mux: 0,
            test_lighting: 0,
            test_battery: 0,
            fan_mode: 0,
            fan_fixed_percent: 60,
            curve_temps: vec![45, 48, 51, 54, 57, 60, 63, 66, 69, 72, 76, 80, 84, 88, 92],
            curve_duties: vec![30, 32, 34, 36, 38, 40, 44, 48, 52, 56, 60, 68, 76, 84, 92],
            fan_control_type: 0,
            independent_cpu_temps: vec![40, 44, 48, 52, 56, 60, 64, 68, 72, 76, 80, 84, 88, 92, 96],
            independent_cpu_duties: vec![25, 27, 30, 34, 39, 45, 52, 60, 68, 76, 84, 90, 95, 98, 100],
            independent_gpu_temps: vec![35, 40, 45, 50, 55, 60, 65, 70, 75, 78, 81, 84, 87, 90, 95],
            independent_gpu_duties: vec![25, 25, 27, 30, 34, 40, 48, 56, 66, 72, 79, 86, 92, 97, 100],
            power_mode: 0,
            charge_limit: 100,
            rgb_effect: 1,
            rgb_color: 7,
            rgb_brightness: 60,
            rgb_speed: 50,
            rgb_direction: 1,
            zone_left_r: 255, zone_left_g: 0, zone_left_b: 0,
            zone_center_r: 0, zone_center_g: 255, zone_center_b: 0,
            zone_right_r: 0, zone_right_g: 0, zone_right_b: 255,
            zone_brightness: 60,
            light_bar_enabled: true,
            light_bar_effect: 1,
            light_bar_color: 7,
            light_bar_brightness: 60,
            light_bar_speed: 50,
            light_bar_direction: 1,
            light_bar_custom_r: 255, light_bar_custom_g: 255, light_bar_custom_b: 255,
            keyboard_rgb_enabled: true,
            active_profile: 0,
            pl1_target: 0,
            pl2_target: 0,
            minimize_to_tray: true,
            apply_rgb_on_start: true,
            restore_fan_on_start: true,
            show_temps_in_tray: true,
            hotkeys_enabled: true,
            auto_check_updates: true,
            last_update_check_utc: String::new(),
            skipped_update_version: String::new(),
            last_page: 0,
            thermal_alert_enabled: false,
            thermal_alert_temp: 90,
            emergency_fan_override: false,
            custom_curve_presets: Vec::new(),
            automation_enabled: true,
            auto_ac_enabled: false,
            auto_ac_profile: 2,
            auto_battery_profile: 1,
            app_profile_rules: Vec::new(),
            schedule_rules: Vec::new(),
        };
        s.normalize();
        s
    }
}

impl Settings {
    pub fn new() -> Self { Self::default() }

    pub fn clamp(v: i32, lo: i32, hi: i32) -> i32 { v.max(lo).min(hi) }

    pub fn feature_state(&self, f: Feature) -> FeatureState {
        FeatureState::from_i32(match f {
            Feature::EcRead => self.test_ec_read,
            Feature::Fans => self.test_fans,
            Feature::Mux => self.test_mux,
            Feature::Lighting => self.test_lighting,
            Feature::Battery => self.test_battery,
        })
    }

    pub fn set_feature_state(&mut self, f: Feature, s: FeatureState) {
        let v = s as i32;
        match f {
            Feature::EcRead => self.test_ec_read = v,
            Feature::Fans => self.test_fans = v,
            Feature::Mux => self.test_mux = v,
            Feature::Lighting => self.test_lighting = v,
            Feature::Battery => self.test_battery = v,
        }
    }

    pub fn passed(&self, f: Feature) -> bool { self.feature_state(f) == FeatureState::Passed }

    fn normalize_curve_pair(temps: &mut Vec<i32>, duties: &mut Vec<i32>, dt: [i32; 15], dd: [i32; 15]) {
        if temps.len() != 15 || duties.len() != 15 {
            *temps = dt.to_vec();
            *duties = dd.to_vec();
            return;
        }
        for i in 0..15 {
            temps[i] = Self::clamp(temps[i], 30, 100);
            duties[i] = Self::clamp(duties[i], 25, 100);
            if i > 0 {
                temps[i] = temps[i].max(temps[i - 1]);
                duties[i] = duties[i].max(duties[i - 1]);
            }
        }
    }

    pub fn normalize(&mut self) {
        self.language = i18n::normalize_code(&self.language).to_string();
        self.test_ec_read = Self::norm_state(self.test_ec_read);
        self.test_fans = Self::norm_state(self.test_fans);
        self.test_mux = Self::norm_state(self.test_mux);
        self.test_lighting = Self::norm_state(self.test_lighting);
        self.test_battery = Self::norm_state(self.test_battery);
        self.active_profile = Self::clamp(self.active_profile, 0, 4);
        self.pl1_target = Self::clamp(self.pl1_target, 0, 250);
        self.pl2_target = Self::clamp(self.pl2_target, 0, 300);
        if self.pl2_target > 0 && self.pl2_target < self.pl1_target { self.pl2_target = self.pl1_target; }

        Self::normalize_curve_pair(&mut self.curve_temps, &mut self.curve_duties,
            [45, 48, 51, 54, 57, 60, 63, 66, 69, 72, 76, 80, 84, 88, 92],
            [30, 32, 34, 36, 38, 40, 44, 48, 52, 56, 60, 68, 76, 84, 92]);
        Self::normalize_curve_pair(&mut self.independent_cpu_temps, &mut self.independent_cpu_duties,
            [40, 44, 48, 52, 56, 60, 64, 68, 72, 76, 80, 84, 88, 92, 96],
            [25, 27, 30, 34, 39, 45, 52, 60, 68, 76, 84, 90, 95, 98, 100]);
        Self::normalize_curve_pair(&mut self.independent_gpu_temps, &mut self.independent_gpu_duties,
            [35, 40, 45, 50, 55, 60, 65, 70, 75, 78, 81, 84, 87, 90, 95],
            [25, 25, 27, 30, 34, 40, 48, 56, 66, 72, 79, 86, 92, 97, 100]);

        self.fan_control_type = Self::clamp(self.fan_control_type, 0, 1);
        self.charge_limit = if self.charge_limit == 60 || self.charge_limit == 80 { self.charge_limit } else { 100 };
        self.power_mode = Self::clamp(self.power_mode, 0, 2);
        self.fan_mode = Self::clamp(self.fan_mode, 0, 5);
        self.rgb_effect = if matches!(self.rgb_effect, 1 | 2 | 3 | 4 | 5 | 6 | 7 | 9) { self.rgb_effect } else { 1 };
        self.rgb_color = if (1..=8).contains(&self.rgb_color) { self.rgb_color } else { 7 };
        self.rgb_brightness = Self::clamp(self.rgb_brightness, 0, 100);
        self.rgb_speed = Self::clamp(self.rgb_speed, 0, 100);
        self.rgb_direction = Self::clamp(self.rgb_direction, 1, 4);
        self.zone_left_r = Self::clamp(self.zone_left_r, 0, 255);
        self.zone_left_g = Self::clamp(self.zone_left_g, 0, 255);
        self.zone_left_b = Self::clamp(self.zone_left_b, 0, 255);
        self.zone_center_r = Self::clamp(self.zone_center_r, 0, 255);
        self.zone_center_g = Self::clamp(self.zone_center_g, 0, 255);
        self.zone_center_b = Self::clamp(self.zone_center_b, 0, 255);
        self.zone_right_r = Self::clamp(self.zone_right_r, 0, 255);
        self.zone_right_g = Self::clamp(self.zone_right_g, 0, 255);
        self.zone_right_b = Self::clamp(self.zone_right_b, 0, 255);
        self.zone_brightness = Self::clamp(self.zone_brightness, 0, 100);
        let lbe = self.light_bar_effect;
        self.light_bar_effect = if (1..=24).contains(&lbe) || (51..=67).contains(&lbe) { lbe } else { 1 };
        self.light_bar_color = if (1..=8).contains(&self.light_bar_color) { self.light_bar_color } else { 7 };
        self.light_bar_brightness = Self::clamp(self.light_bar_brightness, 0, 100);
        self.light_bar_speed = Self::clamp(self.light_bar_speed, 0, 100);
        self.light_bar_direction = Self::clamp(self.light_bar_direction, 1, 4);
        self.light_bar_custom_r = Self::clamp(self.light_bar_custom_r, 0, 255);
        self.light_bar_custom_g = Self::clamp(self.light_bar_custom_g, 0, 255);
        self.light_bar_custom_b = Self::clamp(self.light_bar_custom_b, 0, 255);
        self.last_page = Self::clamp(self.last_page, 0, MAX_PAGE);
        self.fan_fixed_percent = Self::clamp(self.fan_fixed_percent, 25, 100);
        self.thermal_alert_temp = Self::clamp(if self.thermal_alert_temp == 0 { 90 } else { self.thermal_alert_temp }, 60, 105);
        self.custom_curve_presets.truncate(MAX_CURVE_PRESETS);
        let mut presets = Vec::new();
        for mut p in self.custom_curve_presets.drain(..) {
            Self::normalize_curve_pair(&mut p.cpu_temps, &mut p.cpu_duties,
                [40, 44, 48, 52, 56, 60, 64, 68, 72, 76, 80, 84, 88, 92, 96],
                [25, 27, 30, 34, 39, 45, 52, 60, 68, 76, 84, 90, 95, 98, 100]);
            Self::normalize_curve_pair(&mut p.gpu_temps, &mut p.gpu_duties,
                [35, 40, 45, 50, 55, 60, 65, 70, 75, 78, 81, 84, 87, 90, 95],
                [25, 25, 27, 30, 34, 40, 48, 56, 66, 72, 79, 86, 92, 97, 100]);
            p.name = p.name.trim().chars().take(32).collect::<String>();
            if p.name.is_empty() { p.name = format!("Preset {}", presets.len() + 1); }
            presets.push(p);
        }
        self.custom_curve_presets = presets;

        // V1.1 automation rules.
        if !(1..=4).contains(&self.auto_ac_profile) { self.auto_ac_profile = 2; }
        if !(1..=4).contains(&self.auto_battery_profile) { self.auto_battery_profile = 1; }
        let mut app_rules = Vec::new();
        for rule in self.app_profile_rules.drain(..) {
            if app_rules.len() >= MAX_APP_RULES { break; }
            let exe = crate::automation::normalize_exe(&rule.exe);
            if exe.is_empty() { continue; }
            let profile = if (1..=4).contains(&rule.profile) { rule.profile } else { 3 };
            app_rules.push(AppProfileRule { enabled: rule.enabled, exe, profile });
        }
        self.app_profile_rules = app_rules;
        let mut schedule_rules = Vec::new();
        for mut rule in self.schedule_rules.drain(..) {
            if schedule_rules.len() >= MAX_SCHEDULE_RULES { break; }
            rule.days_mask &= ALL_DAYS_MASK;
            rule.start_min = Self::clamp(rule.start_min, 0, 1439);
            rule.end_min = Self::clamp(rule.end_min, 0, 1439);
            if !(1..=4).contains(&rule.profile) { rule.profile = 1; }
            schedule_rules.push(rule);
        }
        self.schedule_rules = schedule_rules;
    }

    /// Apply schema migrations in place, from `from_version` to the current
    /// schema. Pure data transformation so it can be unit tested directly.
    pub fn migrate_from(&mut self, from_version: i32) {
        let mut v = from_version;
        if v < 2 { self.restore_fan_on_start = true; self.apply_rgb_on_start = true; v = 2; }
        if v < 3 { self.language_selected = true; self.test_offer_answered = false; self.keyboard_rgb_enabled = true; v = 3; }
        if v < 4 { self.fan_control_type = 0; v = 4; }
        if v < 5 {
            if self.last_page == 4 { self.last_page = 5; } else if self.last_page == 5 { self.last_page = 6; }
            v = 5;
        }
        if v < 6 {
            // V0.4 inserts the Telemetry page at index 1, so every old
            // page after Overview shifts by one (Fans 1->2 ... Settings 6->7).
            if self.last_page >= 1 {
                self.last_page += 1;
            }
            v = 6;
        }
        if v < 7 {
            // V1.1 inserts the Automation page at index 7, before Settings
            // (Settings 7->8). Earlier pages keep their indices.
            if self.last_page >= 7 {
                self.last_page += 1;
            }
            v = 7;
        }
        let _ = v;
        self.settings_version = SETTINGS_VERSION;
    }

    fn norm_state(v: i32) -> i32 { if v == 1 || v == 2 { v } else { 0 } }

    /// Read from settings.json, .bak, .tmp or the legacy AorusLite location.
    pub fn load() -> Self {
        let path = log::settings_path();
        let legacy = log::legacy_settings_path();
        let candidates = [
            path.clone(),
            path.with_extension("json.bak"),
            path.with_extension("json.tmp"),
            legacy.clone(),
            legacy.with_extension("json.bak"),
        ];
        let mut last_err: Option<String> = None;
        for candidate in &candidates {
            if !candidate.exists() { continue; }
            let text = match fs::read_to_string(candidate) {
                Ok(t) => t,
                Err(e) => { last_err = Some(format!("{}: {e}", candidate.display())); continue; }
            };
            let mut s: Settings = match serde_json::from_str(&text) {
                Ok(s) => s,
                Err(e) => { last_err = Some(format!("{}: {e}", candidate.display())); continue; }
            };
            let migrated = candidate != &path || s.settings_version < SETTINGS_VERSION;
            let from_version = s.settings_version;
            s.migrate_from(from_version);
            s.normalize();
            if migrated {
                log::write(&format!("Settings loaded from {} (migrated to v{SETTINGS_VERSION})", candidate.display()));
                s.save();
            }
            return s;
        }
        if let Some(e) = last_err { log::write(&format!("ERROR: Failed to read settings: {e}")); }
        Settings::default()
    }

    pub fn save(&self) {
        let _guard = SAVE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut copy = self.clone();
        copy.normalize();
        copy.settings_version = SETTINGS_VERSION;
        let json = match serde_json::to_string(&copy) {
            Ok(j) => j,
            Err(e) => { log::error("Failed to serialize settings", e); return; }
        };
        let path = log::settings_path();
        if let Some(dir) = path.parent() { let _ = fs::create_dir_all(dir); }
        let tmp = path.with_extension("json.tmp");
        let bak = path.with_extension("json.bak");
        let mut last: Option<String> = None;
        for attempt in 0..4 {
            let result = (|| -> std::io::Result<()> {
                fs::write(&tmp, json.as_bytes())?;
                if path.exists() {
                    let _ = fs::copy(&path, &bak);
                }
                fs::rename(&tmp, &path)?;
                Ok(())
            })();
            if result.is_ok() { return; }
            if let Err(e) = result { last = Some(e.to_string()); }
            std::thread::sleep(std::time::Duration::from_millis(60 + attempt * 60));
        }
        let _ = fs::remove_file(&tmp);
        log::write(&format!("ERROR: Failed to save settings | {}", last.unwrap_or_default()));
    }

    /// Timestamp in the format understood by V0.3's JavaScriptSerializer
    /// (`/Date(ms)/`), keeping shared settings backward compatible.
    pub fn date_ms_now() -> String {
        let ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        format!("/Date({ms})/")
    }

    pub fn iso_now() -> String {
        #[cfg(windows)]
        unsafe {
            let mut st: windows_sys::Win32::Foundation::SYSTEMTIME = std::mem::zeroed();
            windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut st);
            return format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}", st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond);
        }
        #[allow(unreachable_code)]
        String::new()
    }
}

pub fn save_atomic_json<T: Serialize>(path: &Path, value: &T) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    let data = serde_json::to_vec(value).map_err(std::io::Error::other)?;
    fs::write(&tmp, data)?;
    if path.exists() { let _ = fs::remove_file(path); }
    fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const V03_SAMPLE: &str = r#"{"SettingsVersion":5,"Language":"ru","LanguageSelected":true,"TestOfferAnswered":true,"TestEcRead":1,"TestFans":1,"TestMux":1,"TestLighting":1,"TestBattery":1,"FanMode":2,"FanFixedPercent":60,"CurveTemps":[45,48,51,54,57,60,63,66,69,72,76,80,84,88,92],"CurveDuties":[30,32,34,36,38,40,44,48,52,56,60,68,76,84,92],"FanControlType":1,"IndependentCpuTemps":[40,44,48,52,56,60,64,68,72,76,80,84,88,92,96],"IndependentCpuDuties":[25,25,27,30,35,42,51,61,71,80,88,94,97,99,100],"IndependentGpuTemps":[35,40,45,50,55,60,65,70,75,78,81,84,87,90,95],"IndependentGpuDuties":[25,25,25,28,33,42,53,65,78,85,91,95,98,100,100],"PowerMode":1,"ChargeLimit":60,"RgbEffect":1,"RgbColor":7,"RgbBrightness":60,"RgbSpeed":50,"RgbDirection":1,"ZoneLeftR":246,"ZoneLeftG":220,"ZoneLeftB":43,"ZoneCenterR":80,"ZoneCenterG":167,"ZoneCenterB":192,"ZoneRightR":112,"ZoneRightG":22,"ZoneRightB":234,"ZoneBrightness":60,"LightBarEnabled":false,"LightBarEffect":1,"LightBarColor":7,"LightBarBrightness":60,"LightBarSpeed":50,"LightBarDirection":1,"LightBarCustomR":255,"LightBarCustomG":255,"LightBarCustomB":255,"KeyboardRgbEnabled":false,"ActiveProfile":3,"Pl1Target":75,"Pl2Target":122,"MinimizeToTray":true,"ApplyRgbOnStart":true,"RestoreFanOnStart":true,"ShowTempsInTray":true,"HotkeysEnabled":true,"AutoCheckUpdates":true,"LastUpdateCheckUtc":"\/Date(1798292493820)\/","SkippedUpdateVersion":"","LastPage":1}"#;

    #[test]
    fn reads_v03_pascal_case_settings() {
        let mut s: Settings = serde_json::from_str(V03_SAMPLE).expect("parse V0.3 settings");
        assert_eq!(s.settings_version, 5);
        assert_eq!(s.language, "ru");
        assert_eq!(s.fan_control_type, 1);
        assert_eq!(s.independent_cpu_duties, vec![25, 25, 27, 30, 35, 42, 51, 61, 71, 80, 88, 94, 97, 99, 100]);
        assert_eq!(s.independent_gpu_duties, vec![25, 25, 25, 28, 33, 42, 53, 65, 78, 85, 91, 95, 98, 100, 100]);
        assert_eq!(s.zone_left_r, 246);
        assert_eq!(s.zone_center_g, 167);
        assert_eq!(s.zone_right_b, 234);
        assert!(!s.light_bar_enabled);
        assert!(!s.keyboard_rgb_enabled);
        assert_eq!(s.active_profile, 3);
        assert_eq!(s.pl1_target, 75);
        assert_eq!(s.pl2_target, 122);
        assert_eq!(s.last_update_check_utc, "/Date(1798292493820)/");
        assert_eq!(s.last_page, 1);
        // V0.4/automation defaults arrive through serde.
        assert!(!s.thermal_alert_enabled);
        assert_eq!(s.thermal_alert_temp, 90);
        assert!(!s.emergency_fan_override);
        assert!(s.automation_enabled);
        assert!(!s.auto_ac_enabled);
        assert_eq!(s.auto_ac_profile, 2);
        assert_eq!(s.auto_battery_profile, 1);
        assert!(s.app_profile_rules.is_empty());
        assert!(s.schedule_rules.is_empty());
        // v5 -> v6 page remap: Fans 1 -> 2. v6 -> v7 only shifts Settings.
        let from = s.settings_version;
        assert_eq!(from, 5);
        s.migrate_from(from);
        s.normalize();
        assert_eq!(s.last_page, 2);
        assert_eq!(s.settings_version, SETTINGS_VERSION);
        assert_eq!(s.settings_version, 7);
    }

    #[test]
    fn serializes_pascal_case_for_v03_compatibility() {
        let s = Settings::default();
        let v: serde_json::Value = serde_json::to_value(&s).unwrap();
        for key in [
            "SettingsVersion", "Language", "LanguageSelected", "FanMode", "FanFixedPercent",
            "CurveTemps", "FanControlType", "IndependentCpuDuties", "PowerMode", "ChargeLimit",
            "RgbEffect", "ZoneLeftR", "LightBarCustomB", "KeyboardRgbEnabled", "ActiveProfile",
            "Pl1Target", "Pl2Target", "MinimizeToTray", "LastPage", "ThermalAlertEnabled",
            "ThermalAlertTemp", "EmergencyFanOverride", "CustomCurvePresets",
            "AutomationEnabled", "AutoAcEnabled", "AutoAcProfile", "AutoBatteryProfile",
            "AppProfileRules", "ScheduleRules",
        ] {
            assert!(v.get(key).is_some(), "missing PascalCase key {key}");
        }
        assert!(v.get("settings_version").is_none());
        let round: Settings = serde_json::from_value(v).unwrap();
        assert_eq!(round.settings_version, SETTINGS_VERSION);
    }

    #[test]
    fn normalize_clamps_and_orders() {
        let mut s = Settings::default();
        s.charge_limit = 77;
        s.last_page = 99;
        s.thermal_alert_temp = 500;
        s.independent_cpu_duties[3] = 10;
        s.independent_cpu_temps[3] = 20;
        s.rgb_effect = 8;
        s.light_bar_effect = 30;
        s.normalize();
        assert_eq!(s.charge_limit, 100);
        assert_eq!(s.last_page, MAX_PAGE);
        assert_eq!(s.thermal_alert_temp, 105);
        // Clamped to the minimum and then raised to stay non-decreasing
        // relative to the previous point (duty[2]=30, temp[2]=48).
        assert_eq!(s.independent_cpu_duties[3], 30);
        assert_eq!(s.independent_cpu_temps[3], 48);
        assert_eq!(s.rgb_effect, 1);
        assert_eq!(s.light_bar_effect, 1);
    }

    #[test]
    fn legacy_migration_chain() {
        // A v1 file with LastPage 5 (old Settings page in v1..v2 layout)
        // gets shifted by v<5 (5->6), v<6 (6->7) and v<7 (7->8).
        let mut s = Settings::default();
        s.settings_version = 1;
        s.last_page = 5;
        s.language_selected = false;
        s.restore_fan_on_start = false;
        s.keyboard_rgb_enabled = false;
        s.migrate_from(1);
        assert_eq!(s.settings_version, SETTINGS_VERSION);
        assert!(s.restore_fan_on_start);
        assert!(s.language_selected);
        assert!(s.keyboard_rgb_enabled);
        assert_eq!(s.last_page, 8);
        // Out-of-chain versions are simply clamped to the last page.
        s.last_page = 50;
        s.normalize();
        assert_eq!(s.last_page, MAX_PAGE);
    }

    #[test]
    fn v6_settings_shift_only_the_old_settings_page() {
        // V1.0.1 saved schema v6. The old Settings page (7) becomes index 8.
        let mut s = Settings::default();
        s.settings_version = 6;
        s.last_page = 7;
        s.migrate_from(6);
        s.normalize();
        assert_eq!(s.settings_version, 7);
        assert_eq!(s.last_page, 8);
        assert!(s.app_profile_rules.is_empty());
        assert!(!s.auto_ac_enabled);

        // Earlier pages, including Lighting (6), keep their indices.
        for page in 0..=6 {
            let mut s = Settings::default();
            s.settings_version = 6;
            s.last_page = page;
            s.migrate_from(6);
            s.normalize();
            assert_eq!(s.last_page, page);
        }
        // A v5 file on the old Settings page moves 6->7 (Telemetry) then 7->8.
        let mut s = Settings::default();
        s.settings_version = 5;
        s.last_page = 6;
        s.migrate_from(5);
        s.normalize();
        assert_eq!(s.last_page, 8);
    }

    #[test]
    fn automation_rules_are_normalized_and_capped() {
        let mut s = Settings::default();
        s.auto_ac_profile = 0;
        s.auto_battery_profile = 9;
        s.app_profile_rules.push(AppProfileRule {
            enabled: true,
            exe: "  \"C:\\Games\\Foo Bar\\Game.exe\"  ".into(),
            profile: 7,
        });
        s.app_profile_rules.push(AppProfileRule { enabled: true, exe: "   ".into(), profile: 3 });
        s.app_profile_rules.push(AppProfileRule { enabled: false, exe: "notes".into(), profile: 2 });
        for i in 0..(MAX_APP_RULES + 3) {
            s.app_profile_rules.push(AppProfileRule { enabled: true, exe: format!("extra{i}.exe"), profile: 3 });
        }
        s.normalize();
        assert_eq!(s.auto_ac_profile, 2);
        assert_eq!(s.auto_battery_profile, 1);
        assert_eq!(s.app_profile_rules.len(), MAX_APP_RULES);
        assert_eq!(s.app_profile_rules[0].exe, "Game.exe");
        assert_eq!(s.app_profile_rules[0].profile, 3);
        // The empty-name rule was dropped, so the disabled rule moved up.
        assert!(!s.app_profile_rules[1].enabled);
        assert_eq!(s.app_profile_rules[1].exe, "notes.exe");
        assert_eq!(s.app_profile_rules[1].profile, 2);

        s.schedule_rules.push(ScheduleRule {
            enabled: true,
            days_mask: 0x1FF,
            start_min: -20,
            end_min: 2000,
            profile: 0,
        });
        s.schedule_rules.push(ScheduleRule::default());
        for _ in 0..(MAX_SCHEDULE_RULES + 2) {
            s.schedule_rules.push(ScheduleRule::default());
        }
        s.normalize();
        assert_eq!(s.schedule_rules.len(), MAX_SCHEDULE_RULES);
        assert_eq!(s.schedule_rules[0].days_mask, ALL_DAYS_MASK);
        assert_eq!(s.schedule_rules[0].start_min, 0);
        assert_eq!(s.schedule_rules[0].end_min, 1439);
        assert_eq!(s.schedule_rules[0].profile, 1);
        assert_eq!(s.schedule_rules[1].days_mask, ALL_DAYS_MASK);
        assert_eq!(s.schedule_rules[1].start_min, 23 * 60);
        assert_eq!(s.schedule_rules[1].end_min, 8 * 60);
        assert_eq!(s.schedule_rules[1].profile, 1);
    }

    #[test]
    fn automation_rule_serde_fills_missing_fields_from_defaults() {
        let app: AppProfileRule = serde_json::from_str(r#"{"Exe":"game.exe"}"#).unwrap();
        assert!(app.enabled);
        assert_eq!(app.exe, "game.exe");
        assert_eq!(app.profile, 3);
        let sched: ScheduleRule = serde_json::from_str(r#"{"StartMin":540,"EndMin":1020}"#).unwrap();
        assert!(sched.enabled);
        assert_eq!(sched.days_mask, ALL_DAYS_MASK);
        assert_eq!(sched.start_min, 540);
        assert_eq!(sched.end_min, 1020);
        assert_eq!(sched.profile, 1);

        let mut s = Settings::default();
        s.app_profile_rules.push(AppProfileRule::default());
        s.schedule_rules.push(ScheduleRule::default());
        let v = serde_json::to_value(&s).unwrap();
        assert_eq!(v["AppProfileRules"][0]["Profile"], 3);
        assert_eq!(v["ScheduleRules"][0]["DaysMask"], 0x7F);
        assert_eq!(v["ScheduleRules"][0]["StartMin"], 23 * 60);
        assert_eq!(v["ScheduleRules"][0]["EndMin"], 8 * 60);
        let back: Settings = serde_json::from_value(v).unwrap();
        assert_eq!(back.settings_version, SETTINGS_VERSION);
        assert_eq!(back.schedule_rules.len(), 1);
    }

    #[test]
    fn curve_presets_roundtrip() {
        let mut s = Settings::default();
        s.custom_curve_presets.push(CurvePreset {
            name: "Silent".into(),
            cpu_temps: (0..15).map(|i| 40 + i * 4).collect(),
            cpu_duties: (0..15).map(|i| 25 + i * 5).collect(),
            gpu_temps: (0..15).map(|i| 35 + i * 4).collect(),
            gpu_duties: (0..15).map(|i| 25 + i * 5).collect(),
        });
        let json = serde_json::to_string(&s).unwrap();
        assert!(json.contains("\"CustomCurvePresets\""));
        assert!(json.contains("\"CpuTemps\""));
        let back: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(back.custom_curve_presets.len(), 1);
        assert_eq!(back.custom_curve_presets[0].name, "Silent");
        assert_eq!(back.custom_curve_presets[0].cpu_duties[14], 95);
    }

    #[test]
    fn curve_presets_are_capped_at_the_ui_limit() {
        let mut s = Settings::default();
        for i in 0..(MAX_CURVE_PRESETS + 4) {
            s.custom_curve_presets.push(CurvePreset {
                name: format!("Preset {i}"),
                cpu_temps: s.independent_cpu_temps.clone(),
                cpu_duties: s.independent_cpu_duties.clone(),
                gpu_temps: s.independent_gpu_temps.clone(),
                gpu_duties: s.independent_gpu_duties.clone(),
            });
        }
        s.normalize();
        assert_eq!(s.custom_curve_presets.len(), MAX_CURVE_PRESETS);
    }
}
