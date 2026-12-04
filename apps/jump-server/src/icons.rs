//! Crisp vector icons rendered directly via `egui::Painter` (inspired by `velox/apps/velox/src/icons.rs`).
//! Eliminates all missing-glyph tofu boxes (`□`) across macOS, Linux, and Windows.

use eframe::egui::{
    self, Color32, CornerRadius, FontId, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2, pos2, vec2,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconKind {
    Database,
    Clock,
    Folder,
    FolderPlus,
    Search,
    Lock,
    Key,
    Trash,
    Duplicate,
    Eye,
    EyeOff,
    Sparkle,
    Close,
    Refresh,
    Stop,
    DotFilled,
    DotHollow,
    Check,
    Warning,
    Terminal,
    Plus,
}

/// Paints a crisp vector icon centered inside `rect` using `color`.
pub fn paint_icon(painter: &egui::Painter, rect: Rect, kind: IconKind, color: Color32) {
    let stroke = Stroke::new(1.4_f32, color);
    let thin = Stroke::new(1.15_f32, color);
    let c = rect.center();
    let s = rect.width().min(rect.height()) * 0.42;

    match kind {
        IconKind::Database => {
            // Cylinder stack (top cap + mid band + bottom band)
            let w = s * 0.78;
            let top_y = c.y - s * 0.62;
            let mid_y = c.y + s * 0.04;
            let bot_y = c.y + s * 0.66;
            let cap = Rect::from_center_size(pos2(c.x, top_y), vec2(w * 2.0, s * 0.46));
            painter.rect_stroke(cap, CornerRadius::same(4), stroke, egui::StrokeKind::Inside);
            painter.line_segment([pos2(c.x - w, top_y), pos2(c.x - w, bot_y)], stroke);
            painter.line_segment([pos2(c.x + w, top_y), pos2(c.x + w, bot_y)], stroke);
            painter.line_segment([pos2(c.x - w, mid_y), pos2(c.x + w, mid_y)], thin);
            painter.line_segment([pos2(c.x - w, bot_y), pos2(c.x + w, bot_y)], stroke);
        }
        IconKind::Clock => {
            painter.circle_stroke(c, s * 0.82, stroke);
            painter.line_segment([c, pos2(c.x, c.y - s * 0.48)], stroke);
            painter.line_segment([c, pos2(c.x + s * 0.38, c.y + s * 0.16)], stroke);
        }
        IconKind::Folder => {
            let pts = vec![
                pos2(c.x - s * 0.85, c.y - s * 0.65),
                pos2(c.x - s * 0.22, c.y - s * 0.65),
                pos2(c.x - s * 0.02, c.y - s * 0.40),
                pos2(c.x + s * 0.85, c.y - s * 0.40),
                pos2(c.x + s * 0.85, c.y + s * 0.68),
                pos2(c.x - s * 0.85, c.y + s * 0.68),
            ];
            painter.add(egui::Shape::closed_line(pts, stroke));
        }
        IconKind::FolderPlus => {
            let pts = vec![
                pos2(c.x - s * 0.88, c.y - s * 0.65),
                pos2(c.x - s * 0.24, c.y - s * 0.65),
                pos2(c.x - s * 0.04, c.y - s * 0.40),
                pos2(c.x + s * 0.88, c.y - s * 0.40),
                pos2(c.x + s * 0.88, c.y + s * 0.68),
                pos2(c.x - s * 0.88, c.y + s * 0.68),
            ];
            painter.add(egui::Shape::closed_line(pts, thin));
            // Small '+' inside folder body
            let pc = pos2(c.x, c.y + s * 0.14);
            let pr = s * 0.30;
            painter.line_segment([pos2(pc.x - pr, pc.y), pos2(pc.x + pr, pc.y)], stroke);
            painter.line_segment([pos2(pc.x, pc.y - pr), pos2(pc.x, pc.y + pr)], stroke);
        }
        IconKind::Search => {
            let lens = pos2(c.x - s * 0.14, c.y - s * 0.14);
            let r = s * 0.56;
            painter.circle_stroke(lens, r, stroke);
            painter.line_segment(
                [
                    pos2(lens.x + r * 0.72, lens.y + r * 0.72),
                    pos2(c.x + s * 0.85, c.y + s * 0.85),
                ],
                stroke,
            );
        }
        IconKind::Lock => {
            // Padlock body
            let body = Rect::from_min_max(
                pos2(c.x - s * 0.68, c.y - s * 0.08),
                pos2(c.x + s * 0.68, c.y + s * 0.82),
            );
            painter.rect_stroke(body, CornerRadius::same(2), stroke, egui::StrokeKind::Inside);
            // Shackle arch
            let shackle = vec![
                pos2(c.x - s * 0.40, c.y - s * 0.08),
                pos2(c.x - s * 0.40, c.y - s * 0.52),
                pos2(c.x - s * 0.18, c.y - s * 0.78),
                pos2(c.x + s * 0.18, c.y - s * 0.78),
                pos2(c.x + s * 0.40, c.y - s * 0.52),
                pos2(c.x + s * 0.40, c.y - s * 0.08),
            ];
            painter.add(egui::Shape::line(shackle, stroke));
            // Keyhole dot
            painter.circle_filled(pos2(c.x, c.y + s * 0.36), s * 0.13, color);
        }
        IconKind::Key => {
            // Diagonal key (bow bottom-left, shaft to top-right, teeth)
            let bow = pos2(c.x - s * 0.36, c.y + s * 0.34);
            let r = s * 0.36;
            painter.circle_stroke(bow, r, stroke);
            let start = pos2(bow.x + r * 0.72, bow.y - r * 0.72);
            let tip = pos2(c.x + s * 0.78, c.y - s * 0.76);
            painter.line_segment([start, tip], stroke);
            // Teeth
            let t1 = pos2(c.x + s * 0.52, c.y - s * 0.50);
            painter.line_segment([t1, pos2(t1.x + s * 0.24, t1.y + s * 0.24)], thin);
            let t2 = pos2(c.x + s * 0.28, c.y - s * 0.26);
            painter.line_segment([t2, pos2(t2.x + s * 0.18, t2.y + s * 0.18)], thin);
        }
        IconKind::Trash => {
            // Top lid bar + handle
            painter.line_segment(
                [pos2(c.x - s * 0.78, c.y - s * 0.52), pos2(c.x + s * 0.78, c.y - s * 0.52)],
                stroke,
            );
            painter.line_segment(
                [pos2(c.x - s * 0.28, c.y - s * 0.80), pos2(c.x + s * 0.28, c.y - s * 0.80)],
                stroke,
            );
            painter.line_segment(
                [pos2(c.x - s * 0.28, c.y - s * 0.80), pos2(c.x - s * 0.28, c.y - s * 0.52)],
                thin,
            );
            painter.line_segment(
                [pos2(c.x + s * 0.28, c.y - s * 0.80), pos2(c.x + s * 0.28, c.y - s * 0.52)],
                thin,
            );
            // Bin trapezoid
            let bin = vec![
                pos2(c.x - s * 0.60, c.y - s * 0.52),
                pos2(c.x - s * 0.48, c.y + s * 0.78),
                pos2(c.x + s * 0.48, c.y + s * 0.78),
                pos2(c.x + s * 0.60, c.y - s * 0.52),
            ];
            painter.add(egui::Shape::line(bin, stroke));
            // Inner ribs
            painter.line_segment(
                [pos2(c.x - s * 0.18, c.y - s * 0.22), pos2(c.x - s * 0.14, c.y + s * 0.48)],
                thin,
            );
            painter.line_segment(
                [pos2(c.x + s * 0.18, c.y - s * 0.22), pos2(c.x + s * 0.14, c.y + s * 0.48)],
                thin,
            );
        }
        IconKind::Duplicate => {
            let back = Rect::from_min_max(
                pos2(c.x - s * 0.74, c.y - s * 0.78),
                pos2(c.x + s * 0.28, c.y + s * 0.34),
            );
            let front = Rect::from_min_max(
                pos2(c.x - s * 0.24, c.y - s * 0.30),
                pos2(c.x + s * 0.78, c.y + s * 0.82),
            );
            painter.rect_stroke(back, CornerRadius::same(2), thin, egui::StrokeKind::Inside);
            painter.rect_stroke(front, CornerRadius::same(2), stroke, egui::StrokeKind::Inside);
        }
        IconKind::Eye | IconKind::EyeOff => {
            let top = vec![
                pos2(c.x - s * 0.88, c.y),
                pos2(c.x - s * 0.40, c.y - s * 0.52),
                pos2(c.x + s * 0.40, c.y - s * 0.52),
                pos2(c.x + s * 0.88, c.y),
            ];
            let bot = vec![
                pos2(c.x - s * 0.88, c.y),
                pos2(c.x - s * 0.40, c.y + s * 0.52),
                pos2(c.x + s * 0.40, c.y + s * 0.52),
                pos2(c.x + s * 0.88, c.y),
            ];
            painter.add(egui::Shape::line(top, stroke));
            painter.add(egui::Shape::line(bot, stroke));
            painter.circle_stroke(c, s * 0.26, stroke);
            if kind == IconKind::EyeOff {
                painter.line_segment(
                    [pos2(c.x - s * 0.75, c.y + s * 0.70), pos2(c.x + s * 0.75, c.y - s * 0.70)],
                    stroke,
                );
            }
        }
        IconKind::Sparkle => {
            // 4-point star
            let pts = vec![
                pos2(c.x, c.y - s * 0.88),
                pos2(c.x + s * 0.22, c.y - s * 0.22),
                pos2(c.x + s * 0.88, c.y),
                pos2(c.x + s * 0.22, c.y + s * 0.22),
                pos2(c.x, c.y + s * 0.88),
                pos2(c.x - s * 0.22, c.y + s * 0.22),
                pos2(c.x - s * 0.88, c.y),
                pos2(c.x - s * 0.22, c.y - s * 0.22),
            ];
            painter.add(egui::Shape::closed_line(pts, stroke));
        }
        IconKind::Close => {
            let d = s * 0.62;
            painter.line_segment([pos2(c.x - d, c.y - d), pos2(c.x + d, c.y + d)], stroke);
            painter.line_segment([pos2(c.x + d, c.y - d), pos2(c.x - d, c.y + d)], stroke);
        }
        IconKind::Refresh => {
            // Circular arc with arrowhead
            let r = s * 0.72;
            let mut pts = Vec::with_capacity(14);
            for step in 0..=12 {
                let deg = -40.0_f32 + (step as f32) * (290.0_f32 / 12.0_f32);
                let rad = deg.to_radians();
                pts.push(pos2(c.x + rad.cos() * r, c.y + rad.sin() * r));
            }
            if let Some(&tip) = pts.last() {
                painter.add(egui::Shape::line(pts, stroke));
                painter.line_segment([tip, pos2(tip.x - s * 0.34, tip.y - s * 0.04)], stroke);
                painter.line_segment([tip, pos2(tip.x + s * 0.04, tip.y + s * 0.34)], stroke);
            }
        }
        IconKind::Stop => {
            let box_rect = Rect::from_center_size(c, Vec2::splat(s * 1.15));
            painter.rect_filled(box_rect, CornerRadius::same(2), color);
        }
        IconKind::DotFilled => {
            painter.circle_filled(c, s * 0.45, color);
        }
        IconKind::DotHollow => {
            painter.circle_stroke(c, s * 0.45, stroke);
        }
        IconKind::Check => {
            let pts = vec![
                pos2(c.x - s * 0.72, c.y + s * 0.02),
                pos2(c.x - s * 0.16, c.y + s * 0.58),
                pos2(c.x + s * 0.78, c.y - s * 0.56),
            ];
            painter.add(egui::Shape::line(pts, Stroke::new(1.7_f32, color)));
        }
        IconKind::Warning => {
            let tri = vec![
                pos2(c.x, c.y - s * 0.80),
                pos2(c.x + s * 0.84, c.y + s * 0.72),
                pos2(c.x - s * 0.84, c.y + s * 0.72),
            ];
            painter.add(egui::Shape::closed_line(tri, stroke));
            painter.line_segment([pos2(c.x, c.y - s * 0.24), pos2(c.x, c.y + s * 0.26)], stroke);
            painter.circle_filled(pos2(c.x, c.y + s * 0.48), s * 0.10, color);
        }
        IconKind::Terminal => {
            let chevron = vec![
                pos2(c.x - s * 0.78, c.y - s * 0.48),
                pos2(c.x - s * 0.12, c.y),
                pos2(c.x - s * 0.78, c.y + s * 0.48),
            ];
            painter.add(egui::Shape::line(chevron, stroke));
            painter.line_segment(
                [pos2(c.x + s * 0.08, c.y + s * 0.48), pos2(c.x + s * 0.82, c.y + s * 0.48)],
                stroke,
            );
        }
        IconKind::Plus => {
            let d = s * 0.68;
            painter.line_segment([pos2(c.x - d, c.y), pos2(c.x + d, c.y)], Stroke::new(1.7_f32, color));
            painter.line_segment([pos2(c.x, c.y - d), pos2(c.x, c.y + d)], Stroke::new(1.7_f32, color));
        }
    }
}

/// Allocates and paints a non-interactive inline vector icon.
pub fn inline_icon(ui: &mut Ui, kind: IconKind, size: f32, color: Color32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_icon(ui.painter(), rect, kind, color);
    response
}

/// Renders a clickable square/rounded icon-only button with hover highlight.
#[allow(clippy::too_many_arguments)]
pub fn icon_button(
    ui: &mut Ui,
    kind: IconKind,
    button_size: Vec2,
    icon_size: f32,
    color: Color32,
    fill: Color32,
    border: Stroke,
    rounding: CornerRadius,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(button_size, Sense::click());
    let bg = if response.hovered() {
        if fill == Color32::TRANSPARENT {
            Color32::from_rgba_unmultiplied(255, 255, 255, 18)
        } else {
            fill.linear_multiply(1.18)
        }
    } else {
        fill
    };
    if bg != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, rounding, bg);
    }
    if border != Stroke::NONE {
        ui.painter()
            .rect_stroke(rect, rounding, border, egui::StrokeKind::Inside);
    }
    let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(icon_size));
    let fg = if response.hovered() {
        Color32::WHITE
    } else {
        color
    };
    paint_icon(ui.painter(), icon_rect, kind, fg);
    response
}

