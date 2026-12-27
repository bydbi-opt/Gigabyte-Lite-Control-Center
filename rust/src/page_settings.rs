//! Settings page: language, application behavior, updates, tools, feature
//! status and about information.

use egui::{self, Align, Layout, Ui};

use crate::autostart;
use crate::gcc;
use crate::i18n;
use crate::log;
use crate::settings::{Feature, FeatureState};
use crate::ui_app::{feature_name_key, feature_state_key, App, ConfirmAction, ConfirmDialog, ToastKind};
use crate::ui_theme::*;
use crate::ui_widgets::*;
use crate::update;
use crate::winmsg;

impl App {
    pub fn page_settings(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();

        // Language selection.
        card(ui, |ui| {
            section_title(ui, self.tr("settings_language"));
            muted(ui, self.tr("settings_language_hint"));
            ui.add_space(6.0);
            let avail = ui.available_width();
            let gap = 8.0;
            let w = ((avail - gap * 3.0) / 4.0).max(130.0);
            let mut picked: Option<&'static str> = None;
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
            if let Some(code) = picked {
                self.set_language(&ctx, code);
            }
        });
        ui.add_space(10.0);

        // Application behavior.
        card(ui, |ui| {
            section_title(ui, self.tr("settings_behavior"));

            // Autostart (scheduled task).
            let mut autostart_val = self.autostart_enabled;
            if toggle_row(ui, self.tr("settings_autostart"), self.tr("settings_autostart_desc"), &mut autostart_val) {
                let exe = std::env::current_exe().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
                match autostart::set_enabled(autostart_val, &exe) {
                    Ok(()) => {
                        self.autostart_enabled = autostart_val;
                        self.toast(
                            self.tr(if autostart_val { "toast_autostart_on" } else { "toast_autostart_off" }),
                            ToastKind::Success,
                        );
                    }
                    Err(e) => {
                        self.toast(self.trf("settings_autostart_failed", &e), ToastKind::Error);
                    }
                }
            }

            if toggle_row(ui, self.tr("settings_minimize"), self.tr("settings_minimize_desc"), &mut self.settings.minimize_to_tray) {
                self.settings.save();
            }
            if toggle_row(ui, self.tr("settings_tray_temps"), self.tr("settings_tray_temps_desc"), &mut self.settings.show_temps_in_tray) {
                self.settings.save();
                crate::tray::update_tooltip(self);
            }
            if toggle_row(ui, self.tr("settings_hotkeys"), self.tr("settings_hotkeys_desc"), &mut self.settings.hotkeys_enabled) {
                self.settings.save();
                winmsg::enable_hotkeys(self.settings.hotkeys_enabled && !self.gcc_blocked);
            }
            if toggle_row(ui, self.tr("settings_apply_rgb"), self.tr("settings_apply_rgb_desc"), &mut self.settings.apply_rgb_on_start) {
                self.settings.save();
            }
            if toggle_row(ui, self.tr("settings_restore_fan"), self.tr("settings_restore_fan_desc"), &mut self.settings.restore_fan_on_start) {
                self.settings.save();
            }
        });
        ui.add_space(10.0);

        // Updates.
        card(ui, |ui| {
            section_title(ui, self.tr("settings_updates"));
            if toggle_row(ui, self.tr("settings_auto_updates"), self.tr("settings_auto_updates_desc"), &mut self.settings.auto_check_updates) {
                self.settings.save();
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let busy = self.update.checking || self.update.downloading;
                ui.add_enabled_ui(!busy, |ui| {
                    if primary_button(ui, self.tr("settings_check_updates")).clicked() {
                        self.start_update_check();
                    }
                });
                if self.update.checking {
                    ui.spinner();
                }
                if let Some(status) = &self.update.status {
                    ui.label(normal(status.clone(), 12.5, MUTED));
                }
            });
            if self.update.downloading {
                let p = self.update.progress.load(std::sync::atomic::Ordering::SeqCst);
                ui.label(normal(self.trf("settings_downloading", &p.to_string()), 12.5, TEXT));
                progress_bar(ui, p as f32 / 100.0, ACCENT);
            }
            if let Some(info) = self.update.info.clone() {
                ui.add_space(6.0);
                divider(ui);
                ui.horizontal(|ui| {
                    ui.label(strong(self.trf("settings_update_available", &info.version), 15.0, ACCENT));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if secondary_button(ui, self.tr("settings_release_page")).clicked() {
                            update::open_releases_page();
                        }
                    });
                });
                if !info.notes.trim().is_empty() {
                    ui.label(normal(self.tr("settings_update_notes"), 12.5, MUTED));
                    egui::ScrollArea::vertical().max_height(120.0).show(ui, |ui| {
                        ui.label(normal(info.notes.clone(), 12.5, TEXT));
                    });
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let has_asset = info.download_url.as_deref().map(|u| !u.is_empty()).unwrap_or(false);
                    ui.add_enabled_ui(!self.update.downloading && !self.update.checking, |ui| {
                        if primary_button(ui, self.tr("settings_download_install")).clicked() {
                            if has_asset {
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
                    });
                    if secondary_button(ui, self.tr("settings_skip")).clicked() {
                        self.settings.skipped_update_version = info.version.clone();
                        self.settings.save();
                        self.update.prompt = false;
                        self.toast(self.trf("settings_skipped", &info.version), ToastKind::Info);
                    }
                });
            }
            ui.add_space(4.0);
            muted(ui, &self.trf("settings_installed_version", log::VERSION));
        });
        ui.add_space(10.0);

        // Tools.
        card(ui, |ui| {
            section_title(ui, self.tr("settings_tools"));
            ui.horizontal_wrapped(|ui| {
                if secondary_button(ui, self.tr("settings_quick_test")).on_hover_text(self.tr("settings_quick_test_desc")).clicked() {
                    self.start_test(None);
                }
                if secondary_button(ui, self.tr("settings_diagnostics")).on_hover_text(self.tr("settings_diagnostics_desc")).clicked() {
                    self.export_diagnostics();
                }
                if secondary_button(ui, self.tr("settings_open_data")).clicked() {
                    winmsg::open_path(&log::data_dir());
                }
                if secondary_button(ui, self.tr("settings_open_log")).clicked() {
                    winmsg::open_path(&log::log_path());
                }
                let state = gcc::load_state();
                if state.has_backup() && !self.gcc_blocked {
                    if secondary_button(ui, self.tr("settings_restore_gcc")).on_hover_text(self.tr("settings_restore_gcc_desc")).clicked() {
                        self.confirm = Some(ConfirmDialog {
                            title: self.tr("gcc_restore_title").to_string(),
                            text: self.tr("gcc_restore_text").to_string(),
                            yes: self.tr("gcc_restore_yes").to_string(),
                            no: self.tr("gcc_restore_no").to_string(),
                            danger: false,
                            action: ConfirmAction::GccRestore,
                        });
                    }
                }
                if danger_button(ui, self.tr("settings_reset")).clicked() {
                    self.confirm = Some(ConfirmDialog {
                        title: self.tr("settings_reset").to_string(),
                        text: self.tr("settings_reset_confirm").to_string(),
                        yes: self.tr("reset").to_string(),
                        no: self.tr("cancel").to_string(),
                        danger: true,
                        action: ConfirmAction::ResetSettings,
                    });
                }
            });
            if let Some(p) = &self.diag_path {
                ui.add_space(4.0);
                muted(ui, &self.trf("settings_diagnostics_done", p));
            }
        });
        ui.add_space(10.0);

        // Feature status.
        card(ui, |ui| {
            section_title(ui, self.tr("settings_features"));
            for f in Feature::ALL {
                let state = self.settings.feature_state(f);
                let (fg, bg) = match state {
                    FeatureState::Passed => (GREEN, GREEN_SOFT),
                    FeatureState::Failed => (RED, RED_SOFT),
                    FeatureState::Unknown => (YELLOW, YELLOW_SOFT),
                };
                ui.horizontal(|ui| {
                    ui.add_sized([320.0, 22.0], egui::Label::new(normal(self.tr(feature_name_key(f)), 13.0, TEXT)));
                    pill(ui, self.tr(feature_state_key(state)), fg, bg);
                });
            }
        });
        ui.add_space(10.0);

        // About.
        card(ui, |ui| {
            section_title(ui, self.tr("settings_about"));
            let about = self.tr("settings_about_text").replacen("{}", log::VERSION, 1);
            ui.label(normal(about, 13.0, TEXT));
            ui.add_space(4.0);
            muted(ui, &self.trf("settings_model", &format!("{} ({})", self.model.name, self.model.code)));
            muted(ui, &self.trf("settings_data_folder", &log::data_dir().to_string_lossy()));
            ui.add_space(4.0);
            if secondary_button(ui, self.tr("settings_about_links")).clicked() {
                update::open_releases_page();
            }
        });
    }
}
