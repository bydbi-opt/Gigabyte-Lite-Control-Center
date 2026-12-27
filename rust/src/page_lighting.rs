//! Lighting page: keyboard RGB (effects, colors, three-zone custom colors)
//! and the under-screen light bar / AORUS projection light.

use egui::{self, Align, Layout, Ui};

use crate::rgb::{self, BAR_EFFECTS, KB_EFFECTS, PALETTE};
use crate::ui_app::App;
use crate::ui_theme::*;
use crate::ui_widgets::*;

fn rgb_u8(r: i32, g: i32, b: i32) -> [u8; 3] {
    [r.clamp(0, 255) as u8, g.clamp(0, 255) as u8, b.clamp(0, 255) as u8]
}

impl App {
    pub fn page_lighting(&mut self, ui: &mut Ui) {
        // Global off button.
        ui.horizontal(|ui| {
            if danger_button(ui, self.tr("rgb_turn_off_all")).clicked() {
                self.turn_off_all_lighting();
            }
        });
        ui.add_space(8.0);

        self.lighting_keyboard_card(ui);
        ui.add_space(10.0);

        if self.light_bar_supported {
            self.lighting_bar_card(ui);
            ui.add_space(10.0);
        }

        let note = if self.light_bar_supported {
            if self.model.has_projection_light() {
                self.tr("rgb_note_proj")
            } else {
                self.tr("rgb_note_bar")
            }
        } else {
            self.tr("rgb_note_kb")
        };
        muted(ui, note);
    }

    fn lighting_keyboard_card(&mut self, ui: &mut Ui) {
        let mut changed = false;
        let mut apply = false;
        let mut apply_zones = false;

        card(ui, |ui| {
            ui.horizontal(|ui| {
                section_title(ui, self.tr("rgb_keyboard"));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if toggle(ui, &mut self.settings.keyboard_rgb_enabled) {
                        changed = true;
                        if self.settings.keyboard_rgb_enabled {
                            apply = true;
                        } else {
                            // Turning the switch off sends an explicit SetOff.
                            apply = true;
                        }
                    }
                    ui.label(normal(self.tr("rgb_enabled"), 12.5, MUTED));
                });
            });
            ui.add_space(4.0);

            ui.add_enabled_ui(self.settings.keyboard_rgb_enabled, |ui| {
                // Effects: 4 columns.
                let avail = ui.available_width();
                let gap = 8.0;
                let w = ((avail - gap * 3.0) / 4.0).max(110.0);
                for chunk in KB_EFFECTS.chunks(4) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for &e in chunk {
                            let selected = self.settings.rgb_effect == e;
                            if chip(ui, self.tr(rgb::kb_effect_name_key(e)), selected, w).clicked() {
                                self.settings.rgb_effect = e;
                                changed = true;
                                apply = true;
                            }
                        }
                    });
                }
                ui.add_space(6.0);

                // Color palette.
                ui.horizontal(|ui| {
                    ui.add_sized([150.0, 22.0], egui::Label::new(normal(self.tr("rgb_color"), 13.0, TEXT)));
                    for c in PALETTE {
                        let selected = self.settings.rgb_color == c;
                        if color_swatch(ui, rgb::color_value(c), selected, self.tr(rgb::color_name_key(c))).clicked() {
                            self.settings.rgb_color = c;
                            changed = true;
                            apply = true;
                        }
                    }
                });
                ui.add_space(4.0);

                // Brightness.
                ui.horizontal(|ui| {
                    ui.add_sized([150.0, 22.0], egui::Label::new(normal(self.tr("rgb_brightness"), 13.0, TEXT)));
                    ui.spacing_mut().slider_width = 260.0;
                    let r = ui.add(egui::Slider::new(&mut self.settings.rgb_brightness, 0..=100).suffix(" %"));
                    if r.changed() {
                        changed = true;
                    }
                    if r.drag_stopped() || r.lost_focus() {
                        apply = true;
                    }
                });

                // Speed (animated effects only).
                let animated = self.settings.rgb_effect != rgb::KB_EFFECT_STATIC && self.settings.rgb_effect != rgb::KB_EFFECT_CUSTOM;
                ui.add_enabled_ui(animated, |ui| {
                    ui.horizontal(|ui| {
                        ui.add_sized([150.0, 22.0], egui::Label::new(normal(self.tr("rgb_speed"), 13.0, TEXT)));
                        ui.spacing_mut().slider_width = 260.0;
                        let r = ui.add(egui::Slider::new(&mut self.settings.rgb_speed, 0..=100).suffix(" %"));
                        if r.changed() {
                            changed = true;
                        }
                        if r.drag_stopped() || r.lost_focus() {
                            apply = true;
                        }
                    });
                });

