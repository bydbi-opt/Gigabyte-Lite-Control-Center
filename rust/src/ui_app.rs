//! Main V1.1 application: state, startup phases, polling, automation,
//! tray/hotkeys, update flow and the overall window layout.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use egui::{self, Align, Align2, Color32, CornerRadius, FontFamily, FontId, Layout, Margin, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};
use tray_icon::TrayIcon;

use crate::automation::{self, ActiveAutomation, AutomationRuntime, CustomSnapshot, RestoreTarget, RuleSource};
use crate::cpu_power;
use crate::cpu_profiles::{self, CpuLimit, CpuProfileSet, ProfileDefinition};
use crate::diagnostics::{self, DiagInput};
use crate::disk::{self, DiskSnapshot};
use crate::gcc::{self, GccEvidence};
use crate::hardware::{self, FanPreset, HardwareManager, Snapshot};
use crate::hardware_test::{self, TestReport};
use crate::i18n;
use crate::log;
use crate::model::{self, ModelInfo};
use crate::power;
use crate::rgb::RgbManager;
use crate::settings::{Feature, FeatureState, Settings};
use crate::telemetry::{AlertEvent, Sample, Telemetry};
use crate::test_snapshot;
use crate::ui_theme::*;
use crate::ui_widgets::*;
use crate::update::{self, UpdateCheckResult, UpdateInfo};
use crate::winmsg::{self, WinEvent};

pub const NAV_KEYS: [&str; 9] = [
    "nav_overview",
    "nav_telemetry",
    "nav_fans",
    "nav_power",
    "nav_battery",
    "nav_disk",
    "nav_lighting",
    "nav_automation",
    "nav_settings",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Language,
    GccGuard,
    TestOffer,
    Testing,
    TestReport,
    Ready,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Warn,
    Error,
}

pub struct Toast {
    pub text: String,
    pub kind: ToastKind,
    pub at: Instant,
}

pub struct GccUi {
    pub evidence: Vec<GccEvidence>,
    pub busy: bool,
    pub progress: Arc<Mutex<String>>,
    pub rx: Option<Receiver<Result<Vec<String>, String>>>,
    pub error: Option<String>,
}

pub struct TestUi {
    pub report: Option<TestReport>,
    pub progress: Arc<Mutex<(String, i32)>>,
    pub rx: Option<Receiver<(TestReport, Settings)>>,
    pub only: Option<Feature>,
    pub prev_phase: Option<Phase>,
}

pub struct UpdateUi {
    pub checking: bool,
    pub downloading: bool,
    pub progress: Arc<AtomicU32>,
    pub status: Option<String>,
    pub info: Option<UpdateInfo>,
    pub check_rx: Option<Receiver<UpdateCheckResult>>,
    pub download_rx: Option<Receiver<Result<PathBuf, String>>>,
    pub checked_this_session: bool,
    pub auto_due: Option<Instant>,
    pub prompt: bool,
}

impl Default for UpdateUi {
    fn default() -> Self {
        Self {
            checking: false,
            downloading: false,
            progress: Arc::new(AtomicU32::new(0)),
            status: None,
            info: None,
            check_rx: None,
            download_rx: None,
            checked_this_session: false,
            auto_due: None,
            prompt: false,
        }
    }
}

pub struct FansUi {
    pub classic_curve_tab: bool,
    pub curve_temps: Vec<i32>,
    pub curve_duties: Vec<i32>,
    pub ind_cpu_temps: Vec<i32>,
    pub ind_cpu_duties: Vec<i32>,
    pub ind_gpu_temps: Vec<i32>,
    pub ind_gpu_duties: Vec<i32>,
    pub preset_name: String,
    pub drag: Option<(u8, usize)>,
}

impl FansUi {
    pub fn from_settings(s: &Settings) -> Self {
        Self {
            classic_curve_tab: s.fan_mode == FanPreset::Curve as i32,
            curve_temps: s.curve_temps.clone(),
            curve_duties: s.curve_duties.clone(),
            ind_cpu_temps: s.independent_cpu_temps.clone(),
            ind_cpu_duties: s.independent_cpu_duties.clone(),
            ind_gpu_temps: s.independent_gpu_temps.clone(),
            ind_gpu_duties: s.independent_gpu_duties.clone(),
            preset_name: String::new(),
            drag: None,
        }
    }
}

#[derive(Clone)]
pub struct OverrideSaved {
    pub fan_control_type: i32,
    pub fan_mode: i32,
    pub fan_fixed_percent: i32,
    pub curve_temps: Vec<i32>,
    pub curve_duties: Vec<i32>,
    pub ind_cpu_temps: Vec<i32>,
    pub ind_cpu_duties: Vec<i32>,
    pub ind_gpu_temps: Vec<i32>,
    pub ind_gpu_duties: Vec<i32>,
}

pub enum ConfirmAction {
    None,
    MuxSwitch(bool),
    Reboot,
    ResetSettings,
    GccRestore,
    OpenReleases,
    InstallUpdate(PathBuf),
    SkipUpdate(String),
}

pub struct ConfirmDialog {
    pub title: String,
    pub text: String,
    pub yes: String,
    pub no: String,
    pub danger: bool,
    pub action: ConfirmAction,
}

pub struct Startup {
    pub settings: Settings,
    pub model: ModelInfo,
    pub ec_ok: bool,
    pub gcc_blocked: bool,
    pub gcc_evidence: Vec<GccEvidence>,
    pub tray_only: bool,
}

pub struct App {
    pub settings: Settings,
    pub lang: String,
    pub page: usize,
    pub phase: Phase,
    pub model: ModelInfo,
    pub ec_ok: bool,
    pub gcc_blocked: bool,
    /// Mirror of `gcc_blocked` shared with the independent-fan worker thread so
    /// it stops writing to the EC as soon as the runtime GCC guard trips.
    pub gcc_block_flag: Arc<AtomicBool>,
    pub gcc_ui: GccUi,
    pub test_ui: TestUi,
    pub hardware: Option<Arc<HardwareManager>>,
    pub rgb: Arc<RgbManager>,
    pub telemetry: Telemetry,
    pub disk_snapshot: Arc<Mutex<DiskSnapshot>>,
    pub selected_disk: usize,
    pub profiles: Vec<ProfileDefinition>,
    pub cpu_profiles: Option<CpuProfileSet>,
    pub light_bar_supported: bool,
    pub has_keyboard: bool,
    pub tray: Option<TrayIcon>,
    pub tray_only: bool,
    pub start_hidden: bool,
    pub hidden_to_tray: bool,
    pub exiting: bool,
    pub last_sample_ms: u64,
    pub last_tray_ms: u64,
    pub toast: Option<Toast>,
    pub update: UpdateUi,
    pub fans_ui: FansUi,
    pub confirm: Option<ConfirmDialog>,
    pub override_saved: Option<OverrideSaved>,
    pub restore_msg: Arc<Mutex<Option<String>>>,
    pub diag_path: Option<String>,
    pub gcc_restore_prompt: bool,
    pub last_alert_temp: i32,
    pub last_frame: Instant,
    /// Start of the current page fade/slide transition.
    pub page_anim: Instant,
    pub test_offer_answered_this_run: bool,
    pub autostart_enabled: bool,
    pub restore_busy: Arc<AtomicBool>,
    pub test_paused_hw: bool,
    pub automation: AutomationRuntime,
}

impl App {
    pub fn new(ctx: &egui::Context, startup: Startup) -> Self {
        let mut settings = startup.settings;
        settings.normalize();
        let lang = i18n::normalize_code(&settings.language).to_string();
        settings.language = lang.clone();

        setup_style(ctx);
        install_fonts(ctx, &lang);

        let cpu_name = model::cpu_name();
        let cpu_profiles = cpu_profiles::load(&startup.model.code, &cpu_name);
        let profiles = cpu_profiles::build_profiles(cpu_profiles.as_ref());
        let light_bar_supported = startup.model.has_light_bar() || startup.model.has_projection_light();
        let has_keyboard = startup.model.has_keyboard();

        let disk_snapshot = Arc::new(Mutex::new(DiskSnapshot::default()));
        {
            let slot = disk_snapshot.clone();
            let _ = std::thread::Builder::new().name("disk-monitor".into()).spawn(move || loop {
                let snap = disk::read_snapshot();
                if let Ok(mut g) = slot.lock() {
                    *g = snap;
                }
                std::thread::sleep(Duration::from_millis(2500));
            });
        }

        let gcc_evidence = startup.gcc_evidence;
        let phase = if !settings.language_selected {
            Phase::Language
        } else if !gcc_evidence.is_empty() {
            Phase::GccGuard
        } else {
            Phase::Ready
        };

        let page = settings.last_page.clamp(0, 8) as usize;
        let mut app = Self {
            fans_ui: FansUi::from_settings(&settings),
            lang,
            page,
            phase,
            model: startup.model,
            ec_ok: startup.ec_ok,
            gcc_blocked: startup.gcc_blocked,
            gcc_block_flag: Arc::new(AtomicBool::new(startup.gcc_blocked)),
            gcc_ui: GccUi {
                evidence: gcc_evidence,
                busy: false,
                progress: Arc::new(Mutex::new(String::new())),
                rx: None,
                error: None,
            },
            test_ui: TestUi {
                report: None,
                progress: Arc::new(Mutex::new((String::new(), 0))),
                rx: None,
                only: None,
                prev_phase: None,
            },
            hardware: None,
            rgb: Arc::new(RgbManager::new()),
            telemetry: Telemetry::new(),
            disk_snapshot,
            selected_disk: 0,
            profiles,
            cpu_profiles,
            light_bar_supported,
            has_keyboard,
            tray: None,
            tray_only: startup.tray_only,
            start_hidden: startup.tray_only,
            hidden_to_tray: false,
            exiting: false,
            last_sample_ms: 0,
            last_tray_ms: 0,
            toast: None,
            update: UpdateUi::default(),
            confirm: None,
            override_saved: None,
            restore_msg: Arc::new(Mutex::new(None)),
            diag_path: None,
            gcc_restore_prompt: false,
            last_alert_temp: 0,
            last_frame: Instant::now(),
            page_anim: Instant::now() - Duration::from_secs(1),
            test_offer_answered_this_run: false,
            autostart_enabled: crate::autostart::is_enabled(),
            restore_busy: Arc::new(AtomicBool::new(false)),
            test_paused_hw: false,
            automation: AutomationRuntime::default(),
            settings,
        };

        app.tray = crate::tray::create_tray(&app);
        if app.phase == Phase::Ready {
            app.begin_after_gcc();
        }
        app
    }

    pub fn tr(&self, key: &'static str) -> &'static str {
        i18n::t(&self.lang, key)
    }

    pub fn trf(&self, key: &'static str, arg: &str) -> String {
        self.tr(key).replacen("{}", arg, 1)
    }

    pub fn toast(&mut self, text: impl Into<String>, kind: ToastKind) {
        self.toast = Some(Toast { text: text.into(), kind, at: Instant::now() });
    }

    pub fn set_language(&mut self, ctx: &egui::Context, code: &str) {
        let code = i18n::normalize_code(code);
        self.lang = code.to_string();
        self.settings.language = code.to_string();
        self.settings.save();
        install_fonts(ctx, &self.lang);
        crate::tray::rebuild_menu(self);
        ctx.request_repaint();
    }

    pub fn page_title_key(&self) -> &'static str {
        NAV_KEYS[self.page.min(NAV_KEYS.len() - 1)]
    }

