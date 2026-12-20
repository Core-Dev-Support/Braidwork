use eframe::egui::epaint::PathStroke;
use eframe::egui::{Color32, CornerRadius, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2};
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Home,
    Devices,
    Share,
    Family,
    Settings,
    Bell,
    Plus,
    Back,
    Chevron,
    Wifi,
    Laptop,
    Phone,
    Tablet,
    Clipboard,
    Folder,
    Mirror,
    Shield,
    Cpu,
    Moon,
    Info,
    Bluetooth,
    Hotspot,
    Globe,
    Upload,
    Bolt,
    Refresh,
}

fn pt(rect: Rect, x: f32, y: f32) -> Pos2 {
    Pos2::new(
        rect.left() + rect.width() * (x / 24.0),
        rect.top() + rect.height() * (y / 24.0),
    )
}

fn line(painter: &Painter, rect: Rect, coords: &[(f32, f32)], color: Color32, width: f32) {
    let pts: Vec<Pos2> = coords.iter().map(|&(x, y)| pt(rect, x, y)).collect();
    painter.add(Shape::line(pts, PathStroke::new(width, color)));
}

fn seg(painter: &Painter, rect: Rect, a: (f32, f32), b: (f32, f32), color: Color32, width: f32) {
    painter.line_segment(
        [pt(rect, a.0, a.1), pt(rect, b.0, b.1)],
        Stroke::new(width, color),
    );
}

fn arc(
    painter: &Painter,
    center: Pos2,
    radius: f32,
    start_deg: f32,
    end_deg: f32,
    color: Color32,
    width: f32,
) {
    let steps = 16;
    let s = start_deg.to_radians();
    let e = end_deg.to_radians();
    let pts: Vec<Pos2> = (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let a = s + (e - s) * t;
            Pos2::new(center.x + radius * a.cos(), center.y + radius * a.sin())
        })
        .collect();
    painter.add(Shape::line(pts, PathStroke::new(width, color)));
}

