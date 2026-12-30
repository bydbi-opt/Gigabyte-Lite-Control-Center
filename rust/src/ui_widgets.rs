//! Reusable custom-painted egui widgets with the V1.0 dark glass/orange look.

use egui::text::{LayoutJob, TextWrapping};
use egui::{
    self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, Vec2,
};

use crate::ui_theme::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    Primary,
    Secondary,
    Danger,
    Ghost,
    Success,
}

/// Paint the standard application background: deep navy vertical gradient with
/// two very subtle color washes (warm orange at the top, cool blue at the
/// bottom-left). Painted with two triangles plus two gradient quads, so the
/// visual upgrade costs practically no memory or CPU.
pub fn paint_panel_background(painter: &egui::Painter, rect: Rect) {
    paint_v_gradient(painter, rect, BG_TOP, BG_BOTTOM);
    let glow_h = (rect.height() * 0.34).clamp(120.0, 320.0);
    let top = Rect::from_min_size(rect.min, Vec2::new(rect.width(), glow_h));
    paint_v_gradient(painter, top, alpha(ACCENT, 16), alpha(ACCENT, 0));
    let wash = Rect::from_min_size(Pos2::new(rect.left(), rect.bottom() - rect.height() * 0.55), Vec2::new(rect.width() * 0.55, rect.height() * 0.55));
    paint_h_gradient(painter, wash, alpha(BLUE, 12), alpha(BLUE, 0));
    let wash_r = Rect::from_min_size(Pos2::new(rect.right() - rect.width() * 0.4, rect.top() + rect.height() * 0.25), Vec2::new(rect.width() * 0.4, rect.height() * 0.5));
    paint_h_gradient(painter, wash_r, alpha(PURPLE, 0), alpha(PURPLE, 8));
}

/// Rounded-square "G" brand mark used in the sidebar and dialogs.
pub fn logo_mark(ui: &mut Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(size, size), Sense::hover());
    let painter = ui.painter();
    paint_shadow(painter, rect, (size * 0.28) as u8, 12, 4, 110);
    let r = (size * 0.28) as u8;
    paint_rounded_v_gradient(painter, rect, r, ACCENT_AMBER, Color32::from_rgb(214, 78, 10));
    painter.rect_stroke(rect.shrink(0.6), CornerRadius::same(r), Stroke::new(1.0_f32, alpha(Color32::WHITE, 46)), StrokeKind::Inside);
    let g = painter.layout_no_wrap("G".to_string(), FontId::new(size * 0.58, bold_family()), Color32::WHITE);
    painter.galley(rect.center() - g.size() / 2.0 + Vec2::new(0.0, -1.0), g, Color32::WHITE);
}

// ---------------------------------------------------------------------------
// Vector navigation icons (drawn, so they work in every language without glyphs)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavIcon {
    Overview,
    Telemetry,
    Fans,
    Power,
    Battery,
    Disk,
    Lighting,
    Automation,
    Settings,
}

pub fn paint_nav_icon(painter: &egui::Painter, center: Pos2, icon: NavIcon, color: Color32) {
    let p = |x: f32, y: f32| Pos2::new(center.x + x, center.y + y);
    let stroke = Stroke::new(1.7_f32, color);
    match icon {
        NavIcon::Overview => {
            for (dx, dy) in [(-5.0, -5.0), (5.0, -5.0), (-5.0, 5.0), (5.0, 5.0)] {
                let r = Rect::from_center_size(p(dx, dy), Vec2::splat(6.2));
                painter.rect_filled(r, CornerRadius::same(2), color);
            }
        }
        NavIcon::Telemetry => {
            let pts = vec![p(-9.0, 3.0), p(-4.5, 3.0), p(-1.5, -6.5), p(2.0, 7.0), p(5.0, -2.5), p(9.0, -2.5)];
            painter.line(pts, stroke);
            painter.circle_filled(p(5.0, -2.5), 2.2, color);
        }
        NavIcon::Fans => {
            painter.circle_stroke(center, 8.0, Stroke::new(1.5_f32, color));
            for k in 0..3 {
                let a0 = (k as f32) * std::f32::consts::TAU / 3.0 + 0.35;
                let mut pts = Vec::new();
                for i in 0..6 {
                    let t = i as f32 / 5.0;
                    let ang = a0 + t * 1.25;
                    let rad = 1.6 + t * 5.6;
                    pts.push(p(ang.cos() * rad, ang.sin() * rad));
                }
                painter.line(pts, Stroke::new(1.6_f32, color));
            }
            painter.circle_filled(center, 1.8, color);
        }
        NavIcon::Power => {
            let pts = vec![p(1.5, -9.0), p(-5.5, 1.5), p(-0.5, 1.5), p(-1.5, 9.0), p(6.0, -2.5), p(1.0, -2.5), p(1.5, -9.0)];
            painter.line(pts, stroke);
        }
        NavIcon::Battery => {
            let body = Rect::from_min_max(p(-9.0, -5.5), p(7.0, 5.5));
            painter.rect_stroke(body, CornerRadius::same(2), stroke, StrokeKind::Inside);
            let tip = Rect::from_min_max(p(8.0, -2.6), p(9.8, 2.6));
            painter.rect_filled(tip, CornerRadius::same(1), color);
            let fill = Rect::from_min_max(p(-6.2, -2.8), p(2.2, 2.8));
            painter.rect_filled(fill, CornerRadius::same(1), alpha(color, 210));
        }
        NavIcon::Disk => {
            let body = Rect::from_min_max(p(-8.5, -7.0), p(8.5, 7.0));
            painter.rect_stroke(body, CornerRadius::same(3), stroke, StrokeKind::Inside);
            painter.circle_stroke(p(-2.0, 0.0), 4.2, Stroke::new(1.5_f32, color));
            painter.circle_filled(p(-2.0, 0.0), 1.3, color);
            painter.line_segment([p(1.2, -1.0), p(5.6, -3.6)], Stroke::new(1.5_f32, color));
        }
        NavIcon::Lighting => {
            painter.circle_stroke(center, 3.6, Stroke::new(1.6_f32, color));
            for k in 0..8 {
                let a = k as f32 * std::f32::consts::TAU / 8.0;
                painter.line_segment(
                    [p(a.cos() * 5.8, a.sin() * 5.8), p(a.cos() * 8.4, a.sin() * 8.4)],
                    Stroke::new(1.6_f32, color),
                );
            }
        }
        NavIcon::Automation => {
            // Clock face with two hands: scheduled and automatic switching.
            painter.circle_stroke(center, 8.0, Stroke::new(1.6_f32, color));
            painter.line_segment([p(0.0, -4.6), p(0.0, 0.0)], Stroke::new(1.8_f32, color));
            painter.line_segment([p(0.0, 0.0), p(3.8, 1.9)], Stroke::new(1.8_f32, color));
            painter.circle_filled(center, 1.6, color);
            // Small orbiting dot for the "automatic" part.
            painter.circle_filled(p(6.8, -6.6), 2.1, color);
        }
        NavIcon::Settings => {
            painter.circle_stroke(center, 4.0, Stroke::new(1.6_f32, color));
            for k in 0..8 {
                let a = k as f32 * std::f32::consts::TAU / 8.0;
                painter.line_segment(
                    [p(a.cos() * 6.0, a.sin() * 6.0), p(a.cos() * 8.2, a.sin() * 8.2)],
                    Stroke::new(1.9_f32, color),
                );
            }
            painter.circle_filled(center, 1.3, color);
        }
    }
}