    pub fn page_subtitle(&self) -> String {
        match self.page {
            0 => self.tr("overview_subtitle").to_string(),
            1 => self.tr("telemetry_subtitle").to_string(),
            2 => self.tr("fans_subtitle").to_string(),
            3 => self.tr("power_subtitle").to_string(),
            4 => self.tr("battery_subtitle").to_string(),
            5 => self.tr("disk_subtitle").to_string(),
            6 => {
                if self.light_bar_supported {
                    if self.model.has_projection_light() {
                        self.tr("lighting_subtitle_proj").to_string()
                    } else {
                        self.tr("lighting_subtitle_bar").to_string()
                    }
                } else {
                    self.tr("lighting_subtitle_kb").to_string()
                }
            }
            7 => self.tr("automation_subtitle").to_string(),
            _ => self.tr("settings_subtitle").to_string(),
        }
    }

    pub fn control_blocked(&self) -> bool {
        self.gcc_blocked || !self.ec_ok
    }

    pub fn set_gcc_blocked_state(&mut self, blocked: bool) {
        self.gcc_blocked = blocked;
        self.gcc_block_flag.store(blocked, Ordering::SeqCst);
    }

    /// Switch the running session to the GCC-blocked state. Mirrors the V0.3
    /// `EnterGccBlockedState`: persists the flag, logs the transition, disables
    /// hotkeys, keeps telemetry read-only and shows the GCC banner.
    pub fn enter_gcc_blocked(
        &mut self,
        evidence: Vec<GccEvidence>,
        runtime_log: &str,
        log_message: &str,
    ) {
        if self.gcc_blocked {
            return;
        }
        self.set_gcc_blocked_state(true);
        gcc::set_blocked(true);
        gcc::log_runtime(runtime_log);
        log::write(log_message);
        self.gcc_ui.evidence = evidence;
        winmsg::enable_hotkeys(false);
        if matches!(self.phase, Phase::Ready | Phase::TestOffer) {
            self.toast(self.tr("gcc_banner"), ToastKind::Warn);
        }
    }

    /// Confirm the light probe with full evidence and enter the blocked state.
    fn detect_gcc_now(&mut self, runtime_log: &str, log_message: &str) -> bool {
        let evidence = gcc::detect_active();
        if evidence.is_empty() {
            return false;
        }
        self.enter_gcc_blocked(evidence, runtime_log, log_message);
        true
    }

    /// Lightweight guard run once per second in the Ready loop so GCC (for
    /// example OSDwindow.exe started by a leftover autostart entry) is noticed
    /// even when the user does not trigger a hardware action.
    fn gcc_guard_tick(&mut self) {
        let ready = self.phase == Phase::Ready;
        if !runtime_guard_can_probe(ready, self.gcc_blocked, self.gcc_ui.busy) {
            return;
        }
        if runtime_guard_should_block(ready, self.gcc_blocked, self.gcc_ui.busy, gcc::detect_active_light()) {
            self.detect_gcc_now(
                "GCC became active; writes blocked and independent fan control paused",
                "GCC detected during operation; control blocked",
            );
        }
    }

    /// Fresh light check before any hardware write (V0.3 `EnsureGccUnblocked`).
    /// Returns false and blocks the session when GCC became active.
    pub fn gcc_write_allowed(&mut self) -> bool {
        // Hardware writes are possible from the Ready pages and from the
        // first-run test offer dialog (starting the hardware test).
        let probe_allowed = matches!(self.phase, Phase::Ready | Phase::TestOffer);
        if runtime_guard_can_probe(probe_allowed, self.gcc_blocked, self.gcc_ui.busy) {
            let light_active = gcc::detect_active_light();
            if runtime_guard_should_block(probe_allowed, self.gcc_blocked, self.gcc_ui.busy, light_active) {
                self.detect_gcc_now(
                    "active GCC detected during operation",
                    "GCC detected before hardware action; control blocked",
                );
            }
        }
        !self.control_blocked()
    }

    pub fn snapshot(&self) -> Snapshot {
        self.hardware.as_ref().map(|h| h.last()).unwrap_or_default()
    }

    // -----------------------------------------------------------------------
    // Startup phases
    // -----------------------------------------------------------------------

    pub fn finish_language(&mut self) {
        self.settings.language_selected = true;
        self.settings.save();
        if !self.gcc_ui.evidence.is_empty() {
            self.phase = Phase::GccGuard;
        } else {
            self.begin_after_gcc();
        }
    }

    /// Called when GCC is not blocking (or after it was disabled).
    pub fn begin_after_gcc(&mut self) {
        if !self.ec_ok {
            self.enter_ready();
            return;
        }
        // Restore an unfinished hardware test before applying the saved profile.
        let _ = test_snapshot::restore_pending(&mut self.settings);
        if !self.settings.test_offer_answered {
            self.phase = Phase::TestOffer;
        } else {
            self.enter_ready();
        }
    }

    pub fn enter_ready(&mut self) {
        self.phase = Phase::Ready;
        if self.hardware.is_none() {
            let hw = Arc::new(HardwareManager::new());
            hw.start();
            self.hardware = Some(hw);
        }
        if let Some(hw) = &self.hardware {
            let gcc_flag = self.gcc_block_flag.clone();
            hw.set_independent_guard(Some(Arc::new(move || {
                independent_guard_allows(gcc_flag.load(Ordering::SeqCst), gcc::detect_active_light)
            })));
        }
        // Catch GCC that appeared while startup dialogs were open.
        self.gcc_guard_tick();
        winmsg::enable_hotkeys(self.settings.hotkeys_enabled && !self.gcc_blocked);
        if self.ec_ok && !self.gcc_blocked {
            self.spawn_startup_restore(0);
        }
        if self.settings.auto_check_updates && !self.update.checked_this_session {
            self.update.auto_due = Some(Instant::now() + Duration::from_secs(4));
        }
    }

