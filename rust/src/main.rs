#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// Some helpers, constants and fields mirror the V0.3 API surface, document
// hardware tables or are exercised only by tests. Keep them for parity.
#![allow(dead_code)]

mod automation;
mod autostart;
mod cpu_power;
mod cpu_profiles;
mod diagnostics;
mod disk;
mod gcc;
mod hardware;
mod hardware_test;
mod i18n;
mod i18n_data;
mod log;
mod model;
mod models_generated;
mod page_automation;
mod page_battery;
mod page_disk;
mod page_fans;
mod page_lighting;
mod page_overview;
mod page_power;
mod page_settings;
mod page_telemetry;
mod power;
mod rgb;
mod runner;
mod settings;
mod telemetry;
mod test_snapshot;
mod tray;
mod ui_app;
mod ui_dialogs;
mod ui_theme;
mod ui_widgets;
mod update;
mod winmsg;
mod wmi_gb;

use diagnostics::DiagInput;
use hardware::HardwareManager;
use settings::Settings;
use ui_app::{App, Startup};

/// Read settings without migrating or saving anything (used by --diagnose and
/// the elevation check before the data directory is touched).
fn load_settings_readonly() -> Settings {
    let path = log::settings_path();
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(_) => return Settings::default(),
    };
    match serde_json::from_str::<Settings>(&text) {
        Ok(mut s) => {
            s.normalize();
            s
        }
        Err(_) => Settings::default(),
    }
}

fn run_diagnose() {
    log::init();
    let settings = load_settings_readonly();
    let model = model::detect();
    let hw = HardwareManager::new();
    let ec = hw.probe();
    let disk_snap = disk::read_snapshot();
    let gcc_state = gcc::load_state();
    let evidence = gcc::detect_active();

    let mut app_info = format!(
        "Gigabyte Lite {}\r\nVersion: {}\r\nMode: --diagnose (read-only)\r\nOS: {}\r\nLanguage: {}\r\n",
        log::VERSION,
        log::VERSION_NUM,
        std::env::consts::OS,
        settings.language,
    );
    match &model {
        Ok(m) => app_info.push_str(&format!("Model: {} ({})\r\nCPU: {}\r\n", m.name, m.code, model::cpu_name())),
        Err((raw, reason)) => app_info.push_str(&format!("Model: not supported ({raw}) [{reason}]\r\nCPU: {}\r\n", model::cpu_name())),
    }
    app_info.push_str(&format!(
        "EC probe: {}\r\nFan control type: {}\r\nFan mode: {}\r\nPower mode: {}\r\nCharge limit: {}\r\nActive profile: {}\r\nThermal alert: enabled={} threshold={} override={}\r\n",
        if ec.is_ok() { "OK".to_string() } else { format!("FAILED: {}", ec.as_ref().err().map(|s| s.as_str()).unwrap_or("")) },
        settings.fan_control_type,
        settings.fan_mode,
        settings.power_mode,
        settings.charge_limit,
        settings.active_profile,
        settings.thermal_alert_enabled,
        settings.thermal_alert_temp,
        settings.emergency_fan_override,
    ));
    app_info.push_str(&format!(
        "Automation: enabled={} power_switch={} ac_profile={} battery_profile={} app_rules={} schedule_rules={}\r\n",
        settings.automation_enabled,
        settings.auto_ac_enabled,
        settings.auto_ac_profile,
        settings.auto_battery_profile,
        settings.app_profile_rules.len(),
        settings.schedule_rules.len(),
    ));

    let hardware_info = format!(
        "ec_probe_ok={}\r\ngcc_blocked={}\r\n",
        ec.is_ok(),
        !evidence.is_empty(),
    );
    let mut gcc_info = format!(
        "gcc_blocked={}\r\ngcc_cleanup_performed={}\r\ngcc_user_preference={}\r\nstatus={}\r\ninstalled_waiting_reboot={}\r\n",
        gcc_state.gcc_blocked,
        gcc_state.gcc_cleanup_performed,
        gcc_state.gcc_user_preference,
        gcc_state.status,
        gcc_state.gcc_installed_waiting_reboot,
    );
    for e in &evidence {
        gcc_info.push_str(&format!("active: [{}] {} — {}\r\n", e.kind, e.name, e.detail));
    }

    let input = DiagInput {
        app_info,
        hardware: hardware_info,
        disks: disk::summary(&disk_snap),
        gcc: gcc_info,
        telemetry_csv: None,
    };
    match diagnostics::export(&input) {
        Ok(path) => {
            println!("DIAGNOSTICS_OK {}", path.display());
            #[cfg(not(debug_assertions))]
            winmsg::message_box(
                "Gigabyte Lite",
                &format!("Diagnostics bundle saved:\n{}", path.display()),
                winmsg::MB_OK | winmsg::MB_ICONINFORMATION,
            );
        }
        Err(e) => {
            println!("DIAGNOSTICS_FAILED {e}");
            #[cfg(not(debug_assertions))]
            winmsg::message_box(
                "Gigabyte Lite",
                &format!("Diagnostics export failed:\n{e}"),
                winmsg::MB_OK | winmsg::MB_ICONERROR,
            );
        }
    }
}

