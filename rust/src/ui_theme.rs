//! Theme colors, runtime system-font loading and egui style setup.

use std::sync::Arc;

use egui::{self, Color32, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle};

pub const BG: Color32 = Color32::from_rgb(9, 12, 19);
pub const BG_TOP: Color32 = Color32::from_rgb(15, 20, 33);
pub const BG_BOTTOM: Color32 = Color32::from_rgb(8, 11, 18);
pub const SIDEBAR: Color32 = Color32::from_rgb(12, 16, 25);
pub const SIDEBAR_DEEP: Color32 = Color32::from_rgb(8, 11, 18);
pub const CARD: Color32 = Color32::from_rgb(19, 24, 36);
pub const CARD_HOVER: Color32 = Color32::from_rgb(26, 33, 49);
pub const SURFACE: Color32 = Color32::from_rgb(27, 34, 49);
pub const SURFACE_HOVER: Color32 = Color32::from_rgb(40, 50, 72);
pub const BORDER: Color32 = Color32::from_rgb(35, 44, 63);
pub const BORDER_HI: Color32 = Color32::from_rgb(58, 72, 102);
pub const TEXT: Color32 = Color32::from_rgb(235, 239, 247);
pub const MUTED: Color32 = Color32::from_rgb(146, 156, 178);
pub const ACCENT: Color32 = Color32::from_rgb(255, 108, 20);
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(255, 142, 56);
pub const ACCENT_AMBER: Color32 = Color32::from_rgb(255, 190, 90);
pub const ACCENT_SOFT: Color32 = Color32::from_rgb(54, 34, 18);
pub const GREEN: Color32 = Color32::from_rgb(66, 214, 128);
pub const YELLOW: Color32 = Color32::from_rgb(255, 198, 82);
pub const RED: Color32 = Color32::from_rgb(255, 82, 98);
pub const BLUE: Color32 = Color32::from_rgb(88, 160, 255);
pub const BLUE_SOFT: Color32 = Color32::from_rgb(22, 38, 66);
pub const PURPLE: Color32 = Color32::from_rgb(160, 120, 255);
pub const CYAN: Color32 = Color32::from_rgb(70, 205, 255);
pub const RED_SOFT: Color32 = Color32::from_rgb(62, 24, 32);
pub const GREEN_SOFT: Color32 = Color32::from_rgb(18, 50, 34);
pub const YELLOW_SOFT: Color32 = Color32::from_rgb(58, 45, 19);

/// Opaque color with a custom alpha (unmultiplied, as egui expects).
pub fn alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

/// Linear blend between two opaque colors.
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

pub fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// Vertical two-color gradient painted into `rect` with a single quad.
pub fn paint_v_gradient(painter: &egui::Painter, rect: egui::Rect, top: Color32, bottom: Color32) {
    let mut mesh = egui::epaint::Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    painter.add(mesh);
}

/// Horizontal two-color gradient painted into `rect` with a single quad.
pub fn paint_h_gradient(painter: &egui::Painter, rect: egui::Rect, left: Color32, right: Color32) {
    let mut mesh = egui::epaint::Mesh::default();
    mesh.colored_vertex(rect.left_top(), left);
    mesh.colored_vertex(rect.right_top(), right);
    mesh.colored_vertex(rect.left_bottom(), left);
    mesh.colored_vertex(rect.right_bottom(), right);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    painter.add(mesh);
}

/// Rounded rectangle filled with a vertical gradient. Implemented as a small
/// triangle fan over the rounded perimeter so gradient buttons and the logo
/// keep their rounded silhouette (a plain clipped quad would leave square corners).
pub fn paint_rounded_v_gradient(painter: &egui::Painter, rect: egui::Rect, radius: u8, top: Color32, bottom: Color32) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    use std::f32::consts::{FRAC_PI_2, PI};
    let r = (radius as f32).min(rect.width() * 0.5).min(rect.height() * 0.5).max(0.0);
    let mut pts: Vec<egui::Pos2> = Vec::with_capacity(32);
    let corners = [
        (egui::pos2(rect.right() - r, rect.top() + r), -FRAC_PI_2),
        (egui::pos2(rect.right() - r, rect.bottom() - r), 0.0),
        (egui::pos2(rect.left() + r, rect.bottom() - r), FRAC_PI_2),
        (egui::pos2(rect.left() + r, rect.top() + r), PI),
    ];
    const SEG: usize = 5;
    for (center, start) in corners {
        for i in 0..=SEG {
            let a = start + (i as f32 / SEG as f32) * FRAC_PI_2;
            pts.push(egui::pos2(center.x + a.cos() * r, center.y + a.sin() * r));
        }
    }
    let color_at = |y: f32| {
        let t = ((y - rect.top()) / rect.height()).clamp(0.0, 1.0);
        mix(top, bottom, t)
    };
    let mut mesh = egui::epaint::Mesh::default();
    mesh.colored_vertex(rect.center(), color_at(rect.center().y));
    for p in &pts {
        mesh.colored_vertex(*p, color_at(p.y));
    }
    let n = pts.len() as u32;
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + ((i + 1) % n));
    }
    painter.add(mesh);
}

