//! TablePlus-inspired dark macOS palette + Navy/Slate Modal styling + custom widgets.

use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2, pos2, vec2};
use jump_core::{EnvironmentTag, HostIconKind, ServiceKind};

#[derive(Debug, Clone, Copy)]
pub struct AppPalette {
    // TablePlus main shell colors
    pub sidebar_bg: Color32,
    pub main_bg: Color32,
    pub row_hover: Color32,
    pub row_selected: Color32,
    pub search_bg: Color32,
    pub border: Color32,
    pub fg: Color32,
    pub muted: Color32,
    pub brand_amber: Color32,
    pub brand_amber_dark: Color32,

    // Modal "Chỉnh sửa kết nối" dark navy colors (from reference screenshot 1)
    pub modal_bg: Color32,
    pub modal_card_bg: Color32,
    pub modal_input_bg: Color32,
    pub modal_border: Color32,
    pub accent_sky: Color32,
    pub accent_sky_hover: Color32,
    pub step1_amber: Color32,
    pub step2_sky: Color32,

    // Status colors
    pub ok: Color32,
    pub ok_bg: Color32,
    pub danger: Color32,
    pub danger_bg: Color32,
}

impl AppPalette {
    pub const fn dark() -> Self {
        Self {
            sidebar_bg: Color32::from_rgb(0x25, 0x25, 0x27),
            main_bg: Color32::from_rgb(0x1E, 0x1E, 0x20),
            row_hover: Color32::from_rgb(0x29, 0x2A, 0x2E),
            row_selected: Color32::from_rgb(0x2F, 0x33, 0x3A),
            search_bg: Color32::from_rgb(0x32, 0x32, 0x35),
            border: Color32::from_rgb(0x36, 0x36, 0x3A),
            fg: Color32::from_rgb(0xEC, 0xEE, 0xF2),
            muted: Color32::from_rgb(0x8E, 0x92, 0x9B),
            brand_amber: Color32::from_rgb(0xF5, 0x9E, 0x0B),
            brand_amber_dark: Color32::from_rgb(0xD9, 0x77, 0x06),

            modal_bg: Color32::from_rgb(0x0F, 0x17, 0x2A),
            modal_card_bg: Color32::from_rgb(0x13, 0x1E, 0x33),
            modal_input_bg: Color32::from_rgb(0x0B, 0x12, 0x20),
            modal_border: Color32::from_rgb(0x23, 0x32, 0x4D),
            accent_sky: Color32::from_rgb(0x02, 0x84, 0xC7),
            accent_sky_hover: Color32::from_rgb(0x0E, 0xA5, 0xE9),
            step1_amber: Color32::from_rgb(0xFB, 0xBF, 0x24),
            step2_sky: Color32::from_rgb(0x38, 0xBD, 0xF8),

            ok: Color32::from_rgb(0x4A, 0xDE, 0x80),
            ok_bg: Color32::from_rgb(0x14, 0x42, 0x29),
            danger: Color32::from_rgb(0xF8, 0x71, 0x71),
            danger_bg: Color32::from_rgb(0x4C, 0x1D, 0x24),
        }
    }
}

/// TablePlus circular badge background color per service kind.
pub fn service_badge_color(service: ServiceKind) -> Color32 {
    match service {
        ServiceKind::MySql => Color32::from_rgb(0xEC, 0x8C, 0x18),      // TablePlus Orange "Ms"
        ServiceKind::PostgreSql => Color32::from_rgb(0x2B, 0x8A, 0xE5), // TablePlus Blue "Pg"
        ServiceKind::Redis => Color32::from_rgb(0xDC, 0x26, 0x26),      // Red "Rd"
        ServiceKind::MongoDb => Color32::from_rgb(0x16, 0xA3, 0x4A),    // Green "Mg"
        ServiceKind::Kubernetes => Color32::from_rgb(0x32, 0x6C, 0xE5), // K8s Blue "K8"
        ServiceKind::HttpApi => Color32::from_rgb(0x8B, 0x5C, 0xF6),    // Purple "Ht"
        ServiceKind::GenericTcp => Color32::from_rgb(0x0E, 0xA5, 0xE9), // Sky "SH"
    }
}

/// TablePlus environment tag pill colors: `(background, foreground)`.
pub fn env_pill_colors(env: EnvironmentTag) -> (Color32, Color32) {
    match env {
        EnvironmentTag::Production => (
            Color32::from_rgb(0x6E, 0x26, 0x28),
            Color32::from_rgb(0xF5, 0x9E, 0x9E),
        ),
        EnvironmentTag::Staging => (
            Color32::from_rgb(0x1F, 0x46, 0x75),
            Color32::from_rgb(0x8B, 0xC4, 0xFF),
        ),
        EnvironmentTag::Development => (
            Color32::from_rgb(0x15, 0x54, 0x50),
            Color32::from_rgb(0x6E, 0xE7, 0xDF),
        ),
        EnvironmentTag::Local => (
            Color32::from_rgb(0x23, 0x4F, 0x2B),
            Color32::from_rgb(0x86, 0xEF, 0xAC),
        ),
    }
}