    pub fn start_test(&mut self, only: Option<Feature>) {
        if self.test_ui.rx.is_some() || self.phase == Phase::Testing {
            return;
        }
        if !self.gcc_write_allowed() {
            // Control is locked (GCC active or controller not answering):
            // only the read-only MUX check would be meaningful, so keep all
            // writes blocked just like the main window does. If the guard just
            // tripped while the test offer dialog was open, move on to the
            // Ready screen so the GCC banner and blocked state are visible.
            if self.phase == Phase::TestOffer {
                self.enter_ready();
            }
            self.toast(self.tr("gcc_banner"), ToastKind::Warn);
            return;
        }
        self.test_ui.only = only;
        self.test_ui.report = None;
        if let Ok(mut p) = self.test_ui.progress.lock() {
            *p = (self.tr("test_reading_state").to_string(), 2);
        }
        // Pause the live hardware polling synchronously before the test
        // manager touches the EC (matches V0.3 RunFeatureTest).
        if let Some(hw) = &self.hardware {
            hw.pause();
            self.test_paused_hw = true;
        }
        let lang = self.lang.clone();
        let mut settings = self.settings.clone();
        let progress = self.test_ui.progress.clone();
        let (tx, rx) = channel();
        self.test_ui.rx = Some(rx);
        let prev_phase = self.phase;
        self.test_ui.prev_phase = Some(prev_phase);
        self.phase = Phase::Testing;
        let spawned = std::thread::Builder::new().name("hardware-test".into()).spawn(move || {
            hardware::init_com_mta();
            let progress_cb = |text: &str, percent: i32| {
                if let Ok(mut p) = progress.lock() {
                    *p = (text.to_string(), percent);
                }
            };
            let confirm = || {
                let title = i18n::t(&lang, "test_fans_confirm_title");
                let text = i18n::t(&lang, "test_fans_confirm_text");
                winmsg::confirm_yes_no(title, text, true)
            };
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                hardware_test::execute(&lang, &mut settings, only, &progress_cb, &confirm)
            }));
            let report = match result {
                Ok(r) => r,
                Err(_) => {
                    log::error("Hardware test", "test runner panicked");
                    let mut r = TestReport::default();
                    r.results.push(hardware_test::TestResult {
                        feature: only.unwrap_or(Feature::EcRead),
                        outcome: hardware_test::TestOutcome::Failed,
                        message: i18n::t(&lang, "test_stopped_error").to_string(),
                    });
                    r
                }
            };
            let _ = tx.send((report, settings));
        });
        if spawned.is_err() {
            self.test_ui.rx = None;
            self.phase = prev_phase;
            if self.test_paused_hw {
                if let Some(hw) = &self.hardware {
                    hw.resume();
                }
                self.test_paused_hw = false;
            }
            self.toast(self.tr("test_report_no_result"), ToastKind::Error);
        }
    }

    pub fn start_gcc_disable(&mut self) {
        if self.gcc_ui.busy {
            return;
        }
        self.gcc_ui.busy = true;
        self.gcc_ui.error = None;
        if let Ok(mut p) = self.gcc_ui.progress.lock() {
            *p = self.tr("gcc_disabling").to_string();
        }
        let progress = self.gcc_ui.progress.clone();
        let (tx, rx) = channel();
        self.gcc_ui.rx = Some(rx);
        let _ = std::thread::Builder::new().name("gcc-disable".into()).spawn(move || {
            let report = |msg: &str| {
                if let Ok(mut p) = progress.lock() {
                    *p = msg.to_string();
                }
            };
            let result = gcc::disable(&report);
            let _ = tx.send(result);
        });
    }

    pub fn start_gcc_restore(&mut self) {
        if self.gcc_ui.busy {
            return;
        }
        self.gcc_ui.busy = true;
        self.gcc_ui.error = None;
        let progress = self.gcc_ui.progress.clone();
        let (tx, rx) = channel();
        self.gcc_ui.rx = Some(rx);
        let _ = std::thread::Builder::new().name("gcc-restore".into()).spawn(move || {
            let report = |msg: &str| {
                if let Ok(mut p) = progress.lock() {
                    *p = msg.to_string();
                }
            };
            let result = gcc::restore(&report).map(|_| Vec::new());
            let _ = tx.send(result);
        });
    }

    // -----------------------------------------------------------------------
    // Hardware actions
    // -----------------------------------------------------------------------

    /// Apply a ready-made profile to hardware and settings without toasts or
    /// UI gating. Returns the PL1/PL2 warning (if any); `Err` means the
    /// profile could not be applied at all.
    fn apply_profile_core(&mut self, index: i32) -> Result<Option<String>, String> {
        let Some(profile) = self.profiles.iter().find(|p| p.index == index).cloned() else {
            return Err(format!("unknown profile {index}"));
        };
        let Some(hw) = self.hardware.clone() else {
            return Err("hardware is not available".to_string());
        };
        let independent = self.settings.fan_control_type == 1;
        if independent {
            if let Err(e) = hw.start_independent_fans(
                &self.settings.independent_cpu_temps,
                &self.settings.independent_cpu_duties,
                &self.settings.independent_gpu_temps,
                &self.settings.independent_gpu_duties,
            ) {
                log::error("Profile independent fans", e);
            }
        } else if let Err(e) = hw.apply_fan_preset(
            FanPreset::from_i32(profile.fan_preset),
            self.settings.fan_fixed_percent,
            Some(&self.settings.curve_temps),
            Some(&self.settings.curve_duties),
        ) {
            log::error("Profile fan preset", e);
        }
        power::set(profile.power_mode);
        let pl_err = cpu_power::try_apply(&profile.limit).err();
        self.settings.active_profile = profile.index;
        if !independent {
            self.settings.fan_mode = profile.fan_preset;
        }
        self.settings.power_mode = profile.power_mode;
        self.settings.pl1_target = profile.limit.pl1;
        self.settings.pl2_target = profile.limit.pl2;
        self.settings.save();
        if self.telemetry.alert.override_active {
            self.override_saved = Some(self.capture_override_state());
        }
        Ok(pl_err)
    }

    pub fn apply_profile(&mut self, index: i32) {
        if !self.settings.passed(Feature::Fans) {
            return;
        }
        if !self.gcc_write_allowed() {
            self.toast(self.tr("gcc_banner"), ToastKind::Warn);
            return;
        }
        if self.hardware.is_none() {
            return;
        }
        let Some(profile) = self.profiles.iter().find(|p| p.index == index).cloned() else { return };
        let pl_err = match self.apply_profile_core(index) {
            Ok(err) => err,
            Err(e) => {
                log::error("Profile apply", &e);
                return;
            }
        };
        // A manual click while automation is active becomes the new state to
        // restore when the active rule ends.
        self.automation.note_manual_change(&self.settings);
        let name = self.tr(profile.name_key).to_string();
        self.toast(self.trf("toast_profile_applied", &name), ToastKind::Success);
        if let Some(e) = pl_err {
            self.toast(self.trf("toast_profile_pl_failed", &e), ToastKind::Warn);
        }
    }

    pub fn set_power_mode(&mut self, mode: i32) {
        if !self.gcc_write_allowed() {
            self.toast(self.tr("gcc_banner"), ToastKind::Warn);
            return;
        }
        if power::set(mode) {
            self.settings.power_mode = mode;
            self.settings.save();
            self.automation.note_manual_change(&self.settings);
            let name = self.tr(power::name_key(mode)).to_string();
            self.toast(self.trf("toast_power_set", &name), ToastKind::Success);
        } else {
            self.toast(self.tr("toast_power_failed"), ToastKind::Error);
        }
    }

    pub fn apply_cpu_limits(&mut self, pl1: i32, pl2: i32) {
        if !self.gcc_write_allowed() {
            self.toast(self.tr("gcc_banner"), ToastKind::Warn);
            return;
        }
        let pl1 = Settings::clamp(pl1, 5, 250);
        let pl2 = Settings::clamp(pl2, pl1, 300);
        match cpu_power::try_apply(&CpuLimit::new(pl1, pl2, 56)) {
            Ok(()) => {
                self.settings.pl1_target = pl1;
                self.settings.pl2_target = pl2;
                self.settings.save();
                self.automation.note_manual_change(&self.settings);
                let msg = self
                    .tr("toast_pl_applied")
                    .replacen("{}", &pl1.to_string(), 1)
                    .replacen("{}", &pl2.to_string(), 1);
                self.toast(msg, ToastKind::Success);
            }
            Err(e) => {
                self.toast(self.trf("toast_pl_failed", &e), ToastKind::Error);
            }
        }
    }

    pub fn set_charge_limit(&mut self, limit: i32) {
        if !self.settings.passed(Feature::Battery) {
            return;
        }
        if !self.gcc_write_allowed() {
            self.toast(self.tr("gcc_banner"), ToastKind::Warn);
            return;
        }
        let Some(hw) = self.hardware.clone() else { return };
        match hw.set_charge_limit(limit) {
            Ok(()) => {
                self.settings.charge_limit = limit;
                self.settings.save();
                self.toast(self.trf("toast_charge_set", &format!("{limit}%")), ToastKind::Success);
            }
            Err(e) => self.toast(self.trf("toast_charge_failed", &e), ToastKind::Error),
        }
    }

    pub fn set_fan_control_type(&mut self, kind: i32) {
        if !self.settings.passed(Feature::Fans) {
            return;
        }
        if !self.gcc_write_allowed() {
            self.toast(self.tr("gcc_banner"), ToastKind::Warn);
            return;
        }
        let Some(hw) = self.hardware.clone() else { return };
        if kind == 1 {
            // Independent: start the closed loop with the saved curves.
            match hw.start_independent_fans(
                &self.settings.independent_cpu_temps,
                &self.settings.independent_cpu_duties,
                &self.settings.independent_gpu_temps,
                &self.settings.independent_gpu_duties,
            ) {
                Ok(()) => {
                    self.settings.fan_control_type = 1;
                    self.settings.save();
                    self.automation.note_manual_change(&self.settings);
                    self.toast(self.tr("toast_ind_applied"), ToastKind::Success);
                }
                Err(e) => self.toast(self.trf("fan_apply_failed", &e), ToastKind::Error),
            }
        } else {
            let preset = FanPreset::from_i32(Settings::clamp(self.settings.fan_mode, 0, 5));
            match hw.apply_fan_preset(
                preset,
                self.settings.fan_fixed_percent,
                Some(&self.settings.curve_temps),
                Some(&self.settings.curve_duties),
            ) {
                Ok(()) => {
                    self.settings.fan_control_type = 0;
                    if self.settings.active_profile >= 1 {
                        if let Some(p) = self.profiles.iter().find(|p| p.index == self.settings.active_profile) {
                            if p.fan_preset != preset as i32 {
                                self.settings.active_profile = 0;
                            }
                        }
                    }
                    self.settings.save();
                    self.automation.note_manual_change(&self.settings);
                    self.toast(self.tr("toast_fan_classic"), ToastKind::Success);
                }
                Err(e) => self.toast(self.trf("fan_apply_failed", &e), ToastKind::Error),
            }
        }
    }

    pub fn apply_classic_fan(&mut self, preset: FanPreset, fixed_percent: i32, temps: Option<Vec<i32>>, duties: Option<Vec<i32>>) {
        if !self.settings.passed(Feature::Fans) {
            return;
        }
        if !self.gcc_write_allowed() {
            self.toast(self.tr("gcc_banner"), ToastKind::Warn);
            return;
        }
        let Some(hw) = self.hardware.clone() else { return };
        if preset == FanPreset::Curve {
            let (Some(t), Some(d)) = (temps.as_deref(), duties.as_deref()) else { return };
            if let Err(e) = hardware::validate_curve(t, d) {
                log::error("Classic curve validation", &e);
                self.toast(self.tr("fan_curve_invalid"), ToastKind::Error);
                return;
            }
        }
        match hw.apply_fan_preset(preset, fixed_percent, temps.as_deref(), duties.as_deref()) {
            Ok(()) => {
                self.settings.fan_mode = preset as i32;
                self.settings.fan_fixed_percent = Settings::clamp(fixed_percent, 25, 100);
                if let (Some(t), Some(d)) = (temps, duties) {
                    self.settings.curve_temps = t;
                    self.settings.curve_duties = d;
                }
                self.settings.fan_control_type = 0;
                self.settings.active_profile = 0;
                self.settings.save();
                self.fans_ui.curve_temps = self.settings.curve_temps.clone();
                self.fans_ui.curve_duties = self.settings.curve_duties.clone();
                self.automation.note_manual_change(&self.settings);
                if self.telemetry.alert.override_active {
                    self.override_saved = Some(self.capture_override_state());
                }
                let msg = if preset == FanPreset::Curve {
                    self.tr("toast_curve_applied").to_string()
                } else {
                    self.trf("toast_profile_applied", self.tr(preset.name_key()))
                };
                self.toast(msg, ToastKind::Success);
            }
            Err(e) => self.toast(self.trf("fan_apply_failed", &e), ToastKind::Error),
        }
    }

    pub fn apply_independent_curves(&mut self, cpu_t: Vec<i32>, cpu_d: Vec<i32>, gpu_t: Vec<i32>, gpu_d: Vec<i32>) {
        if !self.settings.passed(Feature::Fans) {
            return;
        }
        if !self.gcc_write_allowed() {
            self.toast(self.tr("gcc_banner"), ToastKind::Warn);
            return;
        }
        let Some(hw) = self.hardware.clone() else { return };
        if let Err(e) = hardware::validate_independent_curve(&cpu_t, &cpu_d) {
            log::error("Independent CPU curve validation", &e);
            self.toast(self.tr("fan_curve_invalid"), ToastKind::Error);
            return;
        }
        if let Err(e) = hardware::validate_independent_curve(&gpu_t, &gpu_d) {
            log::error("Independent GPU curve validation", &e);
            self.toast(self.tr("fan_curve_invalid"), ToastKind::Error);
            return;
        }
        match hw.start_independent_fans(&cpu_t, &cpu_d, &gpu_t, &gpu_d) {
            Ok(()) => {
                self.settings.fan_control_type = 1;
                self.settings.independent_cpu_temps = cpu_t;
                self.settings.independent_cpu_duties = cpu_d;
                self.settings.independent_gpu_temps = gpu_t;
                self.settings.independent_gpu_duties = gpu_d;
                self.settings.active_profile = 0;
                self.settings.save();
                self.fans_ui.ind_cpu_temps = self.settings.independent_cpu_temps.clone();
                self.fans_ui.ind_cpu_duties = self.settings.independent_cpu_duties.clone();
                self.fans_ui.ind_gpu_temps = self.settings.independent_gpu_temps.clone();
                self.fans_ui.ind_gpu_duties = self.settings.independent_gpu_duties.clone();
                self.automation.note_manual_change(&self.settings);
                if self.telemetry.alert.override_active {
                    self.override_saved = Some(self.capture_override_state());
                }
                self.toast(self.tr("toast_ind_applied"), ToastKind::Success);
            }
            Err(e) => self.toast(self.trf("fan_apply_failed", &e), ToastKind::Error),
        }
    }

    pub fn stop_independent(&mut self) {
        if let Some(hw) = &self.hardware {
            hw.stop_independent_fans();
        }
        self.settings.fan_control_type = 0;
        self.settings.save();
        self.automation.note_manual_change(&self.settings);
        self.toast(self.tr("toast_ind_stopped"), ToastKind::Info);
    }

    // -----------------------------------------------------------------------
    // Automation (V1.1)
    // -----------------------------------------------------------------------

    /// Keep the Fans page curve editors in sync with settings after automation
    /// changed the active profile/fan state.
    fn sync_fans_ui_curves(&mut self) {
        self.fans_ui.curve_temps = self.settings.curve_temps.clone();
        self.fans_ui.curve_duties = self.settings.curve_duties.clone();
        self.fans_ui.ind_cpu_temps = self.settings.independent_cpu_temps.clone();
        self.fans_ui.ind_cpu_duties = self.settings.independent_cpu_duties.clone();
        self.fans_ui.ind_gpu_temps = self.settings.independent_gpu_temps.clone();
        self.fans_ui.ind_gpu_duties = self.settings.independent_gpu_duties.clone();
        if self.settings.fan_control_type == 0 {
            self.fans_ui.classic_curve_tab = self.settings.fan_mode == FanPreset::Curve as i32;
        }
    }

    /// Put a previously captured custom (non-profile) fan/power/limit state
    /// back onto the hardware. Returns the PL1/PL2 warning, if any; `Err`
    /// means the fan state could not be restored.
    fn apply_snapshot_core(&mut self, snap: &CustomSnapshot) -> Result<Option<String>, String> {
        let Some(hw) = self.hardware.clone() else {
            return Err("hardware is not available".to_string());
        };
        if snap.fan_control_type == 1 {
            hw.start_independent_fans(
                &snap.independent_cpu_temps,
                &snap.independent_cpu_duties,
                &snap.independent_gpu_temps,
                &snap.independent_gpu_duties,
            )
            .map_err(|e| {
                log::error("Automation restore independent fans", &e);
                e
            })?;
        } else {
            let preset = FanPreset::from_i32(Settings::clamp(snap.fan_mode, 0, 5));
            hw.apply_fan_preset(
                preset,
                Settings::clamp(snap.fan_fixed_percent, 25, 100),
                Some(&snap.curve_temps),
                Some(&snap.curve_duties),
            )
            .map_err(|e| {
                log::error("Automation restore fan preset", &e);
                e
            })?;
        }
        if !power::set(snap.power_mode) {
            log::write(&format!(
                "Automation restore: power mode {} could not be confirmed",
                snap.power_mode
            ));
        }
        let pl1 = Settings::clamp(snap.pl1_target, 5, 250);
        let pl2 = Settings::clamp(snap.pl2_target, pl1, 300);
        let pl_err = cpu_power::try_apply(&CpuLimit::new(pl1, pl2, 56)).err();

        self.settings.fan_control_type = if snap.fan_control_type == 1 { 1 } else { 0 };
        self.settings.fan_mode = if snap.fan_control_type == 1 {
            snap.fan_mode
        } else {
            FanPreset::from_i32(Settings::clamp(snap.fan_mode, 0, 5)) as i32
        };
        self.settings.fan_fixed_percent = Settings::clamp(snap.fan_fixed_percent, 25, 100);
        self.settings.curve_temps = snap.curve_temps.clone();
        self.settings.curve_duties = snap.curve_duties.clone();
        self.settings.independent_cpu_temps = snap.independent_cpu_temps.clone();
        self.settings.independent_cpu_duties = snap.independent_cpu_duties.clone();
        self.settings.independent_gpu_temps = snap.independent_gpu_temps.clone();
        self.settings.independent_gpu_duties = snap.independent_gpu_duties.clone();
        self.settings.power_mode = snap.power_mode;
        self.settings.pl1_target = pl1;
        self.settings.pl2_target = pl2;
        self.settings.active_profile = 0;
        self.settings.save();
        self.sync_fans_ui_curves();
        Ok(pl_err)
    }

    /// Restore the state captured before automation took over.
    fn restore_automation_baseline(&mut self, target: RestoreTarget) -> Result<Option<String>, String> {
        if (1..=4).contains(&target.active_profile)
            && self.profiles.iter().any(|p| p.index == target.active_profile)
        {
            self.apply_profile_core(target.active_profile)
        } else {
            self.apply_snapshot_core(&target.snapshot)
        }
    }

    fn automation_source_label(&self, source: &RuleSource) -> String {
        match source {
            RuleSource::App(i) => {
                let exe = self
                    .settings
                    .app_profile_rules
                    .get(*i)
                    .map(|r| r.exe.clone())
                    .unwrap_or_default();
                self.trf("automation_source_app", &exe)
            }
            RuleSource::Schedule(i) => {
                let (start, end) = match self.settings.schedule_rules.get(*i) {
                    Some(r) => (automation::format_minutes(r.start_min), automation::format_minutes(r.end_min)),
                    None => ("--:--".to_string(), "--:--".to_string()),
                };
                self.tr("automation_source_schedule")
                    .replacen("{}", &start, 1)
                    .replacen("{}", &end, 1)
            }
            RuleSource::Power => self.tr("automation_source_power").to_string(),
        }
    }

    fn automation_profile_name(&self, profile: i32) -> String {
        self.profiles
            .iter()
            .find(|p| p.index == profile)
            .map(|p| self.tr(p.name_key).to_string())
            .unwrap_or_default()
    }

    /// One automation evaluation pass. Called once per second from the live
    /// poll while the app is Ready. Rules are evaluated in the fixed priority
    /// order app > schedule > power source; a manual click while a rule is
    /// active is never overridden until the active rule changes.
    fn automation_tick(&mut self) {
        let now = hardware::now_ms();
        let needs_poll = AutomationRuntime::needs_process_poll(&self.settings);
        if needs_poll {
            if !self.automation.processes_loaded
                || now.saturating_sub(self.automation.processes_at_ms) >= automation::APP_POLL_MS
            {
                self.automation.refresh_processes(now);
            }
        } else if self.automation.processes_loaded {
            self.automation.drop_process_cache();
        }

        // Never touch hardware while control is blocked, a restore is running
        // or the thermal-alert override holds the fans.
        if self.phase != Phase::Ready
            || self.control_blocked()
            || !self.settings.passed(Feature::Fans)
            || self.restore_busy.load(Ordering::SeqCst)
            || self.telemetry.alert.override_active
        {
            return;
        }
        let Some(hw) = self.hardware.clone() else { return };
        let snap = hw.last();
        if !snap.hardware_ok {
            return;
        }
        let (weekday, minutes) = automation::local_weekday_minutes();
        let running: &[String] = if needs_poll && self.automation.processes_loaded {
            &self.automation.process_names_lower
        } else {
            &[]
        };
        let desired = automation::evaluate(&self.settings, weekday, minutes, Some(snap.ac_online), running);
        let active = self.automation.active.clone();

        match (desired, active) {
            (None, None) => {}
            (Some(rule), Some(cur)) if cur.source == rule.source && cur.profile == rule.profile => {}
            (Some(rule), active) => {
                // Keep the original baseline when switching between rules;
                // capture a new one only when automation was idle.
                let prev_restore = self.automation.restore.clone();
                if active.is_none() {
                    self.automation.restore = Some(RestoreTarget::capture(&self.settings));
                }
                let label = self.automation_source_label(&rule.source);
                match self.apply_profile_core(rule.profile) {
                    Ok(pl_err) => {
                        self.sync_fans_ui_curves();
                        let name = self.automation_profile_name(rule.profile);
                        log::write(&format!(
                            "Automation applied profile {} ({})",
                            rule.profile, label
                        ));
                        self.automation.active = Some(ActiveAutomation {
                            source: rule.source,
                            source_label: label.clone(),
                            profile: rule.profile,
                            since_ms: now,
                        });
                        let msg = self
                            .tr("toast_automation_applied")
                            .replacen("{}", &name, 1)
                            .replacen("{}", &label, 1);
                        self.toast(msg, ToastKind::Success);
                        if let Some(e) = pl_err {
                            self.toast(self.trf("toast_profile_pl_failed", &e), ToastKind::Warn);
                        }
                    }
                    Err(e) => {
                        if active.is_none() {
                            self.automation.restore = prev_restore;
                        }
                        log::error("Automation apply profile", &e);
                    }
                }
            }
            (None, Some(cur)) => {
                let target = self.automation.restore.take();
                self.automation.active = None;
                match target {
                    Some(target) => match self.restore_automation_baseline(target) {
                        Ok(pl_err) => {
                            self.sync_fans_ui_curves();
                            log::write(&format!(
                                "Automation ended, previous settings restored ({})",
                                cur.source_label
                            ));
                            self.toast(
                                self.trf("toast_automation_restored", &cur.source_label),
                                ToastKind::Info,
                            );
                            if let Some(e) = pl_err {
                                self.toast(self.trf("toast_profile_pl_failed", &e), ToastKind::Warn);
                            }
                        }
                        Err(e) => {
                            log::error("Automation restore", &e);
                            self.toast(
                                self.trf("toast_automation_restore_failed", &e),
                                ToastKind::Error,
                            );
                        }
                    },
                    None => {
                        self.toast(
                            self.trf("toast_automation_restored", &cur.source_label),
                            ToastKind::Info,
                        );
                    }
                }
            }
        }
    }

    // -----------------------------------------------------------------------
    // Lighting actions
    // -----------------------------------------------------------------------

    pub fn apply_keyboard(&mut self) {
        if !self.gcc_write_allowed() {
            self.toast(self.tr("gcc_banner"), ToastKind::Warn);
            return;
        }
        let r = self.rgb.apply_keyboard(&self.settings);
        match r {
            Ok(()) => {
                self.settings.save();
                self.toast(self.tr("toast_rgb_applied"), ToastKind::Success);
            }
            Err(e) => self.toast(self.trf("rgb_apply_failed", &e), ToastKind::Error),
        }
    }

    pub fn apply_light_bar(&mut self) {
        if !self.gcc_write_allowed() {
            self.toast(self.tr("gcc_banner"), ToastKind::Warn);
            return;
        }
        match self.rgb.apply_light_bar(&self.settings) {
            Ok(()) => {
                self.settings.save();
                self.toast(self.tr("toast_rgb_applied"), ToastKind::Success);
            }
            Err(e) => self.toast(self.trf("rgb_apply_failed", &e), ToastKind::Error),
        }
    }

    /// Push the disabled keyboard state to the controller (Apply on the
    /// lighting page while the keyboard toggle is off). Guarded like every
    /// other hardware write.
    pub fn turn_off_keyboard(&mut self) {
        if !self.gcc_write_allowed() {
            self.toast(self.tr("gcc_banner"), ToastKind::Warn);
            return;
        }
        match self.rgb.off_keyboard() {
            Ok(()) => {
                self.settings.save();
                self.toast(self.tr("toast_rgb_off"), ToastKind::Success);
            }
            Err(e) => self.toast(self.trf("rgb_apply_failed", &e), ToastKind::Error),
        }
    }

    pub fn turn_off_all_lighting(&mut self) {
        if !self.gcc_write_allowed() {
            self.toast(self.tr("gcc_banner"), ToastKind::Warn);
            return;
        }
        self.settings.keyboard_rgb_enabled = false;
        self.settings.light_bar_enabled = false;
        self.settings.save();
        let (kb, bar) = self.rgb.off_all();
        if let Err(e) = kb {
            log::error("Keyboard lighting off", e);
        }
        if self.light_bar_supported {
            if let Err(e) = bar {
                log::error("Light bar off", e);
            }
        }
        self.toast(self.tr("toast_lighting_off"), ToastKind::Success);
    }

    pub fn turn_off_light_bar(&mut self) {
        if !self.gcc_write_allowed() {
            self.toast(self.tr("gcc_banner"), ToastKind::Warn);
            return;
        }
        self.settings.light_bar_enabled = false;
        self.settings.save();
        if let Err(e) = self.rgb.off_light_bar() {
            log::error("Light bar off", e);
        }
        self.toast(self.tr("toast_rgb_off"), ToastKind::Success);
    }

    // -----------------------------------------------------------------------
    // Thermal alert override
    // -----------------------------------------------------------------------

    pub fn capture_override_state(&self) -> OverrideSaved {
        let s = &self.settings;
        OverrideSaved {
            fan_control_type: s.fan_control_type,
            fan_mode: s.fan_mode,
            fan_fixed_percent: s.fan_fixed_percent,
            curve_temps: s.curve_temps.clone(),
            curve_duties: s.curve_duties.clone(),
            ind_cpu_temps: s.independent_cpu_temps.clone(),
            ind_cpu_duties: s.independent_cpu_duties.clone(),
            ind_gpu_temps: s.independent_gpu_temps.clone(),
            ind_gpu_duties: s.independent_gpu_duties.clone(),
        }
    }

    pub fn handle_alert_event(&mut self, ev: AlertEvent, cpu_temp: i32) {
        match ev {
            AlertEvent::None => {}
            AlertEvent::Triggered => {
                self.last_alert_temp = cpu_temp;
                let msg = self.trf("alert_triggered", &cpu_temp.to_string());
                log::write(&format!("Thermal alert triggered: CPU {cpu_temp} C"));
                self.toast(msg, ToastKind::Warn);
            }
            AlertEvent::Cleared => {
                log::write("Thermal alert cleared");
                self.toast(self.tr("alert_cleared"), ToastKind::Info);
            }
            AlertEvent::OverrideOn => {
                self.last_alert_temp = cpu_temp;
                log::write(&format!("Thermal alert: emergency fan override on (CPU {cpu_temp} C)"));
                if !self.gcc_write_allowed() {
                    self.toast(self.tr("alert_override_blocked"), ToastKind::Warn);
                    return;
                }
                let Some(hw) = self.hardware.clone() else { return };
                self.override_saved = Some(self.capture_override_state());
                let flat_temps: Vec<i32> = (0..15).map(|i| 30 + i * 5).collect();
                let flat_duties = vec![100i32; 15];
                let result = if self.settings.fan_control_type == 1 {
                    hw.start_independent_fans(&flat_temps, &flat_duties, &flat_temps, &flat_duties)
                } else {
                    hw.apply_fan_preset(FanPreset::Fixed, 100, None, None)
                };
                match result {
                    Ok(()) => self.toast(self.tr("alert_override_on"), ToastKind::Warn),
                    Err(e) => {
                        log::error("Emergency fan override", &e);
                        self.toast(self.trf("toast_failed", &e), ToastKind::Error);
                    }
                }
            }
            AlertEvent::OverrideOff => {
                log::write("Thermal alert: emergency fan override off, restoring fan mode");
                if let Some(saved) = self.override_saved.take() {
                    if self.gcc_write_allowed() {
                        if let Some(hw) = self.hardware.clone() {
                            let result = if saved.fan_control_type == 1 {
                                hw.start_independent_fans(&saved.ind_cpu_temps, &saved.ind_cpu_duties, &saved.ind_gpu_temps, &saved.ind_gpu_duties)
                            } else {
                                hw.apply_fan_preset(
                                    FanPreset::from_i32(saved.fan_mode),
                                    saved.fan_fixed_percent,
                                    Some(&saved.curve_temps),
                                    Some(&saved.curve_duties),
                                )
                            };
                            if let Err(e) = result {
                                log::error("Restore fan mode after override", &e);
                            }
                        }
                    }
                }
                self.toast(self.tr("alert_override_off"), ToastKind::Info);
            }
        }
    }

    // -----------------------------------------------------------------------
    // Startup restore / resume
    // -----------------------------------------------------------------------

    pub fn spawn_startup_restore(&self, delay_ms: u64) {
        if self.control_blocked() {
            return;
        }
        if self
            .restore_busy
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return;
        }
        let Some(hw) = self.hardware.clone() else {
            self.restore_busy.store(false, Ordering::SeqCst);
            return;
        };
        let s = self.settings.clone();
        let rgb = self.rgb.clone();
        let light_bar_supported = self.light_bar_supported;
        let msg = self.restore_msg.clone();
        let busy = self.restore_busy.clone();
        // Pause live polling synchronously before the worker starts, then
        // always resume and clear the busy flag (V0.3 BeginRestore finally).
        hw.pause();
        struct RestoreDone {
            hw: Arc<HardwareManager>,
            busy: Arc<AtomicBool>,
        }
        impl Drop for RestoreDone {
            fn drop(&mut self) {
                self.hw.resume();
                self.busy.store(false, Ordering::SeqCst);
            }
        }
        let done_hw = hw.clone();
        let fallback_hw = hw.clone();
        let spawned = std::thread::Builder::new().name("startup-restore".into()).spawn(move || {
            hardware::init_com_mta();
            let done = RestoreDone { hw: done_hw, busy };
            if delay_ms > 0 {
                std::thread::sleep(Duration::from_millis(delay_ms));
            }
            let mut restored = false;
            if s.restore_fan_on_start {
                if s.passed(Feature::Fans) {
                    let result = if s.fan_control_type == 1 {
                        hw.start_independent_fans(
                            &s.independent_cpu_temps,
                            &s.independent_cpu_duties,
                            &s.independent_gpu_temps,
                            &s.independent_gpu_duties,
                        )
                    } else {
                        hw.apply_fan_preset(
                            FanPreset::from_i32(s.fan_mode),
                            s.fan_fixed_percent,
                            Some(&s.curve_temps),
                            Some(&s.curve_duties),
                        )
                    };
                    match result {
                        Ok(()) => {
                            restored = true;
                            log::write("Restored fan profile");
                        }
                        Err(e) => log::error("Fan profile restore", e),
                    }
                } else {
                    log::write("Fan profile restore skipped: the fan test has not passed");
                }
                power::set(s.power_mode);
            }
            if s.active_profile > 0 && s.pl1_target > 0 && s.pl2_target > 0 {
                if let Err(e) = cpu_power::try_apply(&CpuLimit::new(s.pl1_target, s.pl2_target, 56)) {
                    log::write(&format!("PL1/PL2 not restored: {e}"));
                }
            }
            if s.passed(Feature::Battery) {
                match hw.set_charge_limit(s.charge_limit) {
                    Ok(()) => {
                        restored = true;
                        log::write("Restored charge limit");
                    }
                    Err(e) => log::error("Charge limit restore", e),
                }
            } else {
                log::write("Charge limit restore skipped: the battery test has not passed");
            }
            if s.passed(Feature::Lighting) {
                if s.apply_rgb_on_start {
                    if s.keyboard_rgb_enabled {
                        if rgb.apply_keyboard(&s).is_ok() {
                            restored = true;
                        }
                    } else {
                        let _ = rgb.off_keyboard();
                    }
                    if light_bar_supported {
                        if s.light_bar_enabled {
                            if rgb.apply_light_bar(&s).is_ok() {
                                restored = true;
                            }
                        } else {
                            let _ = rgb.off_light_bar();
                        }
                    }
                } else {
                    // Disabled lighting must stay off after a reboot even when
                    // "apply lighting at startup" is turned off.
                    if !s.keyboard_rgb_enabled {
                        let _ = rgb.off_keyboard();
                    }
                    if light_bar_supported && !s.light_bar_enabled {
                        let _ = rgb.off_light_bar();
                    }
                }
            } else {
                log::write("Lighting restore skipped: the lighting test has not passed");
            }
            drop(done);
            if restored {
                if let Ok(mut m) = msg.lock() {
                    *m = Some("restored".to_string());
                }
            }
        });
        if spawned.is_err() {
            fallback_hw.resume();
            self.restore_busy.store(false, Ordering::SeqCst);
        }
    }

    // -----------------------------------------------------------------------
    // Updates
    // -----------------------------------------------------------------------

    pub fn start_update_check(&mut self) {
        if self.update.checking || self.update.downloading {
            return;
        }
        self.update.checking = true;
        self.update.status = Some(self.tr("settings_checking").to_string());
        let (tx, rx) = channel();
        self.update.check_rx = Some(rx);
        let _ = std::thread::Builder::new().name("update-check".into()).spawn(move || {
            let _ = tx.send(update::check());
        });
    }

    pub fn start_update_download(&mut self) {
        if self.update.downloading || self.update.checking {
            return;
        }
        let Some(info) = self.update.info.clone() else { return };
        self.update.downloading = true;
        self.update.progress.store(0, Ordering::SeqCst);
        let progress = self.update.progress.clone();
        let (tx, rx) = channel();
        self.update.download_rx = Some(rx);
        let _ = std::thread::Builder::new().name("update-download".into()).spawn(move || {
            let result = update::download(&info, &|p| {
                progress.store(p, Ordering::SeqCst);
            });
            let _ = tx.send(result);
        });
    }

    fn poll_update(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.update.check_rx {
            if let Ok(result) = rx.try_recv() {
                self.update.check_rx = None;
                self.update.checking = false;
                self.update.checked_this_session = true;
                self.settings.last_update_check_utc = Settings::date_ms_now();
                self.settings.save();
                if result.success {
                    if result.has_update {
                        if let Some(info) = result.info {
                            let version = info.version.clone();
                            self.update.status = Some(self.trf("settings_update_available", &version));
                            let skipped = self.settings.skipped_update_version == version;
                            self.update.info = Some(info);
                            if !skipped {
                                self.update.prompt = true;
                            }
                        }
                    } else {
                        self.update.info = None;
                        self.update.status = Some(self.tr("settings_up_to_date").to_string());
                    }
                } else {
                    let err = result.error.unwrap_or_default();
                    self.update.status = Some(self.trf("settings_update_failed", &err));
                }
            }
        }
        if let Some(rx) = &self.update.download_rx {
            if let Ok(result) = rx.try_recv() {
                self.update.download_rx = None;
                self.update.downloading = false;
                match result {
                    Ok(path) => {
                        self.update.status = Some(self.tr("settings_installer_started").to_string());
                        match update::run_installer(&path) {
                            Ok(()) => {
                                log::write("Installer started; closing Gigabyte Lite");
                                self.exiting = true;
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                            Err(e) => {
                                self.update.status = Some(self.trf("settings_download_failed", &e));
                            }
                        }
                    }
                    Err(e) => {
                        self.update.status = Some(self.trf("settings_download_failed", &e));
                        self.toast(self.trf("settings_download_failed", &e), ToastKind::Error);
                    }
                }
            }
        }
    }

    // -----------------------------------------------------------------------
    // Diagnostics
    // -----------------------------------------------------------------------

    pub fn export_diagnostics(&mut self) {
        let snap = self.snapshot();
        let disk_snap = self.disk_snapshot.lock().map(|d| d.clone()).unwrap_or_default();
        let gcc_state = gcc::load_state();
        let evidence = gcc::detect_active();
        let mut app_info = format!(
            "Gigabyte Lite {}\r\nVersion: {}\r\nOS: {}\r\nModel: {} ({})\r\nCPU: {}\r\nLanguage: {}\r\nPage: {}\r\nGCC blocked: {}\r\nEC ok: {}\r\n",
            log::VERSION,
            log::VERSION_NUM,
            std::env::consts::OS,
            self.model.name,
            self.model.code,
            model::cpu_name(),
            self.lang,
            self.page,
            self.gcc_blocked,
            self.ec_ok,
        );
        app_info.push_str(&format!(
            "Fan control type: {}\r\nFan mode: {}\r\nPower mode: {}\r\nCharge limit: {}\r\nActive profile: {}\r\nThermal alert: enabled={} threshold={} override={}\r\n",
            self.settings.fan_control_type,
            self.settings.fan_mode,
            self.settings.power_mode,
            self.settings.charge_limit,
            self.settings.active_profile,
            self.settings.thermal_alert_enabled,
            self.settings.thermal_alert_temp,
            self.settings.emergency_fan_override,
        ));
        let automation_active = match &self.automation.active {
            Some(a) => match a.source {
                RuleSource::App(i) => format!("app[{i}] profile={}", a.profile),
                RuleSource::Schedule(i) => format!("schedule[{i}] profile={}", a.profile),
                RuleSource::Power => format!("power profile={}", a.profile),
            },
            None => "none".to_string(),
        };
        app_info.push_str(&format!(
            "Automation: enabled={} power_switch={} ac_profile={} battery_profile={} app_rules={} schedule_rules={} active={}\r\n",
            self.settings.automation_enabled,
            self.settings.auto_ac_enabled,
            self.settings.auto_ac_profile,
            self.settings.auto_battery_profile,
            self.settings.app_profile_rules.len(),
            self.settings.schedule_rules.len(),
            automation_active,
        ));
        let hardware_info = format!(
            "hardware_ok={}\r\ncpu_temp={}\r\ngpu_temp={}\r\ncpu_duty={}\r\ngpu_duty={}\r\nfan1_rpm={}\r\nfan2_rpm={}\r\nfan3_rpm={}\r\nfan4_rpm={}\r\ncpu_fan_rpm={}\r\ngpu_fan_rpm={}\r\ncharge_limit={}\r\ncharge_stop={}\r\nmux={}\r\nbattery_percent={}\r\nbattery_health={}\r\nbattery_cycles={}\r\nac_online={}\r\n",
            snap.hardware_ok,
            snap.cpu_temp,
            snap.gpu_temp,
            snap.cpu_duty,
            snap.gpu_duty,
            snap.fan1_rpm(),
            snap.fan2_rpm(),
            snap.fan3_rpm(),
            snap.fan4_rpm(),
            snap.cpu_fan_rpm(),
            snap.gpu_fan_rpm(),
            snap.charge_limit(),
            snap.charge_stop,
            snap.mux,
            snap.battery_percent,
            snap.battery_health,
            snap.battery_cycles,
            snap.ac_online,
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
        let telemetry_csv = {
            let mut csv = String::from("timestamp_iso,uptime_s,cpu_temp_c,gpu_temp_c,cpu_fan_rpm,gpu_fan_rpm,cpu_duty_pct,gpu_duty_pct\n");
            let base = self.telemetry.started_ms;
            for s in self.telemetry.samples() {
                let uptime = if base > 0 && s.time_ms >= base { (s.time_ms - base) as f64 / 1000.0 } else { 0.0 };
                csv.push_str(&format!(
                    "{},{:.1},{},{},{},{},{},{}\n",
                    crate::telemetry::ms_to_iso(s.time_ms),
                    uptime,
                    s.cpu_temp.max(0),
                    s.gpu_temp.max(0),
                    s.cpu_rpm.max(0),
                    s.gpu_rpm.max(0),
                    s.cpu_duty.max(0),
                    s.gpu_duty.max(0),
                ));
            }
            Some(csv)
        };
        let input = DiagInput {
            app_info,
            hardware: hardware_info,
            disks: disk::summary(&disk_snap),
            gcc: gcc_info,
            telemetry_csv,
        };
        match diagnostics::export(&input) {
            Ok(path) => {
                let p = path.to_string_lossy().to_string();
                self.diag_path = Some(p.clone());
                self.toast(self.trf("settings_diagnostics_done", &p), ToastKind::Success);
            }
            Err(e) => {
                self.toast(self.trf("settings_diagnostics_failed", &e), ToastKind::Error);
            }
        }
    }

    pub fn reset_settings(&mut self) {
        let lang = self.lang.clone();
        let mut fresh = Settings::default();
        fresh.language = lang.clone();
        fresh.language_selected = true;
        fresh.test_offer_answered = true;
        // Keep the hardware test results: a reset must not unlock untested
        // functions or re-enable features that failed their test.
        fresh.test_ec_read = self.settings.test_ec_read;
        fresh.test_fans = self.settings.test_fans;
        fresh.test_mux = self.settings.test_mux;
        fresh.test_lighting = self.settings.test_lighting;
        fresh.test_battery = self.settings.test_battery;
        fresh.last_page = self.page as i32;
        if let Some(hw) = &self.hardware {
            hw.stop_independent_fans();
        }
        self.settings = fresh;
        self.settings.save();
        self.automation.reset();
        self.fans_ui = FansUi::from_settings(&self.settings);
        self.override_saved = None;
        winmsg::enable_hotkeys(self.settings.hotkeys_enabled && !self.gcc_blocked);
        self.toast(self.tr("toast_settings_reset"), ToastKind::Success);
    }

    // -----------------------------------------------------------------------
    // Event handling
    // -----------------------------------------------------------------------

    fn poll_events(&mut self, ctx: &egui::Context) {
        // Tray icon and menu events (queued by the background listeners,
        // which also wake the event loop).
        while let Some(msg) = crate::tray::poll_message() {
            match msg {
                crate::tray::TrayMessage::Icon(
                    tray_icon::TrayIconEvent::Click { button: tray_icon::MouseButton::Left, button_state: tray_icon::MouseButtonState::Up, .. }
                    | tray_icon::TrayIconEvent::DoubleClick { .. },
                ) => {
                    self.show_window(ctx);
                }
                crate::tray::TrayMessage::Menu(ev) => match ev.id.0.as_str() {
                    "open" => self.show_window(ctx),
                    "exit" => {
                        self.exiting = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    _ => {}
                },
                _ => {}
            }
        }
        // Hidden message window events (single instance, hotkeys, power).
        while let Some(ev) = winmsg::poll_event() {
            match ev {
                WinEvent::ShowWindow => self.show_window(ctx),
                WinEvent::HotkeyFan(i) => {
                    if self.phase == Phase::Ready && self.settings.hotkeys_enabled && !self.gcc_blocked {
                        // Ctrl+Alt+1..4 select classic cooling presets
                        // (Normal / Quiet / Gaming / Turbo), never a
                        // performance profile and never in independent mode.
                        if self.settings.fan_control_type == 1 {
                            self.toast(self.tr("classic_disabled_independent"), ToastKind::Warn);
                        } else {
                            let fixed = self.settings.fan_fixed_percent;
                            self.apply_classic_fan(FanPreset::from_i32(i), fixed, None, None);
                        }
                    }
                }
                WinEvent::HotkeyPower => {
                    if self.phase == Phase::Ready && self.settings.hotkeys_enabled && !self.gcc_blocked {
                        let next = (self.settings.power_mode + 1).rem_euclid(3);
                        self.set_power_mode(next);
                    }
                }
                WinEvent::Resume => {
                    if self.phase == Phase::Ready && self.ec_ok && self.gcc_write_allowed() {
                        log::write("Resume from sleep: restoring hardware settings");
                        self.spawn_startup_restore(3000);
                    }
                }
                WinEvent::SessionEnd => {
                    if let Some(hw) = &self.hardware {
                        let gcc_active = self.gcc_blocked || gcc::detect_active_light();
                        hw.restore_classic_auto_on_exit(gcc_active);
                    }
                    self.settings.save();
                }
                WinEvent::HotkeysFailed => {
                    self.toast(self.tr("toast_hotkeys_failed"), ToastKind::Warn);
                }
            }
        }
    }

    pub fn show_window(&mut self, ctx: &egui::Context) {
        self.hidden_to_tray = false;
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    }

    pub fn hide_to_tray(&mut self, ctx: &egui::Context) {
        self.hidden_to_tray = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
    }

    fn poll_background(&mut self, ctx: &egui::Context) {
        // Hardware test result.
        if let Some(rx) = &self.test_ui.rx {
            if let Ok((report, settings)) = rx.try_recv() {
                self.test_ui.rx = None;
                // Resume live polling before the report is shown (V0.3
                // RunFeatureTest resumes in its finally block).
                if self.test_paused_hw {
                    if let Some(hw) = &self.hardware {
                        hw.resume();
                    }
                    self.test_paused_hw = false;
                }
                // Keep user settings that may have changed while the test ran
                // (e.g. the page or thermal-alert options), take feature
                // states and restored hardware profiles from the test result.
                self.settings.test_ec_read = settings.test_ec_read;
                self.settings.test_fans = settings.test_fans;
                self.settings.test_mux = settings.test_mux;
                self.settings.test_lighting = settings.test_lighting;
                self.settings.test_battery = settings.test_battery;
                if report.ran_any() {
                    self.settings.fan_mode = settings.fan_mode;
                    self.settings.fan_fixed_percent = settings.fan_fixed_percent;
                    self.settings.curve_temps = settings.curve_temps;
                    self.settings.curve_duties = settings.curve_duties;
                    self.settings.fan_control_type = settings.fan_control_type;
                    self.settings.independent_cpu_temps = settings.independent_cpu_temps;
                    self.settings.independent_cpu_duties = settings.independent_cpu_duties;
                    self.settings.independent_gpu_temps = settings.independent_gpu_temps;
                    self.settings.independent_gpu_duties = settings.independent_gpu_duties;
                    self.settings.charge_limit = settings.charge_limit;
                    self.settings.keyboard_rgb_enabled = settings.keyboard_rgb_enabled;
                    self.settings.rgb_effect = settings.rgb_effect;
                    self.settings.rgb_color = settings.rgb_color;
                    self.settings.rgb_brightness = settings.rgb_brightness;
                    self.settings.rgb_speed = settings.rgb_speed;
                    self.settings.rgb_direction = settings.rgb_direction;
                    self.settings.zone_left_r = settings.zone_left_r;
                    self.settings.zone_left_g = settings.zone_left_g;
                    self.settings.zone_left_b = settings.zone_left_b;
                    self.settings.zone_center_r = settings.zone_center_r;
                    self.settings.zone_center_g = settings.zone_center_g;
                    self.settings.zone_center_b = settings.zone_center_b;
                    self.settings.zone_right_r = settings.zone_right_r;
                    self.settings.zone_right_g = settings.zone_right_g;
                    self.settings.zone_right_b = settings.zone_right_b;
                    self.settings.zone_brightness = settings.zone_brightness;
                    self.settings.light_bar_enabled = settings.light_bar_enabled;
                    self.settings.light_bar_effect = settings.light_bar_effect;
                    self.settings.light_bar_color = settings.light_bar_color;
                    self.settings.light_bar_brightness = settings.light_bar_brightness;
                    self.settings.light_bar_speed = settings.light_bar_speed;
                    self.settings.light_bar_direction = settings.light_bar_direction;
                    self.settings.light_bar_custom_r = settings.light_bar_custom_r;
                    self.settings.light_bar_custom_g = settings.light_bar_custom_g;
                    self.settings.light_bar_custom_b = settings.light_bar_custom_b;
                    self.settings.pl1_target = settings.pl1_target;
                    self.settings.pl2_target = settings.pl2_target;
                    self.fans_ui = FansUi::from_settings(&self.settings);
                }
                self.settings.save();
                self.test_ui.report = Some(report);
                self.phase = Phase::TestReport;
            }
        }
        // GCC disable / restore result.
        if let Some(rx) = &self.gcc_ui.rx {
            if let Ok(result) = rx.try_recv() {
                self.gcc_ui.rx = None;
                self.gcc_ui.busy = false;
                match result {
                    Ok(_) => {
                        if self.phase == Phase::GccGuard {
                            gcc::set_user_preference("disabled", false);
                            self.set_gcc_blocked_state(false);
                            self.gcc_ui.error = None;
                            self.gcc_ui.evidence.clear();
                            log::write("GCC disabled at startup; control unlocked");
                            self.begin_after_gcc();
                        } else if self.gcc_restore_prompt {
                            self.gcc_restore_prompt = false;
                            self.gcc_ui.error = None;
                            self.toast(self.tr("gcc_restored"), ToastKind::Success);
                        } else {
                            self.set_gcc_blocked_state(false);
                            gcc::set_blocked(false);
                            self.gcc_ui.error = None;
                            self.gcc_ui.evidence.clear();
                            gcc::log_runtime("GCC disabled from main window; control unlocked");
                            log::write("GCC disabled; control unlocked");
                            self.toast(self.tr("gcc_unlocked"), ToastKind::Success);
                            if self.phase == Phase::Ready {
                                winmsg::enable_hotkeys(self.settings.hotkeys_enabled);
                                self.spawn_startup_restore(0);
                            }
                        }
                    }
                    Err(e) => {
                        if self.gcc_restore_prompt {
                            self.gcc_restore_prompt = false;
                            self.toast(self.trf("gcc_restore_failed", &e), ToastKind::Error);
                        } else {
                            self.gcc_ui.error = Some(e);
                        }
                    }
                }
                // A successful restore brings GCC back and a successful disable
                // clears it; re-evaluate right away instead of waiting for the
                // next one-second Ready tick. No-op in startup phases.
                self.gcc_guard_tick();
            }
        }
        // Startup restore notification.
        let restored = self.restore_msg.lock().ok().and_then(|mut m| m.take());
        if restored.is_some() {
            self.toast(self.tr("toast_restored"), ToastKind::Info);
        }
        self.poll_update(ctx);
    }

    fn poll_live_data(&mut self, ctx: &egui::Context) {
        let now = hardware::now_ms();
        if now.saturating_sub(self.last_sample_ms) >= 1000 {
            self.last_sample_ms = now;
            // Dynamic GCC guard: OSDwindow/GCC can start after the app is Ready.
            self.gcc_guard_tick();
            if let Some(hw) = &self.hardware {
                let snap = hw.last();
                if snap.hardware_ok {
                    self.telemetry.push(Sample {
                        time_ms: now,
                        cpu_temp: snap.cpu_temp,
                        gpu_temp: snap.gpu_temp,
                        cpu_rpm: snap.cpu_fan_rpm(),
                        gpu_rpm: snap.gpu_fan_rpm(),
                        cpu_duty: snap.cpu_duty,
                        gpu_duty: snap.gpu_duty,
                    });
                    let ev = self.telemetry.evaluate_alert(
                        snap.cpu_temp,
                        self.settings.thermal_alert_enabled,
                        self.settings.thermal_alert_temp,
                        self.settings.emergency_fan_override,
                    );
                    if ev != AlertEvent::None {
                        self.handle_alert_event(ev, snap.cpu_temp);
                    }
                }
            }
            self.automation_tick();
        }
        // Tray tooltip refresh (every 2 seconds).
        if now.saturating_sub(self.last_tray_ms) >= 2000 {
            self.last_tray_ms = now;
            crate::tray::update_tooltip(self);
        }
        // Automatic update check (once per 24 hours).
        if let Some(due) = self.update.auto_due {
            if Instant::now() >= due {
                self.update.auto_due = None;
                let last = parse_date_ms(&self.settings.last_update_check_utc).unwrap_or(0);
                let day_ms = 24u64 * 3600 * 1000;
                if now.saturating_sub(last) >= day_ms {
                    self.start_update_check();
                }
            }
        }
        let _ = ctx;
    }

    // -----------------------------------------------------------------------
    // Layout
    // -----------------------------------------------------------------------

    fn draw_sidebar(&mut self, root: &mut egui::Ui) {
        egui::Panel::left("sidebar")
            .frame(egui::Frame::NONE)
            .exact_size(232.0)
            .resizable(false)
            .show_inside(root, |ui| {
                let rect = ui.max_rect();
                let painter = ui.painter().clone();
                // Vertical gradient with a warm glow from the top and a cool
                // glow at the bottom; costs only three gradient quads.
                paint_v_gradient(&painter, rect, Color32::from_rgb(15, 20, 32), SIDEBAR_DEEP);
                let top_glow = Rect::from_min_size(rect.min, Vec2::new(rect.width(), 240.0));
                paint_v_gradient(&painter, top_glow, alpha(ACCENT, 18), alpha(ACCENT, 0));
                let cool = Rect::from_min_size(Pos2::new(rect.left(), rect.bottom() - 260.0), Vec2::new(rect.width(), 260.0));
                paint_v_gradient(&painter, cool, alpha(BLUE, 0), alpha(BLUE, 10));
                // Hairline separator that fades towards the bottom.
                let line = Rect::from_min_max(Pos2::new(rect.right() - 1.0, rect.top()), rect.max);
                paint_v_gradient(&painter, line, alpha(BORDER_HI, 170), alpha(BORDER, 40));

                let inner = rect.shrink2(Vec2::new(16.0, 18.0));
                let header_h = 46.0;
                let bottom_h = 104.0;

                // Header: brand mark, name and version pill.
                let header_rect = Rect::from_min_size(inner.min, Vec2::new(inner.width(), header_h));
                {
                    let mut hui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(header_rect)
                            .layout(Layout::left_to_right(Align::Center)),
                    );
                    logo_mark(&mut hui, 40.0);
                    hui.add_space(10.0);
                    hui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 3.0;
                        ui.label(strong("Gigabyte Lite", 18.0, Color32::WHITE));
                        pill(ui, log::VERSION, ACCENT_AMBER, ACCENT_SOFT);
                    });
                }

                // Navigation items.
                let nav_top = inner.top() + header_h + 22.0;
                let nav_bottom = inner.bottom() - bottom_h - 16.0;
                let nav_rect = Rect::from_min_max(Pos2::new(inner.left(), nav_top), Pos2::new(inner.right(), nav_bottom));
                let icons = [
                    NavIcon::Overview,
                    NavIcon::Telemetry,
                    NavIcon::Fans,
                    NavIcon::Power,
                    NavIcon::Battery,
                    NavIcon::Disk,
                    NavIcon::Lighting,
                    NavIcon::Automation,
                    NavIcon::Settings,
                ];
                let mut nav_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(nav_rect)
                        .layout(Layout::top_down(Align::Min)),
                );
                nav_ui.spacing_mut().item_spacing = Vec2::new(0.0, 4.0);
                let width = nav_ui.available_width();
                for (i, key) in NAV_KEYS.iter().enumerate() {
                    let selected = self.page == i;
                    let text = self.tr(key);
                    let clicked = nav_ui
                        .push_id(("nav", i), |ui| {
                            let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 42.0), Sense::click());
                            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                            let sel = ui.ctx().animate_bool_with_time(resp.id.with("sel"), selected, 0.18);
                            let hov = ui.ctx().animate_bool_with_time(resp.id.with("hov"), resp.hovered(), 0.10);
                            let painter = ui.painter();
                            let radius = CornerRadius::same(10);
                            let base = mix(Color32::from_rgb(15, 20, 32), SURFACE, hov * 0.85);
                            let sel_fill = mix(Color32::from_rgb(27, 24, 25), ACCENT_SOFT, 0.70);
                            let fill = mix(base, sel_fill, sel);
                            if sel > 0.02 {
                                paint_glow_rect(painter, rect, 10, ACCENT, 0.28 * sel);
                                painter.rect_filled(rect, radius, fill);
                                painter.rect_stroke(
                                    rect,
                                    radius,
                                    Stroke::new(1.0_f32, alpha(ACCENT, (120.0 * sel) as u8)),
                                    StrokeKind::Inside,
                                );
                                // Left accent bar with a soft halo.
                                let bar = Rect::from_min_max(
                                    Pos2::new(rect.left() + 2.0, rect.top() + 10.0),
                                    Pos2::new(rect.left() + 5.0, rect.bottom() - 10.0),
                                );
                                painter.rect_filled(bar.expand(3.0), CornerRadius::same(4), alpha(ACCENT, (34.0 * sel) as u8));
                                painter.rect_filled(bar, CornerRadius::same(2), alpha(ACCENT_AMBER, (255.0 * sel) as u8));
                            } else if hov > 0.02 {
                                painter.rect_filled(rect, radius, fill);
                                painter.rect_stroke(
                                    rect,
                                    radius,
                                    Stroke::new(1.0_f32, alpha(BORDER_HI, (80.0 * hov) as u8)),
                                    StrokeKind::Inside,
                                );
                            }
                            let fg = mix(MUTED, Color32::WHITE, sel.max(hov * 0.9));
                            let icon_color = mix(fg, ACCENT_AMBER, sel);
                            paint_nav_icon(painter, Pos2::new(rect.left() + 22.0, rect.center().y), icons[i], icon_color);
                            let font = FontId::new(14.0, if sel > 0.5 { bold_family() } else { FontFamily::Proportional });
                            let g = painter.layout_no_wrap(text.to_string(), font, fg);
                            painter.galley(Pos2::new(rect.left() + 42.0, rect.center().y - g.size().y / 2.0), g, fg);
                            resp.clicked()
                        })
                        .inner;
                    if clicked && self.page != i {
                        self.page = i;
                        self.settings.last_page = i as i32;
                        self.settings.save();
                        self.page_anim = Instant::now();
                    }
                }

                // Bottom status card: connection state, model and live temps.
                let bottom_rect = Rect::from_min_size(
                    Pos2::new(inner.left(), inner.bottom() - bottom_h),
                    Vec2::new(inner.width(), bottom_h),
                );
                {
                    let painter = ui.painter().clone();
                    let radius = CornerRadius::same(13);
                    paint_shadow(&painter, bottom_rect, 13, 12, 3, 70);
                    painter.rect_filled(bottom_rect, radius, alpha(SURFACE, 150));
                    painter.rect_stroke(bottom_rect, radius, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
                    let top = Rect::from_min_max(
                        Pos2::new(bottom_rect.left() + 12.0, bottom_rect.top() + 1.0),
                        Pos2::new(bottom_rect.right() - 12.0, bottom_rect.top() + 1.6),
                    );
                    painter.rect_filled(top, CornerRadius::ZERO, alpha(Color32::WHITE, 20));

                    let b = bottom_rect.shrink(13.0);
                    let (dot, text) = if !self.ec_ok {
                        (RED, self.tr("control_locked"))
                    } else if self.gcc_blocked {
                        (YELLOW, self.tr("gcc_active"))
                    } else {
                        (GREEN, self.tr("connected"))
                    };
                    paint_dot_glow(&painter, Pos2::new(b.left() + 5.0, b.top() + 8.0), 3.4, dot);
                    let g = painter.layout_no_wrap(text.to_string(), FontId::new(12.0, bold_family()), TEXT);
                    painter.galley(Pos2::new(b.left() + 17.0, b.top() + 8.0 - g.size().y / 2.0), g, TEXT);
                    let model_line = format!("{} · {}", self.model.name, self.model.code);
                    let mg = painter.layout(model_line, FontId::new(11.0, FontFamily::Proportional), MUTED, b.width());
                    painter.galley(Pos2::new(b.left(), b.top() + 26.0), mg, MUTED);
                    let snap = self.snapshot();
                    if snap.hardware_ok {
                        let y = b.bottom() - 8.0;
                        let cpu = format!("CPU {} °C", fmt_temp(snap.cpu_temp));
                        let cg = painter.layout_no_wrap(cpu, FontId::new(12.0, bold_family()), temp_color(snap.cpu_temp));
                        painter.galley(Pos2::new(b.left(), y - cg.size().y / 2.0), cg, TEXT);
                        let gpu = format!("GPU {} °C", fmt_temp(snap.gpu_temp));
                        let gg = painter.layout_no_wrap(gpu, FontId::new(12.0, bold_family()), temp_color(snap.gpu_temp));
                        painter.galley(Pos2::new(b.right() - gg.size().x, y - gg.size().y / 2.0), gg, TEXT);
                    }
                }
            });
    }

    fn draw_gcc_banner(&mut self, ui: &mut egui::Ui) {
        if !self.gcc_blocked || self.phase != Phase::Ready {
            return;
        }
        let error = self.gcc_ui.error.clone();
        card_fill(ui, RED_SOFT, Color32::from_rgb(110, 44, 54), |ui| {
            ui.horizontal(|ui| {
                ui.label(strong(self.tr("gcc_banner"), 13.5, RED));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if self.gcc_ui.busy {
                        ui.spinner();
                        ui.label(normal(self.tr("gcc_disabling"), 12.5, MUTED));
                    } else if primary_button(ui, self.tr("gcc_banner_retry")).clicked() {
                        self.start_gcc_disable();
                    }
                });
            });
            if let Some(err) = &error {
                ui.add_space(4.0);
                ui.label(normal(format!("{}: {}", self.tr("gcc_failed"), err), 12.5, RED));
                muted(ui, self.tr("gcc_failed_hint"));
            }
        });
        ui.add_space(10.0);
    }

    fn draw_toast(&mut self, ctx: &egui::Context) {
        const TOTAL_MS: u64 = 4500;
        const FADE_IN_MS: u64 = 180;
        const FADE_OUT_MS: u64 = 320;
        let Some(toast) = &self.toast else { return };
        let elapsed = toast.at.elapsed();
        if elapsed > Duration::from_millis(TOTAL_MS) {
            self.toast = None;
            return;
        }
        let accent = match toast.kind {
            ToastKind::Info => BLUE,
            ToastKind::Success => GREEN,
            ToastKind::Warn => YELLOW,
            ToastKind::Error => RED,
        };
        let text = toast.text.clone();
        let fade_in = (elapsed.as_secs_f32() / (FADE_IN_MS as f32 / 1000.0)).clamp(0.0, 1.0);
        let fade_out = ((TOTAL_MS as f32 - elapsed.as_millis() as f32) / FADE_OUT_MS as f32).clamp(0.0, 1.0);
        let opacity = ease_out_cubic(fade_in) * fade_out;
        let slide = (1.0 - ease_out_cubic(fade_in)) * 14.0;
        egui::Area::new(egui::Id::new("toast"))
            .anchor(Align2::RIGHT_BOTTOM, [-24.0, -20.0 + slide])
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                ui.multiply_opacity(opacity);
                egui::Frame::new()
                    .fill(SURFACE)
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin { left: 15, right: 18, top: 11, bottom: 11 })
                    .stroke(Stroke::new(1.0_f32, mix(BORDER, accent, 0.5)))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 6],
                        blur: 18,
                        spread: 0,
                        color: Color32::from_black_alpha(130),
                    })
                    .show(ui, |ui| {
                        ui.set_max_width(460.0);
                        ui.horizontal(|ui| {
                            let (rect, _) = ui.allocate_exact_size(Vec2::new(14.0, 18.0), Sense::hover());
                            paint_dot_glow(ui.painter(), rect.center(), 3.6, accent);
                            ui.label(normal(text, 13.0, TEXT));
                        });
                    });
            });
        // Animate the entrance and exit only; between them the toast is
        // completely static, so no frames are requested while it rests on
        // screen. With the direct CPU rasterizer a frame costs real CPU time,
        // and holding a fixed 50 ms cadence for 4.5 s would waste ~1.5 s of
        // CPU time per toast.
        let elapsed_ms = elapsed.as_millis() as u64;
        if elapsed_ms < FADE_IN_MS {
            ctx.request_repaint_after(Duration::from_millis(50));
        } else if elapsed_ms < TOTAL_MS - FADE_OUT_MS {
            // Sleep until the exit fade is due (plus a few milliseconds so
            // egui's predicted-frame-time subtraction cannot land early).
            let until_fade_out = TOTAL_MS - FADE_OUT_MS - elapsed_ms + 20;
            ctx.request_repaint_after(Duration::from_millis(until_fade_out));
        } else {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
    }

    fn draw_ready(&mut self, ctx: &egui::Context, root: &mut egui::Ui) {
        self.draw_sidebar(root);
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show_inside(root, |ui| {
                let rect = ui.max_rect();
                paint_panel_background(ui.painter(), rect);
                let inner = rect.shrink2(Vec2::new(28.0, 20.0));
                let mut ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(inner)
                        .layout(Layout::top_down(Align::Min)),
                );

                // Page header: title + subtitle on the left, live status pills
                // on the right.
                let title = self.tr(self.page_title_key());
                let subtitle = self.page_subtitle();
                let snap = self.snapshot();
                let (status_dot_color, status_text) = if !self.ec_ok {
                    (RED, self.tr("control_locked"))
                } else if self.gcc_blocked {
                    (YELLOW, self.tr("gcc_active"))
                } else {
                    (GREEN, self.tr("connected"))
                };
                let status_pill = |ui: &mut egui::Ui, dot: Color32, label: &str| {
                    let g = ui.painter().layout_no_wrap(label.to_string(), FontId::new(11.5, bold_family()), TEXT);
                    let size = Vec2::new(g.size().x + 36.0, 28.0);
                    let (r, _) = ui.allocate_exact_size(size, Sense::hover());
                    let p = ui.painter();
                    p.rect_filled(r, CornerRadius::same(14), alpha(SURFACE, 150));
                    p.rect_stroke(r, CornerRadius::same(14), Stroke::new(1.0_f32, alpha(dot, 80)), StrokeKind::Inside);
                    paint_dot_glow(p, Pos2::new(r.left() + 15.0, r.center().y), 3.2, dot);
                    p.galley(Pos2::new(r.left() + 25.0, r.center().y - g.size().y / 2.0), g, TEXT);
                };
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 3.0;
                        ui.label(strong(title, 25.0, Color32::WHITE));
                        ui.label(normal(subtitle, 12.5, MUTED));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        status_pill(ui, status_dot_color, status_text);
                        ui.add_space(4.0);
                        if snap.hardware_ok {
                            let gpu = format!("GPU {} °C", fmt_temp(snap.gpu_temp));
                            status_pill(ui, temp_color(snap.gpu_temp), &gpu);
                            ui.add_space(2.0);
                            let cpu = format!("CPU {} °C", fmt_temp(snap.cpu_temp));
                            status_pill(ui, temp_color(snap.cpu_temp), &cpu);
                            ui.add_space(2.0);
                        }
                    });
                });
                ui.add_space(12.0);
                self.draw_gcc_banner(&mut ui);

                // Page transition: fade + a few pixels of upward slide.
                let t = (self.page_anim.elapsed().as_secs_f32() / 0.22).clamp(0.0, 1.0);
                let e = ease_out_cubic(t);
                let apply_transition = |ui: &mut egui::Ui| {
                    if t < 1.0 {
                        ui.multiply_opacity(0.30 + 0.70 * e);
                        ui.add_space((1.0 - e) * 10.0);
                        ctx.request_repaint_after(Duration::from_millis(16));
                    }
                };
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(&mut ui, |ui| {
                    apply_transition(ui);
                    ui.set_min_width(ui.available_width());
                    match self.page {
                        0 => self.page_overview(ui),
                        1 => self.page_telemetry(ui),
                        2 => self.page_fans(ui),
                        3 => self.page_power(ui),
                        4 => self.page_battery(ui),
                        5 => self.page_disk(ui),
                        6 => self.page_lighting(ui),
                        7 => self.page_automation(ui),
                        _ => self.page_settings(ui),
                    }
                    ui.add_space(24.0);
                });
            });
        self.draw_toast(ctx);
    }

    fn draw_phase_background(&mut self, root: &mut egui::Ui) {
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show_inside(root, |ui| {
                let rect = ui.max_rect();
                let painter = ui.painter();
                paint_panel_background(painter, rect);
                // Soft centered glow and brand watermark behind the dialogs.
                let c = rect.center();
                painter.circle_filled(c, 300.0, alpha(ACCENT, 6));
                painter.circle_filled(c, 190.0, alpha(ACCENT, 7));
                let text = format!("{} {}", log::APP_NAME, log::VERSION);
                let g = painter.layout_no_wrap(text, FontId::new(30.0, bold_family()), alpha(TEXT, 55));
                painter.galley(c - g.size() / 2.0 + Vec2::new(0.0, 30.0), g, alpha(TEXT, 55));
            });
    }
}

