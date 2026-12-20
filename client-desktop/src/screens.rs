use crate::backend::{AppSnapshot, PeerDto, UiCommand};
use crate::icons::{draw_icon, Icon};
use crate::storage;
use crate::theme::{bold_font, paint_horizontal_gradient_3, regular_font, Palette, ThemeChoice};
use crate::widgets::{
    activity_rings, bw_card, bw_switch, dashed_add_button, icon_button, icon_tile,
    icon_tile_custom, primary_button, row_divider, secondary_button, section_heading,
    section_title, status_chip, Tone,
};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, Frame, Margin, Pos2, Rect, Sense, TextEdit,
    Ui, Vec2,
};
use std::path::Path;
use std::sync::mpsc;
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Home,
    Devices,
    Share,
    Family,
    Settings,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SubScreen {
    Device(String),
    Clipboard,
    Files,
    Notifs,
    Mirror,
    Pair,
    Network,
    Security,
    Background,
    Appearance,
    Core,
    About,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceFilter {
    All,
    Online,
    Nearby,
    Offline,
}

pub struct UiState {
    pub tab: Tab,
    pub sub: Option<SubScreen>,
    pub filter: DeviceFilter,
    pub mode: u8,
    pub ble_on: bool,
    pub soft_ap_on: bool,
    pub theme: ThemeChoice,
    pub autostart: bool,
    pub clip_input: String,
    pub pair_ip: String,
    pub pair_port: String,
    pub toast: Option<(String, Instant)>,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            tab: Tab::Home,
            sub: None,
            filter: DeviceFilter::All,
            mode: 0,
            ble_on: false,
            soft_ap_on: false,
            theme: ThemeChoice::load(),
            autostart: storage::is_autostart_enabled(),
            clip_input: String::new(),
            pair_ip: String::new(),
            pair_port: "42424".to_string(),
            toast: None,
        }
    }
}

impl UiState {
    pub fn show_toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now()));
    }

    pub fn active_drop_target(&self) -> String {
        if let Some(SubScreen::Device(ref id)) = self.sub {
            id.clone()
        } else {
            "all".to_string()
        }
    }
}

pub fn render_content(
    ui: &mut Ui,
    state: &mut UiState,
    snap: &AppSnapshot,
    tx: &mpsc::Sender<UiCommand>,
    pal: Palette,
) {
    if let Some(sub) = state.sub.clone() {
        render_sub(ui, state, sub, snap, tx, pal);
        return;
    }

    match state.tab {
        Tab::Home => render_home(ui, state, snap, pal),
        Tab::Devices => render_devices(ui, state, snap, pal),
        Tab::Share => render_share(ui, state, snap, pal),
        Tab::Family => render_family(ui, state, snap, tx, pal),
        Tab::Settings => render_settings(ui, state, snap, pal),
    }
}

fn render_home(ui: &mut Ui, state: &mut UiState, snap: &AppSnapshot, pal: Palette) {
    let online_count = snap.peers.iter().filter(|p| p.connected).count();

    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(
                egui::RichText::new("Моя семья")
                    .font(bold_font(30.0))
                    .color(pal.ink),
            );
            ui.label(
                egui::RichText::new(device_count_label(snap.peers.len()))
                    .font(regular_font(14.5))
                    .color(pal.ink_2),
            );
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
            if icon_button(ui, Icon::Plus, pal.ink, "Подключить устройство").clicked()
            {
                state.sub = Some(SubScreen::Pair);
            }
            if icon_button(ui, Icon::Bell, pal.ink, "Уведомления").clicked() {
                state.sub = Some(SubScreen::Notifs);
            }
        });
    });

    ui.add_space(10.0);
    ui.horizontal(|ui| {
        let (irect, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
        draw_icon(ui.painter(), irect, Icon::Wifi, pal.ink);
        let port = if snap.lan_port == 0 {
            "—".to_string()
        } else {
            snap.lan_port.to_string()
        };
        ui.label(
            egui::RichText::new(format!("Локальная сеть · {port}"))
                .font(regular_font(13.0))
                .color(pal.ink),
        );
        ui.label(
            egui::RichText::new(format!("•  {online_count} прямых соединений"))
                .font(regular_font(13.0))
                .color(pal.ink_2),
        );
    });

    ui.add_space(14.0);
    bw_card(ui, 28, pal.surface, 14, 18, |ui| {
        ui.horizontal(|ui| {
            icon_tile(ui, Icon::Laptop, Tone::Blue, 62.0, 18, pal);
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new(&snap.name)
                        .font(bold_font(20.0))
                        .color(pal.ink),
                );
                ui.add_space(2.0);
                ui.label(
                    egui::RichText::new("Это устройство · ключи в порядке")
                        .font(regular_font(13.5))
                        .color(pal.ink_2),
                );
            });
        });

        ui.add_space(20.0);
        let col_w = ui.available_width() / 3.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for (idx, label, icon) in [
                (0u8, "Авто", Icon::Wifi),
                (1u8, "LAN", Icon::Laptop),
                (2u8, "Интернет", Icon::Globe),
            ] {
                let active = state.mode == idx;
                let bg = if active { pal.accent } else { pal.mode_idle };
                let fg = if active { Color32::WHITE } else { pal.ink };
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(col_w, 96.0), Sense::click());
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if resp.clicked() {
                    state.mode = idx;
                }
                let center = Pos2::new(rect.center().x, rect.top() + 34.0);
                ui.painter().circle_filled(center, 33.0, bg);
                draw_icon(
                    ui.painter(),
                    Rect::from_center_size(center, Vec2::splat(28.0)),
                    icon,
                    fg,
                );
                ui.painter().text(
                    Pos2::new(rect.center().x, rect.top() + 80.0),
                    Align2::CENTER_CENTER,
                    label,
                    regular_font(13.5),
                    pal.ink,
                );
            }
        });

        ui.add_space(14.0);
        let half_w = (ui.available_width() - 12.0) * 0.5;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            if channel_pill(
                ui,
                half_w,
                Icon::Bluetooth,
                "Рядом (BLE)",
                state.ble_on,
                pal,
            ) {
                state.ble_on = !state.ble_on;
            }
            if channel_pill(
                ui,
                half_w,
                Icon::Hotspot,
                "Точка доступа",
                state.soft_ap_on,
                pal,
            ) {
                state.soft_ap_on = !state.soft_ap_on;
            }
        });
    });

    ui.add_space(16.0);
    bw_card(ui, 28, pal.surface, 8, 16, |ui| {
        let q_w = ui.available_width() * 0.25;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for (label, icon, tone, sub) in [
                ("Буфер", Icon::Clipboard, Tone::Orange, SubScreen::Clipboard),
                ("Файлы", Icon::Folder, Tone::Green, SubScreen::Files),
                ("Уведомления", Icon::Bell, Tone::Purple, SubScreen::Notifs),
                ("Зеркало", Icon::Mirror, Tone::Blue, SubScreen::Mirror),
            ] {
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(q_w, 82.0), Sense::click());
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if resp.clicked() {
                    state.sub = Some(sub);
                }
                let (tbg, tfg) = tone.colors(pal);
                let center = Pos2::new(rect.center().x, rect.top() + 28.0);
                ui.painter().circle_filled(center, 26.0, tbg);
                draw_icon(
                    ui.painter(),
                    Rect::from_center_size(center, Vec2::splat(24.0)),
                    icon,
                    tfg,
                );
                ui.painter().text(
                    Pos2::new(rect.center().x, rect.top() + 68.0),
                    Align2::CENTER_CENTER,
                    label,
                    regular_font(12.0),
                    pal.ink,
                );
            }
        });
    });

    section_heading(ui, "Последняя активность", pal.ink);
    if snap.activity.is_empty() {
        bw_card(ui, 24, pal.surface, 18, 22, |ui| {
            ui.vertical_centered(|ui| {
                ui.label(
                    egui::RichText::new("Пока ничего не происходило")
                        .font(bold_font(16.0))
                        .color(pal.ink),
                );
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(
                        "Ядро готово: ключи созданы, шифрование работает. Откройте Braidwork на телефоне в той же сети Wi-Fi.",
                    )
                    .font(regular_font(13.0))
                    .color(pal.ink_2),
                );
            });
        });
    } else {
        bw_card(ui, 24, pal.surface, 0, 4, |ui| {
            for (i, a) in snap.activity.iter().take(6).enumerate() {
                if i > 0 {
                    row_divider(ui, pal, 68.0);
                }
                let (icon, tone) = match a.kind.as_str() {
                    "online" => (Icon::Wifi, Tone::Green),
                    "clipboard" => (Icon::Clipboard, Tone::Orange),
                    "file" => (Icon::Folder, Tone::Blue),
                    "notif" => (Icon::Bell, Tone::Purple),
                    _ => (Icon::Info, Tone::Neutral),
                };
                static_row(ui, Some((icon, tone)), &a.title, &a.subtitle, &a.time, pal);
            }
        });
    }
}

