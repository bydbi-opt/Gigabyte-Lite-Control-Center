//! Rust installer front-end (port of `SetupProgram.cs`, `SetupForm.cs`,
//! `SetupDialogs.cs` and `PostCleanupForm`).
//!
//! A single native window hosts every screen and dialog: title and size follow
//! the active screen, while wording, layout and workflow order mirror the
//! original WinForms sources. Long-running work runs on worker threads and
//! reports through `setup_core::Progress`.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use egui::{Align2, Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, Sense, Stroke, Vec2, ViewportCommand};

use crate::gcc;
use crate::log;
use crate::model;
use crate::runner;
use crate::setup_core::{self, Progress};
use crate::setup_gcc::{
    GccEnvironmentProbe, GccEnvironmentReport, GccInstallResult, GccSetupWorkflow,
};
use crate::setup_install;
use crate::setup_win;
use crate::ui_theme::{bold_family, install_fonts, load_app_icon, mix};
use crate::winmsg;

// Setup palette (SetupTheme in SetupDialogs.cs).
const BG: Color32 = Color32::from_rgb(15, 17, 21);
const CARD: Color32 = Color32::from_rgb(26, 31, 41);
const SURFACE: Color32 = Color32::from_rgb(35, 42, 56);
const BORDER: Color32 = Color32::from_rgb(39, 47, 62);
const TEXT: Color32 = Color32::from_rgb(232, 236, 243);
const MUTED: Color32 = Color32::from_rgb(139, 148, 167);
const ACCENT: Color32 = Color32::from_rgb(255, 106, 0);
const GREEN: Color32 = Color32::from_rgb(65, 209, 122);
const RED: Color32 = Color32::from_rgb(255, 77, 94);
const NOTE: Color32 = Color32::from_rgb(105, 114, 133);
const DARK_FIELD: Color32 = Color32::from_rgb(22, 26, 35);
const DARK_TRACK: Color32 = Color32::from_rgb(24, 29, 39);
const CHECK_BORDER: Color32 = Color32::from_rgb(92, 101, 122);
const RADIO_BORDER: Color32 = Color32::from_rgb(100, 110, 130);

const LIST_URL: &str = "https://github.com/bydbi-opt/Gigabyte-Lite-Control-Center#supported-models";
const UTILITY_URL: &str = "https://www.gigabyte.com/Support/Utility";

/// C# WinForms sizes are points at 96 DPI; egui sizes are logical pixels.
const PT: f32 = 4.0 / 3.0;
fn pt(size: f32) -> f32 {
    size * PT
}

// ---------------------------------------------------------------------------
// Command line / process entry
// ---------------------------------------------------------------------------

#[derive(Default, Clone, Debug, PartialEq, Eq)]
struct CliFlags {
    uninstall: bool,
    uninstall_run: bool,
    silent_install: bool,
    silent_uninstall: bool,
    post_gcc_cleanup: bool,
}

fn parse_args<I: IntoIterator<Item = String>>(args: I) -> CliFlags {
    let mut flags = CliFlags::default();
    for arg in args {
        if arg.eq_ignore_ascii_case("/uninstall") || arg.eq_ignore_ascii_case("-uninstall") {
            flags.uninstall = true;
        }
        if arg.eq_ignore_ascii_case("/uninstall-run") {
            flags.uninstall_run = true;
        }
        if arg.eq_ignore_ascii_case("/silent")
            || arg.eq_ignore_ascii_case("/s")
            || arg.eq_ignore_ascii_case("/install-silent")
        {
            flags.silent_install = true;
        }
        if arg.eq_ignore_ascii_case("/uninstall-silent") {
            flags.silent_uninstall = true;
        }
        if arg.eq_ignore_ascii_case("/post-gcc-cleanup") {
            flags.post_gcc_cleanup = true;
        }
    }
    flags
}

fn msg_box(text: &str, icon: u32) {
    winmsg::message_box(
        setup_core::PRODUCT,
        text,
        winmsg::MB_OK | icon | winmsg::MB_TOPMOST | winmsg::MB_SETFOREGROUND,
    );
}
fn msg_error(text: &str) {
    msg_box(text, winmsg::MB_ICONERROR);
}
fn msg_warning(text: &str) {
    msg_box(text, winmsg::MB_ICONWARNING);
}
fn msg_info(text: &str) {
    msg_box(text, winmsg::MB_ICONINFORMATION);
}
fn confirm_question(text: &str) -> bool {
    winmsg::confirm_yes_no(setup_core::PRODUCT, text, false)
}
fn confirm_warning(text: &str) -> bool {
    winmsg::confirm_yes_no(setup_core::PRODUCT, text, true)
}

/// Model detection touches WMI/COM. Running it on a short-lived worker thread
/// keeps the UI thread free for winit's OleInitialize (the same reason the app
/// runs its startup probe on a worker thread).
fn detect_model_threaded() -> Result<model::ModelInfo, (String, String)> {
    match std::thread::Builder::new()
        .name("model-detect".into())
        .spawn(model::detect)
    {
        Ok(handle) => match handle.join() {
            Ok(result) => result,
            Err(_) => Err((String::new(), "model detection failed".to_string())),
        },
        Err(e) => Err((String::new(), format!("model detection failed: {e}"))),
    }
}

fn raw_or_unknown(raw: &str) -> &str {
    if raw.is_empty() { "unknown" } else { raw }
}

pub fn main_entry() {
    let flags = parse_args(std::env::args().skip(1));

    if flags.post_gcc_cleanup {
        if !winmsg::is_elevated() {
            msg_warning("Для завершения настройки нужны права администратора.");
            return;
        }
        run_window(SetupApp::new_post());
        return;
    }

    if flags.silent_install || flags.silent_uninstall {
        if !winmsg::is_elevated() {
            msg_warning("Для установки нужны права администратора.");
            return;
        }
        if flags.silent_uninstall {
            if let Err(e) = setup_install::uninstall(&|_| {}) {
                msg_error(&format!("Удаление не завершено: \r\n{e}"));
            }
        } else {
            match detect_model_threaded() {
                Err((raw, err)) => {
                    gcc::log_install(
                        "model-check",
                        &format!("ABORT silent install: {} / {err}", raw_or_unknown(&raw)),
                    );
                }
                Ok(m) => {
                    gcc::log_install("model-check", &format!("OK {}", m.name));
                    if let Err(e) = setup_install::install(&|_| {}) {
                        msg_error(&format!("Установка не завершена: \r\n{e}"));
                    } else if let Err(e) = setup_install::launch() {
                        msg_warning(&format!("Не удалось запустить Gigabyte Lite:\r\n{e}"));
                    }
                }
            }
        }
        return;
    }

    if flags.uninstall && !flags.uninstall_run {
        if let Err(e) = setup_install::relaunch_for_uninstall() {
            msg_error(&format!("Не удалось запустить удаление:\r\n{e}"));
        }
        return;
    }

    if !winmsg::is_elevated() {
        msg_warning("Для установки нужны права администратора.");
        return;
    }

    if !flags.uninstall_run {
        match detect_model_threaded() {
            Ok(m) => {
                gcc::log_install("model-check", &format!("OK {} ({})", m.name, m.code));
            }
            Err((raw, err)) => {
                gcc::log_install(
                    "model-check",
                    &format!("ABORT: {} / {err}", raw_or_unknown(&raw)),
                );
                let raw_opt = if raw.trim().is_empty() { None } else { Some(raw) };
                let app = SetupApp::new_unsupported(raw_opt);
                run_window(app);
                return;
            }
        }
    }

    run_window(SetupApp::new_setup(flags.uninstall_run));
}

fn run_window(app: SetupApp) {
    let (title, width, height) = app.initial_chrome();
    let config = runner::RunnerConfig {
        title,
        inner_size: (width, height),
        min_inner_size: (540.0, 190.0),
        visible: true,
        centered: true,
        icon: load_app_icon().map(Arc::new),
    };
    let result = runner::run(config, move |ctx| {
        install_fonts(ctx, "ru");
        Box::new(app)
    });
    if let Err(e) = result {
        log::error("Setup UI", &e);
        msg_error(&format!("Ошибка интерфейса установщика:\r\n{e}"));
    }
}

// ---------------------------------------------------------------------------
// Drawing primitives (fixed-position canvas mirroring WinForms coordinates)
// ---------------------------------------------------------------------------

struct Cv<'a> {
    ui: &'a mut egui::Ui,
    ctx: egui::Context,
    painter: egui::Painter,
    origin: Pos2,
    salt: &'static str,
}

impl<'a> Cv<'a> {
    fn new(ui: &'a mut egui::Ui, salt: &'static str) -> Self {
        let rect = ui.max_rect();
        let painter = ui.painter().clone();
        let ctx = ui.ctx().clone();
        Self { ui, ctx, painter, origin: rect.min, salt }
    }

    fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(self.origin + Vec2::new(x, y), Vec2::new(w, h))
    }

    fn fill_bg(&self) {
        self.painter.rect_filled(self.ui.max_rect(), CornerRadius::same(0), BG);
    }

    fn label(&self, text: &str, x: f32, y: f32, w: f32, size: f32, color: Color32, bold: bool) {
        let family = if bold { bold_family() } else { FontFamily::Proportional };
        // C# strings use CRLF; egui lays out LF text only.
        let normalized = if text.contains('\r') {
            text.replace("\r\n", "\n").replace('\r', "\n")
        } else {
            text.to_string()
        };
        let galley = self.painter.layout(
            normalized,
            FontId::new(size, family),
            color,
            w.max(1.0),
        );
        self.painter.galley(self.origin + Vec2::new(x, y), galley, color);
    }

    fn panel(&self, x: f32, y: f32, w: f32, h: f32, fill: Color32) {
        self.painter.rect_filled(self.rect(x, y, w, h), CornerRadius::same(0), fill);
    }

    fn button(
        &mut self,
        key: &str,
        label: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        accent: bool,
        enabled: bool,
    ) -> bool {
        let rect = self.rect(x, y, w, h);
        let id = self.ui.id().with((self.salt, "btn", key));
        let response = self.ui.interact(rect, id, Sense::click());
        let hovered = enabled && response.hovered();
        if hovered {
            self.ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let pressed = hovered && response.is_pointer_button_down_on();
        let base = if accent { ACCENT } else { SURFACE };
        let fill = if !enabled {
            mix(base, BG, 0.55)
        } else if pressed {
            mix(base, BG, 0.18)
        } else if hovered {
            if accent { Color32::from_rgb(255, 132, 48) } else { Color32::from_rgb(48, 57, 74) }
        } else {
            base
        };
        let radius = CornerRadius::same(4);
        self.painter.rect_filled(rect, radius, fill);
        if !accent || !enabled {
            let border = if enabled { BORDER } else { mix(BORDER, BG, 0.5) };
            self.painter.rect_stroke(rect, radius, Stroke::new(1.0_f32, border), egui::StrokeKind::Inside);
        }
        let text_color = if !enabled {
            mix(if accent { Color32::WHITE } else { TEXT }, BG, 0.45)
        } else if accent {
            Color32::WHITE
        } else {
            TEXT
        };
        self.painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            FontId::new(pt(9.5), bold_family()),
            text_color,
        );
        enabled && response.clicked()
    }

    fn checkbox(
        &mut self,
        key: &str,
        label: &str,
        x: f32,
        y: f32,
        checked: bool,
        enabled: bool,
    ) -> bool {
        let font = FontId::new(pt(9.5), FontFamily::Proportional);
        let probe = self.painter.layout_no_wrap(label.to_string(), font.clone(), TEXT);
        let width = 24.0 + probe.size().x + 4.0;
        let rect = self.rect(x, y, width, 22.0);
        let id = self.ui.id().with((self.salt, "chk", key));
        let response = self.ui.interact(rect, id, Sense::click());
        if enabled && response.hovered() {
            self.ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let box_rect = Rect::from_min_size(self.origin + Vec2::new(x, y + 2.0), Vec2::new(16.0, 16.0));
        let border = if !enabled {
            mix(BORDER, BG, 0.5)
        } else if response.hovered() {
            ACCENT
        } else {
            CHECK_BORDER
        };
        let fill = if checked && enabled {
            ACCENT
        } else if !enabled {
            mix(SURFACE, BG, 0.5)
        } else {
            DARK_FIELD
        };
        self.painter.rect_filled(box_rect, CornerRadius::same(3), fill);
        self.painter.rect_stroke(
            box_rect,
            CornerRadius::same(3),
            Stroke::new(1.0_f32, border),
            egui::StrokeKind::Inside,
        );
        if checked {
            let p = self.origin;
            let c = if enabled { Color32::WHITE } else { mix(Color32::WHITE, BG, 0.4) };
            self.painter.line_segment(
                [p + Vec2::new(x + 3.5, y + 10.0), p + Vec2::new(x + 6.8, y + 13.4)],
                Stroke::new(2.0_f32, c),
            );
            self.painter.line_segment(
                [p + Vec2::new(x + 6.8, y + 13.4), p + Vec2::new(x + 12.6, y + 6.8)],
                Stroke::new(2.0_f32, c),
            );
        }
        let col = if enabled { TEXT } else { mix(TEXT, BG, 0.5) };
        let galley = self.painter.layout_no_wrap(label.to_string(), font, col);
        let ty = y + (22.0 - galley.size().y) * 0.5;
        self.painter.galley(self.origin + Vec2::new(x + 24.0, ty), galley, col);
        enabled && response.clicked()
    }

    fn radio(
        &mut self,
        key: &str,
        label: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        selected: bool,
        enabled: bool,
    ) -> bool {
        let rect = self.rect(x, y, w, h);
        let id = self.ui.id().with((self.salt, "radio", key));
        let response = self.ui.interact(rect, id, Sense::click());
        if enabled && response.hovered() {
            self.ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let center = self.origin + Vec2::new(x + 9.0, y + h * 0.5);
        let outer = if selected {
            ACCENT
        } else if enabled && response.hovered() {
            Color32::from_rgb(150, 160, 180)
        } else {
            RADIO_BORDER
        };
        self.painter.circle_filled(center, 7.5, DARK_FIELD);
        self.painter.circle_stroke(center, 7.5, Stroke::new(1.5_f32, outer));
        if selected {
            self.painter.circle_filled(center, 4.0, ACCENT);
        }
        let col = if enabled { TEXT } else { mix(TEXT, BG, 0.5) };
        let font = FontId::new(pt(9.0), FontFamily::Proportional);
        let galley = self.painter.layout(label.to_string(), font, col, (w - 28.0).max(1.0));
        let ty = y + ((h - galley.size().y) * 0.5).max(0.0);
        self.painter.galley(self.origin + Vec2::new(x + 26.0, ty), galley, col);
        enabled && response.clicked()
    }

    fn progress_bar(&self, x: f32, y: f32, w: f32, h: f32, percent: Option<u32>, time: f64) {
        let track = self.rect(x, y, w, h);
        self.painter.rect_filled(track, CornerRadius::same(3), DARK_TRACK);
        self.painter.rect_stroke(
            track,
            CornerRadius::same(3),
            Stroke::new(1.0_f32, BORDER),
            egui::StrokeKind::Inside,
        );
        let inner = Rect::from_min_max(
            track.min + Vec2::new(2.0, 2.0),
            track.max - Vec2::new(2.0, 2.0),
        );
        if inner.width() <= 0.0 || inner.height() <= 0.0 {
            return;
        }
        let rad = CornerRadius::same(2);
        match percent {
            Some(p) => {
                let frac = (p.min(100) as f32) / 100.0;
                if frac > 0.0 {
                    let fr = Rect::from_min_size(
                        inner.min,
                        Vec2::new((inner.width() * frac).max(2.0), inner.height()),
                    );
                    self.painter.rect_filled(fr, rad, GREEN);
                }
            }
            None => {
                let block = (inner.width() * 0.32).max(24.0);
                let phase = ((time * 0.6) % 1.0) as f32;
                let bx = -block + phase * (inner.width() + block);
                let left = (inner.min.x + bx).max(inner.min.x);
                let right = (inner.min.x + bx + block).min(inner.max.x);
                if right > left {
                    let fr = Rect::from_min_max(
                        Pos2::new(left, inner.min.y),
                        Pos2::new(right, inner.max.y),
                    );
                    self.painter.rect_filled(fr, rad, GREEN);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Workflow state types
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DriverChoice {
    Cancel,
    Download,
    Manual,
    Website,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum UninstallChoice {
    Cancel,
    Restore,
    Keep,
    Remove,
}

impl UninstallChoice {
    fn name(self) -> &'static str {
        match self {
            UninstallChoice::Cancel => "Cancel",
            UninstallChoice::Restore => "Restore",
            UninstallChoice::Keep => "Keep",
            UninstallChoice::Remove => "Remove",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum UnsupportedAction {
    OpenList,
    Exit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DriverConsentAction {
    Download,
    Manual,
    Website,
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum GccFoundAction {
    Disable,
    Leave,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DriverFailureAction {
    Retry,
    Manual,
    Website,
    Exit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CleanupErrorAction {
    Retry,
    OpenLog,
    Exit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CompletionAction {
    OpenLog,
    Launch,
    Close,
}

enum JobData {
    Preflight(GccEnvironmentReport),
    Disable,
    Restore,
    RemoveGcc,
    Install,
    Uninstall,
    Gcc(GccInstallResult),
    Cleanup,
}

enum JobOutcome {
    Done(JobData),
    Cancelled,
    Failed(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ProgressPurpose {
    Disable,
    Install,
    Gcc,
    CleanupSetup,
    Restore,
    RemoveGcc,
    Uninstall,
    PostCleanup,
}

struct ProgressResult {
    error: Option<String>,
    cancelled: bool,
    data: Option<JobData>,
}

struct ProgressState {
    purpose: ProgressPurpose,
    heading: String,
    confirm_cancel: String,
    progress: Arc<Progress>,
    slot: Arc<Mutex<Option<JobOutcome>>>,
    ui_cancel: bool,
}

impl ProgressState {
    fn start<F>(
        purpose: ProgressPurpose,
        heading: &str,
        confirm_cancel: &str,
        thread_name: &str,
        work: F,
    ) -> Self
    where
        F: FnOnce(&Progress) -> JobOutcome + Send + 'static,
    {
        let progress = Arc::new(Progress::new("Подготовка…"));
        let slot: Arc<Mutex<Option<JobOutcome>>> = Arc::new(Mutex::new(None));
        let worker_progress = progress.clone();
        let worker_slot = slot.clone();
        let spawned = std::thread::Builder::new()
            .name(thread_name.to_string())
            .spawn(move || {
                let outcome = work(&worker_progress);
                if let Ok(mut guard) = worker_slot.lock() {
                    *guard = Some(outcome);
                }
            });
        if let Err(e) = spawned {
            if let Ok(mut guard) = slot.lock() {
                *guard = Some(JobOutcome::Failed(format!(
                    "Не удалось запустить фоновую задачу: {e}"
                )));
            }
        }
        Self {
            purpose,
            heading: heading.to_string(),
            confirm_cancel: confirm_cancel.to_string(),
            progress,
            slot,
            ui_cancel: false,
        }
    }

    fn take_outcome(&self) -> Option<JobOutcome> {
        self.slot.lock().ok().and_then(|mut g| g.take())
    }

    fn into_result(self, outcome: JobOutcome) -> ProgressResult {
        let user_cancelled = self.ui_cancel || self.progress.cancelled();
        match outcome {
            JobOutcome::Done(data) => ProgressResult {
                error: None,
                cancelled: user_cancelled,
                data: Some(data),
            },
            JobOutcome::Cancelled => ProgressResult {
                error: None,
                cancelled: true,
                data: None,
            },
            JobOutcome::Failed(message) => {
                gcc::log_install("progress-error", &message);
                ProgressResult {
                    error: Some(message),
                    cancelled: user_cancelled,
                    data: None,
                }
            }
        }
    }
}

struct EnvCheckState {
    progress: Arc<Progress>,
    slot: Arc<Mutex<Option<JobOutcome>>>,
    cancel_requested: bool,
}

impl EnvCheckState {
    fn start() -> Self {
        let progress = Arc::new(Progress::new("Проверка WMI-интерфейса…"));
        let slot: Arc<Mutex<Option<JobOutcome>>> = Arc::new(Mutex::new(None));
        let worker_progress = progress.clone();
        let worker_slot = slot.clone();
        let spawned = std::thread::Builder::new()
            .name("setup-preflight".into())
            .spawn(move || {
                let outcome = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    GccEnvironmentProbe::check(&worker_progress)
                })) {
                    Ok(report) => JobOutcome::Done(JobData::Preflight(report)),
                    Err(_) => {
                        gcc::log_install("preflight-error", "preflight worker panicked");
                        JobOutcome::Failed("preflight worker panicked".to_string())
                    }
                };
                if let Ok(mut guard) = worker_slot.lock() {
                    *guard = Some(outcome);
                }
            });
        if let Err(e) = spawned {
            gcc::log_install("preflight-error", &e.to_string());
            if let Ok(mut guard) = slot.lock() {
                *guard = Some(JobOutcome::Failed(format!(
                    "Не удалось запустить проверку окружения: {e}"
                )));
            }
        }
        Self { progress, slot, cancel_requested: false }
    }

    fn take_outcome(&self) -> Option<JobOutcome> {
        self.slot.lock().ok().and_then(|mut g| g.take())
    }
}

enum Modal {
    Unsupported { model: Option<String> },
    DriverConsent { pl_only: bool },
    GccFound { evidence_count: usize },
    DriverFailure { text: String },
    UninstallGccChoice { selected: UninstallChoice },
    EnvCheck(EnvCheckState),
    Progress(ProgressState),
    Completion { text: String, offer_launch: bool },
    CleanupError { text: String },
}

// ---------------------------------------------------------------------------
// Dialog screens (SetupDialogs.cs)
// ---------------------------------------------------------------------------

fn draw_unsupported_model(
    ui: &mut egui::Ui,
    model: Option<&str>,
    close_requested: bool,
) -> Option<UnsupportedAction> {
    let mut cv = Cv::new(ui, "unsupported");
    cv.fill_bg();
    cv.label("Неподдерживаемая модель", 24.0, 20.0, 512.0, pt(15.0), RED, true);
    let body = format!(
        "Ваша модель ноутбука ({}) не входит в список поддерживаемых. Gigabyte Lite не будет \
         устанавливаться и не будет отправлять команды в контроллер (EC) на неподдерживаемом \
         оборудовании. Это сделано ради безопасности.",
        model.unwrap_or("не определена")
    );
    cv.label(&body, 26.0, 64.0, 508.0, pt(9.5), TEXT, false);
    if cv.button("open-list", "Открыть список моделей", 26.0, 196.0, 220.0, 40.0, false, true) {
        return Some(UnsupportedAction::OpenList);
    }
    if cv.button("exit", "Выход", 390.0, 196.0, 144.0, 40.0, true, true) {
        return Some(UnsupportedAction::Exit);
    }
    if close_requested { Some(UnsupportedAction::Exit) } else { None }
}

fn draw_driver_consent(
    ui: &mut egui::Ui,
    pl_only: bool,
    close_requested: bool,
) -> Option<DriverConsentAction> {
    let mut cv = Cv::new(ui, "driver-consent");
    cv.fill_bg();
    cv.label("Требуются драйверы Gigabyte", 24.0, 20.0, 572.0, pt(15.0), ACCENT, true);
    let body = if pl_only {
        "WMI работает, основные драйверы найдены. Для записи лимитов PL1/PL2 нужен YccDrvv3.dll \
         из состава официального Gigabyte Control Center (GCC).\r\n\r\nСкачать и установить GCC \
         (~800 МБ) автоматически? Можно выбрать уже скачанный ZIP с сайта GIGABYTE."
    } else {
        "Для работы Gigabyte Lite нужны драйверы из состава официального Gigabyte Control Center \
         (GCC).\r\n\r\nАвтоматически скачать и установить GCC (~800 МБ)?\r\nАрхив можно выбрать \
         вручную, если он уже скачан с сайта GIGABYTE."
    };
    cv.label(body, 26.0, 62.0, 568.0, pt(9.5), TEXT, false);
    if cv.button("download", "Скачать автоматически", 26.0, 180.0, 200.0, 40.0, true, true) {
        return Some(DriverConsentAction::Download);
    }
    if cv.button("manual", "Выбрать ZIP вручную", 238.0, 180.0, 180.0, 40.0, false, true) {
        return Some(DriverConsentAction::Manual);
    }
    if cv.button("site", "Открыть сайт Gigabyte", 430.0, 180.0, 164.0, 40.0, false, true) {
        return Some(DriverConsentAction::Website);
    }
    let (cx, cw, clabel) = if pl_only {
        (404.0, 190.0, "Продолжить без GCC")
    } else {
        (430.0, 164.0, "Отмена")
    };
    if cv.button("cancel", clabel, cx, 264.0, cw, 40.0, false, true) {
        return Some(DriverConsentAction::Cancel);
    }
    cv.label(
        "Gigabyte Lite не скачивает и не запускает файлы без вашего согласия. Установщик GCC \
         проверяется по цифровой подписи GIGABYTE.",
        26.0,
        238.0,
        360.0,
        pt(8.5),
        MUTED,
        false,
    );
    if close_requested { Some(DriverConsentAction::Cancel) } else { None }
}

fn draw_gcc_found(
    ui: &mut egui::Ui,
    evidence_count: usize,
    close_requested: bool,
) -> Option<GccFoundAction> {
    let mut cv = Cv::new(ui, "gcc-found");
    cv.fill_bg();
    cv.label(
        "Обнаружен Gigabyte Control Center",
        24.0,
        20.0,
        572.0,
        pt(15.0),
        ACCENT,
        true,
    );
    cv.label(
        "На вашем ноутбуке установлен официальный GCC. Gigabyte Lite заменяет его функции.\r\n\r\n\
         Отключить автозапуск и фоновые службы GCC, чтобы он не мешал работе и не расходовал \
         ресурсы? (Файлы и драйверы GCC будут сохранены; при желании вы сможете вернуть всё \
         обратно при удалении Gigabyte Lite.)",
        26.0,
        62.0,
        568.0,
        pt(9.5),
        TEXT,
        false,
    );
    cv.label(
        &format!("Найдено: {evidence_count} признак(ов) активного GCC."),
        26.0,
        180.0,
        568.0,
        pt(8.5),
        MUTED,
        false,
    );
    if cv.button("disable", "Отключить GCC (рекомендуется)", 26.0, 224.0, 260.0, 40.0, true, true) {
        return Some(GccFoundAction::Disable);
    }
    if cv.button("leave", "Оставить GCC как есть", 298.0, 224.0, 200.0, 40.0, false, true) {
        return Some(GccFoundAction::Leave);
    }
    if cv.button("cancel", "Отмена", 510.0, 224.0, 84.0, 40.0, false, true) {
        return Some(GccFoundAction::Leave);
    }
    if close_requested { Some(GccFoundAction::Leave) } else { None }
}

fn draw_driver_failure(
    ui: &mut egui::Ui,
    text: &str,
    close_requested: bool,
) -> Option<DriverFailureAction> {
    let mut cv = Cv::new(ui, "driver-failure");
    cv.fill_bg();
    cv.label("Не удалось установить GCC", 24.0, 20.0, 572.0, pt(15.0), RED, true);
    cv.label(text, 26.0, 62.0, 568.0, pt(9.5), TEXT, false);
    cv.label(
        "Повторите скачивание, выберите ZIP вручную или откройте сайт GIGABYTE. Можно выйти — \
         Gigabyte Lite останется установленным, но без драйверов.",
        26.0,
        160.0,
        568.0,
        pt(8.5),
        MUTED,
        false,
    );
    if cv.button("retry", "Повторить", 26.0, 220.0, 140.0, 40.0, true, true) {
        return Some(DriverFailureAction::Retry);
    }
    if cv.button("manual", "Выбрать ZIP", 178.0, 220.0, 150.0, 40.0, false, true) {
        return Some(DriverFailureAction::Manual);
    }
    if cv.button("site", "Открыть сайт", 340.0, 220.0, 150.0, 40.0, false, true) {
        return Some(DriverFailureAction::Website);
    }
    if cv.button("exit", "Выход", 500.0, 220.0, 94.0, 40.0, false, true) {
        return Some(DriverFailureAction::Exit);
    }
    if close_requested { Some(DriverFailureAction::Exit) } else { None }
}

fn draw_uninstall_gcc_choice(
    ui: &mut egui::Ui,
    selected: &mut UninstallChoice,
    close_requested: bool,
) -> Option<UninstallChoice> {
    let mut cv = Cv::new(ui, "uninstall-gcc-choice");
    cv.fill_bg();
    cv.label("Удаление Gigabyte Lite", 24.0, 20.0, 572.0, pt(15.0), ACCENT, true);
    cv.label(
        "Во время установки Gigabyte Lite службы и автозапуск официального GCC были отключены. \
         Что вы хотите сделать с GCC?",
        26.0,
        62.0,
        568.0,
        pt(9.5),
        TEXT,
        false,
    );
    if cv.radio(
        "restore",
        "Восстановить автозапуск и службы GCC (вернуть как было до установки Gigabyte Lite)",
        28.0,
        116.0,
        560.0,
        40.0,
        *selected == UninstallChoice::Restore,
        true,
    ) {
        *selected = UninstallChoice::Restore;
    }
    if cv.radio(
        "keep",
        "Оставить GCC отключённым (рекомендуется, если GCC нужен только для драйверов)",
        28.0,
        164.0,
        560.0,
        40.0,
        *selected == UninstallChoice::Keep,
        true,
    ) {
        *selected = UninstallChoice::Keep;
    }
    if cv.radio(
        "remove",
        "Удалить GCC полностью (запустит официальный деинсталлятор GCC)",
        28.0,
        212.0,
        560.0,
        40.0,
        *selected == UninstallChoice::Remove,
        true,
    ) {
        *selected = UninstallChoice::Remove;
    }
    if cv.button("next", "Далее", 370.0, 286.0, 150.0, 40.0, true, true) {
        return Some(*selected);
    }
    if cv.button("cancel", "Отмена", 500.0, 286.0, 94.0, 40.0, false, true) {
        return Some(UninstallChoice::Cancel);
    }
    // The WinForms dialog only stores `_choice` in the Next/Cancel handlers;
    // closing it with X leaves the default `Keep` (SetupDialogs.cs).
    if close_requested { Some(UninstallChoice::Keep) } else { None }
}

fn draw_cleanup_error(
    ui: &mut egui::Ui,
    text: &str,
    close_requested: bool,
) -> Option<CleanupErrorAction> {
    let mut cv = Cv::new(ui, "cleanup-error");
    cv.fill_bg();
    cv.label("Не удалось завершить настройку", 24.0, 20.0, 572.0, pt(15.0), RED, true);
    cv.label(text, 26.0, 64.0, 568.0, pt(9.5), TEXT, false);
    if cv.button("retry", "Повторить", 26.0, 212.0, 140.0, 40.0, true, true) {
        return Some(CleanupErrorAction::Retry);
    }
    if cv.button("log", "Открыть лог", 182.0, 212.0, 150.0, 40.0, false, true) {
        return Some(CleanupErrorAction::OpenLog);
    }
    if cv.button("exit", "Выход", 500.0, 212.0, 94.0, 40.0, false, true) {
        return Some(CleanupErrorAction::Exit);
    }
    if close_requested { Some(CleanupErrorAction::Exit) } else { None }
}

fn draw_completion(
    ui: &mut egui::Ui,
    text: &str,
    offer_launch: bool,
    close_requested: bool,
) -> Option<CompletionAction> {
    let mut cv = Cv::new(ui, "completion");
    cv.fill_bg();
    cv.label("Настройка завершена", 24.0, 20.0, 572.0, pt(15.0), GREEN, true);
    cv.label(text, 26.0, 64.0, 568.0, pt(9.5), TEXT, false);
    if cv.button("log", "Открыть лог", 26.0, 196.0, 140.0, 38.0, false, true) {
        return Some(CompletionAction::OpenLog);
    }
    if offer_launch
        && cv.button("launch", "Запустить Gigabyte Lite", 300.0, 196.0, 190.0, 38.0, true, true)
    {
        return Some(CompletionAction::Launch);
    }
    if cv.button("close", "Закрыть", 500.0, 196.0, 94.0, 38.0, false, true) {
        return Some(CompletionAction::Close);
    }
    if close_requested { Some(CompletionAction::Close) } else { None }
}

fn draw_env_check(ui: &mut egui::Ui, state: &mut EnvCheckState) {
    let mut cv = Cv::new(ui, "env-check");
    cv.fill_bg();
    let time = cv.ctx.input(|i| i.time);
    cv.label("Проверка окружения", 24.0, 20.0, 492.0, pt(15.0), ACCENT, true);
    let status = if state.cancel_requested {
        "Отмена проверки…".to_string()
    } else {
        state.progress.status()
    };
    cv.label(&status, 26.0, 68.0, 488.0, pt(9.5), TEXT, false);
    cv.progress_bar(26.0, 116.0, 488.0, 14.0, None, time);
    if cv.button("cancel", "Отмена", 364.0, 142.0, 150.0, 36.0, false, !state.cancel_requested) {
        state.cancel_requested = true;
        state.progress.request_cancel();
    }
}

fn draw_progress(ui: &mut egui::Ui, state: &mut ProgressState) {
    let mut cv = Cv::new(ui, "progress");
    cv.fill_bg();
    let time = cv.ctx.input(|i| i.time);
    cv.label(&state.heading, 24.0, 20.0, 552.0, pt(14.0), ACCENT, true);
    cv.label(&state.progress.status(), 26.0, 62.0, 548.0, pt(9.5), TEXT, false);
    cv.progress_bar(26.0, 118.0, 548.0, 14.0, state.progress.percent(), time);
    let cancel_enabled = state.progress.cancel_enabled();
    if cv.button("cancel", "Отмена", 424.0, 152.0, 150.0, 38.0, false, cancel_enabled) {
        let confirmed = state.confirm_cancel.is_empty() || confirm_warning(&state.confirm_cancel);
        if confirmed {
            state.ui_cancel = true;
            state.progress.request_cancel();
            state.progress.report("Отмена…");
        }
    }
}

fn draw_setup_form(ui: &mut egui::Ui, flow: &mut SetupFlow) {
    let mut cv = Cv::new(ui, "setup-form");
    cv.fill_bg();
    let time = cv.ctx.input(|i| i.time);
    cv.label("GIGABYTE", 26.0, 18.0, 628.0, pt(20.0), ACCENT, true);
    cv.label(&format!("LITE  {}", log::VERSION), 28.0, 55.0, 628.0, pt(11.0), TEXT, true);
    cv.panel(26.0, 96.0, 628.0, 190.0, CARD);
    let heading = if flow.auto_uninstall {
        "Удаление Gigabyte Lite"
    } else {
        "Установка Gigabyte Lite"
    };
    cv.label(heading, 44.0, 112.0, 590.0, pt(12.0), TEXT, true);
    let info = format!(
        "Программа: {}\r\nАвтозапуск: задача планировщика {} (при входе в систему)\r\nДанные: {}\r\n\
         Драйверы GCC не встраиваются в установщик: при необходимости он предлагает установить \
         официальный GCC с проверкой подписи.",
        setup_install::target_exe_string(),
        setup_core::TASK_NAME,
        log::data_dir().display()
    );
    cv.label(&info, 46.0, 146.0, 588.0, pt(8.75), MUTED, false);
    cv.label(&flow.status_text, 46.0, 234.0, 588.0, pt(8.75), flow.status_color, false);
    let percent = if flow.progress_marquee { None } else { Some(flow.progress_value) };
    cv.progress_bar(26.0, 302.0, 628.0, 14.0, percent, time);
    if !flow.auto_uninstall
        && cv.checkbox(
            "launch",
            "Запустить Gigabyte Lite после установки",
            28.0,
            332.0,
            flow.launch_after_install,
            !flow.busy,
        )
    {
        flow.launch_after_install = !flow.launch_after_install;
    }
    let mut install = false;
    let mut uninstall = false;
    if !flow.auto_uninstall {
        install = cv.button(
            "install",
            "Установить",
            36.0,
            372.0,
            190.0,
            40.0,
            true,
            flow.preflight_ready && !flow.busy,
        );
    }
    if flow.uninstall_visible {
        uninstall = cv.button(
            "uninstall",
            "Удалить",
            248.0,
            372.0,
            160.0,
            40.0,
            false,
            !flow.busy,
        );
    }
    let close = cv.button("close", "Закрыть", 512.0, 372.0, 142.0, 40.0, false, !flow.busy);
    cv.label(
        "Для работы нужны права администратора. Интерфейс приложения — английский или русский.",
        28.0,
        430.0,
        626.0,
        pt(8.0),
        NOTE,
        false,
    );
    if install {
        flow.start_install();
    }
    if uninstall {
        flow.start_uninstall();
    }
    if close {
        flow.exit_requested = true;
    }
}

fn draw_post_cleanup(ui: &mut egui::Ui, flow: &mut PostFlow) {
    let mut cv = Cv::new(ui, "post-cleanup");
    cv.fill_bg();
    let time = cv.ctx.input(|i| i.time);
    cv.label(
        "Настройка драйверов и автозапуска",
        24.0,
        20.0,
        592.0,
        pt(16.0),
        ACCENT,
        true,
    );
    cv.label(
        "После перезагрузки Gigabyte Lite отключит службы и автозапуск официального GCC. \
         Драйверы и запись в «Программы и компоненты» сохраняются.",
        26.0,
        60.0,
        588.0,
        pt(9.5),
        MUTED,
        false,
    );
    cv.label(&flow.status_text, 26.0, 126.0, 588.0, pt(9.5), flow.status_color, false);
    let percent = if flow.progress_marquee { None } else { Some(flow.progress_value) };
    cv.progress_bar(26.0, 180.0, 588.0, 14.0, percent, time);
    let mut retry = false;
    if flow.show_retry {
        retry = cv.button("retry", "Повторить", 26.0, 238.0, 140.0, 40.0, true, true);
    }
    let log_clicked = cv.button("log", "Открыть лог", 182.0, 238.0, 150.0, 40.0, false, true);
    let exit = cv.button("exit", "Выход", 520.0, 238.0, 94.0, 40.0, false, true);
    if retry {
        flow.start_cleanup();
    }
    if log_clicked {
        setup_win::open_log();
    }
    if exit {
        flow.exit_requested = true;
    }
}

// ---------------------------------------------------------------------------
// SetupForm state machine (SetupForm.cs)
// ---------------------------------------------------------------------------

struct SetupFlow {
    auto_uninstall: bool,
    busy: bool,
    preflight_ready: bool,
    environment: Option<GccEnvironmentReport>,
    driver_choice: DriverChoice,
    zip_path: Option<String>,
    launch_after_install: bool,
    status_text: String,
    status_color: Color32,
    progress_marquee: bool,
    progress_value: u32,
    uninstall_visible: bool,
    modal: Option<Modal>,
    started: bool,
    exit_requested: bool,
}

impl SetupFlow {
    fn new(auto_uninstall: bool) -> Self {
        Self {
            auto_uninstall,
            busy: false,
            preflight_ready: false,
            environment: None,
            driver_choice: DriverChoice::Cancel,
            zip_path: None,
            launch_after_install: true,
            status_text: if auto_uninstall {
                "Подготовка к удалению…".to_string()
            } else {
                "Проверка окружения…".to_string()
            },
            status_color: MUTED,
            progress_marquee: auto_uninstall,
            progress_value: 0,
            uninstall_visible: auto_uninstall || setup_install::is_installed(),
            modal: None,
            started: false,
            exit_requested: false,
        }
    }

    fn chrome(&self) -> (String, f32, f32) {
        match &self.modal {
            Some(Modal::Unsupported { .. }) => ("Неподдерживаемая модель".to_string(), 560.0, 260.0),
            Some(Modal::DriverConsent { .. }) => ("Требуются драйверы Gigabyte".to_string(), 620.0, 330.0),
            Some(Modal::GccFound { .. }) => ("Обнаружен Gigabyte Control Center".to_string(), 620.0, 330.0),
            Some(Modal::DriverFailure { .. }) => ("Не удалось установить GCC".to_string(), 620.0, 330.0),
            Some(Modal::UninstallGccChoice { .. }) => ("Удаление Gigabyte Lite".to_string(), 620.0, 350.0),
            Some(Modal::EnvCheck(_)) => ("Проверка окружения".to_string(), 540.0, 190.0),
            Some(Modal::Progress(st)) => (st.heading.clone(), 600.0, 210.0),
            Some(Modal::Completion { .. }) => ("Настройка завершена".to_string(), 620.0, 260.0),
            Some(Modal::CleanupError { .. }) => ("Настройка не завершена".to_string(), 620.0, 280.0),
            None => (format!("Gigabyte Lite {} — установка", log::VERSION), 680.0, 470.0),
        }
    }

    fn pre_update(&mut self, close_requested: bool) {
        if !self.started {
            self.started = true;
            if self.auto_uninstall {
                self.start_uninstall();
            } else {
                self.start_preflight();
            }
        }
        if self.exit_requested {
            return;
        }

        let env_done = match self.modal.as_ref() {
            Some(Modal::EnvCheck(st)) => st.take_outcome(),
            _ => None,
        };
        if let Some(outcome) = env_done {
            if let Some(Modal::EnvCheck(st)) = self.modal.take() {
                self.handle_env_done(st, outcome);
            }
        } else if close_requested && matches!(self.modal, Some(Modal::EnvCheck(_))) {
            if let Some(Modal::EnvCheck(st)) = self.modal.take() {
                st.progress.request_cancel();
                gcc::log_install("preflight", "cancelled by user");
                self.exit_requested = true;
            }
        }
        if self.exit_requested {
            return;
        }

        let job_done = match self.modal.as_ref() {
            Some(Modal::Progress(st)) => st.take_outcome(),
            _ => None,
        };
        if let Some(outcome) = job_done {
            if let Some(Modal::Progress(st)) = self.modal.take() {
                let purpose = st.purpose;
                let result = st.into_result(outcome);
                self.handle_progress_done(purpose, result);
            }
        } else if close_requested && matches!(self.modal, Some(Modal::Progress(_))) {
            self.handle_progress_close_request();
        }
        if self.exit_requested {
            return;
        }
        if close_requested && self.modal.is_none() {
            self.exit_requested = true;
        }
    }

    fn handle_progress_close_request(&mut self) {
        let (can_cancel, confirm_text) = match self.modal.as_ref() {
            Some(Modal::Progress(st)) => (st.progress.cancel_enabled(), st.confirm_cancel.clone()),
            _ => return,
        };
        // Installer confirmation/cleanup dialogs block closing while cancel is disabled.
        if !can_cancel {
            return;
        }
        if !confirm_text.is_empty() && !confirm_warning(&confirm_text) {
            return;
        }
        if let Some(Modal::Progress(st)) = self.modal.take() {
            st.progress.request_cancel();
            let purpose = st.purpose;
            let result = ProgressResult { error: None, cancelled: true, data: None };
            self.handle_progress_done(purpose, result);
        }
    }

    fn start_preflight(&mut self) {
        self.modal = Some(Modal::EnvCheck(EnvCheckState::start()));
    }

    fn handle_env_done(&mut self, st: EnvCheckState, outcome: JobOutcome) {
        if st.cancel_requested || matches!(outcome, JobOutcome::Cancelled) {
            gcc::log_install("preflight", "cancelled by user");
            self.exit_requested = true;
            return;
        }
        match outcome {
            JobOutcome::Done(JobData::Preflight(report)) => self.handle_preflight_report(report),
            _ => {
                msg_error("Не удалось выполнить проверку окружения. Подробности в журнале.");
                self.exit_requested = true;
            }
        }
    }

    fn handle_preflight_report(&mut self, report: GccEnvironmentReport) {
        if !report.model_supported {
            let model = report.model.clone();
            self.environment = Some(report);
            self.modal = Some(Modal::Unsupported { model });
            return;
        }
        let evidence_count = report.gcc_evidence.len();
        let drivers_ready = report.drivers_ready();
        let pl_only = report.core_ready();
        self.environment = Some(report);
        // Offer the GCC cleanup first even when the drivers are not ready yet:
        // an active GCC keeps its services, autostart entries and OSDwindow
        // running during driver installation.
        if evidence_count > 0 {
            self.modal = Some(Modal::GccFound { evidence_count });
        } else if drivers_ready {
            self.ready_to_install();
        } else {
            self.modal = Some(Modal::DriverConsent { pl_only });
        }
    }

    /// Continue the setup flow after the GCC found dialog (disable or leave).
    fn continue_after_gcc_choice(&mut self) {
        let drivers_ready = self
            .environment
            .as_ref()
            .map(|e| e.drivers_ready())
            .unwrap_or(false);
        if drivers_ready {
            self.ready_to_install();
        } else {
            let pl_only = self
                .environment
                .as_ref()
                .map(|e| e.core_ready())
                .unwrap_or(false);
            self.modal = Some(Modal::DriverConsent { pl_only });
        }
    }

    fn ready_to_install(&mut self) {
        self.preflight_ready = true;
        self.progress_marquee = false;
        self.progress_value = 0;
        self.status_color = TEXT;
        if self.driver_choice == DriverChoice::Cancel {
            let pl_only = self
                .environment
                .as_ref()
                .map(|e| e.core_ready() && !e.drivers_ready())
                .unwrap_or(false);
            self.status_text = if pl_only {
                "Проверка завершена. Можно устанавливать — PL1/PL2 будут недоступны без GCC."
                    .to_string()
            } else {
                "Проверка завершена. Можно устанавливать.".to_string()
            };
        } else {
            self.status_text =
                "Проверка завершена. Драйверы будут установлены вместе с Gigabyte Lite.".to_string();
        }
    }

    fn handle_gcc_found(&mut self, action: GccFoundAction) {
        match action {
            GccFoundAction::Disable => {
                let job = ProgressState::start(
                    ProgressPurpose::Disable,
                    "Отключение GCC",
                    "",
                    "gcc-disable",
                    |p| {
                        p.report("Отключение служб и автозапуска GCC…");
                        match gcc::disable(&|text| p.report(text)) {
                            Ok(_) => JobOutcome::Done(JobData::Disable),
                            Err(e) => {
                                if p.cancelled() {
                                    JobOutcome::Cancelled
                                } else {
                                    JobOutcome::Failed(e)
                                }
                            }
                        }
                    },
                );
                self.modal = Some(Modal::Progress(job));
            }
            GccFoundAction::Leave => {
                gcc::set_user_preference("left_as_is", true);
                gcc::log_install("gcc-choice", "left_as_is");
                self.status_text =
                    "GCC оставлен как есть. Gigabyte Lite заблокирует управление при запуске."
                        .to_string();
                self.continue_after_gcc_choice();
            }
        }
    }

    fn set_busy(&mut self, busy: bool) {
        self.busy = busy;
    }

    fn show_error(&mut self, title: &str, err: &str) {
        self.progress_marquee = false;
        self.status_color = RED;
        self.status_text = format!("{title}: {err}");
        msg_error(&format!(
            "{title}:\r\n{err}\r\n\r\nЖурнал: {}",
            gcc::install_log_path().display()
        ));
    }

    fn start_install(&mut self) {
        if self.busy || !self.preflight_ready {
            return;
        }
        self.set_busy(true);
        self.progress_marquee = true;
        let job = ProgressState::start(
            ProgressPurpose::Install,
            "Установка Gigabyte Lite",
            "",
            "setup-install",
            |p| match setup_install::install(&|text| p.report(text)) {
                Ok(()) => JobOutcome::Done(JobData::Install),
                Err(e) => JobOutcome::Failed(e),
            },
        );
        self.modal = Some(Modal::Progress(job));
    }

    fn run_driver_workflow(&mut self) {
        let choice = self.driver_choice;
        let zip = self.zip_path.clone().unwrap_or_default();
        let job = ProgressState::start(
            ProgressPurpose::Gcc,
            "Установка официального GCC",
            "",
            "gcc-install",
            move |p| {
                let result = if choice == DriverChoice::Manual {
                    GccSetupWorkflow::install_from_zip(&zip, p)
                } else {
                    GccSetupWorkflow::download_and_install(p)
                };
                JobOutcome::Done(JobData::Gcc(result))
            },
        );
        self.modal = Some(Modal::Progress(job));
    }

    fn handle_progress_done(&mut self, purpose: ProgressPurpose, result: ProgressResult) {
        match purpose {
            ProgressPurpose::Disable => {
                if result.error.is_none() && !result.cancelled {
                    self.status_text =
                        "Службы и автозапуск GCC отключены. Драйверы сохранены.".to_string();
                    gcc::log_install("gcc-disable", "OK");
                } else {
                    let text = if result.cancelled {
                        "Отключение GCC отменено.".to_string()
                    } else {
                        result.error.clone().unwrap_or_default()
                    };
                    msg_warning(&format!(
                        "{text}\r\n\r\nУправление будет заблокировано при запуске."
                    ));
                    gcc::log_install("gcc-disable", &format!("FAIL {text}"));
                }
                self.continue_after_gcc_choice();
            }
            ProgressPurpose::Install => {
                if let Some(err) = result.error {
                    self.show_error("Установка не завершена", &err);
                    self.set_busy(false);
                    return;
                }
                if result.cancelled {
                    gcc::log_install("install", "cancelled");
                    self.set_busy(false);
                    return;
                }
                gcc::log_install("install", "files copied");
                self.progress_marquee = false;
                self.progress_value = 60;
                self.status_color = GREEN;
                self.status_text = "Gigabyte Lite установлен.".to_string();
                self.uninstall_visible = true;
                if self.driver_choice != DriverChoice::Cancel {
                    self.run_driver_workflow();
                    return;
                }
                self.finish_installation("Настройка завершена. Gigabyte Lite готов к работе.", true);
            }
            ProgressPurpose::Gcc => {
                let gcc_result: Option<GccInstallResult> = match result.data {
                    Some(JobData::Gcc(r)) => Some(r),
                    _ => None,
                };
                let success = result.error.is_none()
                    && !result.cancelled
                    && gcc_result.as_ref().map(|r| r.success && !r.cancelled).unwrap_or(false);
                if success {
                    let r = gcc_result.unwrap();
                    if r.reboot_required {
                        self.finish_with_reboot();
                    } else {
                        self.start_post_gcc_cleanup();
                    }
                    return;
                }
                let text = if let Some(e) = result.error {
                    e
                } else if gcc_result.is_none() {
                    "Неизвестная ошибка установки GCC.".to_string()
                } else {
                    let r = gcc_result.unwrap();
                    if r.cancelled || result.cancelled {
                        "Установка GCC отменена.".to_string()
                    } else {
                        r.error
                            .unwrap_or_else(|| "Неизвестная ошибка установки GCC.".to_string())
                    }
                };
                self.mark_gcc_install_error(&text);
                self.modal = Some(Modal::DriverFailure {
                    text: format!(
                        "{text}\r\n\r\nЖурнал: {}",
                        gcc::install_log_path().display()
                    ),
                });
            }
            ProgressPurpose::CleanupSetup => {
                if result.error.is_none() && !result.cancelled {
                    gcc::log_install("setup", "completed after GCC install");
                    self.finish_installation(
                        "Настройка завершена. Службы и автозапуск GCC отключены. Драйверы \
                         сохранены. Gigabyte Lite готов к работе.",
                        true,
                    );
                    return;
                }
                let text = if result.cancelled {
                    "Очистка автозапуска GCC отменена.".to_string()
                } else {
                    result
                        .error
                        .unwrap_or_else(|| "Не удалось завершить настройку.".to_string())
                };
                self.modal = Some(Modal::CleanupError { text });
            }
            ProgressPurpose::Restore => {
                if let Some(err) = result.error {
                    gcc::log_uninstall("restore", &err);
                    msg_warning(&format!(
                        "Не удалось полностью восстановить GCC:\r\n{err}\r\n\r\nПродолжить \
                         удаление Gigabyte Lite?"
                    ));
                }
                self.start_uninstall_files();
            }
            ProgressPurpose::RemoveGcc => {
                if let Some(err) = result.error {
                    gcc::log_uninstall("remove-gcc", &err);
                    msg_warning(&format!(
                        "Официальный деинсталлятор GCC не завершил работу:\r\n{err}"
                    ));
                }
                self.start_uninstall_files();
            }
            ProgressPurpose::Uninstall => {
                if let Some(err) = result.error {
                    self.show_error("Удаление не завершено", &err);
                    self.reset_uninstall_ui();
                    return;
                }
                if result.cancelled {
                    self.reset_uninstall_ui();
                    return;
                }
                msg_info(
                    "Gigabyte Lite удалён.\r\n\r\nЖурнал удаления сохранён в \
                     %TEMP%\\GigabyteLite-uninstall.log.",
                );
                if self.auto_uninstall {
                    if let Ok(exe) = std::env::current_exe() {
                        setup_install::delete_on_reboot(&exe.to_string_lossy());
                    }
                }
                self.exit_requested = true;
            }
            ProgressPurpose::PostCleanup => {}
        }
    }

    fn handle_driver_consent(&mut self, pl_only: bool, action: DriverConsentAction) {
        match action {
            DriverConsentAction::Download => {
                self.driver_choice = DriverChoice::Download;
                gcc::log_install("driver-choice", "download");
                self.ready_to_install();
            }
            DriverConsentAction::Manual => {
                if let Some(zip) = setup_win::pick_zip_file() {
                    self.driver_choice = DriverChoice::Manual;
                    self.zip_path = Some(zip.clone());
                    gcc::log_install("driver-choice", &format!("manual {zip}"));
                    self.ready_to_install();
                } else {
                    self.modal = Some(Modal::DriverConsent { pl_only });
                }
            }
            DriverConsentAction::Website => {
                setup_win::open_url(UTILITY_URL);
                self.modal = Some(Modal::DriverConsent { pl_only });
            }
            DriverConsentAction::Cancel => {
                if pl_only {
                    let skip = confirm_question(
                        "Продолжить установку без GCC?\r\n\r\nВентиляторы, питание, батарея, \
                         подсветка и MUX будут работать. Запись PL1/PL2 останется недоступной до \
                         установки GCC.",
                    );
                    if skip {
                        gcc::log_install("driver-choice", "skip_pl_only");
                        self.ready_to_install();
                    } else {
                        self.modal = Some(Modal::DriverConsent { pl_only });
                    }
                } else {
                    let exit = confirm_question(
                        "Без драйверов Gigabyte Lite не сможет управлять железом. Выйти?",
                    );
                    if exit {
                        gcc::log_install("driver-choice", "cancel");
                        self.exit_requested = true;
                    } else {
                        self.modal = Some(Modal::DriverConsent { pl_only });
                    }
                }
            }
        }
    }

    fn mark_gcc_install_error(&mut self, message: &str) {
        let mut state = gcc::load_state();
        state.status = "gcc_install_error".to_string();
        state.last_setup_error = message.to_string();
        state.last_setup_step = "gcc_install_error".to_string();
        state.gcc_installed_waiting_reboot = false;
        gcc::save_state(&state);
        gcc::log_install("gcc-install-error", message);
    }

    fn handle_driver_failure(&mut self, text: String, action: DriverFailureAction) {
        match action {
            DriverFailureAction::Retry => self.run_driver_workflow(),
            DriverFailureAction::Manual => {
                if let Some(zip) = setup_win::pick_zip_file() {
                    self.driver_choice = DriverChoice::Manual;
                    self.zip_path = Some(zip.clone());
                    gcc::log_install("driver-choice", &format!("manual {zip}"));
                    self.run_driver_workflow();
                } else {
                    self.modal = Some(Modal::DriverFailure { text });
                }
            }
            DriverFailureAction::Website => {
                setup_win::open_url(UTILITY_URL);
                self.modal = Some(Modal::DriverFailure { text });
            }
            DriverFailureAction::Exit => {
                self.finish_installation(
                    "Gigabyte Lite установлен, но GCC не установлен. Управление железом может \
                     быть недоступно.",
                    false,
                );
            }
        }
    }

    fn start_post_gcc_cleanup(&mut self) {
        let job = ProgressState::start(
            ProgressPurpose::CleanupSetup,
            "Настройка драйверов и автозапуска",
            "Прервать очистку? Драйверы останутся, но GCC может снова запуститься в фоне.",
            "gcc-cleanup",
            |p| {
                p.report("Ожидание загрузки WMI…");
                if !GccEnvironmentProbe::wait_for_wmi(60, p) {
                    if p.cancelled() {
                        return JobOutcome::Cancelled;
                    }
                    return JobOutcome::Failed(
                        "Не удалось связаться с WMI. Возможно, требуется перезагрузка."
                            .to_string(),
                    );
                }
                if p.cancelled() {
                    return JobOutcome::Cancelled;
                }
                p.report("Отключение служб GCC…");
                if let Err(e) = gcc::disable(&|text| p.report(text)) {
                    if p.cancelled() {
                        return JobOutcome::Cancelled;
                    }
                    return JobOutcome::Failed(e);
                }
                if p.cancelled() {
                    return JobOutcome::Cancelled;
                }
                p.report("Проверка Gigabyte Lite…");
                if !setup_install::target_exe().is_file() {
                    if let Err(e) = setup_install::install(&|text| p.report(text)) {
                        return JobOutcome::Failed(e);
                    }
                }
                if p.cancelled() {
                    return JobOutcome::Cancelled;
                }
                let mut state = gcc::load_state();
                state.status = "completed".to_string();
                state.gcc_installed_waiting_reboot = false;
                state.last_setup_step = "completed".to_string();
                gcc::save_state(&state);
                JobOutcome::Done(JobData::Cleanup)
            },
        );
        self.modal = Some(Modal::Progress(job));
    }

    fn finish_with_reboot(&mut self) {
        let mut state = gcc::load_state();
        state.status = "gcc_installed_waiting_reboot".to_string();
        state.gcc_installed_waiting_reboot = true;
        state.last_setup_step = "waiting_reboot".to_string();
        state.gcc_install_dir = gcc::find_install_dir();
        gcc::save_state(&state);

        GccSetupWorkflow::register_post_gcc_cleanup(&setup_install::setup_exe_string());
        gcc::log_install("reboot", "required; RunOnce registered");
        self.progress_marquee = false;
        self.progress_value = 100;
        self.status_color = GREEN;
        self.status_text = "GCC установлен. Требуется перезагрузка.".to_string();

        let answer = confirm_question(
            "Официальный GCC установлен. После перезагрузки настройка продолжится \
             автоматически: службы и автозапуск GCC будут отключены, драйверы сохранены.\r\n\r\n\
             Перезагрузить сейчас?",
        );
        if answer {
            if let Err(e) = setup_install::launch_hidden_no_wait(
                "shutdown.exe",
                &[
                    "/r",
                    "/t",
                    "15",
                    "/c",
                    "Gigabyte Lite: завершение установки драйверов GCC",
                ],
            ) {
                msg_warning(&format!(
                    "Не удалось запустить перезагрузку: {e}\r\n\r\nПерезагрузите ноутбук \
                     вручную. Настройка продолжится автоматически."
                ));
            }
        } else {
            msg_info(
                "Перезагрузите ноутбук позже. Настройка продолжится автоматически при следующем \
                 входе в Windows.",
            );
        }
        self.exit_requested = true;
    }

    fn finish_installation(&mut self, text: &str, offer_launch: bool) {
        self.progress_marquee = false;
        self.progress_value = 100;
        self.status_color = GREEN;
        self.status_text = "Готово.".to_string();
        self.modal = Some(Modal::Completion {
            text: text.to_string(),
            offer_launch: offer_launch && self.launch_after_install,
        });
    }

    fn handle_completion(&mut self, action: CompletionAction) {
        match action {
            CompletionAction::OpenLog => setup_win::open_log(),
            CompletionAction::Launch => {
                if let Err(e) = setup_install::launch() {
                    msg_warning(&format!("Не удалось запустить Gigabyte Lite:\r\n{e}"));
                }
                self.exit_requested = true;
            }
            CompletionAction::Close => self.exit_requested = true,
        }
    }

    fn relaunch_from_temp_for_uninstall(&mut self) -> bool {
        let Ok(exe) = std::env::current_exe() else { return false };
        let dir = setup_install::install_dir();
        if !setup_win::path_is_inside(&exe, &dir) {
            return false;
        }
        match setup_install::relaunch_for_uninstall() {
            Ok(temp) => {
                gcc::log_uninstall("relaunch", &temp);
                self.exit_requested = true;
                true
            }
            Err(e) => {
                gcc::log_uninstall("relaunch-failed", &e);
                false
            }
        }
    }

    fn start_uninstall(&mut self) {
        if self.busy {
            return;
        }
        if self.relaunch_from_temp_for_uninstall() {
            return;
        }
        self.busy = true;
        self.progress_marquee = true;
        let state = gcc::load_state();
        let gcc_was_disabled = state.gcc_cleanup_performed
            || state.gcc_user_preference.eq_ignore_ascii_case("disabled");
        if gcc_was_disabled {
            self.modal = Some(Modal::UninstallGccChoice { selected: UninstallChoice::Keep });
        } else {
            self.start_uninstall_files();
        }
    }

    fn handle_uninstall_choice(&mut self, choice: UninstallChoice) {
        gcc::log_uninstall("choice", choice.name());
        match choice {
            UninstallChoice::Cancel => self.reset_uninstall_ui(),
            UninstallChoice::Restore => {
                let job = ProgressState::start(
                    ProgressPurpose::Restore,
                    "Восстановление GCC",
                    "",
                    "gcc-restore",
                    |p| match gcc::restore(&|text| p.report(text)) {
                        Ok(()) => JobOutcome::Done(JobData::Restore),
                        Err(e) => {
                            if p.cancelled() {
                                JobOutcome::Cancelled
                            } else {
                                JobOutcome::Failed(e)
                            }
                        }
                    },
                );
                self.modal = Some(Modal::Progress(job));
            }
            UninstallChoice::Remove => {
                let confirmed = confirm_warning(
                    "Внимание! Это запустит официальный деинсталлятор GCC. Драйверы \
                     (acpimof.dll, YccDrvv3.dll) могут быть удалены, что нарушит работу других \
                     утилит. Продолжить?",
                );
                if !confirmed {
                    self.reset_uninstall_ui();
                    return;
                }
                let job = ProgressState::start(
                    ProgressPurpose::RemoveGcc,
                    "Удаление GCC",
                    "",
                    "gcc-uninstall",
                    |p| match gcc::uninstall_gcc(&|text| p.report(text)) {
                        Ok(()) => JobOutcome::Done(JobData::RemoveGcc),
                        Err(e) => {
                            if p.cancelled() {
                                JobOutcome::Cancelled
                            } else {
                                JobOutcome::Failed(e)
                            }
                        }
                    },
                );
                self.modal = Some(Modal::Progress(job));
            }
            UninstallChoice::Keep => {
                gcc::set_user_preference("disabled", false);
                self.start_uninstall_files();
            }
        }
    }

    fn start_uninstall_files(&mut self) {
        let job = ProgressState::start(
            ProgressPurpose::Uninstall,
            "Удаление Gigabyte Lite",
            "",
            "setup-uninstall",
            |p| match setup_install::uninstall(&|text| p.report(text)) {
                Ok(()) => JobOutcome::Done(JobData::Uninstall),
                Err(e) => JobOutcome::Failed(e),
            },
        );
        self.modal = Some(Modal::Progress(job));
    }

    fn reset_uninstall_ui(&mut self) {
        self.busy = false;
        self.progress_marquee = false;
    }



}

impl SetupFlow {
    fn draw(&mut self, root: &mut egui::Ui, close_requested: bool) {
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show_inside(root, |ui| {
                let Some(modal) = self.modal.take() else {
                    draw_setup_form(ui, self);
                    return;
                };
                match modal {
                    Modal::EnvCheck(mut st) => {
                        draw_env_check(ui, &mut st);
                        self.modal = Some(Modal::EnvCheck(st));
                    }
                    Modal::Progress(mut st) => {
                        draw_progress(ui, &mut st);
                        self.modal = Some(Modal::Progress(st));
                    }
                    Modal::Unsupported { model } => {
                        match draw_unsupported_model(ui, model.as_deref(), close_requested) {
                            Some(UnsupportedAction::OpenList) => {
                                setup_win::open_url(LIST_URL);
                                self.modal = Some(Modal::Unsupported { model });
                            }
                            Some(UnsupportedAction::Exit) => self.exit_requested = true,
                            None => self.modal = Some(Modal::Unsupported { model }),
                        }
                    }
                    Modal::DriverConsent { pl_only } => {
                        match draw_driver_consent(ui, pl_only, close_requested) {
                            Some(action) => self.handle_driver_consent(pl_only, action),
                            None => self.modal = Some(Modal::DriverConsent { pl_only }),
                        }
                    }
                    Modal::GccFound { evidence_count } => {
                        match draw_gcc_found(ui, evidence_count, close_requested) {
                            Some(action) => self.handle_gcc_found(action),
                            None => self.modal = Some(Modal::GccFound { evidence_count }),
                        }
                    }
                    Modal::DriverFailure { text } => {
                        let action = draw_driver_failure(ui, &text, close_requested);
                        match action {
                            Some(action) => self.handle_driver_failure(text, action),
                            None => self.modal = Some(Modal::DriverFailure { text }),
                        }
                    }
                    Modal::UninstallGccChoice { mut selected } => {
                        match draw_uninstall_gcc_choice(ui, &mut selected, close_requested) {
                            Some(choice) => self.handle_uninstall_choice(choice),
                            None => {
                                self.modal = Some(Modal::UninstallGccChoice { selected });
                            }
                        }
                    }
                    Modal::Completion { text, offer_launch } => {
                        match draw_completion(ui, &text, offer_launch, close_requested) {
                            Some(CompletionAction::OpenLog) => {
                                setup_win::open_log();
                                self.modal = Some(Modal::Completion { text, offer_launch });
                            }
                            Some(action) => self.handle_completion(action),
                            None => {
                                self.modal = Some(Modal::Completion { text, offer_launch });
                            }
                        }
                    }
                    Modal::CleanupError { text } => {
                        match draw_cleanup_error(ui, &text, close_requested) {
                            Some(CleanupErrorAction::Retry) => self.start_post_gcc_cleanup(),
                            Some(CleanupErrorAction::OpenLog) => {
                                setup_win::open_log();
                                self.start_post_gcc_cleanup();
                            }
                            Some(CleanupErrorAction::Exit) => self.finish_installation(
                                "Gigabyte Lite установлен, но автозапуск GCC не отключён. \
                                 При запуске приложение покажет блокировку и предложит повторить.",
                                false,
                            ),
                            None => self.modal = Some(Modal::CleanupError { text }),
                        }
                    }
                }
            });
    }
}

// ---------------------------------------------------------------------------
// Post-reboot cleanup window (PostCleanupForm in SetupForm.cs)
// ---------------------------------------------------------------------------

enum PostModal {
    Progress(ProgressState),
    Completion { text: String },
    CleanupError { text: String },
}

struct PostFlow {
    started: bool,
    status_text: String,
    status_color: Color32,
    progress_marquee: bool,
    progress_value: u32,
    show_retry: bool,
    modal: Option<PostModal>,
    exit_requested: bool,
}

impl PostFlow {
    fn new() -> Self {
        Self {
            started: false,
            status_text: "Ожидание загрузки WMI…".to_string(),
            status_color: TEXT,
            progress_marquee: true,
            progress_value: 0,
            show_retry: false,
            modal: None,
            exit_requested: false,
        }
    }

    fn chrome(&self) -> (String, f32, f32) {
        match &self.modal {
            Some(PostModal::Progress(st)) => (st.heading.clone(), 600.0, 210.0),
            Some(PostModal::Completion { .. }) => ("Настройка завершена".to_string(), 620.0, 260.0),
            Some(PostModal::CleanupError { .. }) => ("Настройка не завершена".to_string(), 620.0, 280.0),
            None => (
                format!("Gigabyte Lite {} — настройка драйверов", log::VERSION),
                640.0,
                330.0,
            ),
        }
    }

    fn pre_update(&mut self, close_requested: bool) {
        if !self.started {
            self.started = true;
            let state = gcc::load_state();
            GccSetupWorkflow::remove_post_gcc_cleanup();
            let status = if state.status.is_empty() {
                "(none)"
            } else {
                state.status.as_str()
            };
            gcc::log_install("post-cleanup", &format!("started; status={status}"));
            if !state
                .status
                .eq_ignore_ascii_case("gcc_installed_waiting_reboot")
                && !state.gcc_installed_waiting_reboot
            {
                msg_warning(
                    "Состояние установки не найдено. Очистка GCC не выполняется. Запустите \
                     GigabyteLiteSetup.exe заново.",
                );
                self.exit_requested = true;
                return;
            }
            self.start_cleanup();
        }
        if self.exit_requested {
            return;
        }

        let done = match self.modal.as_ref() {
            Some(PostModal::Progress(st)) => st.take_outcome(),
            _ => None,
        };
        if let Some(outcome) = done {
            if let Some(PostModal::Progress(st)) = self.modal.take() {
                let result = st.into_result(outcome);
                self.handle_progress_done(result);
            }
        } else if close_requested && matches!(self.modal, Some(PostModal::Progress(_))) {
            self.handle_progress_close_request();
        }
        if self.exit_requested {
            return;
        }
        if close_requested && self.modal.is_none() {
            self.exit_requested = true;
        }
    }

    fn start_cleanup(&mut self) {
        self.show_retry = false;
        self.progress_marquee = true;
        let job = ProgressState::start(
            ProgressPurpose::PostCleanup,
            "Настройка драйверов и автозапуска",
            "Прервать очистку? Драйверы останутся, но GCC может снова запуститься в фоне.",
            "post-gcc-cleanup",
            |p| {
                p.report("Ожидание загрузки WMI…");
                if !GccEnvironmentProbe::wait_for_wmi(60, p) {
                    if p.cancelled() {
                        return JobOutcome::Cancelled;
                    }
                    return JobOutcome::Failed(
                        "Не удалось связаться с WMI после перезагрузки. Возможно, GCC не \
                         завершил установку драйверов или требуется ещё одна перезагрузка."
                            .to_string(),
                    );
                }
                if p.cancelled() {
                    return JobOutcome::Cancelled;
                }
                p.report("Отключение служб GCC…");
                if let Err(e) = gcc::disable(&|text| p.report(text)) {
                    if p.cancelled() {
                        return JobOutcome::Cancelled;
                    }
                    return JobOutcome::Failed(e);
                }
                if p.cancelled() {
                    return JobOutcome::Cancelled;
                }
                p.report("Очистка автозагрузки и задач…");
                p.report("Проверка Gigabyte Lite…");
                if !setup_install::target_exe().is_file() {
                    if let Err(e) = setup_install::install(&|text| p.report(text)) {
                        return JobOutcome::Failed(e);
                    }
                }
                if p.cancelled() {
                    return JobOutcome::Cancelled;
                }
                let (ok, detail) = crate::setup_gcc::check_wmi(&|| p.cancelled());
                if !ok {
                    if p.cancelled() {
                        return JobOutcome::Cancelled;
                    }
                    return JobOutcome::Failed(format!("WMI не отвечает после очистки: {detail}"));
                }
                let mut state = gcc::load_state();
                state.status = "completed".to_string();
                state.gcc_installed_waiting_reboot = false;
                state.last_setup_step = "completed".to_string();
                gcc::save_state(&state);
                JobOutcome::Done(JobData::Cleanup)
            },
        );
        self.modal = Some(PostModal::Progress(job));
    }

    fn handle_progress_close_request(&mut self) {
        let (can_cancel, confirm_text) = match self.modal.as_ref() {
            Some(PostModal::Progress(st)) => {
                (st.progress.cancel_enabled(), st.confirm_cancel.clone())
            }
            _ => return,
        };
        if !can_cancel {
            return;
        }
        if !confirm_text.is_empty() && !confirm_warning(&confirm_text) {
            return;
        }
        if let Some(PostModal::Progress(st)) = self.modal.take() {
            st.progress.request_cancel();
            let result = ProgressResult {
                error: None,
                cancelled: true,
                data: None,
            };
            self.handle_progress_done(result);
        }
    }

    fn handle_progress_done(&mut self, result: ProgressResult) {
        if result.error.is_none() && !result.cancelled {
            self.progress_marquee = false;
            self.progress_value = 100;
            self.status_color = GREEN;
            self.status_text = "Настройка завершена.".to_string();
            gcc::log_install("post-cleanup", "completed");
            self.modal = Some(PostModal::Completion {
                text: "Настройка завершена. Службы и автозапуск GCC отключены. Драйверы \
                       сохранены. Gigabyte Lite готов к работе."
                    .to_string(),
            });
            return;
        }
        let text = if result.cancelled {
            "Очистка отменена. GCC может снова запуститься в фоне.".to_string()
        } else {
            result
                .error
                .unwrap_or_else(|| "Неизвестная ошибка.".to_string())
        };
        self.status_text = text.clone();
        self.status_color = RED;
        self.show_retry = true;
        self.modal = Some(PostModal::CleanupError { text });
    }

    fn draw(&mut self, root: &mut egui::Ui, close_requested: bool) {
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show_inside(root, |ui| {
                let Some(modal) = self.modal.take() else {
                    draw_post_cleanup(ui, self);
                    return;
                };
                match modal {
                    PostModal::Progress(mut st) => {
                        draw_progress(ui, &mut st);
                        self.modal = Some(PostModal::Progress(st));
                    }
                    PostModal::Completion { text } => {
                        match draw_completion(ui, &text, true, close_requested) {
                            Some(CompletionAction::OpenLog) => {
                                setup_win::open_log();
                                self.modal = Some(PostModal::Completion { text });
                            }
                            Some(CompletionAction::Launch) => {
                                if let Err(e) = setup_install::launch() {
                                    msg_warning(&format!(
                                        "Не удалось запустить Gigabyte Lite:\r\n{e}"
                                    ));
                                }
                                self.exit_requested = true;
                            }
                            Some(CompletionAction::Close) => self.exit_requested = true,
                            None => self.modal = Some(PostModal::Completion { text }),
                        }
                    }
                    PostModal::CleanupError { text } => {
                        match draw_cleanup_error(ui, &text, close_requested) {
                            Some(CleanupErrorAction::Retry) => self.start_cleanup(),
                            Some(CleanupErrorAction::OpenLog) => {
                                setup_win::open_log();
                                self.start_cleanup();
                            }
                            Some(CleanupErrorAction::Exit) => self.exit_requested = true,
                            None => self.modal = Some(PostModal::CleanupError { text }),
                        }
                    }
                }
            });
    }
}

// ---------------------------------------------------------------------------
// Single-window host
// ---------------------------------------------------------------------------

enum AppMode {
    Unsupported { model: Option<String> },
    Setup(SetupFlow),
    Post(PostFlow),
}

struct SetupApp {
    mode: AppMode,
    last_chrome: Option<(String, u32, u32)>,
}

impl SetupApp {
    fn new_unsupported(model: Option<String>) -> Self {
        Self {
            mode: AppMode::Unsupported { model },
            last_chrome: None,
        }
    }

    fn new_setup(auto_uninstall: bool) -> Self {
        Self {
            mode: AppMode::Setup(SetupFlow::new(auto_uninstall)),
            last_chrome: None,
        }
    }

    fn new_post() -> Self {
        Self {
            mode: AppMode::Post(PostFlow::new()),
            last_chrome: None,
        }
    }

    fn chrome(&self) -> (String, f32, f32) {
        match &self.mode {
            AppMode::Unsupported { .. } => ("Неподдерживаемая модель".to_string(), 560.0, 260.0),
            AppMode::Setup(flow) => flow.chrome(),
            AppMode::Post(post) => post.chrome(),
        }
    }

    fn initial_chrome(&self) -> (String, f32, f32) {
        self.chrome()
    }
}

impl runner::App for SetupApp {
    fn update(&mut self, ctx: &egui::Context, root: &mut egui::Ui) {
        let close_requested = ctx.input(|i| i.viewport().close_requested());
        let mut exit_requested = false;
        let mut animating = false;

        match &mut self.mode {
            AppMode::Unsupported { model } => {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show_inside(root, |ui| {
                        if let Some(action) =
                            draw_unsupported_model(ui, model.as_deref(), close_requested)
                        {
                            match action {
                                UnsupportedAction::OpenList => setup_win::open_url(LIST_URL),
                                UnsupportedAction::Exit => exit_requested = true,
                            }
                        }
                    });
            }
            AppMode::Setup(flow) => {
                flow.pre_update(close_requested);
                if !flow.exit_requested {
                    flow.draw(root, close_requested);
                }
                exit_requested = flow.exit_requested;
                animating = flow.busy
                    || matches!(
                        flow.modal.as_ref(),
                        Some(Modal::EnvCheck(_)) | Some(Modal::Progress(_))
                    );
            }
            AppMode::Post(post) => {
                post.pre_update(close_requested);
                if !post.exit_requested {
                    post.draw(root, close_requested);
                }
                exit_requested = post.exit_requested;
                animating = matches!(post.modal.as_ref(), Some(PostModal::Progress(_)));
            }
        }

        if !exit_requested {
            let (title, width, height) = self.chrome();
            let key = (title.clone(), width as u32, height as u32);
            if self.last_chrome.as_ref() != Some(&key) {
                let had_chrome = self.last_chrome.is_some();
                self.last_chrome = Some(key);
                ctx.send_viewport_cmd(ViewportCommand::Title(title));
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(width, height)));
                if had_chrome {
                    ctx.request_repaint();
                }
            }
        }

        if exit_requested {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        } else if close_requested {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
        }
        if animating && !exit_requested {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
    }

    fn on_exit(&mut self, _ctx: &egui::Context) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cli_flags_case_insensitively() {
        let flags = parse_args([
            "/UNINSTALL".to_string(),
            "/Uninstall-Run".to_string(),
            "/S".to_string(),
            "/POST-GCC-CLEANUP".to_string(),
        ]);
        assert!(flags.uninstall);
        assert!(flags.uninstall_run);
        assert!(flags.silent_install);
        assert!(!flags.silent_uninstall);
        assert!(flags.post_gcc_cleanup);
    }

    #[test]
    fn silent_install_and_uninstall_are_distinct() {
        let install = parse_args(["/install-silent".to_string(), "/uninstall".to_string()]);
        assert!(install.silent_install);
        assert!(!install.silent_uninstall);
        assert!(install.uninstall);

        let uninstall = parse_args(["/uninstall-silent".to_string()]);
        assert!(!uninstall.silent_install);
        assert!(uninstall.silent_uninstall);
        assert!(!uninstall.uninstall);
    }

    #[test]
    fn unknown_arguments_are_ignored() {
        let flags = parse_args(["--tray".to_string(), "foo".to_string()]);
        assert_eq!(flags, CliFlags::default());
    }

    #[test]
    fn pt_scale_matches_winforms_points() {
        assert!((pt(9.5) - 12.666_666).abs() < 0.001);
        assert!((pt(15.0) - 20.0).abs() < 0.001);
    }

    #[test]
    fn unsupported_choice_name_matches_csharp_enum() {
        assert_eq!(UninstallChoice::Cancel.name(), "Cancel");
        assert_eq!(UninstallChoice::Restore.name(), "Restore");
        assert_eq!(UninstallChoice::Keep.name(), "Keep");
        assert_eq!(UninstallChoice::Remove.name(), "Remove");
    }
}






