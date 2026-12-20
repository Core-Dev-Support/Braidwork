use crate::icons::{draw_icon, Icon};
use crate::theme::{bold_font, regular_font, Palette};
use eframe::egui::epaint::PathStroke;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, Frame, Margin, Pos2, Rect, Response, Sense,
    Shape, Ui, Vec2,
};
use std::f32::consts::{FRAC_PI_2, TAU};

#[derive(Clone, Copy, Debug)]
pub enum Tone {
    Blue,
    Green,
    Purple,
    Orange,
    Neutral,
}

impl Tone {
    pub fn colors(self, pal: Palette) -> (Color32, Color32) {
        match self {
            Self::Blue => (pal.accent_bg, pal.accent),
            Self::Green => (pal.online_bg, pal.online),
            Self::Purple => (pal.purple_bg, pal.purple),
            Self::Orange => (pal.warn_bg, pal.warn),
            Self::Neutral => (pal.surface_high, pal.ink_2),
        }
    }
}

pub fn icon_tile(ui: &mut Ui, icon: Icon, tone: Tone, size: f32, radius: u8, pal: Palette) {
    let (bg, fg) = tone.colors(pal);
    icon_tile_custom(ui, icon, bg, fg, size, radius);
}

pub fn icon_tile_custom(ui: &mut Ui, icon: Icon, bg: Color32, fg: Color32, size: f32, radius: u8) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(radius), bg);
    let pad = size * 0.25;
    draw_icon(ui.painter(), rect.shrink(pad), icon, fg);
}

pub fn bw_card<R>(
    ui: &mut Ui,
    radius: u8,
    fill: Color32,
    pad_h: i8,
    pad_v: i8,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> R {
    Frame::new()
        .fill(fill)
        .corner_radius(CornerRadius::same(radius))
        .inner_margin(Margin::symmetric(pad_h, pad_v))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add_contents(ui)
        })
        .inner
}

pub fn icon_button(ui: &mut Ui, icon: Icon, color: Color32, tooltip: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(42.0), Sense::click());
    if resp.hovered() {
        ui.painter().circle_filled(
            rect.center(),
            20.0,
            Color32::from_rgba_unmultiplied(128, 134, 148, 36),
        );
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    draw_icon(ui.painter(), rect.shrink(10.0), icon, color);
    resp.on_hover_text(tooltip)
}

pub fn status_chip(ui: &mut Ui, text: &str, bg: Color32, fg: Color32, dot: Option<Color32>) {
    Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::symmetric(10, 5))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if let Some(dcol) = dot {
                    let (drect, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                    ui.painter().circle_filled(drect.center(), 4.0, dcol);
                }
                ui.label(egui::RichText::new(text).font(bold_font(12.0)).color(fg));
            });
        });
}

pub fn bw_switch(ui: &mut Ui, checked: &mut bool, pal: Palette) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(52.0, 32.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if resp.clicked() {
        *checked = !*checked;
        resp.mark_changed();
    }
    let anim = ui.ctx().animate_bool(resp.id, *checked);
    let bg = if *checked {
        pal.accent_active
    } else {
        pal.switch_off
    };
    ui.painter().rect_filled(rect, CornerRadius::same(16), bg);
    let thumb_x = rect.left() + 16.0 + anim * 20.0;
    ui.painter()
        .circle_filled(Pos2::new(thumb_x, rect.center().y), 12.0, Color32::WHITE);
    resp
}

pub fn primary_button(ui: &mut Ui, text: &str, icon: Option<Icon>, pal: Palette) -> Response {
    pill_button(ui, text, icon, pal.accent_active, Color32::WHITE, 50.0)
}

pub fn secondary_button(ui: &mut Ui, text: &str, icon: Option<Icon>, pal: Palette) -> Response {
    pill_button(ui, text, icon, pal.surface, pal.ink, 46.0)
}

fn pill_button(
    ui: &mut Ui,
    text: &str,
    icon: Option<Icon>,
    bg: Color32,
    fg: Color32,
    height: f32,
) -> Response {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, height), Sense::click());
    let fill = if resp.hovered() {
        Color32::from_rgba_unmultiplied(bg.r(), bg.g(), bg.b(), bg.a().saturating_sub(18))
    } else {
        bg
    };
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    ui.painter()
        .rect_filled(rect, CornerRadius::same((height / 2.0) as u8), fill);

    let font = bold_font(15.0);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font.clone(), fg);
    let icon_w = if icon.is_some() { 26.0 } else { 0.0 };
    let total_w = icon_w + galley.size().x;
    let start_x = rect.center().x - total_w * 0.5;
    if let Some(ic) = icon {
        let ir =
            Rect::from_center_size(Pos2::new(start_x + 9.0, rect.center().y), Vec2::splat(18.0));
        draw_icon(ui.painter(), ir, ic, fg);
    }
    ui.painter().text(
        Pos2::new(start_x + icon_w + galley.size().x * 0.5, rect.center().y),
        Align2::CENTER_CENTER,
        text,
        font,
        fg,
    );
    resp
}