// ---------------------------------------------------------------------------
// Buttons
// ---------------------------------------------------------------------------

/// A fully custom-painted button with hover animation, accent glow and depth.
pub fn button(ui: &mut Ui, text: &str, kind: ButtonKind) -> Response {
    let enabled = ui.is_enabled();
    let (fill, hover, stroke, fg, glow) = match kind {
        ButtonKind::Primary => (ACCENT, ACCENT_HOVER, Color32::TRANSPARENT, Color32::WHITE, ACCENT),
        ButtonKind::Secondary => (SURFACE, SURFACE_HOVER, BORDER, TEXT, BLUE),
        ButtonKind::Danger => (RED_SOFT, Color32::from_rgb(92, 34, 44), Color32::from_rgb(132, 52, 64), RED, RED),
        ButtonKind::Ghost => (Color32::TRANSPARENT, SURFACE, Color32::TRANSPARENT, MUTED, Color32::TRANSPARENT),
        ButtonKind::Success => (GREEN_SOFT, Color32::from_rgb(24, 64, 44), Color32::from_rgb(38, 98, 66), GREEN, GREEN),
    };
    let (fill, hover, stroke, fg) = if enabled {
        (fill, hover, stroke, fg)
    } else {
        (SURFACE, SURFACE, BORDER, MUTED)
    };
    let font = FontId::new(14.0, bold_family());
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, fg);
    let pad_x = 17.0;
    let desired = Vec2::new((galley.size().x + pad_x * 2.0).max(68.0), 34.0f32.max(galley.size().y + 14.0));
    let (rect, resp) = ui.allocate_exact_size(desired, if enabled { Sense::click() } else { Sense::hover() });
    let resp = if enabled { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp };
    if ui.is_rect_visible(rect) {
        let ctx = ui.ctx();
        let hov = if enabled { ctx.animate_bool_with_time(resp.id.with("hov"), resp.hovered(), 0.10) } else { 0.0 };
        let pressed = enabled && resp.is_pointer_button_down_on();
        let painter = ui.painter();
        let radius = 9;
        let bg = if !enabled {
            SURFACE
        } else if kind == ButtonKind::Ghost {
            alpha(SURFACE, (hov * 255.0) as u8)
        } else if pressed {
            mix(fill, hover, 0.25).linear_multiply(0.86)
        } else {
            mix(fill, hover, hov)
        };
        if enabled && kind != ButtonKind::Ghost {
            paint_shadow(painter, rect, radius, 10, 3, (60.0 + 60.0 * hov) as u8);
        }
        if enabled && glow != Color32::TRANSPARENT && hov > 0.01 {
            paint_glow_rect(painter, rect, radius, glow, hov * 0.8);
        }
        painter.rect_filled(rect, CornerRadius::same(radius), bg);
        if stroke != Color32::TRANSPARENT {
            let st = if enabled && hov > 0.0 { mix(stroke, glow, 0.35 * hov) } else { stroke };
            painter.rect_stroke(rect, CornerRadius::same(radius), Stroke::new(1.0_f32, st), StrokeKind::Inside);
        }
        // Subtle top highlight for a glassy bevel.
        if enabled && kind != ButtonKind::Ghost {
            let top = Rect::from_min_max(Pos2::new(rect.left() + 10.0, rect.top() + 1.0), Pos2::new(rect.right() - 10.0, rect.top() + 1.5));
            painter.rect_filled(top, CornerRadius::ZERO, alpha(Color32::WHITE, 36));
        }
        let offset = if pressed { Vec2::new(0.0, 1.0) } else { Vec2::ZERO };
        let pos = rect.center() - galley.size() / 2.0 + offset;
        painter.galley(pos, galley, fg);
    }
    resp
}

pub fn primary_button(ui: &mut Ui, text: &str) -> Response {
    button(ui, text, ButtonKind::Primary)
}
pub fn secondary_button(ui: &mut Ui, text: &str) -> Response {
    button(ui, text, ButtonKind::Secondary)
}
pub fn danger_button(ui: &mut Ui, text: &str) -> Response {
    button(ui, text, ButtonKind::Danger)
}

// ---------------------------------------------------------------------------
// Cards and typography
// ---------------------------------------------------------------------------

/// Card frame with the standard padding, fill, border, soft shadow and a thin
/// highlight along the top edge.
pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .fill(CARD)
        .corner_radius(CornerRadius::same(14))
        .inner_margin(egui::Margin::same(16))
        .stroke(Stroke::new(1.0_f32, BORDER))
        .shadow(egui::epaint::Shadow {
            offset: [0, 4],
            blur: 14,
            spread: 0,
            color: Color32::from_black_alpha(64),
        })
        .show(ui, |ui| {
            // Frames shrink to their content by default; cards should always
            // span the available column width.
            ui.set_min_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// Card with a custom fill (for alerts / highlighted blocks).
pub fn card_fill<R>(ui: &mut Ui, fill: Color32, stroke: Color32, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .fill(fill)
        .corner_radius(CornerRadius::same(14))
        .inner_margin(egui::Margin::same(16))
        .stroke(Stroke::new(1.0_f32, stroke))
        .shadow(egui::epaint::Shadow {
            offset: [0, 4],
            blur: 14,
            spread: 0,
            color: Color32::from_black_alpha(60),
        })
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            add(ui)
        })
        .inner
}

