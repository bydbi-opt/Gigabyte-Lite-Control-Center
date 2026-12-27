//! Telemetry page: live history charts, session statistics, CSV export and
//! thermal alert settings.

use egui::{self, Align, Color32, Layout, Ui, Vec2};

use crate::telemetry::{SeriesStats, ALERT_HYSTERESIS};
use crate::ui_app::{App, ToastKind};
use crate::ui_theme::*;
use crate::ui_widgets::*;

fn stat_card(
    ui: &mut Ui,
    width: f32,
    label: &str,
    s: &SeriesStats,
    unit: &str,
    accent: Color32,
    t_min: &str,
    t_avg: &str,
    t_max: &str,
) {
    ui.allocate_ui_with_layout(Vec2::new(width, 112.0), Layout::top_down(Align::Min), |ui| {
        ui.set_min_width(width);
        ui.set_max_width(width);
        card(ui, |ui| {
            ui.label(normal(label, 12.0, MUTED));
            ui.horizontal(|ui| {
                let now = if s.count > 0 { s.now.to_string() } else { "—".to_string() };
                ui.label(strong(now, 24.0, accent));
                ui.label(normal(unit, 12.0, MUTED));
            });
            let stats = if s.count > 0 {
                format!("{} {} · {} {:.0} · {} {}", t_min, s.min, t_avg, s.avg, t_max, s.max)
            } else {
                format!("{} — · {} — · {} —", t_min, t_avg, t_max)
            };
            ui.label(normal(stats, 11.5, MUTED));
        });
    });
}

impl App {
    pub fn page_telemetry(&mut self, ui: &mut Ui) {
        let stats = self.telemetry.stats();
        let tr_min = self.tr("stat_min");
        let tr_avg = self.tr("stat_avg");
        let tr_max = self.tr("stat_max");

        // Session statistics (2x2 on narrow windows, one row otherwise).
        let avail = ui.available_width();
        let gap = 10.0;
        let cols = if avail < 780.0 { 2 } else { 4 };
        let w = ((avail - gap * (cols as f32 - 1.0)) / cols as f32).max(150.0);
        let stat_rows: Vec<Vec<usize>> = (0..4usize).collect::<Vec<_>>().chunks(cols).map(|c| c.to_vec()).collect();
        for (row_idx, row) in stat_rows.iter().enumerate() {
            if row_idx > 0 {
                ui.add_space(10.0);
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for &idx in row {
                    match idx {
                        0 => stat_card(
                            ui,
                            w,
                            self.tr("cpu_temperature"),
                            &stats.cpu_temp,
                            "°C",
                            temp_color(stats.cpu_temp.now),
                            tr_min,
                            tr_avg,
                            tr_max,
                        ),
                        1 => stat_card(
                            ui,
                            w,
                            self.tr("gpu_temperature"),
                            &stats.gpu_temp,
                            "°C",
                            temp_color(stats.gpu_temp.now),
                            tr_min,
                            tr_avg,
                            tr_max,
                        ),
                        2 => stat_card(ui, w, self.tr("cpu_fan"), &stats.cpu_rpm, "RPM", BLUE, tr_min, tr_avg, tr_max),
                        _ => stat_card(ui, w, self.tr("gpu_fan"), &stats.gpu_rpm, "RPM", BLUE, tr_min, tr_avg, tr_max),
                    }
                }
            });
        }
        ui.add_space(8.0);