/// Renders a crisp rounded button containing a vector icon + text label.
#[allow(clippy::too_many_arguments)]
pub fn icon_text_button(
    ui: &mut Ui,
    kind: IconKind,
    icon_color: Color32,
    text: &str,
    font_size: f32,
    text_color: Color32,
    fill: Color32,
    border: Stroke,
    rounding: CornerRadius,
    min_size: Vec2,
) -> Response {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), FontId::proportional(font_size), text_color);
    let icon_sz = (font_size + 2.0).clamp(12.0, 16.0);
    let gap = 6.0;
    let pad_x = 12.0;
    let content_w = icon_sz + gap + galley.size().x;
    let total_w = (content_w + pad_x * 2.0).max(min_size.x);
    let total_h = (galley.size().y + 10.0).max(min_size.y);

    let (rect, response) = ui.allocate_exact_size(vec2(total_w, total_h), Sense::click());
    let bg = if response.hovered() {
        if fill == Color32::TRANSPARENT {
            Color32::from_rgba_unmultiplied(255, 255, 255, 18)
        } else {
            fill.linear_multiply(1.12)
        }
    } else {
        fill
    };
    if bg != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, rounding, bg);
    }
    if border != Stroke::NONE {
        ui.painter()
            .rect_stroke(rect, rounding, border, egui::StrokeKind::Inside);
    }

    let start_x = rect.center().x - content_w * 0.5;
    let icon_center = Pos2::new(start_x + icon_sz * 0.5, rect.center().y);
    let icon_rect = Rect::from_center_size(icon_center, Vec2::splat(icon_sz));
    paint_icon(ui.painter(), icon_rect, kind, icon_color);

    let text_pos = Pos2::new(
        start_x + icon_sz + gap,
        rect.center().y - galley.size().y * 0.5,
    );
    ui.painter().galley(text_pos, galley, text_color);

    response
}

/// Renders a compact rounded pill badge with a crisp vector dot/icon + label.
pub fn icon_pill_badge(
    ui: &mut Ui,
    kind: IconKind,
    text: &str,
    bg: Color32,
    fg: Color32,
) {
    egui::Frame::NONE
        .fill(bg)
        .corner_radius(CornerRadius::same(5))
        .inner_margin(egui::Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                inline_icon(ui, kind, 11.0, fg);
                ui.label(egui::RichText::new(text).size(11.0).color(fg).strong());
            });
        });
}