pub fn section_title(ui: &mut Ui, text: &str) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(4.0, 17.0), Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(2), ACCENT);
        painter.circle_filled(rect.center(), 5.0, alpha(ACCENT, 26));
        ui.add_space(2.0);
        ui.label(strong(text, 16.0, TEXT));
    });
    ui.add_space(2.0);
}

pub fn muted(ui: &mut Ui, text: &str) {
    ui.label(normal(text, 12.5, MUTED));
}

pub fn pill(ui: &mut Ui, text: &str, fg: Color32, bg: Color32) -> Response {
    let font = FontId::new(11.5, bold_family());
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, fg);
    let size = Vec2::new(galley.size().x + 18.0, galley.size().y + 8.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter();
    let r = CornerRadius::same((size.y / 2.0) as u8);
    painter.rect_filled(rect, r, bg);
    painter.rect_stroke(rect, r, Stroke::new(1.0_f32, alpha(fg, 70)), StrokeKind::Inside);
    painter.galley(rect.center() - galley.size() / 2.0, galley, fg);
    resp
}

/// Paint a pill at an explicit position; returns its size.
pub fn paint_pill(painter: &egui::Painter, pos: Pos2, text: &str, fg: Color32, bg: Color32) -> Vec2 {
    let font = FontId::new(11.0, bold_family());
    let galley = painter.layout_no_wrap(text.to_string(), font, fg);
    let size = Vec2::new(galley.size().x + 14.0, galley.size().y + 6.0);
    let rect = Rect::from_min_size(pos, size);
    painter.rect_filled(rect, CornerRadius::same((size.y / 2.0) as u8), bg);
    painter.rect_stroke(rect, CornerRadius::same((size.y / 2.0) as u8), Stroke::new(1.0_f32, alpha(fg, 60)), StrokeKind::Inside);
    painter.galley(rect.center() - galley.size() / 2.0, galley, fg);
    size
}

/// Compact metric card with a glowing accent marker.
pub fn metric_card(ui: &mut Ui, width: f32, label: &str, value: &str, unit: &str, accent: Color32) {
    ui.allocate_ui_with_layout(Vec2::new(width, 110.0), egui::Layout::top_down(egui::Align::Min), |ui| {
        ui.set_min_width(width);
        ui.set_max_width(width);
        card(ui, |ui| {
            ui.set_min_height(78.0);
            ui.horizontal(|ui| {
                let (dot, _) = ui.allocate_exact_size(Vec2::new(10.0, 14.0), Sense::hover());
                paint_dot_glow(ui.painter(), dot.center(), 2.8, accent);
                ui.label(normal(label, 12.0, MUTED));
            });
            ui.add_space(4.0);
            // Shrink long localized values (for example battery health words)
            // so they never overflow or collide with the unit in narrow cards.
            let unit_space = if unit.is_empty() {
                0.0
            } else {
                ui.painter()
                    .layout_no_wrap(unit.to_string(), FontId::new(12.5, egui::FontFamily::Proportional), MUTED)
                    .size()
                    .x
                    + 6.0
            };
            let max_value_w = (width - 34.0 - unit_space).max(36.0);
            let mut value_size = 28.0_f32;
            while value_size > 15.0 {
                let measured = ui
                    .painter()
                    .layout_no_wrap(value.to_string(), FontId::new(value_size, bold_family()), accent)
                    .size()
                    .x;
                if measured <= max_value_w {
                    break;
                }
                value_size -= 1.0;
            }
            ui.horizontal(|ui| {
                ui.label(strong(value, value_size, accent));
                if !unit.is_empty() {
                    ui.add_space(2.0);
                    ui.label(normal(unit, 12.5, MUTED));
                }
            });
        });
    });
}

