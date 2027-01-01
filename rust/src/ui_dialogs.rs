//! Modal dialogs: first-run language chooser, GCC guard, hardware test
//! offer/progress/report, update prompt and confirmation dialogs.

use egui::{self, Align, Color32, Id, Layout};

use crate::gcc;
use crate::hardware_test::TestOutcome;
use crate::i18n;
use crate::log;
use crate::ui_app::{feature_name_key, App, ConfirmAction, ConfirmDialog, Phase, ToastKind};
use crate::ui_theme::*;
use crate::ui_widgets::*;
use crate::update;

fn modal_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(CARD)
        .corner_radius(egui::CornerRadius::same(16))
        .inner_margin(egui::Margin::same(24))
        .stroke(egui::Stroke::new(1.0_f32, BORDER_HI))
        .shadow(egui::epaint::Shadow {
            offset: [0, 12],
            blur: 36,
            spread: 0,
            color: Color32::from_black_alpha(170),
        })
}

impl App {
    pub fn draw_startup_dialogs(&mut self, ctx: &egui::Context) {
        match self.phase {
            Phase::Language => self.dialog_language(ctx),
            Phase::GccGuard => self.dialog_gcc(ctx),
            Phase::TestOffer => self.dialog_test_offer(ctx),
            Phase::Testing => self.dialog_testing(ctx),
            Phase::TestReport => self.dialog_test_report(ctx),
            Phase::Ready => {}
        }
    }

    pub fn draw_dialogs(&mut self, ctx: &egui::Context) {
        self.dialog_update_prompt(ctx);
        self.dialog_confirm(ctx);
    }

    // -----------------------------------------------------------------------
    // First-run language chooser
    // -----------------------------------------------------------------------

