//! Hardware-test snapshot: saved before a hardware test and restored if the
//! app or laptop stopped mid-test. Port of V0.3 `TestSnapshot`.
//!
//! V0.4 fix: disabled keyboard / light-bar lighting is explicitly switched
//! off (`SetOff`) during restore, matching the startup/apply behaviour.

use std::fs;
use std::sync::Mutex;

use serde::{Deserialize, Deserializer, Serialize};

use crate::cpu_power;
use crate::cpu_profiles::CpuLimit;
use crate::hardware::{validate_curve, FanPreset, HardwareManager, Snapshot};
use crate::log;
use crate::model;
use crate::rgb::{KeyboardRgb, LightBarRgb};
use crate::settings::{Feature, FeatureState, Settings};

static SYNC: Mutex<()> = Mutex::new(());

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
pub struct TestSnapshotData {
    pub pending: bool,
    #[serde(deserialize_with = "de_any_string")]
    pub created: String,

    pub fan_mode: i32,
    pub fan_fixed_percent: i32,
    pub curve_temps: Vec<i32>,
    pub curve_duties: Vec<i32>,

    pub fan_control_type: i32,
    pub restore_independent: bool,
    pub independent_cpu_temps: Vec<i32>,
    pub independent_cpu_duties: Vec<i32>,
    pub independent_gpu_temps: Vec<i32>,
    pub independent_gpu_duties: Vec<i32>,

    pub charge_limit: i32,

    pub keyboard_rgb_enabled: bool,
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

    pub pl1: i32,
    pub pl2: i32,
}

impl Default for TestSnapshotData {
    fn default() -> Self {
        Self {
            pending: false,
            created: String::new(),
            fan_mode: 0,
            fan_fixed_percent: 60,
            curve_temps: Vec::new(),
            curve_duties: Vec::new(),
            fan_control_type: 0,
            restore_independent: false,
            independent_cpu_temps: Vec::new(),
            independent_cpu_duties: Vec::new(),
            independent_gpu_temps: Vec::new(),
            independent_gpu_duties: Vec::new(),
            charge_limit: 100,
            keyboard_rgb_enabled: false,
            rgb_effect: 1,
            rgb_color: 7,
            rgb_brightness: 60,
            rgb_speed: 50,
            rgb_direction: 1,
            zone_left_r: 0,
            zone_left_g: 0,
            zone_left_b: 0,
            zone_center_r: 0,
            zone_center_g: 0,
            zone_center_b: 0,
            zone_right_r: 0,
            zone_right_g: 0,
            zone_right_b: 0,
            zone_brightness: 60,
            light_bar_enabled: false,
            light_bar_effect: 1,
            light_bar_color: 7,
            light_bar_brightness: 60,
            light_bar_speed: 50,
            light_bar_direction: 1,
            light_bar_custom_r: 255,
            light_bar_custom_g: 255,
            light_bar_custom_b: 255,
            pl1: 0,
            pl2: 0,
        }
    }
}

pub fn file_path() -> std::path::PathBuf {
    log::test_snapshot_path()
}