/// Large temperature card with an animated arc gauge.
pub fn gauge_metric_card(
    ui: &mut Ui,
    width: f32,
    label: &str,
    value: &str,
    unit: &str,
    accent: Color32,
    fraction: f32,
) {
    let height = 110.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let painter = ui.painter().clone();
    // Leave room for the drop shadow so the card matches the shadow depth of
    // the regular `card` frames.
    let painter = painter.with_clip_rect(rect.expand(24.0));
    let radius = 14;
    paint_shadow(&painter, rect, radius, 14, 4, 64);
    painter.rect_filled(rect, CornerRadius::same(radius), CARD);
    painter.rect_stroke(rect, CornerRadius::same(radius), Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
    // Soft warm/cool tint in the upper-left corner.
    let tint = Rect::from_min_size(rect.min, Vec2::new(rect.width() * 0.65, rect.height() * 0.75));
    paint_h_gradient(&painter, tint, alpha(accent, 16), alpha(accent, 0));
    let top = Rect::from_min_max(Pos2::new(rect.left() + 14.0, rect.top() + 1.0), Pos2::new(rect.right() - 14.0, rect.top() + 1.6));
    painter.rect_filled(top, CornerRadius::ZERO, alpha(Color32::WHITE, 26));

    // Label with glowing dot.
    let dot = Pos2::new(rect.left() + 20.0, rect.top() + 20.0);
    paint_dot_glow(&painter, dot, 2.8, accent);
    let label_g = painter.layout_no_wrap(label.to_string(), FontId::new(12.0, egui::FontFamily::Proportional), MUTED);
    painter.galley(Pos2::new(dot.x + 9.0, dot.y - label_g.size().y / 2.0), label_g, MUTED);

    // Value and unit.
    let value_g = painter.layout_no_wrap(value.to_string(), FontId::new(28.0, bold_family()), accent);
    let value_pos = Pos2::new(rect.left() + 16.0, rect.top() + 41.0);
    painter.galley(value_pos, value_g.clone(), accent);
    let unit_g = painter.layout_no_wrap(unit.to_string(), FontId::new(12.5, egui::FontFamily::Proportional), MUTED);
    let unit_pos = Pos2::new(value_pos.x + value_g.size().x + 5.0, value_pos.y + value_g.size().y - unit_g.size().y - 2.0);
    painter.galley(unit_pos, unit_g, MUTED);

    // Ring gauge on the right. The value is drawn directly instead of being
    // tweened over several frames: live data only changes once per second and
    // each tween frame would repaint the whole window on the CPU.
    let target = (fraction.clamp(0.0, 1.0)) * 0.75; // 270 degrees
    let animated = target;
    let center = Pos2::new(rect.right() - 42.0, rect.center().y + 2.0);
    let r = 25.0;
    let start = std::f32::consts::PI * 0.75;
    let arc_pts = |from: f32, to: f32| -> Vec<Pos2> {
        let n = ((to - from).abs() * 36.0).ceil().max(2.0) as usize;
        (0..=n)
            .map(|i| {
                let a = from + (to - from) * (i as f32 / n as f32);
                Pos2::new(center.x + a.cos() * r, center.y + a.sin() * r)
            })
            .collect()
    };
    let track = arc_pts(start, start + std::f32::consts::TAU * 0.75);
    painter.line(track, Stroke::new(5.5_f32, SURFACE));
    if animated > 0.004 {
        let pts = arc_pts(start, start + std::f32::consts::TAU * animated);
        let halo = pts.iter().map(|p| Pos2::new(center.x + (p.x - center.x) * 1.0, center.y + (p.y - center.y) * 1.0)).collect::<Vec<_>>();
        painter.line(halo, Stroke::new(9.0_f32, alpha(accent, 28)));
        painter.line(pts.clone(), Stroke::new(5.5_f32, accent));
        if let (Some(first), Some(last)) = (pts.first(), pts.last()) {
            painter.circle_filled(*first, 2.75, accent);
            painter.circle_filled(*last, 2.75, accent);
            painter.circle_filled(*last, 5.5, alpha(accent, 36));
        }
    }
    let center_dot = painter.layout_no_wrap("●".to_string(), FontId::new(6.0, egui::FontFamily::Proportional), alpha(accent, 120));
    painter.galley(center - center_dot.size() / 2.0, center_dot, alpha(accent, 120));
}

// ---------------------------------------------------------------------------
// Inputs
// ---------------------------------------------------------------------------

/// Toggle switch with a smooth thumb animation. Returns true when changed.
pub fn toggle(ui: &mut Ui, value: &mut bool) -> bool {
    let size = Vec2::new(44.0, 24.0);
    let (rect, mut resp) = ui.allocate_exact_size(size, Sense::click());
    resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let t = ui.ctx().animate_bool_with_time(resp.id.with("anim"), *value, 0.12);
    let painter = ui.painter();
    if t > 0.02 {
        paint_glow_rect(painter, rect, 12, ACCENT, 0.35 * t);
    }
    let bg = mix(SURFACE, ACCENT, t);
    let border = mix(BORDER_HI, ACCENT_HOVER, t);
    painter.rect_filled(rect, CornerRadius::same(12), bg);
    painter.rect_stroke(rect, CornerRadius::same(12), Stroke::new(1.0_f32, border), StrokeKind::Inside);
    let cx = rect.left() + 12.0 + (rect.width() - 24.0) * t;
    paint_shadow(painter, Rect::from_center_size(Pos2::new(cx, rect.center().y), Vec2::splat(16.0)), 8, 4, 1, 70);
    painter.circle_filled(Pos2::new(cx, rect.center().y), 8.0, mix(MUTED, Color32::WHITE, t));
    if resp.clicked() {
        *value = !*value;
        return true;
    }
    false
}

/// A settings row: title + description on the left, toggle on the right.
/// The whole row is clickable. Returns true when the value changed.
pub fn toggle_row(ui: &mut Ui, title: &str, desc: &str, value: &mut bool) -> bool {
    let width = ui.available_width();
    let height = if desc.is_empty() { 40.0 } else { 52.0 };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let hov = ui.ctx().animate_bool_with_time(resp.id.with("hov"), resp.hovered(), 0.10);
    let t = ui.ctx().animate_bool_with_time(resp.id.with("anim"), *value, 0.12);
    let painter = ui.painter();
    if hov > 0.01 {
        painter.rect_filled(rect, CornerRadius::same(9), mix(CARD, SURFACE, 0.65 * hov));
        painter.rect_stroke(rect, CornerRadius::same(9), Stroke::new(1.0_f32, alpha(BORDER_HI, (90.0 * hov) as u8)), StrokeKind::Inside);
    }
    let title_galley = painter.layout_no_wrap(title.to_string(), FontId::new(14.0, bold_family()), TEXT);
    painter.galley(Pos2::new(rect.left() + 8.0, rect.top() + 4.0), title_galley, TEXT);
    if !desc.is_empty() {
        let desc_galley = painter.layout(desc.to_string(), FontId::new(12.0, egui::FontFamily::Proportional), MUTED, width - 76.0);
        painter.galley(Pos2::new(rect.left() + 8.0, rect.top() + 24.0), desc_galley, MUTED);
    }
    // Toggle on the right.
    let tsize = Vec2::new(44.0, 24.0);
    let trect = Rect::from_min_size(Pos2::new(rect.right() - tsize.x - 8.0, rect.center().y - tsize.y / 2.0), tsize);
    if t > 0.02 {
        paint_glow_rect(painter, trect, 12, ACCENT, 0.35 * t);
    }
    let bg = mix(SURFACE, ACCENT, t);
    let border = mix(BORDER_HI, ACCENT_HOVER, t);
    painter.rect_filled(trect, CornerRadius::same(12), bg);
    painter.rect_stroke(trect, CornerRadius::same(12), Stroke::new(1.0_f32, border), StrokeKind::Inside);
    let cx = trect.left() + 12.0 + (trect.width() - 24.0) * t;
    paint_shadow(painter, Rect::from_center_size(Pos2::new(cx, trect.center().y), Vec2::splat(16.0)), 8, 4, 1, 70);
    painter.circle_filled(Pos2::new(cx, trect.center().y), 8.0, mix(MUTED, Color32::WHITE, t));
    if resp.clicked() {
        *value = !*value;
        return true;
    }
    false
}

/// Fully clickable option card (profile cards, power modes, charge limits).
/// The entire card area reacts to clicks, not only the text.
pub fn option_card(ui: &mut Ui, width: f32, height: f32, selected: bool, title: &str, desc: &str, tag: Option<&str>) -> Response {
    let pad = 15.0;
    let text_width = (width - pad * 2.0).max(40.0);
    let title_color = if selected { Color32::WHITE } else { TEXT };
    let title_font = FontId::new(15.0, bold_family());
    // The title always gets the full card width; the optional tag sits on its
    // own row underneath so long localized titles are never truncated by the
    // tag (for example the Russian "Сбалансированный").
    let mut title_job = LayoutJob::simple_singleline(title.to_string(), title_font, title_color);
    title_job.wrap = TextWrapping {
        max_width: text_width,
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    let title_galley = ui.painter().layout_job(title_job);
    let tag_galley = tag.map(|tag_text| {
        ui.painter()
            .layout_no_wrap(tag_text.to_string(), FontId::new(11.0, bold_family()), ACCENT_AMBER)
    });
    let desc_galley = if desc.is_empty() {
        None
    } else {
        Some(ui.painter().layout(
            desc.to_string(),
            FontId::new(12.0, egui::FontFamily::Proportional),
            MUTED,
            text_width,
        ))
    };
    // Measure the wrapped content and grow the card when a localized
    // description needs more lines than the caller's nominal height allows.
    // This keeps every long translation inside its card at narrow widths.
    let mut content_h = 12.0 + title_galley.size().y + 5.0;
    if let Some(g) = &tag_galley {
        content_h += g.size().y + 6.0 + 6.0;
    }
    if let Some(g) = &desc_galley {
        content_h += g.size().y;
    }
    let h = height.max(content_h + 12.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, h), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let hov = ui.ctx().animate_bool_with_time(resp.id.with("hov"), resp.hovered(), 0.12);
    let painter = ui.painter();
    let radius = 13;
    let base = mix(CARD, CARD_HOVER, hov);
    let fill = if selected { mix(mix(CARD, ACCENT_SOFT, 0.48), mix(CARD_HOVER, ACCENT_SOFT, 0.68), hov) } else { base };
    paint_shadow(painter, rect, radius, 16, if hov > 0.5 { 5 } else { 3 }, (60.0 + 30.0 * hov) as u8);
    if selected {
        paint_glow_rect(painter, rect, radius, ACCENT, 0.30 + 0.25 * hov);
    }
    painter.rect_filled(rect, CornerRadius::same(radius), fill);
    let border = if selected {
        ACCENT
    } else {
        mix(BORDER, ACCENT, 0.35 * hov)
    };
    painter.rect_stroke(
        rect,
        CornerRadius::same(radius),
        Stroke::new(if selected { 1.5_f32 } else { 1.0_f32 }, border),
        StrokeKind::Inside,
    );
    // Top highlight line.
    let top = Rect::from_min_max(Pos2::new(rect.left() + 14.0, rect.top() + 1.0), Pos2::new(rect.right() - 14.0, rect.top() + 1.6));
    painter.rect_filled(top, CornerRadius::ZERO, alpha(Color32::WHITE, if selected { 40 } else { 18 }));
    if selected {
        let bar = Rect::from_min_size(Pos2::new(rect.left() + 1.0, rect.top() + 13.0), Vec2::new(3.0, rect.height() - 26.0));
        painter.rect_filled(bar, CornerRadius::same(2), ACCENT);
        painter.circle_filled(Pos2::new(rect.left() + 2.5, rect.top() + 13.0), 4.0, alpha(ACCENT, 50));
    }

    let title_pos = Pos2::new(rect.left() + pad, rect.top() + 12.0);
    painter.galley(title_pos, title_galley.clone(), title_color);
    let mut y = rect.top() + 12.0 + title_galley.size().y + 5.0;

    if let Some(g) = tag_galley {
        let size = Vec2::new(g.size().x + 14.0, g.size().y + 6.0);
        let prect = Rect::from_min_size(Pos2::new(rect.left() + pad, y), size);
        painter.rect_filled(prect, CornerRadius::same(9), ACCENT_SOFT);
        painter.rect_stroke(prect, CornerRadius::same(9), Stroke::new(1.0_f32, alpha(ACCENT, 80)), StrokeKind::Inside);
        painter.galley(prect.center() - g.size() / 2.0, g, ACCENT_AMBER);
        y += size.y + 6.0;
    }

    let mut text_bottom = y;
    if let Some(g) = desc_galley {
        text_bottom = y + g.size().y;
        painter.galley(Pos2::new(rect.left() + pad, y), g, MUTED);
    }
    // Small selected check mark in the lower-right corner only when it cannot
    // collide with the wrapped description (for example long descriptions at
    // the minimum window width leave no room for it).
    if selected && height >= 96.0 && rect.bottom() - text_bottom >= 20.0 {
        let c = Pos2::new(rect.right() - 20.0, rect.bottom() - 19.0);
        let p = painter;
        p.circle_filled(c, 9.0, ACCENT);
        p.circle_filled(c, 13.0, alpha(ACCENT, 30));
        p.line_segment([Pos2::new(c.x - 4.0, c.y + 0.2), Pos2::new(c.x - 1.2, c.y + 3.0)], Stroke::new(1.8_f32, Color32::WHITE));
        p.line_segment([Pos2::new(c.x - 1.2, c.y + 3.0), Pos2::new(c.x + 4.2, c.y - 2.8)], Stroke::new(1.8_f32, Color32::WHITE));
    }
    resp
}

/// Horizontal slider row with a fixed-width label. Returns true when changed.
pub fn slider_row(ui: &mut Ui, label: &str, value: &mut i32, range: std::ops::RangeInclusive<i32>, suffix: &str) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.add_sized([190.0, 22.0], egui::Label::new(normal(label, 13.0, TEXT)));
        ui.spacing_mut().slider_width = 230.0;
        let resp = ui.add(egui::Slider::new(value, range).suffix(suffix.to_string()));
        changed = resp.changed();
    });
    changed
}