    fn dialog_language(&mut self, ctx: &egui::Context) {
        let mut picked: Option<&'static str> = None;
        let mut cont = false;
        egui::Modal::new(Id::new("lang_modal")).frame(modal_frame()).show(ctx, |ui| {
            ui.set_width(600.0);
            ui.label(strong(self.tr("lang_title"), 22.0, Color32::WHITE));
            ui.add_space(2.0);
            ui.label(normal(self.tr("lang_subtitle"), 13.0, MUTED));
            ui.add_space(12.0);
            let gap = 8.0;
            let w = (600.0 - gap * 3.0) / 4.0;
            for chunk in i18n::LANGUAGES.chunks(4) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for (code, _) in chunk {
                        let selected = self.lang == *code;
                        let name = i18n::language_label(&self.lang, code);
                        if chip(ui, name, selected, w).clicked() && !selected {
                            picked = Some(code);
                        }
                    }
                });
            }
            ui.add_space(14.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if primary_button(ui, self.tr("lang_continue")).clicked() {
                    cont = true;
                }
            });
        });
        if let Some(code) = picked {
            self.set_language(ctx, code);
        }
        if cont {
            self.finish_language();
        }
    }

    // -----------------------------------------------------------------------
    // GCC guard
    // -----------------------------------------------------------------------

    fn dialog_gcc(&mut self, ctx: &egui::Context) {
        let mut disable = false;
        let mut leave = false;
        let mut exit = false;
        let busy = self.gcc_ui.busy;
        let progress = self.gcc_ui.progress.lock().map(|p| p.clone()).unwrap_or_default();
        let error = self.gcc_ui.error.clone();
        egui::Modal::new(Id::new("gcc_modal")).frame(modal_frame()).show(ctx, |ui| {
            ui.set_width(580.0);
            ui.label(strong(self.tr("gcc_title"), 20.0, Color32::WHITE));
            ui.add_space(4.0);
            ui.label(normal(self.tr("gcc_text"), 13.0, TEXT));
            ui.add_space(8.0);
            ui.label(strong(self.tr("gcc_detected"), 13.0, MUTED));
            for e in &self.gcc_ui.evidence {
                ui.label(normal(format!("• [{}] {} — {}", e.kind, e.name, e.detail), 12.5, TEXT));
            }
            ui.add_space(8.0);
            muted(ui, self.tr("gcc_note"));
            if busy {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(normal(progress.clone(), 12.5, TEXT));
                });
            }
            if let Some(err) = &error {
                ui.add_space(8.0);
                ui.label(normal(format!("{}: {}", self.tr("gcc_failed"), err), 12.5, RED));
                muted(ui, self.tr("gcc_failed_hint"));
            }
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                ui.add_enabled_ui(!busy, |ui| {
                    if primary_button(ui, self.tr("gcc_disable_continue")).clicked() {
                        disable = true;
                    }
                    if secondary_button(ui, self.tr("gcc_leave")).clicked() {
                        leave = true;
                    }
                    if button(ui, self.tr("gcc_exit"), ButtonKind::Ghost).clicked() {
                        exit = true;
                    }
                });
            });
        });
        if disable {
            self.start_gcc_disable();
        }
        if leave {
            gcc::set_user_preference("left_as_is", true);
            gcc::log_runtime("user left GCC active at startup");
            self.set_gcc_blocked_state(true);
            self.enter_ready();
        }
        if exit {
            self.exiting = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    // -----------------------------------------------------------------------
    // Hardware test
    // -----------------------------------------------------------------------

    fn dialog_test_offer(&mut self, ctx: &egui::Context) {
        let mut yes = false;
        let mut no = false;
        egui::Modal::new(Id::new("test_offer")).frame(modal_frame()).show(ctx, |ui| {
            ui.set_width(560.0);
            ui.label(strong(self.tr("test_offer_title"), 20.0, Color32::WHITE));
            ui.add_space(6.0);
            ui.label(normal(self.tr("test_offer_text"), 13.0, TEXT));
            ui.add_space(8.0);
            muted(ui, self.tr("test_offer_note"));
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                if primary_button(ui, self.tr("test_offer_yes")).clicked() {
                    yes = true;
                }
                if secondary_button(ui, self.tr("test_offer_no")).clicked() {
                    no = true;
                }
            });
        });
        if yes {
            self.settings.test_offer_answered = true;
            self.settings.save();
            self.start_test(None);
        }
        if no {
            self.settings.test_offer_answered = true;
            self.settings.save();
            self.enter_ready();
        }
    }

    fn dialog_testing(&mut self, ctx: &egui::Context) {
        let (text, pct) = self.test_ui.progress.lock().map(|p| p.clone()).unwrap_or_default();
        egui::Modal::new(Id::new("testing")).frame(modal_frame()).show(ctx, |ui| {
            ui.set_width(520.0);
            ui.label(strong(self.tr("test_title"), 20.0, Color32::WHITE));
            ui.add_space(6.0);
            ui.label(normal(self.tr("test_running"), 13.0, TEXT));
            ui.add_space(10.0);
            ui.label(normal(text, 13.0, TEXT));
            ui.add_space(4.0);
            progress_bar(ui, pct as f32 / 100.0, ACCENT);
            ui.add_space(8.0);
            muted(ui, self.tr("test_do_not_close"));
        });
    }

    fn dialog_test_report(&mut self, ctx: &egui::Context) {
        let Some(report) = self.test_ui.report.clone() else {
            self.enter_ready();
            return;
        };
        let mut close = false;
        egui::Modal::new(Id::new("test_report")).frame(modal_frame()).show(ctx, |ui| {
            ui.set_width(600.0);
            ui.label(strong(self.tr("test_report_title"), 20.0, Color32::WHITE));
            ui.add_space(4.0);
            if report.nothing_to_test {
                ui.label(normal(self.tr("test_nothing_to_test"), 13.5, MUTED));
            } else {
                let summary = if report.results.is_empty() {
                    self.tr("test_report_no_result")
                } else if report.all_passed() {
                    self.tr("test_report_all_ok")
                } else if report.any_failed() {
                    self.tr("test_report_some_blocked")
                } else {
                    self.tr("test_report_no_result")
                };
                ui.label(normal(summary, 13.5, if report.any_failed() { YELLOW } else { GREEN }));
                ui.add_space(8.0);
                egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                    for r in &report.results {
                        let (fg, bg, label) = match r.outcome {
                            TestOutcome::Passed => (GREEN, GREEN_SOFT, self.tr("test_outcome_passed")),
                            TestOutcome::Failed => (RED, RED_SOFT, self.tr("test_outcome_failed")),
                            TestOutcome::Skipped => (MUTED, SURFACE, self.tr("test_outcome_skipped")),
                        };
                        card_fill(ui, Color32::from_rgb(22, 27, 36), BORDER, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(strong(self.tr(feature_name_key(r.feature)), 14.0, TEXT));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    pill(ui, label, fg, bg);
                                });
                            });
                            if !r.message.is_empty() {
                                ui.label(normal(r.message.clone(), 12.5, MUTED));
                            }
                        });
                        ui.add_space(4.0);
                    }
                });
                ui.add_space(4.0);
                muted(ui, self.tr("test_report_note"));
            }
            ui.add_space(10.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if primary_button(ui, self.tr("close")).clicked() {
                    close = true;
                }
            });
        });
        if close {
            self.test_ui.report = None;
            let from_ready = self.test_ui.prev_phase == Some(Phase::Ready);
            self.test_ui.prev_phase = None;
            if from_ready {
                // Quick Test from Settings: return to the current page without
                // re-running the startup restore.
                self.phase = Phase::Ready;
                self.fans_ui = crate::ui_app::FansUi::from_settings(&self.settings);
            } else {
                self.enter_ready();
            }
        }
    }

    // -----------------------------------------------------------------------
    // Update prompt
    // -----------------------------------------------------------------------

    fn dialog_update_prompt(&mut self, ctx: &egui::Context) {
        if !self.update.prompt {
            return;
        }
        let Some(info) = self.update.info.clone() else {
            self.update.prompt = false;
            return;
        };
        let mut install = false;
        let mut skip = false;
        let mut later = false;
        egui::Modal::new(Id::new("update_prompt")).frame(modal_frame()).show(ctx, |ui| {
            ui.set_width(560.0);
            ui.label(strong(self.trf("settings_update_available", &info.version), 20.0, Color32::WHITE));
            ui.add_space(6.0);
            if !info.notes.trim().is_empty() {
                ui.label(normal(self.tr("settings_update_notes"), 12.5, MUTED));
                egui::ScrollArea::vertical().max_height(200.0).show(ui, |ui| {
                    ui.label(normal(info.notes.clone(), 13.0, TEXT));
                });
            }
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if primary_button(ui, self.tr("settings_download_install")).clicked() {
                    install = true;
                }
                if secondary_button(ui, self.tr("settings_skip")).clicked() {
                    skip = true;
                }
                if button(ui, self.tr("cancel"), ButtonKind::Ghost).clicked() {
                    later = true;
                }
            });
        });
        if install {
            self.update.prompt = false;
            if info.download_url.as_deref().map(|u| !u.is_empty()).unwrap_or(false) {
                self.start_update_download();
            } else {
                self.confirm = Some(ConfirmDialog {
                    title: self.tr("settings_updates").to_string(),
                    text: self.tr("settings_no_installer").to_string(),
                    yes: self.tr("settings_release_page").to_string(),
                    no: self.tr("cancel").to_string(),
                    danger: false,
                    action: ConfirmAction::OpenReleases,
                });
            }
        }
        if skip {
            self.update.prompt = false;
            self.settings.skipped_update_version = info.version.clone();
            self.settings.save();
            self.toast(self.trf("settings_skipped", &info.version), ToastKind::Info);
        }
        if later {
            self.update.prompt = false;
        }
    }

    // -----------------------------------------------------------------------
    // Confirmation dialog
    // -----------------------------------------------------------------------

    fn dialog_confirm(&mut self, ctx: &egui::Context) {
        let Some(dlg) = self.confirm.take() else { return };
        let title = dlg.title.clone();
        let text = dlg.text.clone();
        let yes_label = dlg.yes.clone();
        let no_label = dlg.no.clone();
        let danger = dlg.danger;
        let mut yes = false;
        let mut no = false;
        egui::Modal::new(Id::new("confirm_modal")).frame(modal_frame()).show(ctx, |ui| {
            ui.set_width(500.0);
            ui.label(strong(title, 19.0, Color32::WHITE));
            ui.add_space(6.0);
            ui.label(normal(text, 13.0, TEXT));
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                let resp = if danger { danger_button(ui, &yes_label) } else { primary_button(ui, &yes_label) };
                if resp.clicked() {
                    yes = true;
                }
                if secondary_button(ui, &no_label).clicked() {
                    no = true;
                }
            });
        });
        if no || (!yes && !no) {
            if !yes && !no {
                // Clicked outside the dialog: keep it open for the next frame.
                self.confirm = Some(dlg);
            }
            return;
        }
        match dlg.action {
            ConfirmAction::None => {}
            ConfirmAction::MuxSwitch(discrete) => {
                if !self.gcc_write_allowed() {
                    self.toast(self.tr("gcc_banner"), ToastKind::Warn);
                } else if let Some(hw) = self.hardware.clone() {
                    match hw.set_mux(discrete) {
                        Ok(()) => {
                            self.toast(self.tr("toast_mux_changed"), ToastKind::Success);
                            self.confirm = Some(ConfirmDialog {
                                title: self.tr("mux_reboot_title").to_string(),
                                text: self.tr("mux_reboot_text").to_string(),
                                yes: self.tr("yes").to_string(),
                                no: self.tr("no").to_string(),
                                danger: false,
                                action: ConfirmAction::Reboot,
                            });
                        }
                        Err(e) => self.toast(self.trf("mux_failed", &e), ToastKind::Error),
                    }
                }
            }
            ConfirmAction::Reboot => {
                log::write("Rebooting the laptop at the user's request");
                let _ = std::process::Command::new("shutdown").args(["/r", "/t", "0"]).spawn();
            }
            ConfirmAction::ResetSettings => self.reset_settings(),
            ConfirmAction::GccRestore => {
                self.gcc_restore_prompt = true;
                self.start_gcc_restore();
            }
            ConfirmAction::OpenReleases => update::open_releases_page(),
            ConfirmAction::InstallUpdate(path) => match update::run_installer(&path) {
                Ok(()) => {
                    self.exiting = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                Err(e) => self.toast(self.trf("settings_download_failed", &e), ToastKind::Error),
            },
            ConfirmAction::SkipUpdate(version) => {
                self.settings.skipped_update_version = version.clone();
                self.settings.save();
                self.toast(self.trf("settings_skipped", &version), ToastKind::Info);
            }
        }
    }
}
