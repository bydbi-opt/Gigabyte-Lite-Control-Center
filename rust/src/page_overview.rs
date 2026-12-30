//! Overview page: live temperatures, fans and ready-made performance profiles.

use egui::{Color32, Ui};

use crate::hardware::FanPreset;
use crate::power;
use crate::ui_app::App;
use crate::ui_theme::*;
use crate::ui_widgets::*;

impl App {
    pub fn page_overview(&mut self, ui: &mut Ui) {
        let snap = self.snapshot();

        // Thermal alert banners.
        if self.telemetry.alert.override_active {
            card_fill(ui, YELLOW_SOFT, Color32::from_rgb(120, 92, 34), |ui| {
                ui.label(strong(self.tr("alert_override_banner"), 13.5, YELLOW));
            });
            ui.add_space(10.0);
        } else if self.telemetry.alert.active {
            card_fill(ui, RED_SOFT, Color32::from_rgb(110, 44, 54), |ui| {
                let text = self
                    .tr("alert_active_banner")
                    .replacen("{}", &self.last_alert_temp.max(snap.cpu_temp).to_string(), 1)
                    .replacen("{}", &self.settings.thermal_alert_temp.to_string(), 1);
                ui.label(strong(text, 13.5, RED));
            });
            ui.add_space(10.0);
        }

        // Live metric cards. On narrow windows (down to the 1000 px minimum)
        // the four cards wrap into a roomy 2x2 grid instead of being squeezed.
        let fan_count = self.model.fan_count.clamp(2, 4);
        let count = 4 + (fan_count - 2) as usize;
        let avail = ui.available_width();
        let gap = 10.0;
        let cols = if avail < 780.0 { 2 } else { count };
        let card_w = ((avail - gap * (cols as f32 - 1.0)) / cols as f32).max(120.0);
        let metric_rows: Vec<Vec<usize>> = (0..count).collect::<Vec<_>>().chunks(cols).map(|c| c.to_vec()).collect();
        for (row_idx, row) in metric_rows.iter().enumerate() {
            if row_idx > 0 {
                ui.add_space(10.0);
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for &idx in row {
                    match idx {
                        0 => {
                            let cpu_frac = (snap.cpu_temp.max(0) as f32 / 100.0).clamp(0.0, 1.0);
                            gauge_metric_card(
                                ui,
                                card_w,
                                self.tr("cpu_temperature"),
                                &fmt_temp(snap.cpu_temp),
                                "°C",
                                temp_color(snap.cpu_temp),
                                cpu_frac,
                            );
                        }
                        1 => {
                            let gpu_frac = (snap.gpu_temp.max(0) as f32 / 100.0).clamp(0.0, 1.0);
                            gauge_metric_card(
                                ui,
                                card_w,
                                self.tr("gpu_temperature"),
                                &fmt_temp(snap.gpu_temp),
                                "°C",
                                temp_color(snap.gpu_temp),
                                gpu_frac,
                            );
                        }
                        2 => {
                            metric_card(ui, card_w, self.tr("cpu_fan"), &snap.cpu_fan_rpm().max(0).to_string(), "RPM", BLUE);
                        }
                        3 => {
                            metric_card(ui, card_w, self.tr("gpu_fan"), &snap.gpu_fan_rpm().max(0).to_string(), "RPM", BLUE);
                        }
                        4 => {
                            metric_card(ui, card_w, self.tr("fan_3"), &snap.fan3_rpm().max(0).to_string(), "RPM", MUTED);
                        }
                        _ => {
                            metric_card(ui, card_w, self.tr("fan_4"), &snap.fan4_rpm().max(0).to_string(), "RPM", MUTED);
                        }
                    }
                }
            });
        }
        ui.add_space(14.0);

        // Performance profiles.
        section_title(ui, self.tr("profiles_title"));
        let independent = self.settings.fan_control_type == 1;
        muted(
            ui,
            if independent { self.tr("profiles_subtitle_independent") } else { self.tr("profiles_subtitle") },
        );
        ui.add_space(6.0);

        let profiles = self.profiles.clone();
        let avail = ui.available_width();
        let gap = 10.0;
        let cols = if avail < 800.0 { 2 } else { 4 };
        let w = ((avail - gap * (cols as f32 - 1.0)) / cols as f32).max(150.0);
        let mut clicked: Option<i32> = None;
        for (row_idx, chunk) in profiles.chunks(cols).enumerate() {
            if row_idx > 0 {
                ui.add_space(10.0);
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for p in chunk {
                    let selected = self.settings.active_profile == p.index;
                    let tag = format!("PL1 {} W · PL2 {} W", p.limit.pl1, p.limit.pl2);
                    let title = self.tr(p.name_key);
                    let desc = self.tr(p.desc_key);
                    if option_card(ui, w, 136.0, selected, title, desc, Some(&tag)).clicked() {
                        clicked = Some(p.index);
                    }
                }
            });
        }
        if let Some(index) = clicked {
            self.apply_profile(index);
        }
        ui.add_space(12.0);

        // Current state summary.
        card(ui, |ui| {
            let active = self.settings.active_profile;
            let text = if active >= 1 {
                let name = self
                    .profiles
                    .iter()
                    .find(|p| p.index == active)
                    .map(|p| self.tr(p.name_key))
                    .unwrap_or("");
                self.trf("active_profile", name)
            } else if independent {
                self.tr("no_profile_independent").to_string()
            } else {
                self.tr("no_profile").to_string()
            };
            ui.label(normal(text, 13.5, TEXT));
            ui.add_space(4.0);
            let fans = if independent {
                self.tr("fans_independent").to_string()
            } else {
                self.trf("fans_classic", self.tr(FanPreset::from_i32(self.settings.fan_mode).name_key()))
            };
            ui.label(normal(fans, 12.5, MUTED));
            ui.label(normal(self.trf("power_prefix", self.tr(power::name_key(self.settings.power_mode))), 12.5, MUTED));
        });

        // Quick status pills.
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if self.control_blocked() {
                pill(ui, self.tr("control_locked"), RED, RED_SOFT);
            } else {
                pill(ui, self.tr("connected"), GREEN, GREEN_SOFT);
            }
            if self.settings.thermal_alert_enabled {
                let (text, fg, bg) = if self.telemetry.alert.override_active {
                    (self.tr("alert_state_override"), YELLOW, YELLOW_SOFT)
                } else if self.telemetry.alert.active {
                    (self.tr("alert_state_active"), RED, RED_SOFT)
                } else {
                    (self.tr("alert_state_ok"), GREEN, GREEN_SOFT)
                };
                pill(ui, text, fg, bg);
            }
            if self.settings.charge_limit < 100 {
                pill(ui, &format!("{}%", self.settings.charge_limit), BLUE, Color32::from_rgb(22, 38, 64));
            }
        });
        // Active automation rule indicator (V1.1).
        if let Some(active) = self.automation.active.clone() {
            let name = self
                .profiles
                .iter()
                .find(|p| p.index == active.profile)
                .map(|p| self.tr(p.name_key))
                .unwrap_or("");
            let text = self
                .tr("automation_active")
                .replacen("{}", name, 1)
                .replacen("{}", &active.source_label, 1);
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                pill(ui, &text, ACCENT_AMBER, ACCENT_SOFT);
            });
        }
    }
}
