#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod backend;
mod icons;
mod os_bridge;
mod screens;
mod storage;
mod theme;
mod widgets;

use backend::{DesktopBackend, UiCommand};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, Frame, IconData, Margin, Vec2, ViewportBuilder,
};
use screens::{render_bottom_nav, render_content, Tab, UiState};
use std::sync::Arc;
use std::time::Duration;
use theme::{apply_visuals, bold_font, install_fonts, paint_vertical_gradient, Palette};

struct BraidworkApp {
    backend: DesktopBackend,
    ui_state: UiState,
}

impl BraidworkApp {
    fn new(cc: &eframe::CreationContext<'_>, backend: DesktopBackend) -> Self {
        install_fonts(&cc.egui_ctx);
        Self {
            backend,
            ui_state: UiState::default(),
        }
    }
}

impl eframe::App for BraidworkApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.request_repaint_after(Duration::from_millis(500));

        // Handle drag-and-drop file sending anywhere onto the window.
        let hovering_files = ctx.input(|i| !i.raw.hovered_files.is_empty());
        let dropped_files = ctx.input(|i| i.raw.dropped_files.clone());
        if !dropped_files.is_empty() {
            let target = self.ui_state.active_drop_target();
            let mut count = 0usize;
            for f in dropped_files {
                if let Some(path) = f.path {
                    let _ = self.backend.tx.send(UiCommand::SendFile {
                        target: target.clone(),
                        path: path.to_string_lossy().into_owned(),
                    });
                    count += 1;
                }
            }
            if count > 0 {
                self.ui_state
                    .show_toast(format!("Отправка {count} файл(ов)..."));
                self.ui_state.sub = Some(screens::SubScreen::Files);
            }
        }

        let is_dark = self.ui_state.theme.is_dark(ctx);
        let pal = Palette::for_dark(is_dark);
        apply_visuals(ctx, pal);

        let snap = self
            .backend
            .snapshot
            .lock()
            .map(|s| s.clone())
            .unwrap_or_else(|e| e.into_inner().clone());

        let is_share = self.ui_state.sub.is_none() && self.ui_state.tab == Tab::Share;
        let is_devices = self.ui_state.sub.is_none() && self.ui_state.tab == Tab::Devices;

        let panel_frame = Frame::new()
            .fill(if is_share {
                Color32::BLACK
            } else {
                pal.bg_bottom
            })
            .inner_margin(Margin::ZERO);

        egui::CentralPanel::default()
            .frame(panel_frame)
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                if is_share {
                    ui.painter()
                        .rect_filled(rect, CornerRadius::ZERO, Color32::BLACK);
                } else if is_devices && is_dark {
                    paint_vertical_gradient(
                        ui.painter(),
                        rect,
                        pal.bg_top,
                        Some((0.42, pal.bg_devices_mid)),
                        pal.bg_bottom,
                    );
                } else {
                    paint_vertical_gradient(ui.painter(), rect, pal.bg_top, None, pal.bg_bottom);
                }

                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        Frame::new()
                            .inner_margin(Margin {
                                left: 16,
                                right: 16,
                                top: 18,
                                bottom: if self.ui_state.sub.is_none() { 96 } else { 28 },
                            })
                            .show(ui, |ui| {
                                render_content(
                                    ui,
                                    &mut self.ui_state,
                                    &snap,
                                    &self.backend.tx,
                                    pal,
                                );
                            });
                    });
            });

        if self.ui_state.sub.is_none() {
            render_bottom_nav(ctx, &mut self.ui_state.tab, is_share, pal);
        }

        if hovering_files {
            egui::Area::new(egui::Id::new("bw_drop_overlay"))
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    let screen = ctx.screen_rect();
                    ui.painter().rect_filled(
                        screen,
                        CornerRadius::ZERO,
                        Color32::from_rgba_unmultiplied(0x1A, 0x6F, 0xDB, 0x35),
                    );
                    Frame::new()
                        .fill(pal.surface)
                        .corner_radius(CornerRadius::same(24))
                        .inner_margin(Margin::symmetric(28, 22))
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new("Отпустите файлы для отправки")
                                    .font(bold_font(18.0))
                                    .color(pal.accent),
                            );
                        });
                });
        }

        if let Some((msg, at)) = self.ui_state.toast.clone() {
            if at.elapsed() < Duration::from_secs(2) {
                egui::Area::new(egui::Id::new("bw_toast"))
                    .anchor(Align2::CENTER_BOTTOM, Vec2::new(0.0, -90.0))
                    .show(ctx, |ui| {
                        Frame::new()
                            .fill(Color32::from_rgb(0x1C, 0x1F, 0x26))
                            .corner_radius(CornerRadius::same(20))
                            .inner_margin(Margin::symmetric(16, 10))
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new(msg)
                                        .font(bold_font(13.0))
                                        .color(Color32::WHITE),
                                );
                            });
                    });
            } else {
                self.ui_state.toast = None;
            }
        }
    }
}

fn load_icon() -> Option<Arc<IconData>> {
    let bytes = include_bytes!("../icons/icon.png");
    let img = image::load_from_memory(bytes).ok()?.into_rgba8();
    let (width, height) = img.dimensions();
    Some(Arc::new(IconData {
        rgba: img.into_raw(),
        width,
        height,
    }))
}

fn make_options(renderer: eframe::Renderer) -> eframe::NativeOptions {
    let mut viewport = ViewportBuilder::default()
        .with_title("Braidwork")
        .with_inner_size([430.0, 840.0])
        .with_min_inner_size([360.0, 620.0]);
    if let Some(icon) = load_icon() {
        viewport = viewport.with_icon(icon);
    }
    #[cfg(target_os = "windows")]
    let wgpu_options = eframe::egui_wgpu::WgpuConfiguration {
        wgpu_setup: eframe::egui_wgpu::WgpuSetup::CreateNew(
            eframe::egui_wgpu::WgpuSetupCreateNew {
                instance_descriptor: eframe::wgpu::InstanceDescriptor {
                    backends: eframe::wgpu::Backends::DX12,
                    ..Default::default()
                },
                power_preference: eframe::wgpu::PowerPreference::LowPower,
                ..Default::default()
            },
        ),
        ..Default::default()
    };
    #[cfg(not(target_os = "windows"))]
    let wgpu_options = eframe::egui_wgpu::WgpuConfiguration::default();

    eframe::NativeOptions {
        renderer,
        centered: true,
        viewport,
        wgpu_options,
        ..Default::default()
    }
}

fn report_startup_error(err: &eframe::Error) {
    let msg = format!("Не удалось запустить Braidwork:\n{err}");
    let log_path = backend::data_dir().join("crash.log");
    if let Some(parent) = log_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(&log_path, &msg);
    let _ = rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title("Braidwork")
        .set_description(&msg)
        .show();
}

fn main() {
    let res = eframe::run_native(
        "Braidwork",
        make_options(eframe::Renderer::Wgpu),
        Box::new(|cc| Ok(Box::new(BraidworkApp::new(cc, DesktopBackend::start())))),
    );
    #[cfg(not(target_os = "windows"))]
    let res = if res.is_err() {
        eframe::run_native(
            "Braidwork",
            make_options(eframe::Renderer::Glow),
            Box::new(|cc| Ok(Box::new(BraidworkApp::new(cc, DesktopBackend::start())))),
        )
    } else {
        res
    };
    if let Err(err) = res {
        report_startup_error(&err);
    }
}