pub fn row_divider(ui: &mut Ui, pal: Palette, indent: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(
        Rect::from_min_max(Pos2::new(rect.left() + indent, rect.top()), rect.max),
        CornerRadius::ZERO,
        pal.divider,
    );
}

pub fn section_title(ui: &mut Ui, text: &str, color: Color32) {
    ui.add_space(16.0);
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        ui.label(egui::RichText::new(text).font(bold_font(13.0)).color(color));
    });
    ui.add_space(6.0);
}

pub fn section_heading(ui: &mut Ui, text: &str, color: Color32) {
    ui.add_space(18.0);
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        ui.label(egui::RichText::new(text).font(bold_font(20.0)).color(color));
    });
    ui.add_space(8.0);
}

pub fn dashed_add_button(ui: &mut Ui, label: &str, pal: Palette) -> Response {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 54.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let dash_col = if pal.is_dark {
        Color32::from_rgb(0x4D, 0x54, 0x62)
    } else {
        Color32::from_rgb(0xC2, 0xC8, 0xD4)
    };
    let fg = if pal.is_dark {
        Color32::from_rgb(0xC2, 0xC5, 0xCE)
    } else {
        pal.ink_2
    };
    if resp.hovered() {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(20),
            Color32::from_rgba_unmultiplied(128, 134, 148, 22),
        );
    }
    let r = 20.0_f32;
    let dash = 8.0_f32;
    let gap = 6.0_f32;
    let stroke = egui::Stroke::new(1.5_f32, dash_col);
    let draw_dashed = |a: Pos2, b: Pos2| {
        let dir = b - a;
        let len = dir.length();
        if len <= 0.1 {
            return;
        }
        let u = dir / len;
        let mut t = 0.0;
        while t < len {
            let t2 = (t + dash).min(len);
            ui.painter().line_segment([a + u * t, a + u * t2], stroke);
            t += dash + gap;
        }
    };
    draw_dashed(
        Pos2::new(rect.left() + r, rect.top()),
        Pos2::new(rect.right() - r, rect.top()),
    );
    draw_dashed(
        Pos2::new(rect.left() + r, rect.bottom()),
        Pos2::new(rect.right() - r, rect.bottom()),
    );
    draw_dashed(
        Pos2::new(rect.left(), rect.top() + r),
        Pos2::new(rect.left(), rect.bottom() - r),
    );
    draw_dashed(
        Pos2::new(rect.right(), rect.top() + r),
        Pos2::new(rect.right(), rect.bottom() - r),
    );
    let font = bold_font(15.0);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), fg);
    let total_w = 24.0 + galley.size().x;
    let sx = rect.center().x - total_w * 0.5;
    let ir = Rect::from_center_size(Pos2::new(sx + 8.0, rect.center().y), Vec2::splat(18.0));
    draw_icon(ui.painter(), ir, Icon::Plus, fg);
    ui.painter().text(
        Pos2::new(sx + 24.0 + galley.size().x * 0.5, rect.center().y),
        Align2::CENTER_CENTER,
        label,
        font,
        fg,
    );
    resp
}

pub fn activity_rings(
    ui: &mut Ui,
    size: f32,
    progresses: [f32; 3],
    colors: [Color32; 3],
    center_top: &str,
    center_val: &str,
) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let center = rect.center();
    let radii = [size * 0.40, size * 0.30, size * 0.20];
    let stroke_w = size * 0.072;
    let track = Color32::from_rgba_unmultiplied(255, 255, 255, 26);

    for (i, &r) in radii.iter().enumerate() {
        ui.painter()
            .circle_stroke(center, r, egui::Stroke::new(stroke_w, track));
        let p = progresses[i].clamp(0.0, 1.0);
        if p > 0.005 {
            let steps = ((p * 64.0).ceil() as usize).max(8);
            let pts: Vec<Pos2> = (0..=steps)
                .map(|k| {
                    let t = k as f32 / steps as f32;
                    let a = -FRAC_PI_2 + t * p * TAU;
                    Pos2::new(center.x + r * a.cos(), center.y + r * a.sin())
                })
                .collect();
            let first = pts[0];
            let last = pts[pts.len() - 1];
            ui.painter()
                .add(Shape::line(pts, PathStroke::new(stroke_w, colors[i])));
            ui.painter().circle_filled(first, stroke_w * 0.5, colors[i]);
            ui.painter().circle_filled(last, stroke_w * 0.5, colors[i]);
        }
    }

    ui.painter().text(
        Pos2::new(center.x, center.y - 11.0),
        Align2::CENTER_CENTER,
        center_top,
        regular_font(12.5),
        Color32::from_rgb(0xB4, 0xB7, 0xC0),
    );
    ui.painter().text(
        Pos2::new(center.x, center.y + 12.0),
        Align2::CENTER_CENTER,
        center_val,
        bold_font(22.0),
        Color32::WHITE,
    );
}
