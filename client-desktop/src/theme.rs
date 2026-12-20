use crate::backend::data_dir;
use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Mesh, Painter,
    Pos2, Rect, Shape, Stroke, Visuals,
};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

pub const FONT_BOLD: &str = "bold";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeChoice {
    System,
    Light,
    Dark,
}

impl ThemeChoice {
    pub fn label(self) -> &'static str {
        match self {
            Self::System => "Системная",
            Self::Light => "Светлая",
            Self::Dark => "Тёмная",
        }
    }

    pub fn load() -> Self {
        match fs::read_to_string(theme_path()).ok().as_deref() {
            Some("light") => Self::Light,
            Some("dark") => Self::Dark,
            _ => Self::System,
        }
    }

    pub fn save(self) {
        let val = match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        };
        let path = theme_path();
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(path, val);
    }

    pub fn is_dark(self, ctx: &egui::Context) -> bool {
        match self {
            Self::Dark => true,
            Self::Light => false,
            Self::System => matches!(ctx.system_theme(), Some(egui::Theme::Dark)),
        }
    }
}

fn theme_path() -> PathBuf {
    data_dir().join("theme.txt")
}

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub is_dark: bool,
    pub bg_top: Color32,
    pub bg_devices_mid: Color32,
    pub bg_bottom: Color32,
    pub surface: Color32,
    pub surface_high: Color32,
    pub divider: Color32,
    pub ink: Color32,
    pub ink_2: Color32,
    pub ink_3: Color32,
    pub accent: Color32,
    pub accent_active: Color32,
    pub accent_bg: Color32,
    pub online: Color32,
    pub online_bg: Color32,
    pub warn: Color32,
    pub warn_bg: Color32,
    pub purple: Color32,
    pub purple_bg: Color32,
    pub danger: Color32,
    pub orange: Color32,
    pub green: Color32,
    pub cyan: Color32,
    pub switch_off: Color32,
    pub mode_idle: Color32,
    pub nav_bg: Color32,
}

impl Palette {
    pub fn light() -> Self {
        Self {
            is_dark: false,
            bg_top: Color32::from_rgb(0xE3, 0xEA, 0xF4),
            bg_devices_mid: Color32::from_rgb(0xEA, 0xF0, 0xF7),
            bg_bottom: Color32::from_rgb(0xF1, 0xF2, 0xF6),
            surface: Color32::WHITE,
            surface_high: Color32::from_rgb(0xF7, 0xF8, 0xFA),
            divider: Color32::from_rgb(0xF0, 0xF0, 0xF3),
            ink: Color32::from_rgb(0x12, 0x13, 0x16),
            ink_2: Color32::from_rgb(0x66, 0x6A, 0x75),
            ink_3: Color32::from_rgb(0x9A, 0x9C, 0xA6),
            accent: Color32::from_rgb(0x1A, 0x6F, 0xDB),
            accent_active: Color32::from_rgb(0x2B, 0x8C, 0xF5),
            accent_bg: Color32::from_rgb(0xE4, 0xF1, 0xFF),
            online: Color32::from_rgb(0x16, 0x80, 0x4A),
            online_bg: Color32::from_rgb(0xE8, 0xF6, 0xEE),
            warn: Color32::from_rgb(0xC6, 0x5D, 0x0E),
            warn_bg: Color32::from_rgb(0xFF, 0xF1, 0xE6),
            purple: Color32::from_rgb(0x60, 0x38, 0xC9),
            purple_bg: Color32::from_rgb(0xEF, 0xEA, 0xFB),
            danger: Color32::from_rgb(0xC4, 0x2B, 0x2B),
            orange: Color32::from_rgb(0xFF, 0x6A, 0x1F),
            green: Color32::from_rgb(0x9B, 0xEA, 0x3C),
            cyan: Color32::from_rgb(0x4F, 0xE3, 0xF2),
            switch_off: Color32::from_rgb(0xDF, 0xE1, 0xE8),
            mode_idle: Color32::from_rgb(0xEB, 0xED, 0xF2),
            nav_bg: Color32::WHITE,
        }
    }