impl crate::runner::App for App {
    fn update(&mut self, ctx: &egui::Context, root: &mut egui::Ui) {
        self.last_frame = Instant::now();

        // Start hidden when launched with --tray.
        if self.start_hidden {
            self.start_hidden = false;
            self.hidden_to_tray = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }

        // Close button: minimize to tray instead of exiting when enabled.
        if ctx.input(|i| i.viewport().close_requested()) {
            if !self.exiting && self.settings.minimize_to_tray && self.phase == Phase::Ready {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.hide_to_tray(ctx);
                if self.toast.is_none() {
                    self.toast(self.tr("tray_minimized"), ToastKind::Info);
                }
            } else {
                self.exiting = true;
            }
        }

        self.poll_events(ctx);
        self.poll_background(ctx);

        match self.phase {
            Phase::Ready => {
                self.poll_live_data(ctx);
                self.draw_ready(ctx, root);
                self.draw_dialogs(ctx);
                // Live values refresh once per second. Sleep until the next
                // telemetry sample instead of redrawing at a fixed rate: with
                // the direct CPU rasterizer idle frames cost real CPU time,
                // while toasts, page transitions, hover animations and
                // tray/WM wake-ups request their own frames.
                //
                // `request_repaint_after` subtracts egui's predicted frame
                // time (one frame at 60 Hz), so add a small margin: the next
                // frame then lands just after the 1 s sampling interval and
                // every idle frame also takes its sample (one frame per
                // second instead of a sample frame plus an early catch-up).
                let since = hardware::now_ms().saturating_sub(self.last_sample_ms);
                let wait = (1000u64.saturating_sub(since) + 30).clamp(80, 1030);
                ctx.request_repaint_after(Duration::from_millis(wait));
            }
            _ => {
                self.draw_phase_background(root);
                self.draw_startup_dialogs(ctx);
                ctx.request_repaint_after(Duration::from_millis(100));
            }
        }
    }