fn channel_pill(ui: &mut Ui, width: f32, icon: Icon, label: &str, on: bool, pal: Palette) -> bool {
    let bg = if on { pal.accent_bg } else { pal.surface_high };
    let fg = if on { pal.accent } else { pal.ink };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 54.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    ui.painter().rect_filled(rect, CornerRadius::same(27), bg);
    let font = bold_font(14.0);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), fg);
    let total_w = 26.0 + galley.size().x;
    let sx = rect.center().x - total_w * 0.5;
    draw_icon(
        ui.painter(),
        Rect::from_center_size(Pos2::new(sx + 9.0, rect.center().y), Vec2::splat(20.0)),
        icon,
        fg,
    );
    ui.painter().text(
        Pos2::new(sx + 26.0 + galley.size().x * 0.5, rect.center().y),
        Align2::CENTER_CENTER,
        label,
        font,
        fg,
    );
    resp.clicked()
}

fn render_devices(ui: &mut Ui, state: &mut UiState, snap: &AppSnapshot, pal: Palette) {
    let online_n = snap.peers.iter().filter(|p| p.connected).count();
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(
                egui::RichText::new("Устройства семьи")
                    .font(bold_font(28.0))
                    .color(pal.ink),
            );
            ui.label(
                egui::RichText::new(format!("{online_n} в сети · {} всего", snap.peers.len()))
                    .font(regular_font(14.5))
                    .color(pal.ink_2),
            );
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
            if icon_button(ui, Icon::Plus, pal.ink, "Подключить по IP").clicked() {
                state.sub = Some(SubScreen::Pair);
            }
        });
    });

    ui.add_space(12.0);
    ui.horizontal(|ui| {
        for (f, label) in [
            (DeviceFilter::All, "Все"),
            (DeviceFilter::Online, "В сети"),
            (DeviceFilter::Nearby, "Рядом"),
            (DeviceFilter::Offline, "Офлайн"),
        ] {
            let active = state.filter == f;
            let bg = if active {
                if pal.is_dark {
                    Color32::from_rgb(0x3A, 0x42, 0x50)
                } else {
                    pal.accent
                }
            } else {
                pal.surface
            };
            let fg = if active { Color32::WHITE } else { pal.ink_2 };
            let btn = Frame::new()
                .fill(bg)
                .corner_radius(CornerRadius::same(20))
                .inner_margin(Margin::symmetric(16, 9))
                .show(ui, |ui| {
                    ui.label(egui::RichText::new(label).font(bold_font(13.5)).color(fg));
                })
                .response
                .interact(Sense::click());
            if btn.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if btn.clicked() {
                state.filter = f;
            }
        }
    });

    if !snap.problem.is_empty() {
        ui.add_space(12.0);
        bw_card(ui, 20, pal.warn_bg, 14, 12, |ui| {
            ui.label(
                egui::RichText::new("Ошибка транспорта")
                    .font(bold_font(14.0))
                    .color(pal.danger),
            );
            ui.label(
                egui::RichText::new(&snap.problem)
                    .font(regular_font(12.5))
                    .color(pal.ink),
            );
        });
    }

    let filtered: Vec<&PeerDto> = snap
        .peers
        .iter()
        .filter(|p| match state.filter {
            DeviceFilter::All => true,
            DeviceFilter::Online => p.connected,
            DeviceFilter::Nearby => !p.connected,
            DeviceFilter::Offline => false,
        })
        .collect();

    ui.add_space(14.0);
    if filtered.is_empty() {
        bw_card(ui, 24, pal.surface, 18, 28, |ui| {
            ui.vertical_centered(|ui| {
                ui.label(
                    egui::RichText::new("Устройств не найдено")
                        .font(bold_font(16.0))
                        .color(pal.ink),
                );
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(
                        "Убедитесь, что смартфон и ПК в одной сети Wi-Fi и приложение Braidwork запущено.",
                    )
                    .font(regular_font(13.0))
                    .color(pal.ink_2),
                );
            });
        });
    } else {
        let cols = if ui.available_width() > 640.0 { 3 } else { 2 };
        let gap = 12.0;
        let card_w = (ui.available_width() - gap * (cols as f32 - 1.0)) / cols as f32;
        for row in filtered.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for p in row {
                    if device_tile_card(ui, card_w, p, pal) {
                        state.sub = Some(SubScreen::Device(p.id.clone()));
                    }
                }
            });
            ui.add_space(gap);
        }
    }
    ui.add_space(4.0);
    if dashed_add_button(ui, "Добавить устройство", pal).clicked() {
        state.sub = Some(SubScreen::Pair);
    }
}

fn device_tile_card(ui: &mut Ui, width: f32, p: &PeerDto, pal: Palette) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 146.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    ui.painter()
        .rect_filled(rect, CornerRadius::same(24), pal.surface);

    ui.painter().text(
        Pos2::new(rect.left() + 16.0, rect.top() + 26.0),
        Align2::LEFT_CENTER,
        &p.name,
        bold_font(16.0),
        pal.ink,
    );

    let fresh = p.connected && p.pulse_fresh;
    let time = ui.ctx().input(|i| i.time) as f32;
    let pulse = (time * 3.0).sin() * 0.5 + 0.5;
    let dot_r = if fresh {
        4.2 + pulse * 1.4
    } else if p.connected {
        3.0
    } else {
        3.5
    };
    let dot_col = if fresh {
        pal.online
    } else if p.connected {
        Color32::from_rgb(0xB9, 0xC4, 0xBE)
    } else {
        Color32::from_rgb(0x6C, 0x70, 0x7B)
    };
    ui.painter().circle_filled(
        Pos2::new(rect.left() + 20.0, rect.top() + 50.0),
        dot_r,
        dot_col,
    );
    let st = if p.connected {
        "На связи"
    } else {
        "Рядом, не подключено"
    };
    ui.painter().text(
        Pos2::new(rect.left() + 30.0, rect.top() + 50.0),
        Align2::LEFT_CENTER,
        st,
        regular_font(12.0),
        pal.ink_2,
    );

    let (tbg, tfg) = if p.connected {
        (pal.online_bg, pal.online)
    } else {
        (pal.accent_bg, pal.accent)
    };
    let tile = Rect::from_min_size(
        Pos2::new(rect.left() + 16.0, rect.bottom() - 62.0),
        Vec2::splat(46.0),
    );
    ui.painter().rect_filled(tile, CornerRadius::same(14), tbg);
    draw_icon(
        ui.painter(),
        tile.shrink(10.0),
        peer_icon(&p.device_kind),
        tfg,
    );

    if let Some(pct) = p.battery_percent {
        let batt = if p.charging {
            format!("{pct}% ⚡")
        } else {
            format!("{pct}%")
        };
        ui.painter().text(
            Pos2::new(rect.right() - 16.0, rect.bottom() - 46.0),
            Align2::RIGHT_CENTER,
            batt,
            bold_font(12.5),
            pal.ink_2,
        );
    }
    let tag = match p.trust_status.as_str() {
        "trusted" => "В семье",
        "changed" => "Ключ!",
        _ => "",
    };
    if !tag.is_empty() {
        ui.painter().text(
            Pos2::new(rect.right() - 16.0, rect.bottom() - 24.0),
            Align2::RIGHT_CENTER,
            tag,
            bold_font(11.5),
            if p.trust_status == "changed" {
                pal.danger
            } else {
                pal.online
            },
        );
    }
    resp.clicked()
}