    pub fn dark() -> Self {
        Self {
            is_dark: true,
            bg_top: Color32::from_rgb(0x3B, 0x42, 0x52),
            bg_devices_mid: Color32::from_rgb(0x2B, 0x26, 0x24),
            bg_bottom: Color32::from_rgb(0x1B, 0x17, 0x16),
            surface: Color32::from_rgb(0x25, 0x2A, 0x33),
            surface_high: Color32::from_rgb(0x31, 0x37, 0x43),
            divider: Color32::from_rgb(0x3A, 0x40, 0x49),
            ink: Color32::from_rgb(0xED, 0xEF, 0xF5),
            ink_2: Color32::from_rgb(0xA8, 0xAE, 0xBC),
            ink_3: Color32::from_rgb(0x76, 0x7D, 0x8C),
            accent: Color32::from_rgb(0x5B, 0x9B, 0xF5),
            accent_active: Color32::from_rgb(0x7F, 0xB4, 0xF7),
            accent_bg: Color32::from_rgb(0x1B, 0x2C, 0x45),
            online: Color32::from_rgb(0x3D, 0xD6, 0x8C),
            online_bg: Color32::from_rgb(0x13, 0x29, 0x1F),
            warn: Color32::from_rgb(0xE3, 0xA4, 0x3A),
            warn_bg: Color32::from_rgb(0x2E, 0x24, 0x15),
            purple: Color32::from_rgb(0xB3, 0x9A, 0xF0),
            purple_bg: Color32::from_rgb(0x24, 0x1E, 0x3A),
            danger: Color32::from_rgb(0xF0, 0x62, 0x5E),
            orange: Color32::from_rgb(0xFF, 0x8B, 0x4D),
            green: Color32::from_rgb(0x9B, 0xEA, 0x3C),
            cyan: Color32::from_rgb(0x4F, 0xE3, 0xF2),
            switch_off: Color32::from_rgb(0x3A, 0x40, 0x49),
            mode_idle: Color32::from_rgb(0x31, 0x37, 0x43),
            nav_bg: Color32::from_rgb(0x1E, 0x22, 0x2A),
        }
    }

    pub fn for_dark(is_dark: bool) -> Self {
        if is_dark {
            Self::dark()
        } else {
            Self::light()
        }
    }
}

pub fn regular_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn bold_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FONT_BOLD.into()))
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    let regular_candidates: &[&str] = &[
        "C:\\Windows\\Fonts\\segoeui.ttf",
        "C:\\Windows\\Fonts\\arial.ttf",
        "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/ubuntu/Ubuntu-R.ttf",
    ];
    let bold_candidates: &[&str] = &[
        "C:\\Windows\\Fonts\\segoeuib.ttf",
        "C:\\Windows\\Fonts\\arialbd.ttf",
        "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        "/usr/share/fonts/truetype/ubuntu/Ubuntu-B.ttf",
    ];

    let regular_name = load_font(&mut fonts, "bw_regular", regular_candidates);
    let bold_name = load_font(&mut fonts, "bw_bold", bold_candidates);

    if let Some(ref reg) = regular_name {
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, reg.clone());
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .push(reg.clone());
    }

    let prop = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    let bold_family = fonts
        .families
        .entry(FontFamily::Name(FONT_BOLD.into()))
        .or_default();
    if let Some(b) = bold_name {
        bold_family.push(b);
    }
    if let Some(r) = regular_name {
        bold_family.push(r);
    }
    for f in prop {
        if !bold_family.contains(&f) {
            bold_family.push(f);
        }
    }

    ctx.set_fonts(fonts);
}

fn load_font(fonts: &mut FontDefinitions, key: &str, paths: &[&str]) -> Option<String> {
    for p in paths {
        if let Ok(bytes) = fs::read(p) {
            fonts
                .font_data
                .insert(key.to_owned(), Arc::new(FontData::from_owned(bytes)));
            return Some(key.to_owned());
        }
    }
    None
}

