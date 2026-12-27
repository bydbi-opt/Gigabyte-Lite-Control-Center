//! Battery page: charge limit selection and battery status.

use egui::Ui;

use crate::settings::Feature;
use crate::ui_app::App;
use crate::ui_theme::*;
use crate::ui_widgets::*;

impl App {
    pub fn page_battery(&mut self, ui: &mut Ui) {
        let snap = self.snapshot();

        card(ui, |ui| {
            let avail = ui.available_width();
            let gap = 10.0;
            let w = ((avail - gap * 2.0) / 3.0).max(170.0);
            let current = self.settings.charge_limit;
            let mut clicked: Option<i32> = None;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (limit, title_key, desc_key) in [
                    (60, "battery_60", "battery_60_desc"),
                    (80, "battery_80", "battery_80_desc"),
                    (100, "battery_100", "battery_100_desc"),
                ] {
                    let selected = current == limit;
                    if option_card(ui, w, 96.0, selected, self.tr(title_key), self.tr(desc_key), None).clicked() {
                        clicked = Some(limit);
                    }
                }
            });
            if let Some(limit) = clicked {
                if limit != current {
                    if !self.settings.passed(Feature::Battery) {
                        self.toast(self.tr("feature_untested"), crate::ui_app::ToastKind::Warn);
                    } else {
                        self.set_charge_limit(limit);
                    }
                }
            }
            ui.add_space(6.0);
            muted(ui, self.tr("battery_hint"));
        });
        ui.add_space(10.0);

        card(ui, |ui| {
            section_title(ui, self.tr("battery_status"));
            if snap.battery_percent <= 0 && snap.battery_health <= 0 && snap.battery_cycles <= 0 {
                muted(ui, self.tr("battery_no_data"));
                return;
            }
            let avail = ui.available_width();
            let gap = 10.0;
            let w = ((avail - gap * 3.0) / 4.0).max(140.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                // The EC reports battery health as a status code, not a
                // percentage: 0 = unavailable, 1 = good, other values are
                // passed through (same semantics as the original application).
                let (health_value, health_unit, health_color) = match snap.battery_health {
                    0 => ("—".to_string(), "", MUTED),
                    1 => (self.tr("battery_health_good").to_string(), "", GREEN),
                    n => (n.to_string(), "%", GREEN),
                };
                metric_card(ui, w, self.tr("battery_charge_now"), &format!("{}", snap.battery_percent.max(0)), "%", GREEN);
                metric_card(ui, w, self.tr("battery_health"), &health_value, health_unit, health_color);
                metric_card(ui, w, self.tr("battery_cycles"), &format!("{}", snap.battery_cycles.max(0)), "", TEXT);
                metric_card(
                    ui,
                    w,
                    self.tr("status"),
                    if snap.ac_online { self.tr("battery_ac_power") } else { self.tr("battery_on_battery") },
                    "",
                    if snap.ac_online { GREEN } else { YELLOW },
                );
            });
        });
    }
}