fn render_share(ui: &mut Ui, state: &mut UiState, snap: &AppSnapshot, pal: Palette) {
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("Обмен")
                .font(bold_font(30.0))
                .color(Color32::WHITE),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
            if icon_button(ui, Icon::Plus, Color32::WHITE, "Подключить устройство").clicked()
            {
                state.sub = Some(SubScreen::Pair);
            }
        });
    });

    let active_n = snap
        .transfers
        .iter()
        .filter(|t| t.status == "active" || t.status == "verifying")
        .count();
    let max_speed = snap
        .transfers
        .iter()
        .map(|t| t.speed_bps)
        .max()
        .unwrap_or(0);
    let any_online = snap.peers.iter().any(|p| p.connected);
    let c_prog = (snap.stats.clipboard_count as f32 / 10.0).min(1.0);
    let f_prog = (snap.stats.files_count as f32 / 5.0).min(1.0);
    let q_prog = if active_n > 0 {
        0.65
    } else if snap.stats.bytes_total > 0 {
        0.2
    } else {
        0.0
    };

    ui.add_space(6.0);
    ui.vertical_centered(|ui| {
        activity_rings(
            ui,
            242.0,
            [c_prog, f_prog, q_prog],
            [pal.orange, pal.green, pal.cyan],
            "Сегодня",
            &format_bytes(snap.stats.bytes_total),
        );
    });

    ui.add_space(12.0);
    let dark_card = Color32::from_rgb(0x1C, 0x1C, 0x1F);
    let div_col = Color32::from_rgb(0x34, 0x34, 0x3A);
    let muted = Color32::from_rgb(0xB4, 0xB7, 0xC0);

    bw_card(ui, 26, dark_card, 16, 16, |ui| {
        let cell_w = ui.available_width() / 3.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for (title, val, unit, icon, col, sub) in [
                (
                    "Буфер",
                    snap.stats.clipboard_count.to_string(),
                    "записей",
                    Icon::Clipboard,
                    pal.orange,
                    SubScreen::Clipboard,
                ),
                (
                    "Файлы",
                    snap.stats.files_count.to_string(),
                    "штук",
                    Icon::Folder,
                    pal.green,
                    SubScreen::Files,
                ),
                (
                    "Уведом.",
                    snap.notifications.len().to_string(),
                    "шт.",
                    Icon::Bell,
                    pal.cyan,
                    SubScreen::Notifs,
                ),
            ] {
                let (r, resp) = ui.allocate_exact_size(Vec2::new(cell_w, 72.0), Sense::click());
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if resp.clicked() {
                    state.sub = Some(sub);
                }
                draw_icon(
                    ui.painter(),
                    Rect::from_center_size(
                        Pos2::new(r.left() + 12.0, r.top() + 14.0),
                        Vec2::splat(16.0),
                    ),
                    icon,
                    col,
                );
                ui.painter().text(
                    Pos2::new(r.left() + 26.0, r.top() + 14.0),
                    Align2::LEFT_CENTER,
                    title,
                    regular_font(12.5),
                    muted,
                );
                ui.painter().text(
                    Pos2::new(r.left() + 4.0, r.top() + 42.0),
                    Align2::LEFT_CENTER,
                    val,
                    bold_font(22.0),
                    Color32::WHITE,
                );
                ui.painter().text(
                    Pos2::new(r.left() + 4.0, r.top() + 62.0),
                    Align2::LEFT_CENTER,
                    unit,
                    regular_font(11.5),
                    muted,
                );
            }
        });

        ui.add_space(10.0);
        let (dr, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
        ui.painter().rect_filled(dr, CornerRadius::ZERO, div_col);

        let (qr, qresp) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 46.0), Sense::click());
        if qresp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if qresp.clicked() {
            state.sub = Some(SubScreen::Files);
        }
        draw_icon(
            ui.painter(),
            Rect::from_center_size(Pos2::new(qr.left() + 12.0, qr.center().y), Vec2::splat(19.0)),
            Icon::Upload,
            pal.cyan,
        );
        let q_text = if active_n > 0 {
            format!("Передач сейчас ({active_n})")
        } else {
            "Очередь отправки (0)".to_string()
        };
        ui.painter().text(
            Pos2::new(qr.left() + 30.0, qr.center().y),
            Align2::LEFT_CENTER,
            q_text,
            bold_font(15.0),
            Color32::WHITE,
        );
        draw_icon(
            ui.painter(),
            Rect::from_center_size(Pos2::new(qr.right() - 10.0, qr.center().y), Vec2::splat(16.0)),
            Icon::Chevron,
            muted,
        );
    });

    ui.add_space(12.0);
    let card_w = (ui.available_width() - 12.0) * 0.5;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;

        // Связь
        let (lr, _) = ui.allocate_exact_size(Vec2::new(card_w, 174.0), Sense::hover());
        ui.painter()
            .rect_filled(lr, CornerRadius::same(26), dark_card);
        let l_icon_c = Pos2::new(lr.left() + 34.0, lr.top() + 34.0);
        ui.painter()
            .circle_filled(l_icon_c, 18.0, Color32::from_rgb(0x3A, 0x6B, 0xFF));
        draw_icon(
            ui.painter(),
            Rect::from_center_size(l_icon_c, Vec2::splat(19.0)),
            Icon::Wifi,
            Color32::WHITE,
        );
        ui.painter().text(
            Pos2::new(lr.left() + 16.0, lr.top() + 74.0),
            Align2::LEFT_CENTER,
            "Связь",
            bold_font(19.0),
            Color32::WHITE,
        );
        ui.painter().text(
            Pos2::new(lr.left() + 16.0, lr.top() + 98.0),
            Align2::LEFT_CENTER,
            if any_online {
                "Задержка < 12 мс"
            } else {
                "Нет канала"
            },
            regular_font(13.0),
            muted,
        );
        let bar = Rect::from_min_max(
            Pos2::new(lr.left() + 16.0, lr.bottom() - 48.0),
            Pos2::new(lr.right() - 16.0, lr.bottom() - 35.0),
        );
        paint_horizontal_gradient_3(
            ui.painter(),
            bar,
            6,
            Color32::from_rgb(0xFF, 0x5A, 0x5A),
            Color32::from_rgb(0xFF, 0xC2, 0x47),
            Color32::from_rgb(0x3D, 0xDC, 0x84),
        );
        let notch_x = if any_online {
            bar.right() - 18.0
        } else {
            bar.left() + 18.0
        };
        ui.painter().rect_filled(
            Rect::from_center_size(Pos2::new(notch_x, bar.center().y), Vec2::new(6.0, 20.0)),
            CornerRadius::same(3),
            Color32::WHITE,
        );
        ui.painter().text(
            Pos2::new(lr.left() + 16.0, lr.bottom() - 18.0),
            Align2::LEFT_CENTER,
            "Плохо",
            regular_font(12.0),
            muted,
        );
        ui.painter().text(
            Pos2::new(lr.right() - 16.0, lr.bottom() - 18.0),
            Align2::RIGHT_CENTER,
            "Отлично",
            regular_font(12.0),
            muted,
        );

        // Скорость
        let (rr, _) = ui.allocate_exact_size(Vec2::new(card_w, 174.0), Sense::hover());
        ui.painter()
            .rect_filled(rr, CornerRadius::same(26), dark_card);
        let r_icon_c = Pos2::new(rr.left() + 34.0, rr.top() + 34.0);
        ui.painter()
            .circle_filled(r_icon_c, 18.0, Color32::from_rgb(0x12, 0xA8, 0xB8));
        draw_icon(
            ui.painter(),
            Rect::from_center_size(r_icon_c, Vec2::splat(19.0)),
            Icon::Bolt,
            Color32::WHITE,
        );
        ui.painter().text(
            Pos2::new(rr.left() + 16.0, rr.top() + 74.0),
            Align2::LEFT_CENTER,
            "Скорость",
            bold_font(19.0),
            Color32::WHITE,
        );
        ui.painter().text(
            Pos2::new(rr.left() + 16.0, rr.top() + 98.0),
            Align2::LEFT_CENTER,
            if max_speed > 0 {
                format!("{}/с", format_bytes(max_speed))
            } else {
                "Готов к обмену".to_string()
            },
            regular_font(13.0),
            muted,
        );
        let bars: [f32; 16] = [
            10.0, 14.0, 22.0, 18.0, 30.0, 26.0, 16.0, 12.0, 24.0, 34.0, 40.0, 28.0, 20.0, 26.0,
            36.0, 30.0,
        ];
        let bw = (rr.width() - 32.0 - 15.0 * 3.0) / 16.0;
        let base_y = rr.bottom() - 16.0;
        for (i, bh) in bars.iter().enumerate() {
            let col = if i > 11 && any_online {
                pal.cyan
            } else {
                Color32::from_rgb(0x2C, 0x7F, 0x89)
            };
            let br = Rect::from_min_max(
                Pos2::new(rr.left() + 16.0 + i as f32 * (bw + 3.0), base_y - bh),
                Pos2::new(rr.left() + 16.0 + i as f32 * (bw + 3.0) + bw, base_y),
            );
            ui.painter().rect_filled(br, CornerRadius::same(2), col);
        }
    });
}