fn data_from_settings(settings: &Settings) -> TestSnapshotData {
    TestSnapshotData {
        pending: true,
        created: Settings::date_ms_now(),
        fan_mode: settings.fan_mode,
        fan_fixed_percent: settings.fan_fixed_percent,
        curve_temps: settings.curve_temps.clone(),
        curve_duties: settings.curve_duties.clone(),
        fan_control_type: settings.fan_control_type,
        restore_independent: false,
        independent_cpu_temps: settings.independent_cpu_temps.clone(),
        independent_cpu_duties: settings.independent_cpu_duties.clone(),
        independent_gpu_temps: settings.independent_gpu_temps.clone(),
        independent_gpu_duties: settings.independent_gpu_duties.clone(),
        charge_limit: settings.charge_limit,
        keyboard_rgb_enabled: settings.keyboard_rgb_enabled,
        rgb_effect: settings.rgb_effect,
        rgb_color: settings.rgb_color,
        rgb_brightness: settings.rgb_brightness,
        rgb_speed: settings.rgb_speed,
        rgb_direction: settings.rgb_direction,
        zone_left_r: settings.zone_left_r,
        zone_left_g: settings.zone_left_g,
        zone_left_b: settings.zone_left_b,
        zone_center_r: settings.zone_center_r,
        zone_center_g: settings.zone_center_g,
        zone_center_b: settings.zone_center_b,
        zone_right_r: settings.zone_right_r,
        zone_right_g: settings.zone_right_g,
        zone_right_b: settings.zone_right_b,
        zone_brightness: settings.zone_brightness,
        light_bar_enabled: settings.light_bar_enabled,
        light_bar_effect: settings.light_bar_effect,
        light_bar_color: settings.light_bar_color,
        light_bar_brightness: settings.light_bar_brightness,
        light_bar_speed: settings.light_bar_speed,
        light_bar_direction: settings.light_bar_direction,
        light_bar_custom_r: settings.light_bar_custom_r,
        light_bar_custom_g: settings.light_bar_custom_g,
        light_bar_custom_b: settings.light_bar_custom_b,
        pl1: settings.pl1_target,
        pl2: settings.pl2_target,
    }
}

/// Save the pre-test snapshot. The real EC state wins over the saved profile.
pub fn begin(settings: &Settings, hardware: Option<&Snapshot>) {
    let _guard = SYNC.lock().unwrap_or_else(|e| e.into_inner());
    let mut data = data_from_settings(settings);
    match hardware {
        Some(hw) if hw.hardware_ok => {
            if settings.fan_control_type == 1 && hw.fixed_fan && hw.step_fan {
                data.fan_control_type = 1;
                data.restore_independent = true;
            } else {
                data.restore_independent = false;
                let preset = hw.detect_preset();
                data.fan_mode = preset as i32;
                if preset == FanPreset::Fixed && hw.fixed_speed > 0 {
                    data.fan_fixed_percent = crate::hardware::duty_to_percent(hw.fixed_speed);
                }
            }
            if hw.charge_stop > 0 {
                data.charge_limit = hw.charge_limit();
            }
        }
        _ => {
            data.restore_independent = settings.fan_control_type == 1;
        }
    }
    let path = file_path();
    match serde_json::to_string(&data) {
        Ok(json) => {
            let tmp = path.with_extension("json.tmp");
            let write = || -> std::io::Result<()> {
                fs::write(&tmp, json.as_bytes())?;
                if path.exists() {
                    let _ = fs::remove_file(&path);
                }
                fs::rename(&tmp, &path)
            };
            if let Err(e) = write() {
                log::error("Test snapshot save", e);
            } else {
                log::write("Test snapshot saved");
            }
        }
        Err(e) => log::error("Test snapshot save", e),
    }
}

/// Delete the snapshot after a completed test.
pub fn complete() {
    let _guard = SYNC.lock().unwrap_or_else(|e| e.into_inner());
    let path = file_path();
    if path.exists() {
        if let Err(e) = fs::remove_file(&path) {
            log::error("Test snapshot delete", e);
        }
    }
}

pub fn load_pending() -> Option<TestSnapshotData> {
    let path = file_path();
    if !path.exists() {
        return None;
    }
    let text = fs::read_to_string(&path).ok()?;
    let data: TestSnapshotData = match serde_json::from_str(&text) {
        Ok(d) => d,
        Err(e) => {
            log::error("Test snapshot read", e);
            return None;
        }
    };
    if data.pending { Some(data) } else { None }
}

fn to_settings(data: &TestSnapshotData) -> Settings {
    let mut s = Settings::default();
    apply_to_settings(data, &mut s);
    s
}

