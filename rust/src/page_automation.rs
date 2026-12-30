//! Automation page (V1.1): power-source switching, application profile rules
//! and time schedules. All rules are opt-in; the engine runs in `ui_app.rs`.

use egui::{self, Align, Layout, Ui};

use crate::automation;
use crate::settings::{AppProfileRule, ScheduleRule, MAX_APP_RULES, MAX_SCHEDULE_RULES};
use crate::ui_app::App;
use crate::ui_theme::*;
use crate::ui_widgets::*;

const DAY_KEYS: [&str; 7] = ["day_mon", "day_tue", "day_wed", "day_thu", "day_fri", "day_sat", "day_sun"];

enum RowIcon {
    Up,
    Down,
    Remove,
}

fn profile_combo(
    ui: &mut Ui,
    id_salt: impl std::hash::Hash,
    current: &mut i32,
    profiles: &[(i32, String)],
    width: f32,
) -> bool {
    let selected = profiles
        .iter()
        .find(|(index, _)| index == current)
        .map(|(_, name)| name.as_str())
        .unwrap_or("—");
    let mut changed = false;
    egui::ComboBox::from_id_salt(id_salt)
        .selected_text(selected)
        .width(width)
        .show_ui(ui, |ui| {
            for (index, name) in profiles {
                if ui.selectable_value(current, *index, name).changed() {
                    changed = true;
                }
            }
        });
    changed
}

/// Compact 30x30 vector icon button (no font glyphs, so it renders in every
/// language). The caller controls whether it is enabled via `add_enabled_ui`.
fn row_icon_button(ui: &mut Ui, icon: RowIcon, tooltip: &str, danger: bool) -> bool {
    let size = egui::Vec2::new(30.0, 30.0);
    let enabled = ui.is_enabled();
    let sense = if enabled { egui::Sense::click() } else { egui::Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    let resp = if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tooltip)
    } else {
        resp
    };
    let hov = if enabled {
        ui.ctx().animate_bool_with_time(resp.id.with("hov"), resp.hovered(), 0.10)
    } else {
        0.0
    };
    let (fill, border, fg) = if !enabled {
        (alpha(SURFACE, 110), alpha(BORDER, 120), alpha(MUTED, 90))
    } else if danger {
        (
            mix(SURFACE, RED_SOFT, 0.25 + 0.75 * hov),
            mix(BORDER, RED, 0.2 + 0.8 * hov),
            mix(MUTED, RED, 0.25 + 0.75 * hov),
        )
    } else {
        (
            mix(SURFACE, SURFACE_HOVER, hov),
            mix(BORDER, BORDER_HI, 0.35 + 0.65 * hov),
            mix(MUTED, TEXT, 0.25 + 0.75 * hov),
        )
    };
    let painter = ui.painter();
    if enabled && hov > 0.02 {
        paint_glow_rect(painter, rect, 8, if danger { RED } else { BLUE }, 0.18 * hov);
    }
    painter.rect_filled(rect, egui::CornerRadius::same(8), fill);
    painter.rect_stroke(
        rect,
        egui::CornerRadius::same(8),
        egui::Stroke::new(1.0_f32, border),
        egui::StrokeKind::Inside,
    );
    let p = |x: f32, y: f32| egui::Pos2::new(rect.center().x + x, rect.center().y + y);
    let stroke = egui::Stroke::new(1.8_f32, fg);
    match icon {
        RowIcon::Up => {
            painter.line(vec![p(-4.4, 2.2), p(0.0, -3.4), p(4.4, 2.2)], stroke);
        }
        RowIcon::Down => {
            painter.line(vec![p(-4.4, -2.2), p(0.0, 3.4), p(4.4, -2.2)], stroke);
        }
        RowIcon::Remove => {
            painter.line_segment([p(-3.6, -3.6), p(3.6, 3.6)], stroke);
            painter.line_segment([p(3.6, -3.6), p(-3.6, 3.6)], stroke);
        }
    }
    resp.clicked()
}

fn drag_time_part(ui: &mut Ui, value: &mut i32, max: i32) -> bool {
    ui.add(
        egui::DragValue::new(value)
            .range(0..=max)
            .speed(0.25)
            .update_while_editing(false)
            .custom_formatter(|n, _| format!("{:02}", n.round() as i32)),
    )
    .changed()
}