/// Draws a TablePlus-inspired low-poly amber emblem for the left sidebar.
pub fn paint_brand_logo(ui: &mut Ui, size: f32, palette: &AppPalette) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let p = ui.painter();
    let cx = rect.center().x;
    let cy = rect.center().y;
    let r = size * 0.44;

    // Outer origami hexagon/bridge facets
    let top = pos2(cx, cy - r);
    let right_top = pos2(cx + r * 0.88, cy - r * 0.32);
    let right_bot = pos2(cx + r * 0.68, cy + r * 0.72);
    let bot = pos2(cx, cy + r * 0.96);
    let left_bot = pos2(cx - r * 0.68, cy + r * 0.72);
    let left_top = pos2(cx - r * 0.88, cy - r * 0.32);
    let mid = pos2(cx, cy + r * 0.04);

    p.add(egui::Shape::convex_polygon(
        vec![top, right_top, mid, left_top],
        Color32::from_rgb(0xFB, 0xBF, 0x24),
        Stroke::NONE,
    ));
    p.add(egui::Shape::convex_polygon(
        vec![left_top, mid, bot, left_bot],
        palette.brand_amber,
        Stroke::NONE,
    ));
    p.add(egui::Shape::convex_polygon(
        vec![right_top, right_bot, bot, mid],
        palette.brand_amber_dark,
        Stroke::NONE,
    ));

    // Inner white tunnel arch accent
    let arch_r = r * 0.32;
    p.circle_stroke(
        pos2(cx, cy + r * 0.08),
        arch_r,
        Stroke::new(3.0_f32, Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 220)),
    );
    p.line_segment(
        [pos2(cx - arch_r * 1.45, cy + r * 0.08), pos2(cx + arch_r * 1.45, cy + r * 0.08)],
        Stroke::new(2.5_f32, Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 220)),
    );
}

/// Draws a circular TablePlus-style service badge (`Ms`, `Pg`, `K8`, etc.).
pub fn paint_service_badge(ui: &mut Ui, service: ServiceKind, diameter: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(diameter, diameter), Sense::hover());
    let painter = ui.painter();
    let bg = service_badge_color(service);
    painter.circle_filled(rect.center(), diameter * 0.48, bg);
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        service.short_badge(),
        egui::FontId::proportional(diameter * 0.42),
        Color32::WHITE,
    );
    response
}

/// Draws a Termius-style rounded-square server host badge (Ubuntu coral, VPS blue, Cloud amber, etc.).
pub fn paint_host_badge(ui: &mut Ui, kind: HostIconKind, size: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let painter = ui.painter();
    let bg = match kind {
        HostIconKind::Ubuntu => Color32::from_rgb(0xE9, 0x54, 0x3A),
        HostIconKind::Server => Color32::from_rgb(0x1D, 0x6F, 0xB8),
        HostIconKind::Cloud => Color32::from_rgb(0xD9, 0x77, 0x06),
        HostIconKind::Database => Color32::from_rgb(0x02, 0x84, 0xC7),
        HostIconKind::Storage => Color32::from_rgb(0x0F, 0x76, 0x6E),
    };
    painter.rect_filled(rect, CornerRadius::same((size * 0.26) as u8), bg);

    let c = rect.center();
    let r = size * 0.28;
    let white = Color32::WHITE;
    let stroke = Stroke::new(1.8_f32, white);

    match kind {
        HostIconKind::Ubuntu => {
            // Circle of friends (3 outer dots + ring)
            painter.circle_stroke(c, r * 0.72, stroke);
            for deg in [0.0_f32, 120.0_f32, 240.0_f32] {
                let rad = deg.to_radians();
                let pt = pos2(c.x + rad.cos() * r * 0.88, c.y + rad.sin() * r * 0.88);
                painter.circle_filled(pt, r * 0.25, white);
            }
        }
        HostIconKind::Server | HostIconKind::Storage => {
            // 2 stacked server rack units with status LEDs
            let w = r * 1.65;
            let h = r * 0.62;
            let top = Rect::from_center_size(pos2(c.x, c.y - r * 0.44), vec2(w, h));
            let bot = Rect::from_center_size(pos2(c.x, c.y + r * 0.44), vec2(w, h));
            painter.rect_stroke(top, CornerRadius::same(2), stroke, egui::StrokeKind::Inside);
            painter.rect_stroke(bot, CornerRadius::same(2), stroke, egui::StrokeKind::Inside);
            painter.circle_filled(pos2(top.left() + r * 0.36, top.center().y), 1.6, white);
            painter.circle_filled(pos2(bot.left() + r * 0.36, bot.center().y), 1.6, white);
        }
        HostIconKind::Cloud => {
            painter.circle_stroke(pos2(c.x - r * 0.38, c.y + r * 0.12), r * 0.44, stroke);
            painter.circle_stroke(pos2(c.x + r * 0.08, c.y - r * 0.14), r * 0.56, stroke);
            painter.circle_stroke(pos2(c.x + r * 0.52, c.y + r * 0.16), r * 0.36, stroke);
        }
        HostIconKind::Database => {
            let cap = Rect::from_center_size(pos2(c.x, c.y - r * 0.52), vec2(r * 1.4, r * 0.48));
            painter.rect_stroke(cap, CornerRadius::same(4), stroke, egui::StrokeKind::Inside);
            painter.line_segment([pos2(c.x - r * 0.7, c.y - r * 0.52), pos2(c.x - r * 0.7, c.y + r * 0.62)], stroke);
            painter.line_segment([pos2(c.x + r * 0.7, c.y - r * 0.52), pos2(c.x + r * 0.7, c.y + r * 0.62)], stroke);
            painter.line_segment([pos2(c.x - r * 0.7, c.y + r * 0.62), pos2(c.x + r * 0.7, c.y + r * 0.62)], stroke);
        }
    }
    response
}