pub fn apply_to_settings(data: &TestSnapshotData, s: &mut Settings) {
    s.fan_mode = data.fan_mode;
    s.fan_fixed_percent = data.fan_fixed_percent;
    if data.curve_temps.len() == 15 {
        s.curve_temps = data.curve_temps.clone();
    }
    if data.curve_duties.len() == 15 {
        s.curve_duties = data.curve_duties.clone();
    }
    s.fan_control_type = Settings::clamp(data.fan_control_type, 0, 1);
    if data.independent_cpu_temps.len() == 15 {
        s.independent_cpu_temps = data.independent_cpu_temps.clone();
    }
    if data.independent_cpu_duties.len() == 15 {
        s.independent_cpu_duties = data.independent_cpu_duties.clone();
    }
    if data.independent_gpu_temps.len() == 15 {
        s.independent_gpu_temps = data.independent_gpu_temps.clone();
    }
    if data.independent_gpu_duties.len() == 15 {
        s.independent_gpu_duties = data.independent_gpu_duties.clone();
    }
    s.charge_limit = data.charge_limit;

    s.keyboard_rgb_enabled = data.keyboard_rgb_enabled;
    s.rgb_effect = data.rgb_effect;
    s.rgb_color = data.rgb_color;
    s.rgb_brightness = data.rgb_brightness;
    s.rgb_speed = data.rgb_speed;
    s.rgb_direction = data.rgb_direction;
    s.zone_left_r = data.zone_left_r;
    s.zone_left_g = data.zone_left_g;
    s.zone_left_b = data.zone_left_b;
    s.zone_center_r = data.zone_center_r;
    s.zone_center_g = data.zone_center_g;
    s.zone_center_b = data.zone_center_b;
    s.zone_right_r = data.zone_right_r;
    s.zone_right_g = data.zone_right_g;
    s.zone_right_b = data.zone_right_b;
    s.zone_brightness = data.zone_brightness;

    s.light_bar_enabled = data.light_bar_enabled;
    s.light_bar_effect = data.light_bar_effect;
    s.light_bar_color = data.light_bar_color;
    s.light_bar_brightness = data.light_bar_brightness;
    s.light_bar_speed = data.light_bar_speed;
    s.light_bar_direction = data.light_bar_direction;
    s.light_bar_custom_r = data.light_bar_custom_r;
    s.light_bar_custom_g = data.light_bar_custom_g;
    s.light_bar_custom_b = data.light_bar_custom_b;

    s.pl1_target = data.pl1;
    s.pl2_target = data.pl2;
    s.normalize();
}

/// Apply an unfinished snapshot. Called before the main window is created so
/// test values do not stay in the controller after a crash. Returns true when
/// the snapshot was fully restored and deleted.
pub fn restore_pending(settings: &mut Settings) -> bool {
    let _guard = SYNC.lock().unwrap_or_else(|e| e.into_inner());
    let path = file_path();
    if !path.exists() {
        return false;
    }
    let data = match load_pending() {
        Some(d) => d,
        None => return false,
    };
    log::write("Unfinished hardware test found: restoring the previous state");
    let mut all_ok = true;

    {
        let hardware = HardwareManager::new();
        let fan_result = (|| -> Result<(), String> {
            if data.restore_independent {
                // Independent control is a background loop, not a static EC
                // state. This temporary manager stops right after restore, so
                // return the EC to a safe classic mode; the main window will
                // restart the loop from the saved curves.
                let mut safe = FanPreset::from_i32(Settings::clamp(data.fan_mode, 0, 5));
                if safe == FanPreset::Curve && validate_curve(&data.curve_temps, &data.curve_duties).is_err() {
                    safe = FanPreset::Gaming;
                }
                hardware.apply_fan_preset(safe, data.fan_fixed_percent, Some(&data.curve_temps), Some(&data.curve_duties))?;
                log::write("Test snapshot: EC returned to a safe GCC-like fan mode; independent control will be restarted by the main window");
            } else {
                hardware.apply_fan_preset(
                    FanPreset::from_i32(Settings::clamp(data.fan_mode, 0, 5)),
                    data.fan_fixed_percent,
                    Some(&data.curve_temps),
                    Some(&data.curve_duties),
                )?;
                log::write("Test snapshot: fan state restored");
            }
            Ok(())
        })();
        if let Err(e) = fan_result {
            all_ok = false;
            log::error("Test snapshot fan restore", e);
        }

        match hardware.set_charge_limit(data.charge_limit) {
            Ok(()) => log::write("Test snapshot: charge limit restored"),
            Err(e) => {
                all_ok = false;
                log::error("Test snapshot charge restore", e);
            }
        }
    }

    if data.pl1 > 0 && data.pl2 > 0 {
        if let Err(e) = cpu_power::try_apply(&CpuLimit::new(data.pl1, data.pl2, 56)) {
            // Expected on Intel without the GCC driver; not a restore failure.
            log::write(&format!("Test snapshot: PL1/PL2 not restored: {e}"));
        }
    }

    let snapshot_settings = to_settings(&data);
    {
        let mut kb = KeyboardRgb::new();
        if data.keyboard_rgb_enabled {
            if !kb.apply_from_settings(&snapshot_settings) {
                log::write("Test snapshot: keyboard lighting not restored");
            }
        } else if !kb.set_off() {
            log::write("Test snapshot: keyboard lighting not turned off");
        }
    }

    let has_light_bar = model::current()
        .map(|m| m.is_light_bar_model() || m.has_projection_light())
        .unwrap_or(false);
    if has_light_bar {
        let mut bar = LightBarRgb::new();
        let ok = if data.light_bar_enabled {
            bar.apply_from_settings(&snapshot_settings)
        } else {
            bar.set_off()
        };
        if !ok {
            log::write(if data.light_bar_enabled {
                "Test snapshot: light bar not restored"
            } else {
                "Test snapshot: light bar not turned off"
            });
        }
    }

    // Return the app settings to the snapshot as well.
    apply_to_settings(&data, settings);
    settings.save();

    if all_ok {
        let _ = fs::remove_file(&path);
        log::write("Test snapshot restored");
    } else {
        log::write("Test snapshot partially restored; will retry on next launch");
    }
    all_ok
}