fn render_family(
    ui: &mut Ui,
    state: &mut UiState,
    snap: &AppSnapshot,
    tx: &mpsc::Sender<UiCommand>,
    pal: Palette,
) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(
                egui::RichText::new("Семья")
                    .font(bold_font(30.0))
                    .color(pal.ink),
            );
            ui.label(
                egui::RichText::new("Устройства связаны напрямую")
                    .font(regular_font(14.5))
                    .color(pal.ink_2),
            );
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
            if icon_button(ui, Icon::Plus, pal.ink, "Пригласить").clicked() {
                state.sub = Some(SubScreen::Pair);
            }
        });
    });

    ui.add_space(16.0);
    bw_card(ui, 28, pal.surface, 18, 20, |ui| {
        ui.horizontal(|ui| {
            if snap.trusted_devices.is_empty() {
                ui.label(
                    egui::RichText::new("Пока нет участников")
                        .font(bold_font(15.0))
                        .color(pal.ink_2),
                );
            } else {
                let tones = [
                    (pal.accent_bg, pal.accent),
                    (pal.online_bg, pal.online),
                    (pal.purple_bg, pal.purple),
                    (pal.warn_bg, pal.warn),
                ];
                for (i, td) in snap.trusted_devices.iter().take(5).enumerate() {
                    let (bg, fg) = tones[i % tones.len()];
                    let (ar, _) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::hover());
                    ui.painter().circle_filled(ar.center(), 19.0, bg);
                    let ch = td
                        .name
                        .chars()
                        .next()
                        .unwrap_or('?')
                        .to_uppercase()
                        .to_string();
                    ui.painter().text(
                        ar.center(),
                        Align2::CENTER_CENTER,
                        ch,
                        bold_font(16.0),
                        fg,
                    );
                }
            }
        });
        ui.add_space(12.0);
        ui.label(
            egui::RichText::new("Семья")
                .font(bold_font(22.0))
                .color(pal.ink),
        );
        ui.label(
            egui::RichText::new(format!(
                "{} участников · {} устройств",
                snap.trusted_devices.len(),
                snap.peers.len()
            ))
            .font(regular_font(14.0))
            .color(pal.ink_2),
        );
        ui.add_space(16.0);
        if primary_button(ui, "Пригласить устройство", Some(Icon::Plus), pal).clicked() {
            state.sub = Some(SubScreen::Pair);
        }
    });

    section_heading(ui, "Участники", pal.ink);
    if snap.trusted_devices.is_empty() {
        bw_card(ui, 24, pal.surface, 18, 22, |ui| {
            ui.vertical_centered(|ui| {
                ui.label(
                    egui::RichText::new("Участников пока нет")
                        .font(bold_font(15.5))
                        .color(pal.ink),
                );
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(
                        "Устройство попадает в семью один раз: его вводит тот, кому вы доверяете.",
                    )
                    .font(regular_font(13.0))
                    .color(pal.ink_2),
                );
            });
        });
    } else {
        bw_card(ui, 24, pal.surface, 0, 4, |ui| {
            for (i, td) in snap.trusted_devices.iter().enumerate() {
                if i > 0 {
                    row_divider(ui, pal, 68.0);
                }
                ui.horizontal(|ui| {
                    ui.add_space(14.0);
                    let tone = if td.online { Tone::Green } else { Tone::Purple };
                    icon_tile(ui, Icon::Shield, tone, 36.0, 11, pal);
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new(&td.name)
                                .font(bold_font(14.5))
                                .color(pal.ink),
                        );
                        ui.label(
                            egui::RichText::new(format!(
                                "{} · {}",
                                td.fingerprint,
                                if td.online {
                                    "На связи"
                                } else {
                                    "Не в сети"
                                }
                            ))
                            .font(regular_font(12.0))
                            .color(pal.ink_2),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_space(12.0);
                        if ui
                            .button(
                                egui::RichText::new("Забыть")
                                    .font(regular_font(12.0))
                                    .color(pal.danger),
                            )
                            .clicked()
                        {
                            let _ = tx.send(UiCommand::ForgetPeer { id: td.id.clone() });
                            state.show_toast("Устройство удалено из семьи");
                        }
                    });
                });
                ui.add_space(6.0);
            }
        });
    }

    let nearby: Vec<&PeerDto> = snap
        .peers
        .iter()
        .filter(|p| p.trust_status != "trusted")
        .collect();
    if !nearby.is_empty() {
        section_title(ui, "Рядом (не сопряжены)", pal.ink_2);
        bw_card(ui, 24, pal.surface, 0, 4, |ui| {
            for (i, p) in nearby.iter().enumerate() {
                if i > 0 {
                    row_divider(ui, pal, 68.0);
                }
                ui.horizontal(|ui| {
                    ui.add_space(14.0);
                    icon_tile(ui, peer_icon(&p.device_kind), Tone::Blue, 36.0, 11, pal);
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new(&p.name)
                                .font(bold_font(14.5))
                                .color(pal.ink),
                        );
                        ui.label(
                            egui::RichText::new(&p.fingerprint)
                                .font(egui::FontId::monospace(11.5))
                                .color(pal.ink_2),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_space(12.0);
                        if ui
                            .button(
                                egui::RichText::new("Сопрячь")
                                    .font(bold_font(12.0))
                                    .color(pal.accent),
                            )
                            .clicked()
                        {
                            let _ = tx.send(UiCommand::TrustPeer {
                                id: p.id.clone(),
                                fingerprint: p.fingerprint.clone(),
                            });
                            state.show_toast("Устройство добавлено в семью");
                        }
                    });
                });
                ui.add_space(6.0);
            }
        });
    }

    section_heading(ui, "Сеть семьи", pal.ink);
    bw_card(ui, 24, pal.surface, 0, 4, |ui| {
        if nav_row(
            ui,
            Some((Icon::Refresh, Tone::Blue)),
            "Адреса устройств",
            "Обновлены только что",
            "",
            pal,
        ) {
            state.sub = Some(SubScreen::Network);
        }
        row_divider(ui, pal, 68.0);
        if nav_row(
            ui,
            Some((Icon::Shield, Tone::Purple)),
            "Доверие и ключи",
            "Локальное хранилище отпечатков",
            "",
            pal,
        ) {
            state.sub = Some(SubScreen::Security);
        }
        row_divider(ui, pal, 68.0);
        if nav_row(
            ui,
            Some((Icon::Globe, Tone::Green)),
            "Маршруты",
            "LAN · Noise XX",
            "",
            pal,
        ) {
            state.sub = Some(SubScreen::Network);
        }
    });
}

fn render_settings(ui: &mut Ui, state: &mut UiState, snap: &AppSnapshot, pal: Palette) {
    ui.label(
        egui::RichText::new("Настройки")
            .font(bold_font(30.0))
            .color(pal.ink),
    );
    ui.add_space(16.0);

    // Карточка профиля как в SettingsScreen.kt
    bw_card(ui, 28, pal.surface, 16, 16, |ui| {
        let resp = ui
            .horizontal(|ui| {
                let (ar, _) = ui.allocate_exact_size(Vec2::splat(60.0), Sense::hover());
                ui.painter()
                    .circle_filled(ar.center(), 30.0, Color32::from_rgb(0xDC, 0xEB, 0xFF));
                let init = snap
                    .name
                    .chars()
                    .next()
                    .unwrap_or('B')
                    .to_uppercase()
                    .to_string();
                ui.painter().text(
                    ar.center(),
                    Align2::CENTER_CENTER,
                    init,
                    bold_font(24.0),
                    Color32::from_rgb(0x1A, 0x5C, 0xB8),
                );
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new(&snap.name)
                            .font(bold_font(19.0))
                            .color(pal.ink),
                    );
                    ui.label(
                        egui::RichText::new("Это устройство · Локальная сеть")
                            .font(regular_font(13.0))
                            .color(pal.ink_2),
                    );
                    ui.label(
                        egui::RichText::new(format!(
                            "Идентификатор устройства: {}",
                            shorten_id(&snap.device_id)
                        ))
                        .font(regular_font(12.0))
                        .color(pal.ink_2),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (cr, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                    draw_icon(ui.painter(), cr, Icon::Chevron, pal.ink_3);
                });
            })
            .response
            .interact(Sense::click());
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if resp.clicked() {
            state.tab = Tab::Family;
        }
    });

    ui.add_space(16.0);
    bw_card(ui, 24, pal.surface, 0, 4, |ui| {
        if nav_row(
            ui,
            Some((Icon::Wifi, Tone::Blue)),
            "Сеть и соединение",
            "",
            &format!("Порт {}", snap.lan_port),
            pal,
        ) {
            state.sub = Some(SubScreen::Network);
        }
        row_divider(ui, pal, 68.0);
        if nav_row(
            ui,
            Some((Icon::Shield, Tone::Purple)),
            "Безопасность и ключи",
            "",
            "Noise XX",
            pal,
        ) {
            state.sub = Some(SubScreen::Security);
        }
        row_divider(ui, pal, 68.0);
        if nav_row(
            ui,
            Some((Icon::Cpu, Tone::Green)),
            "Фоновая работа",
            "",
            if state.autostart {
                "Автозапуск"
            } else {
                "Вручную"
            },
            pal,
        ) {
            state.autostart = storage::is_autostart_enabled();
            state.sub = Some(SubScreen::Background);
        }
    });

    section_title(ui, "Обмен", pal.ink_2);
    bw_card(ui, 24, pal.surface, 0, 4, |ui| {
        if nav_row(
            ui,
            Some((Icon::Clipboard, Tone::Orange)),
            "Буфер обмена",
            "",
            if snap.clipboard_sync {
                "Вкл."
            } else {
                "Выкл."
            },
            pal,
        ) {
            state.sub = Some(SubScreen::Clipboard);
        }
        row_divider(ui, pal, 68.0);
        if nav_row(
            ui,
            Some((Icon::Folder, Tone::Green)),
            "Файлы и хранилище",
            "",
            &format_bytes(snap.stats.bytes_total),
            pal,
        ) {
            state.sub = Some(SubScreen::Files);
        }
        row_divider(ui, pal, 68.0);
        if nav_row(
            ui,
            Some((Icon::Bell, Tone::Purple)),
            "Уведомления",
            "",
            if snap.desktop_notifications {
                "Вкл."
            } else {
                "Выкл."
            },
            pal,
        ) {
            state.sub = Some(SubScreen::Notifs);
        }
        row_divider(ui, pal, 68.0);
        if nav_row(
            ui,
            Some((Icon::Mirror, Tone::Blue)),
            "Зеркало экрана",
            "",
            "Выкл.",
            pal,
        ) {
            state.sub = Some(SubScreen::Mirror);
        }
    });

    section_title(ui, "Приложение", pal.ink_2);
    bw_card(ui, 24, pal.surface, 0, 4, |ui| {
        if nav_row(
            ui,
            Some((Icon::Moon, Tone::Neutral)),
            "Внешний вид",
            "",
            state.theme.label(),
            pal,
        ) {
            state.sub = Some(SubScreen::Appearance);
        }
        row_divider(ui, pal, 68.0);
        if nav_row(
            ui,
            Some((Icon::Cpu, Tone::Neutral)),
            "Ядро и диагностика",
            "",
            &snap.core_version,
            pal,
        ) {
            state.sub = Some(SubScreen::Core);
        }
        row_divider(ui, pal, 68.0);
        if nav_row(
            ui,
            Some((Icon::Info, Tone::Neutral)),
            "О приложении",
            "",
            "",
            pal,
        ) {
            state.sub = Some(SubScreen::About);
        }
    });
}