/// Draws a modern pill toggle switch (matching Screenshot 1's blue/slate switches).
pub fn toggle_switch(ui: &mut Ui, on: &mut bool, accent: Color32) -> Response {
    let desired_size = Vec2::new(38.0, 21.0);
    let (rect, mut response) = ui.allocate_exact_size(desired_size, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }

    if ui.is_rect_visible(rect) {
        let how_on = ui.ctx().animate_bool_responsive(response.id, *on);
        let bg = if *on {
            accent
        } else {
            Color32::from_rgb(0x33, 0x41, 0x55)
        };
        let radius = rect.height() * 0.5;
        ui.painter().rect_filled(rect, CornerRadius::same(radius as u8), bg);

        let circle_x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), how_on);
        let center = Pos2::new(circle_x, rect.center().y);
        ui.painter().circle_filled(center, radius - 2.5, Color32::WHITE);
    }

    response
}

/// Draws a compact rounded pill badge.
pub fn pill_badge(ui: &mut Ui, text: &str, bg: Color32, fg: Color32) {
    egui::Frame::NONE
        .fill(bg)
        .corner_radius(CornerRadius::same(5))
        .inner_margin(egui::Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).size(11.0).color(fg).strong());
        });
}

/// Helper to create a clean dark-styled TextEdit rect border frame.
pub fn styled_input_frame(palette: &AppPalette) -> egui::Frame {
    egui::Frame::NONE
        .fill(palette.modal_input_bg)
        .stroke(Stroke::new(1.0_f32, palette.modal_border))
        .corner_radius(CornerRadius::same(7))
        .inner_margin(egui::Margin::symmetric(8, 6))
}

/// Configures global `egui::Visuals` for crisp dark TablePlus feel.
pub fn apply_global_visuals(ctx: &egui::Context, palette: &AppPalette) {
    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = palette.modal_bg;
    visuals.panel_fill = palette.main_bg;
    visuals.extreme_bg_color = palette.modal_input_bg;
    visuals.widgets.noninteractive.bg_fill = palette.sidebar_bg;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, palette.fg);
    visuals.widgets.inactive.bg_fill = palette.search_bg;
    visuals.widgets.inactive.weak_bg_fill = palette.search_bg;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, palette.fg);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(7);
    visuals.widgets.hovered.bg_fill = palette.row_hover;
    visuals.widgets.hovered.weak_bg_fill = palette.row_hover;
    visuals.widgets.hovered.corner_radius = CornerRadius::same(7);
    visuals.widgets.active.bg_fill = palette.accent_sky;
    visuals.widgets.active.corner_radius = CornerRadius::same(7);
    visuals.selection.bg_fill = Color32::from_rgb(0x1D, 0x4E, 0x89);
    visuals.window_corner_radius = CornerRadius::same(12);
    visuals.window_stroke = Stroke::new(1.0_f32, palette.modal_border);
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(8.0, 7.0);
    style.spacing.button_padding = Vec2::new(10.0, 5.0);
    ctx.set_style(style);
}

#[allow(dead_code)]
pub fn dimmed_backdrop(ctx: &egui::Context, screen_rect: Rect) {
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Middle,
        egui::Id::new("modal_backdrop"),
    ));
    painter.rect_filled(
        screen_rect,
        CornerRadius::ZERO,
        Color32::from_rgba_unmultiplied(0, 0, 0, 150),
    );
}