    fn on_exit(&mut self, _ctx: &egui::Context) {
        if let Some(hw) = &self.hardware {
            let gcc_active = self.gcc_blocked || gcc::detect_active_light();
            hw.restore_classic_auto_on_exit(gcc_active);
            hw.shutdown();
        }
        self.settings.save();
        self.tray = None;
        log::write("Gigabyte Lite exited");
    }
}

/// Pure guard decision: the runtime light probe may run only when the current
/// phase allows hardware writes, control is not blocked yet and no GCC
/// disable/restore operation is in flight.
pub fn runtime_guard_can_probe(probe_allowed: bool, already_blocked: bool, busy: bool) -> bool {
    probe_allowed && !already_blocked && !busy
}

/// Pure guard decision: a positive light probe during a permitted moment puts
/// the session into the GCC-blocked state (V0.3 `EnterGccBlockedState`).
pub fn runtime_guard_should_block(
    probe_allowed: bool,
    already_blocked: bool,
    busy: bool,
    light_active: bool,
) -> bool {
    runtime_guard_can_probe(probe_allowed, already_blocked, busy) && light_active
}

/// Pure guard decision for the independent-fan worker. The light probe is
/// lazy so a flagged block never triggers registry/process scans.
pub fn independent_guard_allows(blocked_flag: bool, light_probe: impl FnOnce() -> bool) -> bool {
    !blocked_flag && !light_probe()
}