                // Direction.
                ui.horizontal(|ui| {
                    ui.add_sized([150.0, 22.0], egui::Label::new(normal(self.tr("rgb_direction"), 13.0, TEXT)));
                    for d in 1..=4 {
                        let selected = self.settings.rgb_direction == d;
                        if chip(ui, self.tr(rgb::direction_name_key(d)), selected, 128.0).clicked() {
                            self.settings.rgb_direction = d;
                            changed = true;
                            apply = true;
                        }
                    }
                });
                ui.add_space(8.0);
                divider(ui);

                // Three-zone custom colors.
                ui.label(strong(self.tr("rgb_custom_zones"), 14.0, TEXT));
                muted(ui, self.tr("rgb_custom_hint"));
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let mut left = rgb_u8(self.settings.zone_left_r, self.settings.zone_left_g, self.settings.zone_left_b);
                    let mut center = rgb_u8(self.settings.zone_center_r, self.settings.zone_center_g, self.settings.zone_center_b);
                    let mut right = rgb_u8(self.settings.zone_right_r, self.settings.zone_right_g, self.settings.zone_right_b);
                    ui.label(normal(self.tr("rgb_zone_left"), 12.5, MUTED));
                    if ui.color_edit_button_srgb(&mut left).changed() {
                        self.settings.zone_left_r = left[0] as i32;
                        self.settings.zone_left_g = left[1] as i32;
                        self.settings.zone_left_b = left[2] as i32;
                        changed = true;
                    }
                    ui.add_space(10.0);
                    ui.label(normal(self.tr("rgb_zone_center"), 12.5, MUTED));
                    if ui.color_edit_button_srgb(&mut center).changed() {
                        self.settings.zone_center_r = center[0] as i32;
                        self.settings.zone_center_g = center[1] as i32;
                        self.settings.zone_center_b = center[2] as i32;
                        changed = true;
                    }
                    ui.add_space(10.0);
                    ui.label(normal(self.tr("rgb_zone_right"), 12.5, MUTED));
                    if ui.color_edit_button_srgb(&mut right).changed() {
                        self.settings.zone_right_r = right[0] as i32;
                        self.settings.zone_right_g = right[1] as i32;
                        self.settings.zone_right_b = right[2] as i32;
                        changed = true;
                    }
                });
                ui.horizontal(|ui| {
                    ui.add_sized([150.0, 22.0], egui::Label::new(normal(self.tr("rgb_zone_brightness"), 13.0, TEXT)));
                    ui.spacing_mut().slider_width = 260.0;
                    let r = ui.add(egui::Slider::new(&mut self.settings.zone_brightness, 0..=100).suffix(" %"));
                    if r.changed() {
                        changed = true;
                    }
                });
                muted(ui, self.tr("rgb_zone_hint"));
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if primary_button(ui, self.tr("rgb_apply_zones")).clicked() {
                        self.settings.rgb_effect = rgb::KB_EFFECT_CUSTOM;
                        changed = true;
                        apply_zones = true;
                    }
                    if secondary_button(ui, self.tr("rgb_apply")).clicked() {
                        apply = true;
                    }
                });
            });
        });

        if changed {
            self.settings.save();
        }
        if apply_zones {
            self.apply_keyboard();
        } else if apply {
            if self.settings.keyboard_rgb_enabled {
                self.apply_keyboard();
            } else {
                // Explicitly switch the keyboard off.
                match self.rgb.off_keyboard() {
                    Ok(()) => {
                        self.settings.save();
                        self.toast(self.tr("toast_rgb_off"), crate::ui_app::ToastKind::Success);
                    }
                    Err(e) => self.toast(self.trf("rgb_apply_failed", &e), crate::ui_app::ToastKind::Error),
                }
            }
        }
    }

    fn lighting_bar_card(&mut self, ui: &mut Ui) {
        let mut changed = false;
        let mut apply = false;
        let mut turn_off = false;

        card(ui, |ui| {
            ui.horizontal(|ui| {
                let title = if self.model.has_projection_light() {
                    self.tr("rgb_projection")
                } else {
                    self.tr("rgb_light_bar")
                };
                section_title(ui, title);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if toggle(ui, &mut self.settings.light_bar_enabled) {
                        changed = true;
                        apply = true;
                    }
                    ui.label(normal(self.tr("rgb_enabled"), 12.5, MUTED));
                });
            });
            ui.add_space(4.0);

            ui.add_enabled_ui(self.settings.light_bar_enabled, |ui| {
                // Effects: 3 columns.
                let avail = ui.available_width();
                let gap = 8.0;
                let w = ((avail - gap * 2.0) / 3.0).max(140.0);
                for chunk in BAR_EFFECTS.chunks(3) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for &e in chunk {
                            let selected = self.settings.light_bar_effect == e;
                            if chip(ui, self.tr(rgb::bar_effect_name_key(e)), selected, w).clicked() {
                                self.settings.light_bar_effect = e;
                                changed = true;
                                apply = true;
                            }
                        }
                    });
                }
                ui.add_space(6.0);

                // Color palette (not used by custom color mode).
                if self.settings.light_bar_effect != rgb::BAR_EFFECT_CUSTOM {
                    ui.horizontal(|ui| {
                        ui.add_sized([150.0, 22.0], egui::Label::new(normal(self.tr("rgb_color"), 13.0, TEXT)));
                        for c in PALETTE {
                            let selected = self.settings.light_bar_color == c;
                            if color_swatch(ui, rgb::color_value(c), selected, self.tr(rgb::color_name_key(c))).clicked() {
                                self.settings.light_bar_color = c;
                                changed = true;
                                apply = true;
                            }
                        }
                    });
                    ui.add_space(4.0);
                } else {
                    ui.horizontal(|ui| {
                        ui.add_sized([150.0, 22.0], egui::Label::new(normal(self.tr("rgb_custom_color"), 13.0, TEXT)));
                        let mut c = rgb_u8(self.settings.light_bar_custom_r, self.settings.light_bar_custom_g, self.settings.light_bar_custom_b);
                        if ui.color_edit_button_srgb(&mut c).changed() {
                            self.settings.light_bar_custom_r = c[0] as i32;
                            self.settings.light_bar_custom_g = c[1] as i32;
                            self.settings.light_bar_custom_b = c[2] as i32;
                            changed = true;
                        }
                    });
                    ui.add_space(4.0);
                }

                // Brightness.
                ui.horizontal(|ui| {
                    ui.add_sized([150.0, 22.0], egui::Label::new(normal(self.tr("rgb_brightness"), 13.0, TEXT)));
                    ui.spacing_mut().slider_width = 260.0;
                    let r = ui.add(egui::Slider::new(&mut self.settings.light_bar_brightness, 0..=100).suffix(" %"));
                    if r.changed() {
                        changed = true;
                    }
                    if r.drag_stopped() || r.lost_focus() {
                        apply = true;
                    }
                });

                // Speed (animated effects only).
                let animated = self.settings.light_bar_effect != rgb::BAR_EFFECT_STATIC && self.settings.light_bar_effect != rgb::BAR_EFFECT_CUSTOM;
                ui.add_enabled_ui(animated, |ui| {
                    ui.horizontal(|ui| {
                        ui.add_sized([150.0, 22.0], egui::Label::new(normal(self.tr("rgb_speed"), 13.0, TEXT)));
                        ui.spacing_mut().slider_width = 260.0;
                        let r = ui.add(egui::Slider::new(&mut self.settings.light_bar_speed, 0..=100).suffix(" %"));
                        if r.changed() {
                            changed = true;
                        }
                        if r.drag_stopped() || r.lost_focus() {
                            apply = true;
                        }
                    });
                });

                // Direction.
                ui.horizontal(|ui| {
                    ui.add_sized([150.0, 22.0], egui::Label::new(normal(self.tr("rgb_direction"), 13.0, TEXT)));
                    for d in 1..=4 {
                        let selected = self.settings.light_bar_direction == d;
                        if chip(ui, self.tr(rgb::direction_name_key(d)), selected, 128.0).clicked() {
                            self.settings.light_bar_direction = d;
                            changed = true;
                            apply = true;
                        }
                    }
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if primary_button(ui, self.tr("rgb_apply")).clicked() {
                        apply = true;
                    }
                    if danger_button(ui, self.tr("rgb_turn_off_bar")).clicked() {
                        turn_off = true;
                    }
                });
            });
        });

        if changed {
            self.settings.save();
        }
        if turn_off {
            self.turn_off_light_bar();
        } else if apply {
            if self.settings.light_bar_enabled {
                self.apply_light_bar();
            } else {
                match self.rgb.off_light_bar() {
                    Ok(()) => {
                        self.settings.save();
                        self.toast(self.tr("toast_rgb_off"), crate::ui_app::ToastKind::Success);
                    }
                    Err(e) => self.toast(self.trf("rgb_apply_failed", &e), crate::ui_app::ToastKind::Error),
                }
            }
        }
    }
}