impl App {
    pub fn page_automation(&mut self, ui: &mut Ui) {
        let profiles: Vec<(i32, String)> = self
            .profiles
            .iter()
            .map(|p| (p.index, self.tr(p.name_key).to_string()))
            .collect();
        let snap = self.snapshot();
        let hw_ok = snap.hardware_ok;
        let ac_online = snap.ac_online;

        // Status + master switch.
        card(ui, |ui| {
            if let Some(active) = self.automation.active.clone() {
                let name = profiles
                    .iter()
                    .find(|(index, _)| *index == active.profile)
                    .map(|(_, name)| name.as_str())
                    .unwrap_or("");
                let text = self
                    .tr("automation_active")
                    .replacen("{}", name, 1)
                    .replacen("{}", &active.source_label, 1);
                ui.horizontal(|ui| {
                    pill(ui, &text, ACCENT_AMBER, ACCENT_SOFT);
                });
                ui.add_space(4.0);
            } else {
                muted(ui, self.tr("automation_active_none"));
                ui.add_space(2.0);
            }
            if toggle_row(
                ui,
                self.tr("automation_master"),
                self.tr("automation_master_desc"),
                &mut self.settings.automation_enabled,
            ) {
                self.settings.save();
            }
            ui.add_space(2.0);
            muted(ui, self.tr("automation_priority_hint"));
        });
        ui.add_space(10.0);

        // Power source switching.
        card(ui, |ui| {
            section_title(ui, self.tr("automation_power_title"));
            if toggle_row(
                ui,
                self.tr("automation_power_enable"),
                self.tr("automation_power_desc"),
                &mut self.settings.auto_ac_enabled,
            ) {
                self.settings.save();
            }
            ui.add_space(4.0);
            if hw_ok {
                let source = if ac_online {
                    self.tr("automation_source_ac")
                } else {
                    self.tr("automation_source_battery")
                };
                muted(ui, &self.trf("automation_power_current", source));
                ui.add_space(4.0);
            }
            let mut ac_profile = self.settings.auto_ac_profile;
            let mut battery_profile = self.settings.auto_battery_profile;
            let mut changed = false;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.add_sized(
                    [200.0, 24.0],
                    egui::Label::new(normal(self.tr("automation_power_ac"), 13.0, TEXT)),
                );
                if profile_combo(ui, "auto_ac_profile", &mut ac_profile, &profiles, 190.0) {
                    changed = true;
                }
            });
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.add_sized(
                    [200.0, 24.0],
                    egui::Label::new(normal(self.tr("automation_power_battery"), 13.0, TEXT)),
                );
                if profile_combo(ui, "auto_battery_profile", &mut battery_profile, &profiles, 190.0) {
                    changed = true;
                }
            });
            if changed {
                self.settings.auto_ac_profile = ac_profile;
                self.settings.auto_battery_profile = battery_profile;
                self.settings.save();
            }
        });
        ui.add_space(10.0);

        self.automation_apps_card(ui, &profiles);
        ui.add_space(10.0);
        self.automation_schedules_card(ui, &profiles);
    }

    fn automation_apps_card(&mut self, ui: &mut Ui, profiles: &[(i32, String)]) {
        let tr_title = self.tr("automation_apps_title");
        let tr_hint = self.tr("automation_apps_hint");
        let tr_empty = self.tr("automation_apps_empty");
        let tr_limit = self.tr("automation_apps_limit");
        let tr_exe = self.tr("automation_apps_exe");
        let tr_exe_hint = self.tr("automation_apps_exe_hint");
        let tr_profile = self.tr("automation_profile");
        let tr_add = self.tr("automation_apps_add");
        let tr_running = self.tr("automation_apps_running");
        let tr_up = self.tr("automation_move_up");
        let tr_down = self.tr("automation_move_down");
        let tr_delete = self.tr("automation_delete");

        let mut rules = self.settings.app_profile_rules.clone();
        let mut changed = false;
        let mut exe_input = std::mem::take(&mut self.automation.exe_input);
        let mut new_profile = self.automation.new_app_profile.clamp(1, 4);
        let mut input_error = self.automation.app_input_error;
        let mut show_running = self.automation.show_running;
        let mut refresh_running = false;
        let mut remove_idx: Option<usize> = None;
        let mut move_up: Option<usize> = None;
        let mut move_down: Option<usize> = None;
        let mut add_clicked = false;

        card(ui, |ui| {
            section_title(ui, tr_title);
            muted(ui, tr_hint);
            ui.add_space(8.0);
            if rules.is_empty() {
                muted(ui, tr_empty);
            }
            let rule_count = rules.len();
            let row_w = ui.available_width();
            let gap = 6.0;
            let toggle_w = 44.0;
            let combo_w = 160.0;
            let icon_w = 30.0;
            let exe_w = (row_w - toggle_w - combo_w - icon_w * 3.0 - gap * 5.0).max(110.0);
            for (i, rule) in rules.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    if toggle(ui, &mut rule.enabled) {
                        changed = true;
                    }
                    ui.allocate_ui_with_layout(
                        egui::Vec2::new(exe_w, 30.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            let color = if rule.enabled { TEXT } else { MUTED };
                            ui.add(egui::Label::new(normal(rule.exe.clone(), 13.0, color)).truncate());
                        },
                    );
                    if profile_combo(ui, ("app_profile", i), &mut rule.profile, profiles, combo_w) {
                        changed = true;
                    }
                    ui.add_enabled_ui(i > 0, |ui| {
                        if row_icon_button(ui, RowIcon::Up, tr_up, false) {
                            move_up = Some(i);
                        }
                    });
                    ui.add_enabled_ui(i + 1 < rule_count, |ui| {
                        if row_icon_button(ui, RowIcon::Down, tr_down, false) {
                            move_down = Some(i);
                        }
                    });
                    if row_icon_button(ui, RowIcon::Remove, tr_delete, true) {
                        remove_idx = Some(i);
                    }
                });
                ui.add_space(4.0);
            }

            ui.add_space(4.0);
            divider(ui);
            ui.add_space(6.0);

            // Add a rule by executable name.
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let edit = ui.add(
                    egui::TextEdit::singleline(&mut exe_input)
                        .hint_text(tr_exe_hint)
                        .desired_width(260.0),
                );
                if edit.changed() {
                    input_error = None;
                }
                if edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    add_clicked = true;
                }
                ui.add_sized(
                    [70.0, 22.0],
                    egui::Label::new(normal(tr_profile, 12.5, MUTED)),
                );
                profile_combo(ui, "new_app_profile", &mut new_profile, profiles, 140.0);
                ui.add_enabled_ui(rules.len() < MAX_APP_RULES, |ui| {
                    if primary_button(ui, tr_add).clicked() {
                        add_clicked = true;
                    }
                });
            });
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.label(normal(tr_exe, 12.0, MUTED));
                if let Some(key) = input_error {
                    ui.label(normal(self.tr(key), 12.5, RED));
                }
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if secondary_button(ui, tr_running).clicked() {
                    show_running = !show_running;
                    if show_running {
                        // Freeze a fresh snapshot for this open: the open list
                        // must not change or reset its scroll position while
                        // the user browses it.
                        self.automation.refresh_picker_processes();
                        refresh_running = true;
                    }
                }
            });
            if show_running {
                ui.add_space(6.0);
                let mut picked: Option<String> = None;
                egui::Frame::new()
                    .fill(SURFACE)
                    .corner_radius(egui::CornerRadius::same(10))
                    .stroke(egui::Stroke::new(1.0_f32, BORDER))
                    .inner_margin(egui::Margin::same(8))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        let list_w = ui.available_width();
                        let mut list_area = egui::ScrollArea::vertical()
                            .id_salt("automation_running_list")
                            .max_height(180.0)
                            .auto_shrink([false, true]);
                        if refresh_running {
                            // Start each newly opened picker at the top.
                            list_area = list_area.vertical_scroll_offset(0.0);
                        }
                        list_area.show(ui, |ui| {
                            if self.automation.picker_names.is_empty() {
                                muted(ui, tr_running);
                            }
                            let typed = automation::normalize_exe(&exe_input);
                            for name in &self.automation.picker_names {
                                let selected = !typed.is_empty() && typed.eq_ignore_ascii_case(name);
                                if list_row(ui, list_w, selected, name, None).clicked() {
                                    picked = Some(name.clone());
                                }
                            }
                        });
                    });
                if let Some(name) = picked {
                    exe_input = name;
                    show_running = false;
                    input_error = None;
                }
            }
            ui.add_space(2.0);
            muted(ui, tr_limit);
        });

        // Apply list actions after the UI closure released the cloned rules.
        if let Some(i) = remove_idx {
            if i < rules.len() {
                rules.remove(i);
                changed = true;
            }
        }
        if let Some(i) = move_up {
            if i > 0 && i < rules.len() {
                rules.swap(i - 1, i);
                changed = true;
            }
        }
        if let Some(i) = move_down {
            if i + 1 < rules.len() {
                rules.swap(i, i + 1);
                changed = true;
            }
        }
        if add_clicked {
            let norm = automation::normalize_exe(&exe_input);
            if norm.is_empty() {
                input_error = Some("automation_apps_invalid");
            } else if rules.len() >= MAX_APP_RULES {
                input_error = Some("automation_apps_limit");
            } else if rules
                .iter()
                .any(|r| automation::normalize_exe(&r.exe).eq_ignore_ascii_case(&norm))
            {
                input_error = Some("automation_apps_duplicate");
            } else {
                rules.push(AppProfileRule { enabled: true, exe: norm, profile: new_profile });
                exe_input.clear();
                input_error = None;
                changed = true;
            }
            show_running = false;
        }
        self.automation.exe_input = exe_input;
        self.automation.new_app_profile = new_profile;
        self.automation.app_input_error = input_error;
        self.automation.show_running = show_running;
        if changed {
            self.settings.app_profile_rules = rules;
            self.settings.save();
        }
    }

    fn automation_schedules_card(&mut self, ui: &mut Ui, profiles: &[(i32, String)]) {
        let day_names: Vec<&'static str> = DAY_KEYS.iter().map(|k| self.tr(k)).collect();
        let tr_title = self.tr("automation_schedules_title");
        let tr_hint = self.tr("automation_schedules_hint");
        let tr_empty = self.tr("automation_schedules_empty");
        let tr_add = self.tr("automation_schedules_add");
        let tr_limit = self.tr("automation_schedules_limit");
        let tr_profile = self.tr("automation_profile");
        let tr_delete = self.tr("automation_delete");

        let mut rules = self.settings.schedule_rules.clone();
        let mut changed = false;
        let mut remove_idx: Option<usize> = None;
        let mut add_clicked = false;

        card(ui, |ui| {
            section_title(ui, tr_title);
            muted(ui, tr_hint);
            ui.add_space(8.0);
            if rules.is_empty() {
                muted(ui, tr_empty);
                ui.add_space(4.0);
            }
            for (i, rule) in rules.iter_mut().enumerate() {
                let mut row_changed = false;
                let mut remove_here = false;
                egui::Frame::new()
                    .fill(SURFACE)
                    .corner_radius(egui::CornerRadius::same(11))
                    .stroke(egui::Stroke::new(1.0_f32, BORDER))
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            if toggle(ui, &mut rule.enabled) {
                                row_changed = true;
                            }
                            ui.add_space(3.0);
                            let remaining = ui.available_width();
                            let chip_w = ((remaining - 30.0 - 6.0 * 4.0 - 6.0) / 7.0).clamp(34.0, 58.0);
                            for (d, name) in day_names.iter().enumerate() {
                                let selected = (rule.days_mask & (1 << d)) != 0;
                                if chip(ui, name, selected, chip_w).clicked() {
                                    rule.days_mask ^= 1 << d;
                                    row_changed = true;
                                }
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if row_icon_button(ui, RowIcon::Remove, tr_delete, true) {
                                    remove_here = true;
                                }
                            });
                        });
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            let mut sh = rule.start_min / 60;
                            let mut sm = rule.start_min % 60;
                            let mut eh = rule.end_min / 60;
                            let mut em = rule.end_min % 60;
                            let mut time_changed = false;
                            time_changed |= drag_time_part(ui, &mut sh, 23);
                            ui.label(normal(":", 14.0, MUTED));
                            time_changed |= drag_time_part(ui, &mut sm, 59);
                            ui.add_space(3.0);
                            ui.label(normal("→", 14.0, MUTED));
                            ui.add_space(3.0);
                            time_changed |= drag_time_part(ui, &mut eh, 23);
                            ui.label(normal(":", 14.0, MUTED));
                            time_changed |= drag_time_part(ui, &mut em, 59);
                            ui.add_space(12.0);
                            ui.label(normal(tr_profile, 12.5, MUTED));
                            if profile_combo(ui, ("sched_profile", i), &mut rule.profile, profiles, 150.0) {
                                row_changed = true;
                            }
                            if time_changed {
                                rule.start_min = (sh.clamp(0, 23) * 60 + sm.clamp(0, 59)).clamp(0, 1439);
                                rule.end_min = (eh.clamp(0, 23) * 60 + em.clamp(0, 59)).clamp(0, 1439);
                                row_changed = true;
                            }
                        });
                    });
                if row_changed {
                    changed = true;
                }
                if remove_here {
                    remove_idx = Some(i);
                }
                ui.add_space(6.0);
            }
            ui.add_space(2.0);
            ui.add_enabled_ui(rules.len() < MAX_SCHEDULE_RULES, |ui| {
                if primary_button(ui, tr_add).clicked() {
                    add_clicked = true;
                }
            });
            ui.add_space(2.0);
            muted(ui, tr_limit);
        });

        if let Some(i) = remove_idx {
            if i < rules.len() {
                rules.remove(i);
                changed = true;
            }
        }
        if add_clicked && rules.len() < MAX_SCHEDULE_RULES {
            rules.push(ScheduleRule::default());
            changed = true;
        }
        if changed {
            self.settings.schedule_rules = rules;
            self.settings.save();
        }
    }
}