/// Parse the `/Date(ms)/` format used by V0.3 settings.
pub fn parse_date_ms(s: &str) -> Option<u64> {
    let start = s.find("Date(")? + 5;
    let end = s[start..].find(')')? + start;
    s[start..end].trim().parse::<i64>().ok().filter(|v| *v > 0).map(|v| v as u64)
}

/// Helper used by page modules to read a feature state label.
pub fn feature_state_key(state: FeatureState) -> &'static str {
    match state {
        FeatureState::Passed => "feature_passed",
        FeatureState::Failed => "feature_failed",
        FeatureState::Unknown => "feature_untested",
    }
}

/// Helper: localized label for a feature.
pub fn feature_name_key(f: Feature) -> &'static str {
    match f {
        Feature::EcRead => "settings_feature_ec",
        Feature::Fans => "settings_feature_fans",
        Feature::Mux => "settings_feature_mux",
        Feature::Lighting => "settings_feature_lighting",
        Feature::Battery => "settings_feature_battery",
    }
}

/// Helper: format a byte count in human units.
pub fn format_bytes(bytes: f64) -> String {
    if bytes >= 1e12 {
        format!("{:.2} TB", bytes / 1e12)
    } else if bytes >= 1e9 {
        format!("{:.1} GB", bytes / 1e9)
    } else if bytes >= 1e6 {
        format!("{:.1} MB", bytes / 1e6)
    } else if bytes >= 1e3 {
        format!("{:.1} KB", bytes / 1e3)
    } else {
        format!("{:.0} B", bytes)
    }
}