fn render_sub(
    ui: &mut Ui,
    state: &mut UiState,
    sub: SubScreen,
    snap: &AppSnapshot,
    tx: &mpsc::Sender<UiCommand>,
    pal: Palette,
) {
    match sub {
        SubScreen::Device(peer_id) => {
            let Some(p) = snap.peers.iter().find(|x| x.id == peer_id) else {
                state.sub = None;
                return;
            };
            sub_header(
                ui,
                state,
                &p.name,
                if p.connected {
                    "На связи"
                } else {
                    "Рядом, канал не установлен"
                },
                pal,
            );
            bw_card(ui, 26, pal.surface, 14, 16, |ui| {
                ui.horizontal(|ui| {
                    let tone = if p.connected { Tone::Green } else { Tone::Blue };
                    icon_tile(ui, peer_icon(&p.device_kind), tone, 52.0, 17, pal);
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new(&p.name)
                                .font(bold_font(19.0))
                                .color(pal.ink),
                        );
                        ui.label(
                            egui::RichText::new(format!("{}:{}", p.ip, p.port))
                                .font(egui::FontId::monospace(12.0))
                                .color(pal.ink_2),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (t_label, t_bg, t_fg) = match p.trust_status.as_str() {
                            "trusted" => ("В семье", pal.online_bg, pal.online),
                            "changed" => ("Ключ изм.", pal.warn_bg, pal.danger),
                            _ => ("Не сверено", pal.surface_high, pal.ink_2),
                        };
                        status_chip(ui, t_label, t_bg, t_fg, None);
                    });
                });
            });
            ui.add_space(12.0);
            if !p.connected {
                if primary_button(ui, "Подключиться", None, pal).clicked() {
                    let _ = tx.send(UiCommand::Connect {
                        ip: p.ip.clone(),
                        port: p.port,
                    });
                    state.show_toast("Подключение...");
                }
            } else {
                if primary_button(ui, "Отправить файлы", Some(Icon::Upload), pal).clicked()
                {
                    spawn_multi_file_picker(tx.clone(), p.id.clone());
                    state.show_toast("Выберите файлы...");
                }
                ui.add_space(8.0);
                if secondary_button(ui, "Отправить мой буфер ПК", Some(Icon::Clipboard), pal)
                    .clicked()
                {
                    let _ = tx.send(UiCommand::SendCurrentClipboard {
                        target: p.id.clone(),
                    });
                    state.show_toast("Буфер отправлен");
                }
                ui.add_space(8.0);
                if secondary_button(ui, "Отключить", None, pal).clicked() {
                    let _ = tx.send(UiCommand::DisconnectPeer { id: p.id.clone() });
                    state.show_toast("Отключение...");
                }
            }
            ui.add_space(8.0);
            if p.trust_status == "trusted" {
                if secondary_button(ui, "Забыть устройство", Some(Icon::Shield), pal).clicked()
                {
                    let _ = tx.send(UiCommand::ForgetPeer { id: p.id.clone() });
                    state.show_toast("Удалено из семьи");
                }
            } else if secondary_button(ui, "Сопрячь (в семью)", Some(Icon::Shield), pal).clicked()
            {
                let _ = tx.send(UiCommand::TrustPeer {
                    id: p.id.clone(),
                    fingerprint: p.fingerprint.clone(),
                });
                state.show_toast("Устройство сопряжено");
            }

            section_title(ui, "О устройстве", pal.ink_2);
            bw_card(ui, 24, pal.surface, 0, 4, |ui| {
                static_row(ui, None, "Идентификатор", "", &p.id, pal);
                row_divider(ui, pal, 16.0);
                static_row(ui, None, "Отпечаток", "", &p.fingerprint, pal);
                row_divider(ui, pal, 16.0);
                static_row(ui, None, "Адрес", "", &format!("{}:{}", p.ip, p.port), pal);
                row_divider(ui, pal, 16.0);
                let plat = if p.platform.is_empty() {
                    "—"
                } else {
                    &p.platform
                };
                static_row(ui, None, "Платформа", "", plat, pal);
                row_divider(ui, pal, 16.0);
                static_row(
                    ui,
                    None,
                    "Тип устройства",
                    "",
                    peer_kind_label(&p.device_kind),
                    pal,
                );
                row_divider(ui, pal, 16.0);
                let ver = if p.core_version.is_empty() {
                    "—"
                } else {
                    &p.core_version
                };
                static_row(ui, None, "Версия ядра", "", ver, pal);
                if let Some(pct) = p.battery_percent {
                    row_divider(ui, pal, 16.0);
                    let b_txt = if p.charging {
                        format!("{pct}% (заряжается)")
                    } else {
                        format!("{pct}%")
                    };
                    static_row(ui, None, "Заряд", "", &b_txt, pal);
                }
                if let Some(ago) = p.pulse_ago_secs {
                    row_divider(ui, pal, 16.0);
                    let p_txt = if p.pulse_fresh && ago < 8 {
                        "только что".to_string()
                    } else {
                        format!("{ago} с назад")
                    };
                    static_row(ui, None, "Пульс", "", &p_txt, pal);
                }
            });

            if !p.trail.is_empty() {
                section_title(ui, "Журнал соединения", pal.ink_2);
                bw_card(ui, 24, pal.surface, 14, 12, |ui| {
                    for line in &p.trail {
                        ui.label(
                            egui::RichText::new(line)
                                .font(egui::FontId::monospace(11.5))
                                .color(pal.ink_2),
                        );
                    }
                });
            }
        }
        SubScreen::Clipboard => {
            sub_header(ui, state, "Буфер обмена", "Синхронизация ПК ↔ телефон", pal);
            bw_card(ui, 24, pal.surface, 16, 12, |ui| {
                let mut enabled = snap.clipboard_sync;
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new("Автосинхронизация")
                                .font(bold_font(15.5))
                                .color(pal.ink),
                        );
                        ui.label(
                            egui::RichText::new("Копируете на ПК — сразу уходит на телефон")
                                .font(regular_font(12.5))
                                .color(pal.ink_2),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if bw_switch(ui, &mut enabled, pal).changed() {
                            let _ = tx.send(UiCommand::UpdateSettings {
                                clipboard_sync: enabled,
                                desktop_notifications: snap.desktop_notifications,
                                auto_connect_trusted: snap.auto_connect_trusted,
                            });
                        }
                    });
                });
            });
            ui.add_space(10.0);
            if secondary_button(ui, "Отправить текущий буфер ПК", Some(Icon::Clipboard), pal)
                .clicked()
            {
                let _ = tx.send(UiCommand::SendCurrentClipboard {
                    target: "all".to_string(),
                });
                state.show_toast("Текущий буфер отправлен");
            }
            ui.add_space(10.0);
            bw_card(ui, 24, pal.surface, 14, 14, |ui| {
                ui.add_sized(
                    [ui.available_width(), 74.0],
                    TextEdit::multiline(&mut state.clip_input)
                        .hint_text("Введите текст для отправки на устройства..."),
                );
                ui.add_space(10.0);
                if primary_button(ui, "Отправить", None, pal).clicked() {
                    let text = state.clip_input.trim().to_string();
                    if !text.is_empty() {
                        let _ = tx.send(UiCommand::SendClipboard {
                            target: "all".to_string(),
                            text,
                        });
                        state.clip_input.clear();
                        state.show_toast("Отправлено в буфер");
                    }
                }
            });
            section_title(ui, "История (нажмите, чтобы скопировать)", pal.ink_2);
            bw_card(ui, 24, pal.surface, 0, 4, |ui| {
                if snap.clipboard_history.is_empty() {
                    ui.add_space(18.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            egui::RichText::new("Пока пусто")
                                .font(regular_font(13.0))
                                .color(pal.ink_2),
                        );
                    });
                    ui.add_space(18.0);
                } else {
                    for (i, c) in snap.clipboard_history.iter().enumerate() {
                        if i > 0 {
                            row_divider(ui, pal, 16.0);
                        }
                        let sub_txt = if c.outgoing {
                            format!("Отправлено · {}", c.time)
                        } else {
                            format!("От {} · {}", c.from, c.time)
                        };
                        if nav_row(ui, None, &c.text, &sub_txt, "Копия", pal) {
                            ui.ctx().copy_text(c.text.clone());
                            state.show_toast("Скопировано в буфер");
                        }
                    }
                }
            });
        }
        SubScreen::Files => {
            sub_header(
                ui,
                state,
                "Файлы",
                "Перетащите файлы в окно или выберите вручную",
                pal,
            );
            if primary_button(ui, "Выбрать и отправить файлы", Some(Icon::Upload), pal).clicked()
            {
                spawn_multi_file_picker(tx.clone(), "all".to_string());
                state.show_toast("Выберите файлы...");
            }
            ui.add_space(8.0);
            if secondary_button(ui, "Открыть папку загрузок", Some(Icon::Folder), pal).clicked()
            {
                open_folder(Path::new(&snap.downloads_dir));
            }
            ui.add_space(8.0);
            if secondary_button(ui, "Изменить папку загрузок", Some(Icon::Settings), pal).clicked()
            {
                let tx_c = tx.clone();
                std::thread::spawn(move || {
                    if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                        let _ = tx_c.send(UiCommand::SetDownloadsDir {
                            path: folder.to_string_lossy().into_owned(),
                        });
                    }
                });
            }
            section_title(ui, "Передачи", pal.ink_2);
            bw_card(ui, 24, pal.surface, 0, 4, |ui| {
                if snap.transfers.is_empty() {
                    ui.add_space(18.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            egui::RichText::new("Передач пока не было")
                                .font(regular_font(13.0))
                                .color(pal.ink_2),
                        );
                    });
                    ui.add_space(18.0);
                } else {
                    for (i, t) in snap.transfers.iter().enumerate() {
                        if i > 0 {
                            row_divider(ui, pal, 68.0);
                        }
                        let arrow = if t.direction == "out" { "→" } else { "←" };
                        let is_active = t.status == "active" || t.status == "verifying";
                        let st = match t.status.as_str() {
                            "done" => "Готово".to_string(),
                            "error" => "Ошибка".to_string(),
                            "cancelled" => "Отменено".to_string(),
                            _ => {
                                let pct = (t.progress * 100.0).round() as u32;
                                if t.speed_bps > 0 {
                                    format!("{pct}% · {}/с", format_bytes(t.speed_bps))
                                } else {
                                    format!("{pct}%")
                                }
                            }
                        };
                        let tone = match t.status.as_str() {
                            "done" => Tone::Green,
                            "error" | "cancelled" => Tone::Orange,
                            _ => Tone::Blue,
                        };
                        let subtitle = format!(
                            "{arrow} {} · {} · {st}",
                            t.peer_name,
                            format_bytes(t.total_bytes)
                        );
                        ui.horizontal(|ui| {
                            ui.add_space(14.0);
                            icon_tile(ui, Icon::Folder, tone, 36.0, 11, pal);
                            ui.vertical(|ui| {
                                ui.label(
                                    egui::RichText::new(&t.file_name)
                                        .font(bold_font(14.0))
                                        .color(pal.ink),
                                );
                                ui.label(
                                    egui::RichText::new(subtitle)
                                        .font(regular_font(12.0))
                                        .color(pal.ink_2),
                                );
                            });
                            if is_active {
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.add_space(12.0);
                                        if ui
                                            .button(
                                                egui::RichText::new("Отмена")
                                                    .font(regular_font(12.0))
                                                    .color(pal.danger),
                                            )
                                            .clicked()
                                        {
                                            let _ = tx.send(UiCommand::CancelTransfer {
                                                id: t.id.clone(),
                                            });
                                        }
                                    },
                                );
                            }
                        });
                        if is_active {
                            let (bar, _) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width() - 32.0, 6.0),
                                Sense::hover(),
                            );
                            let shifted = bar.translate(Vec2::new(16.0, 2.0));
                            ui.painter().rect_filled(
                                shifted,
                                CornerRadius::same(3),
                                pal.surface_high,
                            );
                            let fill_w = shifted.width() * t.progress.clamp(0.0, 1.0);
                            let fill = Rect::from_min_size(shifted.min, Vec2::new(fill_w, 6.0));
                            ui.painter().rect_filled(
                                fill,
                                CornerRadius::same(3),
                                pal.accent_active,
                            );
                        }
                        ui.add_space(8.0);
                    }
                }
            });
        }
        SubScreen::Notifs => {
            sub_header(ui, state, "Уведомления", "Оповещения со смартфона", pal);
            bw_card(ui, 24, pal.surface, 16, 12, |ui| {
                let mut enabled = snap.desktop_notifications;
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new("Системные уведомления")
                                .font(bold_font(15.5))
                                .color(pal.ink),
                        );
                        ui.label(
                            egui::RichText::new("Windows Toast / Linux D-Bus")
                                .font(regular_font(12.5))
                                .color(pal.ink_2),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if bw_switch(ui, &mut enabled, pal).changed() {
                            let _ = tx.send(UiCommand::UpdateSettings {
                                clipboard_sync: snap.clipboard_sync,
                                desktop_notifications: enabled,
                                auto_connect_trusted: snap.auto_connect_trusted,
                            });
                        }
                    });
                });
            });
            section_title(ui, "Полученные", pal.ink_2);
            bw_card(ui, 24, pal.surface, 0, 4, |ui| {
                if snap.notifications.is_empty() {
                    ui.add_space(18.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            egui::RichText::new("Уведомлений пока нет")
                                .font(regular_font(13.0))
                                .color(pal.ink_2),
                        );
                    });
                    ui.add_space(18.0);
                } else {
                    for (i, n) in snap.notifications.iter().enumerate() {
                        if i > 0 {
                            row_divider(ui, pal, 68.0);
                        }
                        let sub_txt = format!("{} · {} · {} · {}", n.body, n.from, n.app, n.time);
                        ui.horizontal(|ui| {
                            ui.add_space(14.0);
                            icon_tile(ui, Icon::Bell, Tone::Purple, 36.0, 11, pal);
                            ui.vertical(|ui| {
                                ui.label(
                                    egui::RichText::new(&n.title)
                                        .font(bold_font(14.0))
                                        .color(pal.ink),
                                );
                                ui.label(
                                    egui::RichText::new(sub_txt)
                                        .font(regular_font(12.0))
                                        .color(pal.ink_2),
                                );
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.add_space(12.0);
                                    if ui
                                        .button(
                                            egui::RichText::new("Скрыть")
                                                .font(regular_font(12.0))
                                                .color(pal.ink_2),
                                        )
                                        .clicked()
                                    {
                                        let _ = tx.send(UiCommand::DismissNotification {
                                            android_key: n.android_key.clone(),
                                        });
                                    }
                                },
                            );
                        });
                        ui.add_space(6.0);
                    }
                }
            });
        }
        SubScreen::Background => {
            sub_header(
                ui,
                state,
                "Фоновая работа",
                "Автозапуск и доступ в сети",
                pal,
            );
            bw_card(ui, 24, pal.surface, 16, 12, |ui| {
                let mut auto = state.autostart;
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new("Запускать вместе с ОС")
                                .font(bold_font(15.5))
                                .color(pal.ink),
                        );
                        ui.label(
                            egui::RichText::new("Старт Braidwork при входе в систему")
                                .font(regular_font(12.5))
                                .color(pal.ink_2),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if bw_switch(ui, &mut auto, pal).changed() {
                            match storage::set_autostart(auto) {
                                Ok(()) => {
                                    state.autostart = auto;
                                    state.show_toast(if auto {
                                        "Автозапуск включён"
                                    } else {
                                        "Автозапуск выключен"
                                    });
                                }
                                Err(e) => state.show_toast(e),
                            }
                        }
                    });
                });
                row_divider(ui, pal, 0.0);
                ui.add_space(6.0);
                let mut ac = snap.auto_connect_trusted;
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new("Автоподключение к семье")
                                .font(bold_font(15.5))
                                .color(pal.ink),
                        );
                        ui.label(
                            egui::RichText::new("Сам соединяется с сопряжёнными устройствами")
                                .font(regular_font(12.5))
                                .color(pal.ink_2),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if bw_switch(ui, &mut ac, pal).changed() {
                            let _ = tx.send(UiCommand::UpdateSettings {
                                clipboard_sync: snap.clipboard_sync,
                                desktop_notifications: snap.desktop_notifications,
                                auto_connect_trusted: ac,
                            });
                        }
                    });
                });
            });
            #[cfg(target_os = "windows")]
            {
                ui.add_space(12.0);
                if secondary_button(ui, "Открыть брандмауэр Windows", Some(Icon::Shield), pal)
                    .clicked()
                {
                    let _ = std::process::Command::new("cmd")
                        .args(["/C", "start", "wf.msc"])
                        .spawn();
                }
            }
        }
        SubScreen::Mirror => {
            sub_header(ui, state, "Зеркало экрана", "Скоро", pal);
            bw_card(ui, 24, pal.surface, 18, 26, |ui| {
                ui.vertical_centered(|ui| {
                    ui.label(
                        egui::RichText::new("Трансляция экрана в разработке")
                            .font(bold_font(16.0))
                            .color(pal.ink),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(
                            "Когда будет готов видеоканал, здесь можно будет открыть экран смартфона прямо в окне ПК.",
                        )
                        .font(regular_font(13.0))
                        .color(pal.ink_2),
                    );
                });
            });
        }
        SubScreen::Pair => {
            sub_header(ui, state, "Подключение", "Прямой вход по IP-адресу", pal);
            bw_card(ui, 24, pal.surface, 16, 16, |ui| {
                ui.label(
                    egui::RichText::new("IP-адрес устройства")
                        .font(bold_font(14.0))
                        .color(pal.ink),
                );
                ui.add_space(6.0);
                ui.add_sized(
                    [ui.available_width(), 36.0],
                    TextEdit::singleline(&mut state.pair_ip).hint_text("192.168.1.42"),
                );
                ui.add_space(10.0);
                ui.label(
                    egui::RichText::new("Порт")
                        .font(bold_font(14.0))
                        .color(pal.ink),
                );
                ui.add_space(6.0);
                ui.add_sized(
                    [ui.available_width(), 36.0],
                    TextEdit::singleline(&mut state.pair_port),
                );
                ui.add_space(14.0);
                if primary_button(ui, "Подключиться", None, pal).clicked() {
                    let ip = state.pair_ip.trim().to_string();
                    let port: u16 = state.pair_port.trim().parse().unwrap_or(42424);
                    if !ip.is_empty() {
                        let _ = tx.send(UiCommand::Connect {
                            ip: ip.clone(),
                            port,
                        });
                        state.show_toast(format!("Подключение к {ip}:{port}..."));
                        state.sub = None;
                        state.tab = Tab::Devices;
                    }
                }
            });
        }
        SubScreen::Network => {
            sub_header(ui, state, "Сеть и соединение", "Локальный транспорт", pal);
            bw_card(ui, 24, pal.surface, 0, 4, |ui| {
                static_row(ui, None, "Порт LAN", "", &snap.lan_port.to_string(), pal);
                row_divider(ui, pal, 16.0);
                static_row(
                    ui,
                    None,
                    "Найдено устройств",
                    "",
                    &snap.peers.len().to_string(),
                    pal,
                );
                row_divider(ui, pal, 16.0);
                static_row(ui, None, "Протокол", "", "UDP + TCP + Noise XX", pal);
            });
        }
        SubScreen::Security => {
            sub_header(
                ui,
                state,
                "Безопасность и ключи",
                "Локальная криптография",
                pal,
            );
            bw_card(ui, 24, pal.surface, 0, 4, |ui| {
                static_row(ui, None, "Идентификатор", "", &snap.device_id, pal);
                row_divider(ui, pal, 16.0);
                let fp = if snap.fingerprint.is_empty() {
                    "—"
                } else {
                    &snap.fingerprint
                };
                static_row(ui, None, "Отпечаток ключа", "", fp, pal);
                row_divider(ui, pal, 16.0);
                static_row(ui, None, "Шифрование", "", "Noise XX (X25519)", pal);
            });
            ui.add_space(12.0);
            if secondary_button(ui, "Скопировать идентификатор", Some(Icon::Clipboard), pal)
                .clicked()
            {
                ui.ctx().copy_text(snap.device_id.clone());
                state.show_toast("Идентификатор скопирован");
            }
        }
        SubScreen::Appearance => {
            sub_header(ui, state, "Внешний вид", "Единая тема со смартфоном", pal);
            bw_card(ui, 24, pal.surface, 0, 4, |ui| {
                for (i, (choice, sub_txt)) in [
                    (ThemeChoice::System, "Подстраивается под ОС"),
                    (ThemeChoice::Light, "Фирменный светло-голубой градиент"),
                    (ThemeChoice::Dark, "Графитовый фон"),
                ]
                .into_iter()
                .enumerate()
                {
                    if i > 0 {
                        row_divider(ui, pal, 16.0);
                    }
                    let mark = if state.theme == choice { "✓" } else { "" };
                    if nav_row(ui, None, choice.label(), sub_txt, mark, pal) {
                        state.theme = choice;
                        choice.save();
                    }
                }
            });
        }
        SubScreen::Core => {
            sub_header(
                ui,
                state,
                "Ядро и диагностика",
                "Rust-ядро braidwork-core",
                pal,
            );
            bw_card(ui, 24, pal.surface, 0, 4, |ui| {
                static_row(ui, None, "Версия", "", &snap.core_version, pal);
                row_divider(ui, pal, 16.0);
                static_row(ui, None, "Платформа", "", &snap.platform, pal);
                row_divider(ui, pal, 16.0);
                static_row(ui, None, "Протокол", "", "v1 (Protobuf)", pal);
                row_divider(ui, pal, 16.0);
                static_row(ui, None, "Зависимости GUI", "", "Нет (чистый Rust)", pal);
            });
            ui.add_space(12.0);
            if secondary_button(ui, "Открыть папку загрузок", Some(Icon::Folder), pal).clicked()
            {
                open_folder(Path::new(&snap.downloads_dir));
            }
        }
        SubScreen::About => {
            sub_header(ui, state, "О приложении", "", pal);
            bw_card(ui, 28, pal.surface, 20, 28, |ui| {
                ui.vertical_centered(|ui| {
                    icon_tile_custom(
                        ui,
                        Icon::Share,
                        Color32::from_rgb(0x2B, 0x8C, 0xF5),
                        Color32::WHITE,
                        72.0,
                        22,
                    );
                    ui.add_space(12.0);
                    ui.label(
                        egui::RichText::new("Braidwork")
                            .font(bold_font(24.0))
                            .color(pal.ink),
                    );
                    ui.label(
                        egui::RichText::new(format!(
                            "Версия {} · {}",
                            snap.core_version, snap.platform
                        ))
                        .font(regular_font(14.0))
                        .color(pal.ink_2),
                    );
                    ui.add_space(10.0);
                    ui.label(
                        egui::RichText::new(
                            "Связь между устройствами без сервера и без аккаунта. Автономный клиент — не требует WebView2 или дополнительных установок.",
                        )
                        .font(regular_font(13.0))
                        .color(pal.ink_2),
                    );
                });
            });
        }
    }
}

