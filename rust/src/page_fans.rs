//! Fans page: classic GCC-like presets, custom EC curve, independent CPU/GPU
//! closed-loop curves and user curve presets.

use egui::{self, Color32, Id, Ui};

use crate::hardware::{self, FanPreset, IndependentFanStatus};
use crate::settings::{CurvePreset, Feature, Settings};
use crate::ui_app::{App, ToastKind};
use crate::ui_theme::*;
use crate::ui_widgets::*;

impl App {
    pub fn page_fans(&mut self, ui: &mut Ui) {
        // Fan control type selector.
        card(ui, |ui| {
            section_title(ui, self.tr("fan_control_type"));
            let avail = ui.available_width();
            let w = ((avail - 10.0) / 2.0).max(200.0);
            let classic = self.settings.fan_control_type == 0;
            let mut clicked: Option<i32> = None;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                if option_card(ui, w, 108.0, classic, self.tr("fan_type_classic"), self.tr("fan_type_classic_desc"), None).clicked() {
                    clicked = Some(0);
                }
                if option_card(ui, w, 108.0, !classic, self.tr("fan_type_independent"), self.tr("fan_type_independent_desc"), None).clicked() {
                    clicked = Some(1);
                }
            });
            if let Some(kind) = clicked {
                if kind != self.settings.fan_control_type {
                    self.set_fan_control_type(kind);
                }
            }
        });
        ui.add_space(10.0);

        if self.control_blocked() {
            card_fill(ui, RED_SOFT, Color32::from_rgb(110, 44, 54), |ui| {
                ui.label(normal(self.tr("fan_ec_locked"), 13.0, RED));
            });
            ui.add_space(10.0);
        } else if !self.settings.passed(Feature::Fans) {
            card_fill(ui, YELLOW_SOFT, Color32::from_rgb(120, 92, 34), |ui| {
                ui.label(normal(self.tr("feature_untested"), 13.0, YELLOW));
            });
            ui.add_space(10.0);
        }

        if self.settings.fan_control_type == 1 {
            self.fans_independent_ui(ui);
        } else {
            self.fans_classic_ui(ui);
        }
    }

    fn fans_classic_ui(&mut self, ui: &mut Ui) {
        // Cooling profile presets.
        card(ui, |ui| {
            section_title(ui, self.tr("cooling_profile"));
            muted(ui, self.tr("cooling_profile_hint"));
            ui.add_space(6.0);
            let avail = ui.available_width();
            let gap = 10.0;
            let w = ((avail - gap * 3.0) / 4.0).max(140.0);
            let presets = [FanPreset::Normal, FanPreset::Quiet, FanPreset::Gaming, FanPreset::Turbo];
            let current = self.settings.fan_mode;
            let mut clicked: Option<FanPreset> = None;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for p in presets {
                    let selected = current == p as i32;
                    if option_card(ui, w, 54.0, selected, self.tr(p.name_key()), "", None).clicked() {
                        clicked = Some(p);
                    }
                }
            });
            if let Some(p) = clicked {
                let fixed = self.settings.fan_fixed_percent;
                self.apply_classic_fan(p, fixed, None, None);
            }
        });
        ui.add_space(10.0);

        // Fixed speed / custom curve tabs.
        card(ui, |ui| {
            ui.horizontal(|ui| {
                if chip(ui, self.tr("fan_fixed"), !self.fans_ui.classic_curve_tab, 190.0).clicked() {
                    self.fans_ui.classic_curve_tab = false;
                }
                if chip(ui, self.tr("fan_curve"), self.fans_ui.classic_curve_tab, 190.0).clicked() {
                    self.fans_ui.classic_curve_tab = true;
                }
            });
            ui.add_space(8.0);

            if !self.fans_ui.classic_curve_tab {
                ui.label(normal(self.tr("fan_fixed_speed"), 13.5, TEXT));
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().slider_width = 320.0;
                    let resp = ui.add(egui::Slider::new(&mut self.settings.fan_fixed_percent, 25..=100).suffix(" %"));
                    if resp.changed() {
                        self.settings.save();
                    }
                    if primary_button(ui, self.tr("apply")).clicked() {
                        let pct = self.settings.fan_fixed_percent;
                        self.apply_classic_fan(FanPreset::Fixed, pct, None, None);
                    }
                });
                muted(ui, self.tr("fan_fixed_hint"));
            } else {
                ui.label(normal(self.tr("fan_curve_hint"), 12.5, MUTED));
                ui.add_space(4.0);
                let changed = curve_editor(
                    ui,
                    Id::new("classic_curve_editor"),
                    &mut self.fans_ui.curve_temps,
                    &mut self.fans_ui.curve_duties,
                    ACCENT,
                    250.0,
                );
                let _ = changed;
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if primary_button(ui, self.tr("fan_apply_curve")).clicked() {
                        let t = self.fans_ui.curve_temps.clone();
                        let d = self.fans_ui.curve_duties.clone();
                        let fixed = self.settings.fan_fixed_percent;
                        self.apply_classic_fan(FanPreset::Curve, fixed, Some(t), Some(d));
                    }
                    if secondary_button(ui, self.tr("fan_reset_curve")).clicked() {
                        let def = Settings::default();
                        self.fans_ui.curve_temps = def.curve_temps;
                        self.fans_ui.curve_duties = def.curve_duties;
                    }
                    if secondary_button(ui, self.tr("fan_read_ec")).clicked() {
                        if let Some(hw) = self.hardware.clone() {
                            match hw.read_curve() {
                                Ok((t, d)) => {
                                    self.fans_ui.curve_temps = t;
                                    self.fans_ui.curve_duties = d;
                                    self.toast(self.tr("toast_curve_read"), ToastKind::Success);
                                }
                                Err(e) => self.toast(self.trf("fan_apply_failed", &e), ToastKind::Error),
                            }
                        }
                    }
                });
            }
        });
    }

    /// One independent-curve card (CPU or GPU): title, live temperature/RPM
    /// line, 15-point curve editor and a reset button. Returns `(changed, reset)`.
    fn fans_curve_card(&mut self, ui: &mut Ui, cpu: bool, st: &IndependentFanStatus) -> (bool, bool) {
        let mut changed = false;
        let mut reset = false;
        let (title_key, cur_key, color) = if cpu {
            ("fan_cpu_curve", "cpu", ACCENT)
        } else {
            ("fan_gpu_curve", "gpu", BLUE)
        };
        let (temp, rpm) = if cpu {
            (st.cpu_temp.max(0), st.cpu_rpm.max(0))
        } else {
            (st.gpu_temp.max(0), st.gpu_rpm.max(0))
        };
        card(ui, |ui| {
            section_title(ui, self.tr(title_key));
            ui.label(normal(
                format!("{} {} °C · {} RPM", self.tr(cur_key), temp, rpm),
                12.5,
                MUTED,
            ));
            ui.add_space(4.0);
            if cpu {
                changed = curve_editor(
                    ui,
                    Id::new("ind_cpu_curve"),
                    &mut self.fans_ui.ind_cpu_temps,
                    &mut self.fans_ui.ind_cpu_duties,
                    color,
                    250.0,
                );
            } else {
                changed = curve_editor(
                    ui,
                    Id::new("ind_gpu_curve"),
                    &mut self.fans_ui.ind_gpu_temps,
                    &mut self.fans_ui.ind_gpu_duties,
                    color,
                    250.0,
                );
            }
            if secondary_button(ui, self.tr("fan_reset_curve")).clicked() {
                reset = true;
            }
        });
        (changed, reset)
    }

    fn fans_independent_ui(&mut self, ui: &mut Ui) {
        let st: IndependentFanStatus = self
            .hardware
            .as_ref()
            .map(|h| h.independent_state())
            .unwrap_or_default();
        let running = self.hardware.as_ref().map(|h| h.independent_running()).unwrap_or(false);

        // Live status card.
        card(ui, |ui| {
            let (title, color) = if self.control_blocked() || st.blocked {
                (self.tr("fan_ind_blocked"), RED)
            } else if st.active {
                (self.tr("fan_ind_active"), GREEN)
            } else if running {
                (self.tr("fan_ind_paused"), YELLOW)
            } else {
                (self.tr("fan_ind_off"), MUTED)
            };
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 18.0), egui::Sense::hover());
                paint_dot_glow(ui.painter(), rect.center(), 3.6, color);
                ui.label(strong(title, 15.0, color));
            });
            if st.active {
                let targets = self
                    .tr("fan_ind_targets")
                    .replacen("{}", &st.cpu_percent.to_string(), 1)
                    .replacen("{}", &st.gpu_percent.to_string(), 1);
                ui.label(normal(targets, 13.0, TEXT));
                // `cpu_actual_duty` / `gpu_actual_duty` are raw EC duty values
                // (about 57..229); convert them back to percent for display.
                ui.label(normal(
                    format!(
                        "CPU {} °C · PWM {}% · {} RPM    |    GPU {} °C · PWM {}% · {} RPM",
                        st.cpu_temp,
                        hardware::duty_to_percent(st.cpu_actual_duty),
                        st.cpu_rpm,
                        st.gpu_temp,
                        hardware::duty_to_percent(st.gpu_actual_duty),
                        st.gpu_rpm
                    ),
                    12.5,
                    MUTED,
                ));
                if st.extra_fans {
                    ui.label(normal(self.trf("fan_ind_extra", &st.extra_duty.to_string()), 12.5, MUTED));
                }
            } else if !st.error.is_empty() {
                ui.label(normal(&st.error, 12.5, RED));
            }
            muted(ui, self.tr("fan_ind_closed_loop"));
            muted(ui, self.tr("fan_ind_hint"));
        });
        ui.add_space(10.0);

        // CPU and GPU curve editors side by side on wide windows; at the
        // minimum window width the long localized titles need the full width,
        // so the two cards stack instead of colliding with each other.
        let mut reset_cpu = false;
        let mut reset_gpu = false;
        if ui.available_width() < 820.0 {
            let (_, r_cpu) = self.fans_curve_card(ui, true, &st);
            reset_cpu = r_cpu;
            ui.add_space(10.0);
            let (_, r_gpu) = self.fans_curve_card(ui, false, &st);
            reset_gpu = r_gpu;
        } else {
            let mut cpu_changed = false;
            let mut gpu_changed = false;
            ui.columns(2, |cols| {
                let (c, r) = self.fans_curve_card(&mut cols[0], true, &st);
                cpu_changed = c;
                reset_cpu = r;
                let (c, r) = self.fans_curve_card(&mut cols[1], false, &st);
                gpu_changed = c;
                reset_gpu = r;
            });
            let _ = (cpu_changed, gpu_changed);
        }
        if reset_cpu || reset_gpu {
            let def = Settings::default();
            if reset_cpu {
                self.fans_ui.ind_cpu_temps = def.independent_cpu_temps;
                self.fans_ui.ind_cpu_duties = def.independent_cpu_duties;
            }
            if reset_gpu {
                self.fans_ui.ind_gpu_temps = def.independent_gpu_temps;
                self.fans_ui.ind_gpu_duties = def.independent_gpu_duties;
            }
        }
        ui.add_space(10.0);

        ui.horizontal(|ui| {
            if primary_button(ui, self.tr("fan_apply_curves")).clicked() {
                let ct = self.fans_ui.ind_cpu_temps.clone();
                let cd = self.fans_ui.ind_cpu_duties.clone();
                let gt = self.fans_ui.ind_gpu_temps.clone();
                let gd = self.fans_ui.ind_gpu_duties.clone();
                self.apply_independent_curves(ct, cd, gt, gd);
            }
            if secondary_button(ui, self.tr("fan_reset_curves")).clicked() {
                let def = Settings::default();
                self.fans_ui.ind_cpu_temps = def.independent_cpu_temps;
                self.fans_ui.ind_cpu_duties = def.independent_cpu_duties;
                self.fans_ui.ind_gpu_temps = def.independent_gpu_temps;
                self.fans_ui.ind_gpu_duties = def.independent_gpu_duties;
            }
            if running && secondary_button(ui, self.tr("fan_ind_off")).clicked() {
                self.stop_independent();
            }
        });
        ui.add_space(10.0);

        // User curve presets.
        card(ui, |ui| {
            section_title(ui, self.tr("fan_presets_title"));
            muted(ui, self.tr("fan_preset_limit"));
            ui.add_space(4.0);
            let name_hint = self.tr("fan_preset_name");
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.fans_ui.preset_name)
                        .hint_text(name_hint)
                        .desired_width(240.0)
                        .char_limit(32),
                );
                if secondary_button(ui, self.tr("fan_preset_save")).clicked() {
                    let count = self.settings.custom_curve_presets.len();
                    if count >= crate::settings::MAX_CURVE_PRESETS {
                        self.toast(self.tr("fan_preset_limit"), ToastKind::Warn);
                    } else {
                        let name = self.fans_ui.preset_name.trim().to_string();
                        let name = if name.is_empty() { format!("Preset {}", count + 1) } else { name };
                        self.settings.custom_curve_presets.push(CurvePreset {
                            name: name.clone(),
                            cpu_temps: self.fans_ui.ind_cpu_temps.clone(),
                            cpu_duties: self.fans_ui.ind_cpu_duties.clone(),
                            gpu_temps: self.fans_ui.ind_gpu_temps.clone(),
                            gpu_duties: self.fans_ui.ind_gpu_duties.clone(),
                        });
                        self.settings.save();
                        self.fans_ui.preset_name.clear();
                        self.toast(self.trf("fan_preset_saved", &name), ToastKind::Success);
                    }
                }
            });
            ui.add_space(6.0);
            if self.settings.custom_curve_presets.is_empty() {
                muted(ui, self.tr("fan_preset_empty"));
            } else {
                let mut apply_idx: Option<usize> = None;
                let mut delete_idx: Option<usize> = None;
                for (i, p) in self.settings.custom_curve_presets.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.add_sized([280.0, 22.0], egui::Label::new(strong(p.name.clone(), 13.5, TEXT)));
                        ui.label(normal(
                            format!(
                                "CPU {}–{}% · GPU {}–{}%",
                                p.cpu_duties.first().copied().unwrap_or(0),
                                p.cpu_duties.last().copied().unwrap_or(0),
                                p.gpu_duties.first().copied().unwrap_or(0),
                                p.gpu_duties.last().copied().unwrap_or(0),
                            ),
                            12.0,
                            MUTED,
                        ));
                        if secondary_button(ui, self.tr("fan_preset_apply")).clicked() {
                            apply_idx = Some(i);
                        }
                        if danger_button(ui, self.tr("fan_preset_delete")).clicked() {
                            delete_idx = Some(i);
                        }
                    });
                }
                if let Some(i) = apply_idx {
                    if let Some(p) = self.settings.custom_curve_presets.get(i).cloned() {
                        self.fans_ui.ind_cpu_temps = p.cpu_temps.clone();
                        self.fans_ui.ind_cpu_duties = p.cpu_duties.clone();
                        self.fans_ui.ind_gpu_temps = p.gpu_temps.clone();
                        self.fans_ui.ind_gpu_duties = p.gpu_duties.clone();
                        self.apply_independent_curves(p.cpu_temps, p.cpu_duties, p.gpu_temps, p.gpu_duties);
                        self.toast(self.trf("fan_preset_applied", &p.name), ToastKind::Success);
                    }
                }
                if let Some(i) = delete_idx {
                    if i < self.settings.custom_curve_presets.len() {
                        self.settings.custom_curve_presets.remove(i);
                        self.settings.save();
                        self.toast(self.tr("fan_preset_deleted"), ToastKind::Info);
                    }
                }
            }
        });
        ui.add_space(6.0);
        muted(ui, self.tr("fan_curve_help"));
    }
}