/// Soft drop shadow behind a rounded rectangle.
pub fn paint_shadow(painter: &egui::Painter, rect: egui::Rect, radius: u8, blur: u8, offset_y: i8, alpha: u8) {
    if alpha == 0 {
        return;
    }
    let shadow = egui::epaint::Shadow {
        offset: [0, offset_y],
        blur,
        spread: 0,
        color: Color32::from_black_alpha(alpha),
    };
    painter.add(shadow.as_shape(rect, egui::CornerRadius::same(radius)));
}

/// Soft colored halo around a rounded rectangle (strength 0..=1).
pub fn paint_glow_rect(painter: &egui::Painter, rect: egui::Rect, radius: u8, color: Color32, strength: f32) {
    let s = strength.clamp(0.0, 1.0);
    if s <= 0.0 {
        return;
    }
    for i in 0..4 {
        let grow = 1.0 + i as f32 * 1.8;
        let a = ((1.0 - i as f32 / 4.0) * 40.0 * s).round() as u8;
        if a == 0 {
            continue;
        }
        painter.rect_stroke(
            rect.expand(grow),
            egui::CornerRadius::same(radius.saturating_add(grow as u8)),
            Stroke::new(1.5_f32, alpha(color, a)),
            egui::StrokeKind::Outside,
        );
    }
}

/// Small glowing status dot.
pub fn paint_dot_glow(painter: &egui::Painter, pos: egui::Pos2, radius: f32, color: Color32) {
    painter.circle_filled(pos, radius + 4.0, alpha(color, 28));
    painter.circle_filled(pos, radius + 2.0, alpha(color, 46));
    painter.circle_filled(pos, radius, color);
}

pub fn bold_family() -> FontFamily {
    FontFamily::Name(Arc::from("bold"))
}

pub fn bold(size: f32, color: Color32) -> egui::RichText {
    egui::RichText::new("").family(bold_family()).size(size).color(color)
}

/// RichText with the bold family and custom text.
pub fn strong(text: impl Into<String>, size: f32, color: Color32) -> egui::RichText {
    egui::RichText::new(text.into()).family(bold_family()).size(size).color(color)
}

pub fn normal(text: impl Into<String>, size: f32, color: Color32) -> egui::RichText {
    egui::RichText::new(text.into()).size(size).color(color)
}

/// Load Windows system fonts at runtime. No fonts are bundled with the
/// application: Segoe UI covers Latin, Cyrillic, Vietnamese and every symbol
/// used by the interface (arrows, bullets, degree sign, dashes, ellipsis), so
/// no separate symbol font is loaded. A CJK face is loaded only when a CJK
/// language is active so the idle memory footprint stays low. Language
/// buttons always use labels that the active fonts can draw (localized names
/// for Chinese/Japanese/Korean instead of native script), so no language ever
/// shows missing-glyph boxes.
pub fn install_fonts(ctx: &egui::Context, lang: &str) {
    let mut fonts = FontDefinitions::empty();
    let windir = std::env::var_os("WINDIR").map(std::path::PathBuf::from).unwrap_or_else(|| std::path::PathBuf::from(r"C:\Windows"));
    let dir = windir.join("Fonts");

    let add = |fonts: &mut FontDefinitions, name: &str, file: &str, index: u32| -> bool {
        let path = dir.join(file);
        match std::fs::read(&path) {
            Ok(bytes) => {
                let mut fd = FontData::from_owned(bytes);
                fd.index = index;
                fonts.font_data.insert(name.to_string(), Arc::new(fd));
                true
            }
            Err(_) => false,
        }
    };

    let mut regular: Vec<String> = Vec::new();
    let mut bold_list: Vec<String> = Vec::new();

    // Latin + Cyrillic + Vietnamese + extended Latin + UI symbols (with Arial
    // as a rare fallback in case a Windows installation lacks Segoe UI).
    if add(&mut fonts, "segoe", "segoeui.ttf", 0) || add(&mut fonts, "segoe", "arial.ttf", 0) {
        regular.push("segoe".into());
    }
    if add(&mut fonts, "segoe_bold", "segoeuib.ttf", 0) || add(&mut fonts, "segoe_bold", "arialbd.ttf", 0) {
        bold_list.push("segoe_bold".into());
    }

    // One CJK face, only for the active CJK language. Bold text falls back to
    // the regular CJK face so no second heavy font file is kept in memory.
    let cjk_file = match lang {
        "zh-CN" => Some("msyh.ttc"),
        "ja" => Some("YuGothR.ttc"),
        "ko" => Some("malgun.ttf"),
        _ => None,
    };
    if let Some(file) = cjk_file {
        if add(&mut fonts, "cjk", file, 0) {
            regular.push("cjk".into());
        }
    }

    // Bold text falls back to the regular faces (including the active CJK
    // face) so a missing bold CJK face never produces empty boxes.
    for name in &regular {
        if !bold_list.contains(name) {
            bold_list.push(name.clone());
        }
    }

    fonts.families.insert(FontFamily::Proportional, regular.clone());
    fonts.families.insert(FontFamily::Monospace, regular);
    fonts.families.insert(bold_family(), bold_list);
    ctx.set_fonts(fonts);
}