pub fn draw_icon(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let s = (rect.width() / 24.0).max(0.5);
    let w = (1.9 * s).max(1.3);
    let stroke = Stroke::new(w, color);

    match icon {
        Icon::Home => {
            line(
                painter,
                rect,
                &[(3.5, 10.5), (12.0, 3.5), (20.5, 10.5)],
                color,
                w,
            );
            line(
                painter,
                rect,
                &[(5.5, 9.5), (5.5, 20.0), (18.5, 20.0), (18.5, 9.5)],
                color,
                w,
            );
            line(
                painter,
                rect,
                &[(9.8, 20.0), (9.8, 14.0), (14.2, 14.0), (14.2, 20.0)],
                color,
                w,
            );
        }
        Icon::Devices => {
            let r1 = Rect::from_min_max(pt(rect, 3.0, 4.5), pt(rect, 15.5, 14.5));
            painter.rect_stroke(
                r1,
                CornerRadius::same((2.0 * s) as u8),
                stroke,
                StrokeKind::Middle,
            );
            seg(painter, rect, (6.5, 18.0), (11.5, 18.0), color, w);
            let r2 = Rect::from_min_max(pt(rect, 15.5, 8.5), pt(rect, 21.2, 20.0));
            painter.rect_stroke(
                r2,
                CornerRadius::same((1.5 * s) as u8),
                stroke,
                StrokeKind::Middle,
            );
        }
        Icon::Share => {
            arc(
                painter,
                pt(rect, 12.0, 12.0),
                7.2 * s,
                -155.0,
                -25.0,
                color,
                w,
            );
            arc(
                painter,
                pt(rect, 12.0, 12.0),
                7.2 * s,
                25.0,
                155.0,
                color,
                w,
            );
            line(
                painter,
                rect,
                &[(16.0, 5.2), (19.0, 7.6), (15.5, 9.4)],
                color,
                w,
            );
            line(
                painter,
                rect,
                &[(8.0, 18.8), (5.0, 16.4), (8.5, 14.6)],
                color,
                w,
            );
        }
        Icon::Family => {
            painter.circle_stroke(pt(rect, 9.2, 7.5), 3.3 * s, stroke);
            arc(
                painter,
                pt(rect, 9.2, 19.5),
                6.2 * s,
                -165.0,
                -15.0,
                color,
                w,
            );
            painter.circle_stroke(pt(rect, 17.2, 8.5), 2.4 * s, stroke);
            arc(
                painter,
                pt(rect, 17.2, 19.2),
                4.6 * s,
                -110.0,
                -20.0,
                color,
                w,
            );
        }
        Icon::Settings => {
            painter.circle_stroke(pt(rect, 12.0, 12.0), 3.3 * s, stroke);
            painter.circle_stroke(pt(rect, 12.0, 12.0), 7.2 * s, stroke);
            for i in 0..8 {
                let a = i as f32 * (TAU / 8.0);
                let c = pt(rect, 12.0, 12.0);
                let p0 = Pos2::new(c.x + 7.2 * s * a.cos(), c.y + 7.2 * s * a.sin());
                let p1 = Pos2::new(c.x + 9.5 * s * a.cos(), c.y + 9.5 * s * a.sin());
                painter.line_segment([p0, p1], Stroke::new(w * 1.15, color));
            }
        }
        Icon::Bell => {
            arc(painter, pt(rect, 12.0, 9.8), 5.6 * s, -180.0, 0.0, color, w);
            line(
                painter,
                rect,
                &[(6.4, 9.8), (5.0, 16.8), (19.0, 16.8), (17.6, 9.8)],
                color,
                w,
            );
            arc(
                painter,
                pt(rect, 12.0, 17.2),
                2.2 * s,
                10.0,
                170.0,
                color,
                w,
            );
        }
        Icon::Plus => {
            seg(painter, rect, (12.0, 5.0), (12.0, 19.0), color, w);
            seg(painter, rect, (5.0, 12.0), (19.0, 12.0), color, w);
        }
        Icon::Back => {
            line(
                painter,
                rect,
                &[(15.0, 5.5), (8.5, 12.0), (15.0, 18.5)],
                color,
                w,
            );
        }
        Icon::Chevron => {
            line(
                painter,
                rect,
                &[(9.0, 6.0), (15.0, 12.0), (9.0, 18.0)],
                color,
                w,
            );
        }
        Icon::Wifi => {
            arc(
                painter,
                pt(rect, 12.0, 18.0),
                11.2 * s,
                -140.0,
                -40.0,
                color,
                w,
            );
            arc(
                painter,
                pt(rect, 12.0, 18.0),
                7.2 * s,
                -138.0,
                -42.0,
                color,
                w,
            );
            arc(
                painter,
                pt(rect, 12.0, 18.0),
                3.6 * s,
                -135.0,
                -45.0,
                color,
                w,
            );
            painter.circle_filled(pt(rect, 12.0, 18.6), 1.3 * s, color);
        }
        Icon::Laptop => {
            let r = Rect::from_min_max(pt(rect, 3.8, 5.0), pt(rect, 20.2, 16.2));
            painter.rect_stroke(
                r,
                CornerRadius::same((2.0 * s) as u8),
                stroke,
                StrokeKind::Middle,
            );
            seg(painter, rect, (2.2, 19.2), (21.8, 19.2), color, w);
        }
        Icon::Phone => {
            let r = Rect::from_min_max(pt(rect, 6.5, 2.8), pt(rect, 17.5, 21.2));
            painter.rect_stroke(
                r,
                CornerRadius::same((2.4 * s) as u8),
                stroke,
                StrokeKind::Middle,
            );
            painter.circle_filled(pt(rect, 12.0, 18.2), 1.0 * s, color);
        }
        Icon::Tablet => {
            let r = Rect::from_min_max(pt(rect, 4.5, 2.8), pt(rect, 19.5, 21.2));
            painter.rect_stroke(
                r,
                CornerRadius::same((2.2 * s) as u8),
                stroke,
                StrokeKind::Middle,
            );
            painter.circle_filled(pt(rect, 12.0, 18.2), 1.0 * s, color);
        }
        Icon::Clipboard => {
            let r = Rect::from_min_max(pt(rect, 5.5, 4.5), pt(rect, 18.5, 20.5));
            painter.rect_stroke(
                r,
                CornerRadius::same((2.0 * s) as u8),
                stroke,
                StrokeKind::Middle,
            );
            let top = Rect::from_min_max(pt(rect, 9.0, 2.5), pt(rect, 15.0, 6.0));
            painter.rect_stroke(
                top,
                CornerRadius::same((1.2 * s) as u8),
                stroke,
                StrokeKind::Middle,
            );
            seg(painter, rect, (8.8, 11.2), (15.2, 11.2), color, w * 0.9);
            seg(painter, rect, (8.8, 15.2), (13.4, 15.2), color, w * 0.9);
        }
        Icon::Folder => {
            line(
                painter,
                rect,
                &[
                    (3.2, 7.2),
                    (9.0, 7.2),
                    (11.2, 9.4),
                    (20.8, 9.4),
                    (20.8, 19.2),
                    (3.2, 19.2),
                    (3.2, 7.2),
                ],
                color,
                w,
            );
        }
        Icon::Mirror => {
            let r = Rect::from_min_max(pt(rect, 2.8, 4.5), pt(rect, 21.2, 16.5));
            painter.rect_stroke(
                r,
                CornerRadius::same((2.0 * s) as u8),
                stroke,
                StrokeKind::Middle,
            );
            seg(painter, rect, (12.0, 16.5), (12.0, 20.0), color, w);
            seg(painter, rect, (8.0, 20.0), (16.0, 20.0), color, w);
        }
        Icon::Shield => {
            line(
                painter,
                rect,
                &[
                    (12.0, 3.0),
                    (19.5, 5.8),
                    (19.5, 11.6),
                    (17.4, 16.4),
                    (12.0, 20.8),
                    (6.6, 16.4),
                    (4.5, 11.6),
                    (4.5, 5.8),
                    (12.0, 3.0),
                ],
                color,
                w,
            );
        }
        Icon::Cpu => {
            let r = Rect::from_min_max(pt(rect, 6.2, 6.2), pt(rect, 17.8, 17.8));
            painter.rect_stroke(
                r,
                CornerRadius::same((2.0 * s) as u8),
                stroke,
                StrokeKind::Middle,
            );
            for v in [9.2, 14.8] {
                seg(painter, rect, (v, 3.2), (v, 6.2), color, w);
                seg(painter, rect, (v, 17.8), (v, 20.8), color, w);
                seg(painter, rect, (3.2, v), (6.2, v), color, w);
                seg(painter, rect, (17.8, v), (20.8, v), color, w);
            }
        }
        Icon::Moon => {
            arc(
                painter,
                pt(rect, 12.2, 12.2),
                7.8 * s,
                30.0,
                300.0,
                color,
                w,
            );
            arc(painter, pt(rect, 15.8, 8.8), 6.2 * s, 60.0, 220.0, color, w);
        }
        Icon::Info => {
            painter.circle_stroke(pt(rect, 12.0, 12.0), 8.6 * s, stroke);
            seg(painter, rect, (12.0, 11.2), (12.0, 16.4), color, w);
            painter.circle_filled(pt(rect, 12.0, 7.9), 1.15 * s, color);
        }
        Icon::Bluetooth => {
            line(
                painter,
                rect,
                &[
                    (7.0, 7.5),
                    (17.0, 16.5),
                    (12.0, 20.8),
                    (12.0, 3.2),
                    (17.0, 7.5),
                    (7.0, 16.5),
                ],
                color,
                w,
            );
        }
        Icon::Hotspot => {
            painter.circle_filled(pt(rect, 12.0, 12.0), 2.1 * s, color);
            arc(
                painter,
                pt(rect, 12.0, 12.0),
                5.6 * s,
                -45.0,
                45.0,
                color,
                w,
            );
            arc(
                painter,
                pt(rect, 12.0, 12.0),
                5.6 * s,
                135.0,
                225.0,
                color,
                w,
            );
            arc(
                painter,
                pt(rect, 12.0, 12.0),
                8.8 * s,
                -45.0,
                45.0,
                color,
                w,
            );
            arc(
                painter,
                pt(rect, 12.0, 12.0),
                8.8 * s,
                135.0,
                225.0,
                color,
                w,
            );
        }
        Icon::Globe => {
            painter.circle_stroke(pt(rect, 12.0, 12.0), 8.6 * s, stroke);
            seg(painter, rect, (3.4, 12.0), (20.6, 12.0), color, w * 0.9);
            painter.add(Shape::ellipse_stroke(
                pt(rect, 12.0, 12.0),
                Vec2::new(4.1 * s, 8.6 * s),
                Stroke::new(w * 0.85, color),
            ));
        }
        Icon::Upload => {
            line(
                painter,
                rect,
                &[(4.0, 15.5), (4.0, 19.5), (20.0, 19.5), (20.0, 15.5)],
                color,
                w,
            );
            seg(painter, rect, (12.0, 15.0), (12.0, 4.5), color, w);
            line(
                painter,
                rect,
                &[(7.5, 9.0), (12.0, 4.5), (16.5, 9.0)],
                color,
                w,
            );
        }
        Icon::Bolt => {
            line(
                painter,
                rect,
                &[
                    (13.5, 2.5),
                    (5.5, 13.5),
                    (11.8, 13.5),
                    (10.5, 21.5),
                    (18.5, 10.5),
                    (12.2, 10.5),
                    (13.5, 2.5),
                ],
                color,
                w,
            );
        }
        Icon::Refresh => {
            arc(
                painter,
                pt(rect, 12.0, 12.0),
                7.5 * s,
                -140.0,
                140.0,
                color,
                w,
            );
            line(
                painter,
                rect,
                &[(5.5, 4.5), (6.5, 8.8), (10.8, 7.6)],
                color,
                w,
            );
        }
    }
}