        // Session info + actions.
        let uptime = if self.telemetry.started_ms > 0 {
            let now = crate::hardware::now_ms();
            now.saturating_sub(self.telemetry.started_ms) / 1000
        } else {
            0
        };
        ui.horizontal(|ui| {
            ui.label(normal(self.trf("telemetry_samples", &stats.samples.to_string()), 12.5, MUTED));
            ui.label(normal("·", 12.5, MUTED));
            ui.label(normal(self.trf("telemetry_uptime", &crate::ui_app::format_duration(uptime)), 12.5, MUTED));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if secondary_button(ui, self.tr("clear_history")).clicked() {
                    self.telemetry.clear();
                    self.toast(self.tr("toast_cleared"), ToastKind::Info);
                }
                if primary_button(ui, self.tr("export_csv")).clicked() {
                    match self.telemetry.export_csv() {
                        Ok(path) => {
                            let p = path.to_string_lossy().to_string();
                            self.toast(self.trf("csv_exported", &p), ToastKind::Success);
                        }
                        Err(e) => self.toast(self.trf("csv_failed", &e), ToastKind::Error),
                    }
                }
            });
        });
        ui.add_space(8.0);

        // Build chart series from the in-memory history.
        let base = self.telemetry.started_ms;
        let mut temp_cpu: Vec<(f32, f32)> = Vec::new();
        let mut temp_gpu: Vec<(f32, f32)> = Vec::new();
        let mut rpm_cpu: Vec<(f32, f32)> = Vec::new();
        let mut rpm_gpu: Vec<(f32, f32)> = Vec::new();
        let mut duty_cpu: Vec<(f32, f32)> = Vec::new();
        let mut duty_gpu: Vec<(f32, f32)> = Vec::new();
        let mut max_rpm = 2000.0f32;
        for s in self.telemetry.samples() {
            let x = if base > 0 && s.time_ms >= base { (s.time_ms - base) as f32 / 1000.0 } else { 0.0 };
            if s.cpu_temp > 0 {
                temp_cpu.push((x, s.cpu_temp as f32));
            }
            if s.gpu_temp > 0 {
                temp_gpu.push((x, s.gpu_temp as f32));
            }
            if s.cpu_rpm > 0 {
                rpm_cpu.push((x, s.cpu_rpm as f32));
                max_rpm = max_rpm.max(s.cpu_rpm as f32);
            }
            if s.gpu_rpm > 0 {
                rpm_gpu.push((x, s.gpu_rpm as f32));
                max_rpm = max_rpm.max(s.gpu_rpm as f32);
            }
            if s.cpu_duty >= 0 {
                duty_cpu.push((x, s.cpu_duty as f32));
            }
            if s.gpu_duty >= 0 {
                duty_gpu.push((x, s.gpu_duty as f32));
            }
        }
        let rpm_max = ((max_rpm / 500.0).ceil() * 500.0).max(2000.0);

        let cpu_label = self.tr("cpu");
        let gpu_label = self.tr("gpu");

        section_title(ui, self.tr("chart_temperatures"));
        line_chart(
            ui,
            210.0,
            20.0,
            105.0,
            "°C",
            &[
                (cpu_label, ACCENT, temp_cpu),
                (gpu_label, BLUE, temp_gpu),
            ],
        );
        ui.add_space(10.0);

        section_title(ui, self.tr("chart_fans"));
        line_chart(
            ui,
            210.0,
            0.0,
            rpm_max,
            "RPM",
            &[
                (cpu_label, ACCENT, rpm_cpu),
                (gpu_label, BLUE, rpm_gpu),
            ],
        );
        ui.add_space(10.0);

        section_title(ui, self.tr("chart_duty"));
        line_chart(
            ui,
            190.0,
            0.0,
            100.0,
            "%",
            &[
                (cpu_label, ACCENT, duty_cpu),
                (gpu_label, BLUE, duty_gpu),
            ],
        );
        ui.add_space(14.0);

        // Thermal alert settings.
        card(ui, |ui| {
            ui.horizontal(|ui| {
                section_title(ui, self.tr("alert_title"));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let (text, fg, bg) = if self.telemetry.alert.override_active {
                        (self.tr("alert_state_override"), YELLOW, YELLOW_SOFT)
                    } else if self.telemetry.alert.active {
                        (self.tr("alert_state_active"), RED, RED_SOFT)
                    } else {
                        (self.tr("alert_state_ok"), GREEN, GREEN_SOFT)
                    };
                    pill(ui, text, fg, bg);
                });
            });

            if toggle_row(ui, self.tr("alert_enabled"), "", &mut self.settings.thermal_alert_enabled) {
                self.settings.save();
            }
            ui.add_enabled_ui(self.settings.thermal_alert_enabled, |ui| {
                ui.horizontal(|ui| {
                    ui.add_sized([260.0, 22.0], egui::Label::new(normal(self.tr("alert_threshold"), 13.0, TEXT)));
                    ui.spacing_mut().slider_width = 240.0;
                    let resp = ui.add(egui::Slider::new(&mut self.settings.thermal_alert_temp, 60..=105).suffix(" °C"));
                    if resp.changed() {
                        self.settings.save();
                    }
                });
                if toggle_row(ui, self.tr("alert_override"), self.tr("alert_override_desc"), &mut self.settings.emergency_fan_override) {
                    self.settings.save();
                }
            });
            muted(ui, self.tr("alert_hint"));
            if self.settings.thermal_alert_enabled {
                muted(
                    ui,
                    &format!("{}: {} °C → {} °C", self.tr("alert_title"), self.settings.thermal_alert_temp, self.settings.thermal_alert_temp - ALERT_HYSTERESIS),
                );
            }
        });
    }
}