pub fn setup_style(ctx: &egui::Context) {
    let mut style = (*ctx.global_style()).clone();
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG;
    visuals.window_fill = CARD;
    visuals.extreme_bg_color = SURFACE;
    visuals.faint_bg_color = SURFACE;
    visuals.code_bg_color = SURFACE;
    visuals.override_text_color = Some(TEXT);
    visuals.window_stroke = Stroke::new(1.0_f32, BORDER_HI);
    visuals.window_corner_radius = 14.into();
    visuals.menu_corner_radius = 10.into();
    visuals.selection.bg_fill = ACCENT_SOFT;
    visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT);

    visuals.widgets.noninteractive.bg_fill = CARD;
    visuals.widgets.noninteractive.weak_bg_fill = CARD;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    visuals.widgets.noninteractive.corner_radius = 10.into();

    // Slider rails use `inactive.bg_fill`; a slightly lighter blue-grey keeps
    // the track and handle clearly visible on the dark cards.
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(48, 60, 86);
    visuals.widgets.inactive.weak_bg_fill = SURFACE;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(226, 233, 246));
    visuals.widgets.inactive.corner_radius = 10.into();

    visuals.widgets.hovered.bg_fill = SURFACE_HOVER;
    visuals.widgets.hovered.weak_bg_fill = SURFACE_HOVER;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT);
    visuals.widgets.hovered.corner_radius = 10.into();

    visuals.widgets.active.bg_fill = ACCENT_SOFT;
    visuals.widgets.active.weak_bg_fill = ACCENT_SOFT;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, TEXT);
    visuals.widgets.active.corner_radius = 10.into();

    visuals.widgets.open.bg_fill = SURFACE_HOVER;
    visuals.widgets.open.weak_bg_fill = SURFACE_HOVER;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, ACCENT);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, TEXT);
    visuals.widgets.open.corner_radius = 10.into();

    // Fill the part of a slider left of the handle with the selection colour.
    visuals.slider_trailing_fill = true;

    style.visuals = visuals;
    style.animation_time = 0.12;
    style.spacing.item_spacing = egui::vec2(10.0, 10.0);
    style.spacing.button_padding = egui::vec2(14.0, 7.0);
    style.spacing.interact_size.y = 32.0;
    style.spacing.scroll.bar_width = 8.0;
    style.spacing.scroll.floating = true;
    style.spacing.window_margin = egui::Margin::same(16);
    style.spacing.menu_margin = egui::Margin::same(8);

    style.text_styles.insert(TextStyle::Body, FontId::new(14.0, FontFamily::Proportional));
    style.text_styles.insert(TextStyle::Button, FontId::new(14.0, FontFamily::Proportional));
    style.text_styles.insert(TextStyle::Small, FontId::new(12.0, FontFamily::Proportional));
    style.text_styles.insert(TextStyle::Heading, FontId::new(24.0, bold_family()));
    style.text_styles.insert(TextStyle::Monospace, FontId::new(13.0, FontFamily::Monospace));
    ctx.set_global_style(style);
}

/// Decode the embedded application icon into RGBA pixels.
pub fn load_app_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../../app.ico");
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Ico).ok()?;
    let rgba = img.to_rgba8();
    Some(egui::IconData { rgba: rgba.as_raw().clone(), width: rgba.width(), height: rgba.height() })
}

/// RGBA pixels resized to 32x32 for the notification-area icon.
pub fn tray_icon_rgba() -> Option<(Vec<u8>, u32, u32)> {
    let bytes = include_bytes!("../../app.ico");
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Ico).ok()?;
    let rgba = img.to_rgba8();
    let resized = image::imageops::resize(&rgba, 32, 32, image::imageops::FilterType::Lanczos3);
    Some((resized.into_raw(), 32, 32))
}