/// Horizontal progress bar with rounded fill and a soft leading glow.
pub fn progress_bar(ui: &mut Ui, fraction: f32, color: Color32) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 9.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(5), SURFACE);
    painter.rect_stroke(rect, CornerRadius::same(5), Stroke::new(1.0_f32, alpha(BORDER_HI, 90)), StrokeKind::Inside);
    let f = fraction.clamp(0.0, 1.0);
    if f > 0.0 {
        let fill_w = (rect.width() * f).max(9.0);
        let fill = Rect::from_min_size(rect.min, Vec2::new(fill_w, rect.height()));
        painter.rect_filled(fill, CornerRadius::same(5), mix(color, ACCENT_AMBER, 0.25));
        let hi = Rect::from_min_max(Pos2::new(fill.left() + 3.0, fill.top() + 1.0), Pos2::new(fill.right() - 3.0, fill.top() + 2.0));
        if hi.width() > 2.0 {
            painter.rect_filled(hi, CornerRadius::same(1), alpha(Color32::WHITE, 50));
        }
        let tip = Pos2::new(fill.right() - 4.5, fill.center().y);
        if f < 0.995 {
            painter.circle_filled(tip, 6.0, alpha(color, 40));
        }
    }
}

pub fn divider(ui: &mut Ui) {
    ui.add_space(4.0);
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 1.0), Sense::hover());
    let p = ui.painter();
    paint_h_gradient(p, rect, alpha(BORDER, 0), BORDER);
    p.rect_filled(Rect::from_min_size(rect.min, Vec2::new(width * 0.5, 1.0)), CornerRadius::ZERO, BORDER);
    ui.add_space(4.0);
}