/// Mark a feature as passed/failed in settings (used by the test runner).
pub fn record_feature(settings: &mut Settings, feature: Feature, passed: bool) {
    settings.set_feature_state(feature, if passed { FeatureState::Passed } else { FeatureState::Failed });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_roundtrip_uses_pascal_case() {
        let mut s = Settings::default();
        s.fan_mode = 5;
        s.fan_fixed_percent = 70;
        s.curve_temps = (0..15).map(|i| 40 + i * 3).collect();
        s.curve_duties = (0..15).map(|i| 30 + i * 4).collect();
        s.charge_limit = 80;
        s.keyboard_rgb_enabled = false;
        s.light_bar_enabled = false;
        s.pl1_target = 75;
        s.pl2_target = 122;
        let data = data_from_settings(&s);
        let json = serde_json::to_string(&data).unwrap();
        assert!(json.contains("\"Pending\":true"));
        assert!(json.contains("\"FanMode\":5"));
        assert!(json.contains("\"ChargeLimit\":80"));
        assert!(json.contains("\"Pl1\":75"));
        let back: TestSnapshotData = serde_json::from_str(&json).unwrap();
        let mut s2 = Settings::default();
        apply_to_settings(&back, &mut s2);
        assert_eq!(s2.fan_mode, 5);
        assert_eq!(s2.charge_limit, 80);
        assert!(!s2.keyboard_rgb_enabled);
        assert!(!s2.light_bar_enabled);
        assert_eq!(s2.pl2_target, 122);
        assert_eq!(s2.curve_duties[14], 86);
    }

    #[test]
    fn parses_v03_snapshot_with_date_string() {
        let json = r#"{"Pending":true,"Created":"\/Date(1798292493820)\/","FanMode":2,"FanFixedPercent":60,
            "CurveTemps":[45,48,51,54,57,60,63,66,69,72,76,80,84,88,92],
            "CurveDuties":[30,32,34,36,38,40,44,48,52,56,60,68,76,84,92],
            "FanControlType":0,"RestoreIndependent":false,"ChargeLimit":80,"KeyboardRgbEnabled":false,
            "LightBarEnabled":false,"Pl1":0,"Pl2":0}"#;
        let data: TestSnapshotData = serde_json::from_str(json).unwrap();
        assert!(data.pending);
        assert_eq!(data.fan_mode, 2);
        assert_eq!(data.charge_limit, 80);
        assert_eq!(data.curve_temps.len(), 15);
        assert!(!data.keyboard_rgb_enabled);
    }
}