pub fn apply_visuals(ctx: &egui::Context, pal: Palette) {
    let mut visuals = if pal.is_dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    visuals.override_text_color = Some(pal.ink);
    visuals.panel_fill = pal.bg_bottom;
    visuals.extreme_bg_color = pal.surface_high;
    visuals.window_corner_radius = CornerRadius::same(24);
    visuals.widgets.noninteractive.bg_fill = pal.surface;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, pal.ink);
    visuals.widgets.inactive.bg_fill = pal.surface_high;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, pal.ink);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(16);
    visuals.widgets.hovered.bg_fill = pal.surface_high;
    visuals.widgets.hovered.corner_radius = CornerRadius::same(16);
    visuals.widgets.active.bg_fill = pal.accent_bg;
    visuals.widgets.active.corner_radius = CornerRadius::same(16);
    visuals.selection.bg_fill = pal.accent_bg;
    visuals.selection.stroke = Stroke::new(1.0_f32, pal.accent_active);

    ctx.style_mut(|style| {
        style.visuals = visuals;
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.scroll = egui::style::ScrollStyle::floating();
    });
}

pub fn paint_vertical_gradient(
    painter: &Painter,
    rect: Rect,
    top: Color32,
    mid: Option<(f32, Color32)>,
    bottom: Color32,
) {
    let mut mesh = Mesh::default();
    let x0 = rect.left();
    let x1 = rect.right();
    let y0 = rect.top();
    let y1 = rect.bottom();

    if let Some((frac, mid_col)) = mid {
        let ym = y0 + (y1 - y0) * frac.clamp(0.05, 0.95);
        mesh.colored_vertex(Pos2::new(x0, y0), top);
        mesh.colored_vertex(Pos2::new(x1, y0), top);
        mesh.colored_vertex(Pos2::new(x0, ym), mid_col);
        mesh.colored_vertex(Pos2::new(x1, ym), mid_col);
        mesh.colored_vertex(Pos2::new(x0, y1), bottom);
        mesh.colored_vertex(Pos2::new(x1, y1), bottom);
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(1, 3, 2);
        mesh.add_triangle(2, 3, 4);
        mesh.add_triangle(3, 5, 4);
    } else {
        mesh.colored_vertex(Pos2::new(x0, y0), top);
        mesh.colored_vertex(Pos2::new(x1, y0), top);
        mesh.colored_vertex(Pos2::new(x0, y1), bottom);
        mesh.colored_vertex(Pos2::new(x1, y1), bottom);
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(1, 3, 2);
    }

    painter.add(Shape::mesh(mesh));
}

pub fn paint_horizontal_gradient_3(
    painter: &Painter,
    rect: Rect,
    radius: u8,
    left: Color32,
    mid: Color32,
    right: Color32,
) {
    let steps = 24usize;
    let seg_w = rect.width() / steps as f32;
    painter.rect_filled(rect, CornerRadius::same(radius), mid);
    for i in 0..steps {
        let t = (i as f32 + 0.5) / steps as f32;
        let col = if t < 0.5 {
            lerp_color(left, mid, t * 2.0)
        } else {
            lerp_color(mid, right, (t - 0.5) * 2.0)
        };
        let r = Rect::from_min_size(
            Pos2::new(rect.left() + i as f32 * seg_w, rect.top()),
            egui::vec2(seg_w + 0.6, rect.height()),
        );
        let cr = if i == 0 {
            CornerRadius {
                nw: radius,
                sw: radius,
                ne: 0,
                se: 0,
            }
        } else if i == steps - 1 {
            CornerRadius {
                nw: 0,
                sw: 0,
                ne: radius,
                se: radius,
            }
        } else {
            CornerRadius::ZERO
        };
        painter.rect_filled(r, cr, col);
    }
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}