// ---------------------------------------------------------------------------
// Charts
// ---------------------------------------------------------------------------

fn paint_area_under(painter: &egui::Painter, mapped: &[Pos2], bottom: f32, color: Color32) {
    if mapped.len() < 2 {
        return;
    }
    let mut mesh = egui::epaint::Mesh::default();
    let top = alpha(color, 52);
    let base = alpha(color, 0);
    for pair in mapped.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if (b.x - a.x).abs() < 0.01 {
            continue;
        }
        let i0 = mesh.vertices.len() as u32;
        mesh.colored_vertex(a, top);
        mesh.colored_vertex(b, top);
        mesh.colored_vertex(Pos2::new(b.x, bottom), base);
        mesh.colored_vertex(Pos2::new(a.x, bottom), base);
        mesh.add_triangle(i0, i0 + 1, i0 + 2);
        mesh.add_triangle(i0, i0 + 2, i0 + 3);
    }
    painter.add(mesh);
}

/// Line chart with grid, axis labels, legend, gradient area fills and glowing
/// latest-value markers.
/// Each series is (name, color, points of (x, y)).
pub fn line_chart(
    ui: &mut Ui,
    height: f32,
    y_min: f32,
    y_max: f32,
    y_suffix: &str,
    series: &[(&str, Color32, Vec<(f32, f32)>)],
) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let painter = ui.painter();
    paint_shadow(painter, rect, 14, 16, 4, 64);
    painter.rect_filled(rect, CornerRadius::same(14), CARD);
    painter.rect_stroke(rect, CornerRadius::same(14), Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
    let top_line = Rect::from_min_max(Pos2::new(rect.left() + 14.0, rect.top() + 1.0), Pos2::new(rect.right() - 14.0, rect.top() + 1.6));
    painter.rect_filled(top_line, CornerRadius::ZERO, alpha(Color32::WHITE, 22));

    // Soft tinted wash in the plot area.
    let plot = Rect::from_min_max(
        Pos2::new(rect.left() + 48.0, rect.top() + 34.0),
        Pos2::new(rect.right() - 14.0, rect.bottom() - 22.0),
    );
    if plot.width() <= 10.0 || plot.height() <= 10.0 {
        return;
    }
    let y_range = (y_max - y_min).max(1.0);
    let grid_color = alpha(BORDER_HI, 85);
    let grid_soft = alpha(BORDER, 110);
    let label_font = FontId::new(10.5, egui::FontFamily::Proportional);
    for i in 0..=4 {
        let t = i as f32 / 4.0;
        let y = plot.bottom() - t * plot.height();
        painter.line_segment([Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)], Stroke::new(1.0_f32, grid_color));
        let val = y_min + t * y_range;
        let text = if y_suffix == "RPM" { format!("{:.0}", val) } else { format!("{:.0}{}", val, y_suffix) };
        painter.text(Pos2::new(plot.left() - 8.0, y), Align2::RIGHT_CENTER, text, label_font.clone(), MUTED);
    }
    for i in 1..4 {
        let x = plot.left() + i as f32 / 4.0 * plot.width();
        painter.line_segment([Pos2::new(x, plot.top()), Pos2::new(x, plot.bottom())], Stroke::new(1.0_f32, alpha(grid_soft, 60)));
    }
    // Axis lines.
    painter.line_segment([Pos2::new(plot.left(), plot.top()), Pos2::new(plot.left(), plot.bottom())], Stroke::new(1.0_f32, grid_color));
    painter.line_segment([Pos2::new(plot.left(), plot.bottom()), Pos2::new(plot.right(), plot.bottom())], Stroke::new(1.0_f32, grid_color));

    let max_x = series
        .iter()
        .flat_map(|(_, _, pts)| pts.iter().map(|(x, _)| *x))
        .fold(0.0f32, f32::max)
        .max(1.0);
    let map = |x: f32, y: f32| -> Pos2 {
        let px = plot.left() + (x / max_x).clamp(0.0, 1.0) * plot.width();
        let py = plot.bottom() - ((y - y_min) / y_range).clamp(0.0, 1.0) * plot.height();
        Pos2::new(px, py)
    };

    // X axis labels: seconds from the start of the visible window.
    painter.text(Pos2::new(plot.left(), plot.bottom() + 7.0), Align2::LEFT_TOP, "0 s", label_font.clone(), MUTED);
    painter.text(
        Pos2::new(plot.right(), plot.bottom() + 7.0),
        Align2::RIGHT_TOP,
        format!("{:.0} s", max_x),
        label_font.clone(),
        MUTED,
    );

    // Legend as small translucent chips.
    let mut lx = rect.left() + 14.0;
    let ly = rect.top() + 18.0;
    for (name, color, _) in series {
        let g = painter.layout_no_wrap((*name).to_string(), FontId::new(11.5, egui::FontFamily::Proportional), TEXT);
        let chip_w = g.size().x + 30.0;
        let chip = Rect::from_min_size(Pos2::new(lx, ly - 10.0), Vec2::new(chip_w, 20.0));
        painter.rect_filled(chip, CornerRadius::same(10), alpha(*color, 22));
        painter.rect_stroke(chip, CornerRadius::same(10), Stroke::new(1.0_f32, alpha(*color, 70)), StrokeKind::Inside);
        paint_dot_glow(painter, Pos2::new(chip.left() + 10.0, ly), 2.6, *color);
        painter.galley(Pos2::new(chip.left() + 19.0, ly - g.size().y / 2.0), g, TEXT);
        lx += chip_w + 8.0;
    }

    // Area fills first, then lines and markers.
    for (_, color, pts) in series {
        let mapped: Vec<Pos2> = pts.iter().map(|(x, y)| map(*x, *y)).collect();
        paint_area_under(painter, &mapped, plot.bottom(), *color);
    }
    for (_, color, pts) in series {
        let mapped: Vec<Pos2> = pts.iter().map(|(x, y)| map(*x, *y)).collect();
        if mapped.len() >= 2 {
            painter.line(mapped.clone(), Stroke::new(5.5_f32, alpha(*color, 26)));
            painter.line(mapped.clone(), Stroke::new(2.2_f32, *color));
            let last = *mapped.last().unwrap();
            painter.circle_filled(last, 7.5, alpha(*color, 34));
            painter.circle_filled(last, 3.4, *color);
        } else if mapped.len() == 1 {
            paint_dot_glow(painter, mapped[0], 3.2, *color);
        }
    }
}