fn sub_header(ui: &mut Ui, state: &mut UiState, title: &str, subtitle: &str, pal: Palette) {
    ui.horizontal(|ui| {
        if icon_button(ui, Icon::Back, pal.ink, "Назад").clicked() {
            state.sub = None;
        }
        ui.vertical(|ui| {
            ui.label(
                egui::RichText::new(title)
                    .font(bold_font(22.0))
                    .color(pal.ink),
            );
            if !subtitle.is_empty() {
                ui.label(
                    egui::RichText::new(subtitle)
                        .font(regular_font(12.5))
                        .color(pal.ink_2),
                );
            }
        });
    });
    ui.add_space(12.0);
}

fn nav_row(
    ui: &mut Ui,
    leading: Option<(Icon, Tone)>,
    title: &str,
    sub: &str,
    value: &str,
    pal: Palette,
) -> bool {
    let h = if sub.is_empty() { 58.0 } else { 66.0 };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), h), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(
            rect,
            CornerRadius::ZERO,
            Color32::from_rgba_unmultiplied(128, 134, 148, 18),
        );
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let mut x = rect.left() + 16.0;
    if let Some((icon, tone)) = leading {
        let (bg, fg) = tone.colors(pal);
        let tr = Rect::from_center_size(Pos2::new(x + 19.0, rect.center().y), Vec2::splat(38.0));
        ui.painter().rect_filled(tr, CornerRadius::same(12), bg);
        draw_icon(ui.painter(), tr.shrink(9.0), icon, fg);
        x += 52.0;
    }
    if sub.is_empty() {
        ui.painter().text(
            Pos2::new(x, rect.center().y),
            Align2::LEFT_CENTER,
            title,
            regular_font(15.5),
            pal.ink,
        );
    } else {
        ui.painter().text(
            Pos2::new(x, rect.center().y - 9.0),
            Align2::LEFT_CENTER,
            title,
            regular_font(15.5),
            pal.ink,
        );
        ui.painter().text(
            Pos2::new(x, rect.center().y + 11.0),
            Align2::LEFT_CENTER,
            sub,
            regular_font(12.5),
            pal.ink_2,
        );
    }
    let mut rx = rect.right() - 16.0;
    let chev = Rect::from_center_size(Pos2::new(rx - 7.0, rect.center().y), Vec2::splat(16.0));
    draw_icon(ui.painter(), chev, Icon::Chevron, pal.ink_3);
    rx -= 24.0;
    if !value.is_empty() {
        ui.painter().text(
            Pos2::new(rx, rect.center().y),
            Align2::RIGHT_CENTER,
            value,
            regular_font(13.5),
            pal.ink_2,
        );
    }
    resp.clicked()
}