/// Helper: format a duration in seconds as h/m.
pub fn format_duration(secs: u64) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    if h > 0 {
        format!("{h} h {m} min")
    } else if m > 0 {
        format!("{m} min {s} s")
    } else {
        format!("{s} s")
    }
}

/// Helper: RichText for a page section heading.
pub fn heading(text: &str) -> RichText {
    strong(text, 16.0, TEXT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runtime_guard_probes_only_when_ready_and_unblocked() {
        assert!(runtime_guard_can_probe(true, false, false));
        assert!(!runtime_guard_can_probe(false, false, false)); // startup dialogs / testing
        assert!(!runtime_guard_can_probe(true, true, false)); // already blocked
        assert!(!runtime_guard_can_probe(true, false, true)); // disable/restore in flight
    }

    #[test]
    fn runtime_guard_blocks_on_positive_probe() {
        // GCC appears while the app is Ready and idle: must enter blocked state.
        assert!(runtime_guard_should_block(true, false, false, true));
        // No GCC or not eligible: never enter/retrigger the blocked state.
        assert!(!runtime_guard_should_block(true, false, false, false));
        assert!(!runtime_guard_should_block(true, true, false, true));
        assert!(!runtime_guard_should_block(true, false, true, true));
        assert!(!runtime_guard_should_block(false, false, false, true));
    }

    #[test]
    fn independent_guard_flag_short_circuits_light_probe() {
        assert!(independent_guard_allows(false, || false));
        assert!(!independent_guard_allows(false, || true));
        // A set block flag must deny writes without probing GCC at all.
        assert!(!independent_guard_allows(true, || panic!("light probe must not run")));
    }
}