/// Draw a small colored status dot with a soft glow followed by text.
pub fn status_dot(ui: &mut Ui, color: Color32, text: &str) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(12.0, 16.0), Sense::hover());
        paint_dot_glow(ui.painter(), rect.center(), 3.4, color);
        ui.label(normal(text, 12.0, MUTED));
    });
}

/// Selectable chip / tab button. The whole area is clickable.
pub fn chip(ui: &mut Ui, text: &str, selected: bool, width: f32) -> Response {
    let enabled = ui.is_enabled();
    let font = FontId::new(13.0, if selected { bold_family() } else { egui::FontFamily::Proportional });
    let galley = ui.painter().layout(text.to_string(), font, if selected { Color32::WHITE } else { TEXT }, (width - 18.0).max(20.0));
    let h = (galley.size().y + 16.0).max(34.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, h), if enabled { Sense::click() } else { Sense::hover() });
    let resp = if enabled { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp };
    let hov = if enabled { ui.ctx().animate_bool_with_time(resp.id.with("hov"), resp.hovered(), 0.10) } else { 0.0 };
    let painter = ui.painter();
    let fill = if selected {
        mix(ACCENT_SOFT, Color32::from_rgb(72, 42, 20), hov * 0.7)
    } else {
        mix(SURFACE, SURFACE_HOVER, hov)
    };
    if selected {
        paint_glow_rect(painter, rect, 10, ACCENT, 0.22 + 0.2 * hov);
    }
    painter.rect_filled(rect, CornerRadius::same(10), fill);
    let border = if selected { ACCENT } else { mix(BORDER, BORDER_HI, hov) };
    painter.rect_stroke(rect, CornerRadius::same(10), Stroke::new(if selected { 1.4_f32 } else { 1.0_f32 }, border), StrokeKind::Inside);
    if selected {
        let bar = Rect::from_min_size(Pos2::new(rect.left() + 14.0, rect.bottom() - 2.5), Vec2::new(rect.width() - 28.0, 2.0));
        painter.rect_filled(bar, CornerRadius::same(1), ACCENT);
    }
    let pos = rect.center() - galley.size() / 2.0;
    painter.galley(pos, galley, TEXT);
    resp
}

/// Round color swatch button used in the lighting page.
pub fn color_swatch(ui: &mut Ui, rgb: (u8, u8, u8), selected: bool, tooltip: &str) -> Response {
    let size = 32.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(size, size), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tooltip);
    let hov = ui.ctx().animate_bool_with_time(resp.id.with("hov"), resp.hovered(), 0.10);
    let painter = ui.painter();
    let center = rect.center();
    let col = Color32::from_rgb(rgb.0, rgb.1, rgb.2);
    let r = 10.5 + hov * 0.8;
    if selected {
        painter.circle_filled(center, 15.5, alpha(col, 40));
        painter.circle_stroke(center, 14.0, Stroke::new(2.0_f32, ACCENT));
    } else if hov > 0.05 {
        painter.circle_filled(center, 14.0, alpha(col, (35.0 * hov) as u8));
    }
    painter.circle_filled(center, r, col);
    painter.circle_stroke(center, r, Stroke::new(1.0_f32, alpha(Color32::WHITE, 60)));
    resp
}

/// Small "label: value" row used in info cards.
pub fn kv_row(ui: &mut Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.add_sized([150.0, 20.0], egui::Label::new(normal(label, 12.5, MUTED)));
        ui.label(normal(value, 13.0, TEXT));
    });
}

pub fn temp_color(t: i32) -> Color32 {
    if t >= 90 {
        RED
    } else if t >= 75 {
        YELLOW
    } else if t > 0 {
        GREEN
    } else {
        MUTED
    }
}

pub fn fmt_temp(t: i32) -> String {
    if t > 0 {
        t.to_string()
    } else {
        "—".to_string()
    }
}

/// A selectable list row used in the language chooser and disk selector.
pub fn list_row(ui: &mut Ui, width: f32, selected: bool, text: &str, right_text: Option<&str>) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 40.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let hov = ui.ctx().animate_bool_with_time(resp.id.with("hov"), resp.hovered(), 0.10);
    let painter = ui.painter();
    let fill = if selected {
        mix(ACCENT_SOFT, Color32::from_rgb(70, 42, 20), hov * 0.6)
    } else {
        alpha(SURFACE, (hov * 200.0) as u8)
    };
    if fill.a() > 0 {
        painter.rect_filled(rect, CornerRadius::same(9), fill);
    }
    if selected {
        painter.rect_stroke(rect, CornerRadius::same(9), Stroke::new(1.0_f32, alpha(ACCENT, 170)), StrokeKind::Inside);
        let bar = Rect::from_min_size(Pos2::new(rect.left() + 4.0, rect.top() + 9.0), Vec2::new(3.0, rect.height() - 18.0));
        painter.rect_filled(bar, CornerRadius::same(2), ACCENT);
    }
    let g = painter.layout_no_wrap(
        text.to_string(),
        FontId::new(14.0, if selected { bold_family() } else { egui::FontFamily::Proportional }),
        if selected { Color32::WHITE } else { TEXT },
    );
    painter.galley(Pos2::new(rect.left() + 14.0, rect.center().y - g.size().y / 2.0), g, TEXT);
    if let Some(r) = right_text {
        painter.text(Pos2::new(rect.right() - 12.0, rect.center().y), Align2::RIGHT_CENTER, r, FontId::new(12.0, egui::FontFamily::Proportional), MUTED);
    }
    resp
}

