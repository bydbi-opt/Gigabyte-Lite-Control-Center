//! Power page: Windows power mode, MUX switch and CPU power limits.

use egui::{self, Ui};

use crate::power;
use crate::ui_app::{App, ConfirmAction, ConfirmDialog, ToastKind};
use crate::ui_theme::*;
use crate::ui_widgets::*;

impl App {
    pub fn page_power(&mut self, ui: &mut Ui) {
        let snap = self.snapshot();

        // Windows power mode.
        card(ui, |ui| {
            section_title(ui, self.tr("power_mode_title"));
            ui.add_space(4.0);
            let avail = ui.available_width();
            let gap = 10.0;
            let w = ((avail - gap * 2.0) / 3.0).max(170.0);
            let current = self.settings.power_mode;
            let mut clicked: Option<i32> = None;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for mode in 0..=2 {
                    let selected = current == mode;
                    if option_card(ui, w, 104.0, selected, self.tr(power::name_key(mode)), self.tr(power::desc_key(mode)), None).clicked() {
                        clicked = Some(mode);
                    }
                }
            });
            if let Some(mode) = clicked {
                if mode != current {
                    self.set_power_mode(mode);
                }
            }
            ui.add_space(4.0);
            muted(ui, &self.trf("power_current_mode", self.tr(power::name_key(current))));
            muted(ui, self.tr("power_mode_hint"));
        });
        ui.add_space(10.0);

        // MUX switch.
        card(ui, |ui| {
            section_title(ui, self.tr("power_mux_title"));
            ui.add_space(4.0);
            let avail = ui.available_width();
            let gap = 10.0;
            let w = ((avail - gap) / 2.0).max(200.0);
            let discrete = snap.mux == 1;
            let mut clicked: Option<bool> = None;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                if option_card(ui, w, 84.0, !discrete, self.tr("mux_hybrid"), "", Some(self.tr("mux_hybrid_tag"))).clicked() {
                    clicked = Some(false);
                }
                if option_card(ui, w, 84.0, discrete, self.tr("mux_discrete"), "", Some(self.tr("mux_discrete_tag"))).clicked() {
                    clicked = Some(true);
                }
            });
            if let Some(want_discrete) = clicked {
                if want_discrete != discrete {
                    if !self.settings.passed(crate::settings::Feature::Mux) {
                        self.toast(self.tr("feature_untested"), ToastKind::Warn);
                    } else if self.control_blocked() {
                        self.toast(self.tr("gcc_banner"), ToastKind::Warn);
                    } else {
                        self.confirm = Some(ConfirmDialog {
                            title: self.tr("mux_confirm_title").to_string(),
                            text: self.tr("mux_confirm_text").to_string(),
                            yes: self.tr("continue").to_string(),
                            no: self.tr("cancel").to_string(),
                            danger: true,
                            action: ConfirmAction::MuxSwitch(want_discrete),
                        });
                    }
                }
            }
            ui.add_space(4.0);
            let current = if discrete { self.tr("mux_discrete") } else { self.tr("mux_hybrid") };
            muted(ui, &self.trf("mux_current", current));
            muted(ui, self.tr("mux_hint"));
        });
        ui.add_space(10.0);

        // CPU power limits.
        card(ui, |ui| {
            section_title(ui, self.tr("power_limits_title"));
            muted(ui, self.tr("power_limits_desc"));
            ui.add_space(6.0);
            let mut pl1 = self.settings.pl1_target;
            let mut pl2 = self.settings.pl2_target;
            if pl1 <= 0 {
                pl1 = 45;
            }
            if pl2 < pl1 {
                pl2 = pl1;
            }
            let mut changed = false;
            ui.horizontal(|ui| {
                ui.add_sized([190.0, 22.0], egui::Label::new(normal(self.tr("power_pl1"), 13.0, TEXT)));
                ui.spacing_mut().slider_width = 300.0;
                if ui.add(egui::Slider::new(&mut pl1, 5..=250).suffix(" W")).changed() {
                    changed = true;
                    if pl2 < pl1 {
                        pl2 = pl1;
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.add_sized([190.0, 22.0], egui::Label::new(normal(self.tr("power_pl2"), 13.0, TEXT)));
                ui.spacing_mut().slider_width = 300.0;
                if ui.add(egui::Slider::new(&mut pl2, 5..=300).suffix(" W")).changed() {
                    changed = true;
                    if pl2 < pl1 {
                        pl1 = pl2;
                    }
                }
            });
            if changed {
                self.settings.pl1_target = pl1;
                self.settings.pl2_target = pl2;
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if primary_button(ui, self.tr("power_limits_apply")).clicked() {
                    self.apply_cpu_limits(pl1, pl2);
                }
                if self.settings.pl1_target > 0 && self.settings.pl2_target > 0 {
                    let text = self
                        .tr("power_limits_current")
                        .replacen("{}", &self.settings.pl1_target.to_string(), 1)
                        .replacen("{}", &self.settings.pl2_target.to_string(), 1);
                    ui.label(normal(text, 12.5, MUTED));
                }
            });
        });
    }
}