fn static_row(
    ui: &mut Ui,
    leading: Option<(Icon, Tone)>,
    title: &str,
    sub: &str,
    value: &str,
    pal: Palette,
) {
    let h = if sub.is_empty() { 50.0 } else { 60.0 };
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), h), Sense::hover());
    let mut x = rect.left() + 16.0;
    if let Some((icon, tone)) = leading {
        let (bg, fg) = tone.colors(pal);
        let tr = Rect::from_center_size(Pos2::new(x + 18.0, rect.center().y), Vec2::splat(36.0));
        ui.painter().rect_filled(tr, CornerRadius::same(11), bg);
        draw_icon(ui.painter(), tr.shrink(9.0), icon, fg);
        x += 50.0;
    }
    if sub.is_empty() {
        ui.painter().text(
            Pos2::new(x, rect.center().y),
            Align2::LEFT_CENTER,
            title,
            regular_font(14.5),
            pal.ink,
        );
    } else {
        ui.painter().text(
            Pos2::new(x, rect.center().y - 8.5),
            Align2::LEFT_CENTER,
            title,
            regular_font(14.5),
            pal.ink,
        );
        ui.painter().text(
            Pos2::new(x, rect.center().y + 10.5),
            Align2::LEFT_CENTER,
            sub,
            regular_font(12.0),
            pal.ink_2,
        );
    }
    if !value.is_empty() {
        ui.painter().text(
            Pos2::new(rect.right() - 16.0, rect.center().y),
            Align2::RIGHT_CENTER,
            value,
            egui::FontId::monospace(11.5),
            pal.ink_2,
        );
    }
}