/// Interactive 15-point fan curve editor (temperature 30–100 °C, duty 25–100%).
/// Points can be dragged with the mouse; monotonic order is enforced.
/// Returns true when a point changed.
pub fn curve_editor(ui: &mut Ui, id: egui::Id, temps: &mut [i32], duties: &mut [i32], color: Color32, height: f32) -> bool {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click_and_drag());
    let painter = ui.painter().clone();
    let radius = 14;
    paint_shadow(&painter, rect, radius, 16, 4, 64);
    painter.rect_filled(rect, CornerRadius::same(radius), CARD);
    painter.rect_stroke(rect, CornerRadius::same(radius), Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
    let top_line = Rect::from_min_max(Pos2::new(rect.left() + 14.0, rect.top() + 1.0), Pos2::new(rect.right() - 14.0, rect.top() + 1.6));
    painter.rect_filled(top_line, CornerRadius::ZERO, alpha(Color32::WHITE, 22));
    let plot = Rect::from_min_max(
        Pos2::new(rect.left() + 42.0, rect.top() + 16.0),
        Pos2::new(rect.right() - 16.0, rect.bottom() - 24.0),
    );
    if plot.width() < 40.0 || plot.height() < 30.0 {
        return false;
    }
    let (t_min, t_max, d_min, d_max) = (30.0f32, 100.0f32, 25.0f32, 100.0f32);
    let map = |t: f32, d: f32| -> Pos2 {
        Pos2::new(
            plot.left() + ((t - t_min) / (t_max - t_min)).clamp(0.0, 1.0) * plot.width(),
            plot.bottom() - ((d - d_min) / (d_max - d_min)).clamp(0.0, 1.0) * plot.height(),
        )
    };
    let grid = alpha(BORDER_HI, 85);
    let label_font = FontId::new(10.5, egui::FontFamily::Proportional);
    for t in [40.0f32, 60.0, 80.0, 100.0] {
        let x = map(t, d_min).x;
        painter.line_segment([Pos2::new(x, plot.top()), Pos2::new(x, plot.bottom())], Stroke::new(1.0_f32, grid));
        painter.text(Pos2::new(x, plot.bottom() + 7.0), Align2::CENTER_TOP, format!("{:.0}°", t), label_font.clone(), MUTED);
    }
    for d in [25.0f32, 50.0, 75.0, 100.0] {
        let y = map(t_min, d).y;
        painter.line_segment([Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)], Stroke::new(1.0_f32, grid));
        painter.text(Pos2::new(plot.left() - 6.0, y), Align2::RIGHT_CENTER, format!("{:.0}%", d), label_font.clone(), MUTED);
    }

    let n = temps.len().min(duties.len());
    if n == 0 {
        return false;
    }
    let pts: Vec<Pos2> = (0..n).map(|i| map(temps[i] as f32, duties[i] as f32)).collect();
    // Gradient-like soft fill under the curve.
    let mut fill_pts = pts.clone();
    fill_pts.push(Pos2::new(pts[n - 1].x, plot.bottom()));
    fill_pts.push(Pos2::new(pts[0].x, plot.bottom()));
    let fill_color = alpha(color, 30);
    painter.add(Shape::convex_polygon(fill_pts, fill_color, Stroke::NONE));
    if n >= 2 {
        painter.line(pts.clone(), Stroke::new(5.5_f32, alpha(color, 28)));
    }
    painter.add(Shape::line(pts.clone(), Stroke::new(2.3_f32, color)));

    let drag_id = id.with("drag");
    let mut drag: Option<usize> = ui.memory(|m| m.data.get_temp(drag_id));
    let pointer = ui.input(|i| i.pointer.interact_pos());
    if resp.drag_started() || resp.clicked() {
        if let Some(p) = pointer {
            let mut best: Option<(usize, f32)> = None;
            for (i, pt) in pts.iter().enumerate() {
                let d = pt.distance(p);
                if d < 20.0 && best.map(|(_, bd)| d < bd).unwrap_or(true) {
                    best = Some((i, d));
                }
            }
            if let Some((i, _)) = best {
                drag = Some(i);
            }
        }
    }
    if !resp.is_pointer_button_down_on() {
        drag = None;
    }
    let mut changed = false;
    if let Some(i) = drag {
        if let Some(p) = pointer {
            let t = t_min + ((p.x - plot.left()) / plot.width()).clamp(0.0, 1.0) * (t_max - t_min);
            let d = d_min + ((plot.bottom() - p.y) / plot.height()).clamp(0.0, 1.0) * (d_max - d_min);
            let lo_t = if i == 0 { 30 } else { temps[i - 1] };
            let hi_t = if i == n - 1 { 100 } else { temps[i + 1] };
            let lo_d = if i == 0 { 25 } else { duties[i - 1] };
            let hi_d = if i == n - 1 { 100 } else { duties[i + 1] };
            let nt = (t.round() as i32).clamp(lo_t, hi_t);
            let nd = (d.round() as i32).clamp(lo_d, hi_d);
            if temps[i] != nt || duties[i] != nd {
                temps[i] = nt;
                duties[i] = nd;
                changed = true;
            }
        }
    }
    ui.memory_mut(|m| m.data.insert_temp(drag_id, drag));

    let hover = resp.hover_pos();
    for i in 0..n {
        let pt = map(temps[i] as f32, duties[i] as f32);
        let active = drag == Some(i) || hover.map(|h| h.distance(pt) < 12.0).unwrap_or(false);
        let r = if active { 6.5 } else { 4.6 };
        if active {
            painter.circle_filled(pt, r + 5.0, alpha(color, 40));
        }
        painter.circle_filled(pt, r, if active { Color32::WHITE } else { color });
        painter.circle_stroke(pt, r, Stroke::new(1.5_f32, if active { color } else { CARD }));
    }
    if let Some(i) = drag {
        let pt = map(temps[i] as f32, duties[i] as f32);
        let text = format!("{} °C · {}%", temps[i], duties[i]);
        let g = painter.layout_no_wrap(text, FontId::new(11.5, bold_family()), Color32::WHITE);
        let size = g.size() + Vec2::new(16.0, 8.0);
        let mut pos = Pos2::new(pt.x - size.x / 2.0, pt.y - size.y - 14.0);
        pos.x = pos.x.clamp(rect.left() + 4.0, rect.right() - size.x - 4.0);
        pos.y = pos.y.max(rect.top() + 4.0);
        let brect = Rect::from_min_size(pos, size);
        painter.rect_filled(brect, CornerRadius::same(7), SURFACE_HOVER);
        painter.rect_stroke(brect, CornerRadius::same(7), Stroke::new(1.0_f32, color), StrokeKind::Inside);
        painter.galley(brect.center() - g.size() / 2.0, g, Color32::WHITE);
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(if drag.is_some() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
    }
    changed
}