fn run_native(startup: Startup) {
    let config = runner::RunnerConfig {
        title: format!("{} {}", log::APP_NAME, log::VERSION),
        inner_size: (1200.0, 780.0),
        min_inner_size: (1000.0, 680.0),
        visible: !startup.tray_only,
        centered: true,
        icon: ui_theme::load_app_icon().map(std::sync::Arc::new),
    };
    let result = runner::run(config, move |ctx| Box::new(App::new(ctx, startup)));
    if let Err(e) = result {
        log::error("UI host failed", &e);
        let lang = i18n::normalize_code(&load_settings_readonly().language);
        let text = format!("{}\n\n{e}", i18n::t(lang, "msg_fatal"));
        winmsg::message_box(&format!("{} {}", log::APP_NAME, log::VERSION), &text, winmsg::MB_OK | winmsg::MB_ICONERROR);
    }
}

/// Result of the pre-window hardware checks.
struct StartupProbe {
    model: Result<model::ModelInfo, (String, String)>,
    ec_result: Result<(), String>,
    gcc_evidence: Vec<gcc::GccEvidence>,
}

/// Runs model detection, the EC probe and the GCC guard on a dedicated worker
/// thread.
///
/// WMI/COM initializes the multithreaded apartment (MTA) on the thread that
/// connects to the controller. Doing that on the UI thread before winit creates
/// its window makes winit's `OleInitialize` fail with `RPC_E_CHANGED_MODE`, so
/// the process aborts at startup (`0xC0000409` in release builds). All COM/WMI
/// work performed before the main window exists stays on this short-lived thread;
/// the UI thread remains free for winit's single-threaded apartment setup.
fn run_startup_probe() -> Result<StartupProbe, String> {
    let worker = std::thread::Builder::new()
        .name("startup-probe".into())
        .spawn(|| -> StartupProbe {
            let model = model::detect();
            let mut ec_result = Ok(());
            let mut gcc_evidence = Vec::new();
            if model.is_ok() {
                let probe_hw = HardwareManager::new();
                ec_result = probe_hw.probe();
                if ec_result.is_ok() {
                    gcc_evidence = gcc::detect_active();
                }
            }
            StartupProbe { model, ec_result, gcc_evidence }
        })
        .map_err(|e| format!("Failed to start the startup probe thread: {e}"))?;
    worker.join().map_err(|_| "The startup probe thread panicked.".to_string())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let tray_only = args.iter().any(|a| a == "--tray");
    if args.iter().any(|a| a == "--diagnose") {
        run_diagnose();
        return;
    }

    // Elevation check: ACPI-WMI access requires administrator rights.
    if !winmsg::is_elevated() {
        let peek = load_settings_readonly();
        let lang = i18n::normalize_code(&peek.language);
        winmsg::message_box(
            &format!("{} {}", log::APP_NAME, log::VERSION),
            i18n::t(lang, "msg_elevation_text"),
            winmsg::MB_OK | winmsg::MB_ICONWARNING,
        );
        return;
    }

    // Single instance: a second launch wakes the existing window.
    if !winmsg::acquire_single_instance() {
        return;
    }

    log::init();
    winmsg::set_app_user_model_id();
    log::write(&format!("Gigabyte Lite {} ({}) starting", log::VERSION, log::VERSION_NUM));

    let mut settings = Settings::load();
    let lang = i18n::normalize_code(&settings.language).to_string();
    settings.language = lang.clone();

    // Model detection, EC probe and GCC guard run on a worker thread so the UI
    // thread never enters the multithreaded COM apartment before winit creates
    // the main window.
    let probe = match run_startup_probe() {
        Ok(p) => p,
        Err(e) => {
            log::error("Startup probe", &e);
            let text = format!("{}\n\n{e}", i18n::t(&lang, "msg_fatal"));
            winmsg::message_box(
                &format!("{} {}", log::APP_NAME, log::VERSION),
                &text,
                winmsg::MB_OK | winmsg::MB_ICONERROR,
            );
            return;
        }
    };

    // Model detection: unsupported models exit safely.
    let model = match probe.model {
        Ok(m) => m,
        Err((raw, reason)) => {
            log::write(&format!("Unsupported model: '{raw}' ({reason})"));
            let text = format!("{}\n\n{}: {}", i18n::t(&lang, "msg_unsupported_text"), raw, reason);
            winmsg::message_box(
                i18n::t(&lang, "msg_unsupported_title"),
                &text,
                winmsg::MB_OK | winmsg::MB_ICONERROR,
            );
            return;
        }
    };

    // Controller probe: failure locks control for this session.
    let ec_result = probe.ec_result;
    let ec_ok = ec_result.is_ok();
    if let Err(e) = &ec_result {
        log::write(&format!("EC probe failed: {e}"));
        log::write("EC control locked for this session");
        let text = format!("{}\n\n{e}", i18n::t(&lang, "msg_ec_failed"));
        winmsg::message_box(
            &format!("{} {}", log::APP_NAME, log::VERSION),
            &text,
            winmsg::MB_OK | winmsg::MB_ICONERROR,
        );
    }

    // GCC guard: active GCC services block control until disabled.
    let gcc_evidence = probe.gcc_evidence;
    let gcc_blocked = !gcc_evidence.is_empty();
    if gcc_blocked {
        log::write(&format!("GCC guard: {} active component(s) detected", gcc_evidence.len()));
    }

    // Hidden message window for hotkeys, resume-from-sleep and session end.
    winmsg::start_message_window();
    // Background listeners for tray icon/menu events (they wake the UI loop).
    tray::start_listeners();

    let startup = Startup {
        settings,
        model,
        ec_ok,
        gcc_blocked,
        gcc_evidence,
        tray_only,
    };
    run_native(startup);
}