pub fn render_bottom_nav(ctx: &egui::Context, active: &mut Tab, dark_bar: bool, pal: Palette) {
    let nav_bg = if dark_bar {
        Color32::from_rgb(0x14, 0x16, 0x1A)
    } else {
        pal.nav_bg
    };
    let div_col = if dark_bar {
        Color32::from_rgb(0x28, 0x2B, 0x33)
    } else {
        pal.divider
    };
    egui::TopBottomPanel::bottom("bw_bottom_bar")
        .exact_height(76.0)
        .frame(Frame::new().fill(nav_bg).inner_margin(Margin::ZERO))
        .show(ctx, |ui| {
            let rect = ui.max_rect();
            ui.painter().rect_filled(
                Rect::from_min_max(rect.min, Pos2::new(rect.right(), rect.top() + 1.0)),
                CornerRadius::ZERO,
                div_col,
            );
            let items = [
                (Tab::Home, "Главная", Icon::Home),
                (Tab::Devices, "Устройства", Icon::Devices),
                (Tab::Share, "Обмен", Icon::Share),
                (Tab::Family, "Семья", Icon::Family),
                (Tab::Settings, "Настройки", Icon::Settings),
            ];
            let slot_w = rect.width() / 5.0;
            for (i, (tab, label, icon)) in items.into_iter().enumerate() {
                let srect = Rect::from_min_size(
                    Pos2::new(rect.left() + i as f32 * slot_w, rect.top() + 6.0),
                    Vec2::new(slot_w, 64.0),
                );
                let resp = ui.interact(srect, egui::Id::new(("nav_tab", i)), Sense::click());
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if resp.clicked() {
                    *active = tab;
                }
                let is_active = *active == tab;
                let color = if dark_bar {
                    if is_active {
                        Color32::WHITE
                    } else {
                        Color32::from_rgb(0x8C, 0x92, 0xA0)
                    }
                } else if is_active {
                    pal.accent
                } else {
                    pal.ink_2
                };
                draw_icon(
                    ui.painter(),
                    Rect::from_center_size(
                        Pos2::new(srect.center().x, srect.top() + 22.0),
                        Vec2::splat(24.0),
                    ),
                    icon,
                    color,
                );
                ui.painter().text(
                    Pos2::new(srect.center().x, srect.bottom() - 14.0),
                    Align2::CENTER_CENTER,
                    label,
                    bold_font(11.0),
                    color,
                );
            }
        });
}

fn spawn_multi_file_picker(tx: mpsc::Sender<UiCommand>, target: String) {
    std::thread::spawn(move || {
        if let Some(paths) = rfd::FileDialog::new().pick_files() {
            for path in paths {
                let _ = tx.send(UiCommand::SendFile {
                    target: target.clone(),
                    path: path.to_string_lossy().into_owned(),
                });
            }
        }
    });
}

fn open_folder(dir: &Path) {
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("explorer").arg(dir).spawn();
    #[cfg(not(target_os = "windows"))]
    let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
}

fn peer_icon(kind: &str) -> Icon {
    match kind {
        "phone" => Icon::Phone,
        "tablet" => Icon::Tablet,
        _ => Icon::Laptop,
    }
}

fn peer_kind_label(kind: &str) -> &'static str {
    match kind {
        "phone" => "Смартфон",
        "tablet" => "Планшет",
        "laptop" => "Компьютер",
        _ => "Неизвестно",
    }
}

fn shorten_id(id: &str) -> String {
    let chars: Vec<char> = id.chars().filter(|c| c.is_alphanumeric()).collect();
    if chars.len() <= 10 {
        return id.to_string();
    }
    let start: String = chars[..4].iter().collect();
    let end: String = chars[chars.len() - 4..].iter().collect();
    format!("{start}…{end}")
}

fn device_count_label(n: usize) -> String {
    let m100 = n % 100;
    let m10 = n % 10;
    let word = if (11..=14).contains(&m100) {
        "устройств"
    } else if m10 == 1 {
        "устройство"
    } else if (2..=4).contains(&m10) {
        "устройства"
    } else {
        "устройств"
    };
    format!("{n} {word} в сети")
}

fn format_bytes(b: u64) -> String {
    if b == 0 {
        "0 Б".to_string()
    } else if b < 1024 {
        format!("{b} Б")
    } else if b < 1024 * 1024 {
        format!("{:.1} КБ", b as f64 / 1024.0)
    } else if b < 1024 * 1024 * 1024 {
        format!("{:.1} МБ", b as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.2} ГБ", b as f64 / (1024.0 * 1024.0 * 1024.0))
    }
}
