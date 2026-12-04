//! Native TablePlus-inspired Desktop GUI (`eframe` / `egui`) for JumpServer.

use std::time::Duration;

use eframe::egui::{
    self, Align, Button, CentralPanel, Color32, CornerRadius, Frame, Key, Layout, Margin,
    Modifiers, RichText, ScrollArea, Sense, SidePanel, Stroke, TextEdit, TopBottomPanel, Ui, Vec2,
};
use jump_core::{ConnectionProfile, ConnectionProtocol, EnvironmentTag, TunnelStatus};
use jump_engine::{UpdateManager, UpdateState};
use jump_ui::{JumpAppShell, SidebarView};

use crate::font::setup_system_fonts;
use crate::icons::{IconKind, icon_button, icon_pill_badge, icon_text_button, inline_icon};
use crate::modal::{ModalAction, render_connection_modal};
use crate::theme::{
    AppPalette, apply_global_visuals, env_pill_colors, paint_host_badge,
    paint_service_badge, pill_badge,
};

const EMBEDDED_APP_ICON_256_RGBA: &[u8] = include_bytes!("../../../assets/app_icon_256.rgba");

pub fn launch_native_window(shell: JumpAppShell) -> Result<(), String> {
    let icon = std::sync::Arc::new(egui::IconData {
        rgba: EMBEDDED_APP_ICON_256_RGBA.to_vec(),
        width: 256,
        height: 256,
    });
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("JumpServer — SSH Hosts & Port Forwarding Manager")
            .with_icon(icon)
            .with_inner_size([1180.0, 720.0])
            .with_min_inner_size([920.0, 540.0]),
        ..Default::default()
    };

    eframe::run_native(
        "JumpServer",
        options,
        Box::new(|cc| {
            setup_system_fonts(&cc.egui_ctx);
            let palette = AppPalette::dark();
            apply_global_visuals(&cc.egui_ctx, &palette);
            let brand_logo_tex = cc.egui_ctx.load_texture(
                "jump_server_brand_logo",
                egui::ColorImage::from_rgba_unmultiplied([256, 256], EMBEDDED_APP_ICON_256_RGBA),
                egui::TextureOptions::LINEAR,
            );
            Ok(Box::new(JumpGuiApp::new(shell, palette, brand_logo_tex)))
        }),
    )
    .map_err(|e| format!("Không thể mở cửa sổ desktop: {e}"))
}

pub struct JumpGuiApp {
    shell: JumpAppShell,
    palette: AppPalette,
    delete_confirm_id: Option<String>,
    updater: UpdateManager,
    brand_logo_tex: egui::TextureHandle,
}

impl JumpGuiApp {
    pub fn new(
        shell: JumpAppShell,
        palette: AppPalette,
        brand_logo_tex: egui::TextureHandle,
    ) -> Self {
        let mut updater = UpdateManager::new();
        updater.start_check_and_download(env!("CARGO_PKG_VERSION"), true);
        Self {
            shell,
            palette,
            delete_confirm_id: None,
            updater,
            brand_logo_tex,
        }
    }

    fn render_update_banner(&mut self, ctx: &egui::Context) {
        if self.updater.is_dismissed() {
            return;
        }
        let state = self.updater.state();
        match state {
            UpdateState::Downloading { version } => {
                let palette = self.palette;
                TopBottomPanel::top("jump_update_banner")
                    .frame(
                        Frame::NONE
                            .fill(Color32::from_rgb(0x16, 0x26, 0x3A))
                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0x25, 0x4E, 0x7A)))
                            .inner_margin(Margin::symmetric(14, 7)),
                    )
                    .show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            inline_icon(ui, IconKind::Clock, 13.0, palette.step2_sky);
                            ui.label(
                                RichText::new(format!(
                                    "Phát hiện bản mới {version} — đang tự động tải về và xác minh SHA-256..."
                                ))
                                .size(12.0)
                                .color(palette.fg),
                            );
                        });
                    });
            }
            UpdateState::ReadyToInstall {
                version,
                release_url,
                ..
            } => {
                let palette = self.palette;
                let mut trigger_install = false;
                let mut dismiss = false;
                TopBottomPanel::top("jump_update_banner")
                    .frame(
                        Frame::NONE
                            .fill(Color32::from_rgb(0x13, 0x2E, 0x22))
                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0x22, 0x7A, 0x4B)))
                            .inner_margin(Margin::symmetric(14, 7)),
                    )
                    .show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            inline_icon(ui, IconKind::DotFilled, 11.0, palette.ok);
                            ui.label(
                                RichText::new(format!(
                                    "Đã tải sẵn JumpServer {version} — bấm cài đặt để cập nhật & khởi động lại."
                                ))
                                .size(12.0)
                                .color(palette.fg)
                                .strong(),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if icon_button(
                                    ui,
                                    IconKind::Close,
                                    Vec2::splat(22.0),
                                    11.0,
                                    palette.muted,
                                    Color32::TRANSPARENT,
                                    Stroke::NONE,
                                    CornerRadius::same(4),
                                )
                                .on_hover_text("Để sau")
                                .clicked()
                                {
                                    dismiss = true;
                                }
                                if ui
                                    .add(
                                        Button::new(
                                            RichText::new("Cài đặt & Khởi động lại")
                                                .size(11.5)
                                                .color(Color32::WHITE)
                                                .strong(),
                                        )
                                        .fill(Color32::from_rgb(0x16, 0xA3, 0x4A))
                                        .corner_radius(CornerRadius::same(6)),
                                    )
                                    .clicked()
                                {
                                    trigger_install = true;
                                }
                                ui.hyperlink_to(
                                    RichText::new("Chi tiết").size(11.5).color(palette.step2_sky),
                                    &release_url,
                                );
                            });
                        });
                    });
                if dismiss {
                    self.updater.dismiss_banner();
                }
                if trigger_install {
                    let _ = self.shell.store.save(&self.shell.state);
                    self.shell.tunnels.stop_all();
                    match self.updater.apply_staged_update_and_relaunch() {
                        Ok(_) => {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        Err(err) => {
                            self.shell.status_toast = Some(format!("Lỗi cập nhật: {err}"));
                        }
                    }
                }
            }
            UpdateState::Installing { version } => {
                let palette = self.palette;
                TopBottomPanel::top("jump_update_banner")
                    .frame(
                        Frame::NONE
                            .fill(Color32::from_rgb(0x13, 0x2E, 0x22))
                            .inner_margin(Margin::symmetric(14, 7)),
                    )
                    .show(ctx, |ui| {
                        ui.label(
                            RichText::new(format!(
                                "Đang cài đặt JumpServer {version} và khởi động lại..."
                            ))
                            .size(12.0)
                            .color(palette.ok)
                            .strong(),
                        );
                    });
            }
            _ => {}
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.shell.close_editor_modal();
            self.shell.new_group_modal_open = false;
            self.delete_confirm_id = None;
            return;
        }

        if ctx.wants_keyboard_input() {
            return;
        }

        let cmd_n = ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::N));
        let cmd_z = ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z));
        let cmd_shift_z =
            ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z));

        if cmd_n {
            let proto = if self.shell.sidebar_view == SidebarView::Hosts {
                ConnectionProtocol::SshTerminal
            } else {
                ConnectionProtocol::SshTunnel
            };
            self.shell.open_new_connection_modal(proto);
        } else if cmd_shift_z {
            let _ = self.shell.redo();
        } else if cmd_z {
            let _ = self.shell.undo();
        }
    }

    fn render_sidebar(&mut self, ctx: &egui::Context) {
        let palette = self.palette;
        SidePanel::left("tableplus_sidebar")
            .resizable(false)
            .exact_width(248.0)
            .frame(
                Frame::NONE
                    .fill(palette.sidebar_bg)
                    .inner_margin(Margin::symmetric(16, 14)),
            )
            .show(ctx, |ui| {
                // Top Termius + TablePlus vertical navigation menu
                let nav_w = ui.available_width();
                let hosts_selected = self.shell.sidebar_view == SidebarView::Hosts;
                let pf_selected = self.shell.sidebar_view == SidebarView::Connections;
                let active_selected = self.shell.sidebar_view == SidebarView::ActiveTunnels;

                let host_cnt = self.shell.host_count();
                let pf_cnt = self.shell.tunnel_profile_count();
                let active_cnt = self.shell.tunnels.active_count();

                let nav_fill = |sel: bool| {
                    if sel {
                        Color32::from_rgb(0x36, 0x3B, 0x47)
                    } else {
                        Color32::TRANSPARENT
                    }
                };
                let nav_fg = |sel: bool| if sel { Color32::WHITE } else { palette.muted };

                if icon_text_button(
                    ui,
                    IconKind::Terminal,
                    if hosts_selected {
                        Color32::from_rgb(0x4A, 0xDE, 0x80)
                    } else {
                        palette.muted
                    },
                    &format!("Hosts (Terminal)  ({host_cnt})"),
                    12.5,
                    nav_fg(hosts_selected),
                    nav_fill(hosts_selected),
                    Stroke::NONE,
                    CornerRadius::same(8),
                    Vec2::new(nav_w, 30.0),
                )
                .clicked()
                {
                    self.shell.sidebar_view = SidebarView::Hosts;
                    if let Some(first_host) = self
                        .shell
                        .state
                        .connections
                        .iter()
                        .find(|c| c.protocol.is_terminal())
                        .map(|c| c.id.clone())
                    {
                        self.shell.select_connection(&first_host);
                    }
                }

                if icon_text_button(
                    ui,
                    IconKind::Database,
                    if pf_selected {
                        palette.step2_sky
                    } else {
                        palette.muted
                    },
                    &format!("Port Forwarding  ({pf_cnt})"),
                    12.5,
                    nav_fg(pf_selected),
                    nav_fill(pf_selected),
                    Stroke::NONE,
                    CornerRadius::same(8),
                    Vec2::new(nav_w, 30.0),
                )
                .clicked()
                {
                    self.shell.sidebar_view = SidebarView::Connections;
                }

                let active_icon = if active_cnt > 0 {
                    IconKind::DotFilled
                } else {
                    IconKind::Clock
                };
                let active_fg = if active_cnt > 0 {
                    palette.ok
                } else {
                    nav_fg(active_selected)
                };
                if icon_text_button(
                    ui,
                    active_icon,
                    active_fg,
                    &format!("Tunnel đang mở  ({active_cnt})"),
                    12.5,
                    active_fg,
                    nav_fill(active_selected),
                    Stroke::NONE,
                    CornerRadius::same(8),
                    Vec2::new(nav_w, 30.0),
                )
                .clicked()
                {
                    self.shell.sidebar_view = SidebarView::ActiveTunnels;
                }

                ui.add_space(12.0);

                // TablePlus-style centered AppIcon + Title + Version
                ui.vertical_centered(|ui| {
                    ui.add(egui::Image::new((
                        self.brand_logo_tex.id(),
                        Vec2::splat(96.0),
                    )));
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("JumpServer")
                            .size(22.0)
                            .color(palette.fg)
                            .strong(),
                    );
                    ui.label(
                        RichText::new(format!("Phiên bản {}", env!("CARGO_PKG_VERSION")))
                            .size(12.0)
                            .color(palette.muted),
                    );
                    ui.add_space(4.0);
                    match self.updater.state() {
                        UpdateState::Checking => {
                            ui.label(
                                RichText::new("Đang kiểm tra bản mới...")
                                    .size(11.0)
                                    .color(palette.step2_sky),
                            );
                        }
                        UpdateState::Downloading { version } => {
                            ui.label(
                                RichText::new(format!("Đang tải {version}..."))
                                    .size(11.0)
                                    .color(palette.step2_sky),
                            );
                        }
                        UpdateState::ReadyToInstall { version, .. } => {
                            if ui
                                .add(
                                    Button::new(
                                        RichText::new(format!("Cập nhật {version}"))
                                            .size(11.0)
                                            .color(Color32::WHITE)
                                            .strong(),
                                    )
                                    .fill(Color32::from_rgb(0x16, 0xA3, 0x4A))
                                    .corner_radius(CornerRadius::same(12)),
                                )
                                .on_hover_text("Bản mới đã tải sẵn — nhấn để cài đặt & khởi động lại")
                                .clicked()
                            {
                                let _ = self.shell.store.save(&self.shell.state);
                                self.shell.tunnels.stop_all();
                                match self.updater.apply_staged_update_and_relaunch() {
                                    Ok(_) => {
                                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                    }
                                    Err(err) => {
                                        self.shell.status_toast =
                                            Some(format!("Lỗi cập nhật: {err}"));
                                    }
                                }
                            }
                        }
                        UpdateState::UpToDate { .. } => {
                            ui.label(
                                RichText::new("Đang dùng bản mới nhất")
                                    .size(11.0)
                                    .color(palette.ok),
                            );
                        }
                        UpdateState::Error { message } => {
                            if ui
                                .add(
                                    Button::new(
                                        RichText::new("Thử kiểm tra lại")
                                            .size(11.0)
                                            .color(palette.step1_amber),
                                    )
                                    .fill(Color32::from_rgb(0x2B, 0x2D, 0x35))
                                    .corner_radius(CornerRadius::same(12)),
                                )
                                .on_hover_text(message)
                                .clicked()
                            {
                                self.updater
                                    .start_check_and_download(env!("CARGO_PKG_VERSION"), false);
                            }
                        }
                        UpdateState::Idle | UpdateState::Installing { .. } => {
                            if ui
                                .add(
                                    Button::new(
                                        RichText::new("Kiểm tra cập nhật")
                                            .size(11.0)
                                            .color(palette.muted),
                                    )
                                    .fill(Color32::from_rgb(0x28, 0x2A, 0x31))
                                    .corner_radius(CornerRadius::same(12)),
                                )
                                .clicked()
                            {
                                self.updater
                                    .start_check_and_download(env!("CARGO_PKG_VERSION"), false);
                            }
                        }
                    }
                    ui.add_space(6.0);
                    let total = self.shell.state.connections.len();
                    let active = self.shell.tunnels.active_count();
                    let summary = if active > 0 {
                        format!("{total} cấu hình • {active} cổng đang mở")
                    } else {
                        format!("{total} cấu hình kết nối")
                    };
                    ui.label(
                        RichText::new(summary)
                            .size(12.0)
                            .color(if active > 0 {
                                palette.ok
                            } else {
                                palette.brand_amber
                            }),
                    );
                });

                ui.add_space(16.0);
                ui.separator();
                ui.add_space(8.0);

                // Quick Environment Filter
                ui.label(
                    RichText::new("MÔI TRƯỜNG")
                        .size(10.5)
                        .color(palette.muted)
                        .strong(),
                );
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    let all_env = self.shell.env_filter.is_none();
                    if ui
                        .add(
                            Button::new(RichText::new("Tất cả").size(11.5))
                                .fill(if all_env {
                                    palette.accent_sky
                                } else {
                                    Color32::from_rgb(0x32, 0x32, 0x36)
                                })
                                .corner_radius(CornerRadius::same(6)),
                        )
                        .clicked()
                    {
                        self.shell.env_filter = None;
                    }
                    for env in EnvironmentTag::all() {
                        let selected = self.shell.env_filter == Some(*env);
                        let (bg, fg) = env_pill_colors(*env);
                        if ui
                            .add(
                                Button::new(RichText::new(env.as_str()).size(11.5).color(
                                    if selected { Color32::WHITE } else { fg },
                                ))
                                .fill(if selected {
                                    palette.accent_sky
                                } else {
                                    bg
                                })
                                .corner_radius(CornerRadius::same(6)),
                            )
                            .clicked()
                        {
                            self.shell.env_filter = if selected { None } else { Some(*env) };
                        }
                    }
                });

                // Folders / Groups Filter
                if !self.shell.state.groups.is_empty() {
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new("THƯ MỤC")
                            .size(10.5)
                            .color(palette.muted)
                            .strong(),
                    );
                    ui.add_space(4.0);
                    let groups = self.shell.state.groups.clone();
                    for grp in groups {
                        let selected = self.shell.group_filter.as_deref() == Some(grp.id.as_str());
                        ui.horizontal(|ui| {
                            inline_icon(
                                ui,
                                IconKind::Folder,
                                14.0,
                                if selected {
                                    palette.step2_sky
                                } else {
                                    palette.muted
                                },
                            );
                            if ui.selectable_label(selected, &grp.name).clicked() {
                                self.shell.group_filter =
                                    if selected { None } else { Some(grp.id.clone()) };
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if icon_button(
                                    ui,
                                    IconKind::Close,
                                    Vec2::splat(20.0),
                                    11.0,
                                    palette.muted,
                                    Color32::TRANSPARENT,
                                    Stroke::NONE,
                                    CornerRadius::same(4),
                                )
                                .on_hover_text("Xoá thư mục")
                                .clicked()
                                {
                                    let _ = self.shell.delete_group(&grp.id);
                                }
                            });
                        });
                    }
                }

                // Bottom TablePlus-style pill action button + Vault Encryption indicator
                ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
                    ui.add_space(4.0);
                    let config_display = self.shell.store.path().display().to_string();
                    ui.horizontal(|ui| {
                        inline_icon(ui, IconKind::Lock, 13.0, palette.ok);
                        ui.label(
                            RichText::new("Mã hóa ChaCha20-Poly1305")
                                .size(11.0)
                                .color(palette.ok),
                        )
                        .on_hover_text(format!("Tự động lưu & mã hóa tại:\n{config_display}"));
                    });
                    ui.add_space(4.0);

                    if icon_text_button(
                        ui,
                        IconKind::Refresh,
                        palette.muted,
                        "Copy cấu hình JSON",
                        12.5,
                        palette.fg,
                        Color32::from_rgb(0x2F, 0x2F, 0x33),
                        Stroke::new(1.0_f32, palette.border),
                        CornerRadius::same(18),
                        Vec2::new(ui.available_width(), 34.0),
                    )
                    .on_hover_text(format!("Copy JSON (đã ẩn mật khẩu)\nVault: {config_display}"))
                    .clicked()
                        && let Ok(json) =
                            jump_engine::ConfigStore::export_pretty_json(&self.shell.state)
                    {
                        ctx.copy_text(json);
                        self.shell.status_toast = Some(
                            "Đã copy cấu hình JSON (đã ẩn mật khẩu) vào clipboard".to_string(),
                        );
                    }

                    if self.shell.tunnels.active_count() > 0 {
                        ui.add_space(6.0);
                        if icon_text_button(
                            ui,
                            IconKind::Stop,
                            palette.danger,
                            "Dừng tất cả tunnel",
                            12.5,
                            palette.danger,
                            palette.danger_bg,
                            Stroke::new(1.0_f32, palette.danger),
                            CornerRadius::same(18),
                            Vec2::new(ui.available_width(), 32.0),
                        )
                        .clicked()
                        {
                            self.shell.stop_all_tunnels();
                        }
                    }
                });
            });
    }

    fn render_log_drawer(&mut self, ctx: &egui::Context) {
        if !self.shell.show_log_drawer || self.shell.sidebar_view == SidebarView::Hosts {
            return;
        }
        let palette = self.palette;
        let selected = self.shell.selected_connection().cloned();

        TopBottomPanel::bottom("tunnel_log_drawer")
            .resizable(true)
            .default_height(165.0)
            .min_height(100.0)
            .max_height(320.0)
            .frame(
                Frame::NONE
                    .fill(Color32::from_rgb(0x16, 0x18, 0x1D))
                    .stroke(Stroke::new(1.0_f32, palette.border))
                    .inner_margin(Margin::symmetric(14, 8)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if let Some(conn) = &selected {
                        let status = self.shell.tunnel_status(&conn.id);
                        ui.label(
                            RichText::new(format!("TERMINAL LOG — {}", conn.name))
                                .size(11.5)
                                .color(palette.fg)
                                .strong(),
                        );
                        match &status {
                            TunnelStatus::Running { pid, local_port } => {
                                icon_pill_badge(
                                    ui,
                                    IconKind::DotFilled,
                                    &format!("PID {pid} | 127.0.0.1:{local_port}"),
                                    palette.ok_bg,
                                    palette.ok,
                                );
                                if ui.small_button("Copy endpoint").clicked() {
                                    ctx.copy_text(format!("127.0.0.1:{local_port}"));
                                    self.shell.status_toast =
                                        Some(format!("Đã copy 127.0.0.1:{local_port}"));
                                }
                            }
                            TunnelStatus::Starting => {
                                icon_pill_badge(
                                    ui,
                                    IconKind::Clock,
                                    "Đang kết nối lại...",
                                    Color32::from_rgb(0x45, 0x2B, 0x0F),
                                    palette.step1_amber,
                                );
                            }
                            TunnelStatus::Error { .. } => {
                                icon_pill_badge(
                                    ui,
                                    IconKind::Close,
                                    "Lỗi",
                                    palette.danger_bg,
                                    palette.danger,
                                );
                            }
                            _ => {
                                icon_pill_badge(
                                    ui,
                                    IconKind::DotHollow,
                                    "Chưa kết nối",
                                    Color32::from_rgb(0x2D, 0x2F, 0x36),
                                    palette.muted,
                                );
                            }
                        }

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.small_button("Ẩn log").clicked() {
                                self.shell.show_log_drawer = false;
                            }
                            if ui.small_button("Xoá log").clicked() {
                                self.shell.tunnels.clear_logs(&conn.id);
                            }
                            if ui.small_button("Copy lệnh").clicked() {
                                ctx.copy_text(conn.command_preview());
                                self.shell.status_toast =
                                    Some("Đã copy lệnh vào clipboard".to_string());
                            }
                        });
                    } else {
                        ui.label(
                            RichText::new("Chọn một kết nối để xem lệnh & log tunnel")
                                .color(palette.muted)
                                .size(12.0),
                        );
                    }
                });

                ui.add_space(4.0);
                if let Some(conn) = &selected {
                    ui.label(
                        RichText::new(format!("$ {}", conn.command_preview()))
                            .font(egui::FontId::monospace(11.5))
                            .color(palette.step2_sky),
                    );
                    ui.add_space(4.0);
                    let logs = self.shell.tunnels.logs(&conn.id);
                    ScrollArea::vertical()
                        .stick_to_bottom(true)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if logs.is_empty() {
                                ui.label(
                                    RichText::new("Nhấn 'Kết nối' (hoặc double-click vào dòng kết nối) để mở port tunnel.")
                                        .font(egui::FontId::monospace(11.5))
                                        .color(palette.muted),
                                );
                            } else {
                                for line in &logs {
                                    let is_benign_ssh_warn = line.contains("** WARNING:")
                                        || line.contains("** This session")
                                        || line.contains("** The server")
                                        || line.contains("** See https://")
                                        || line.contains("Warning: Permanently added");
                                    let color = if is_benign_ssh_warn || line.starts_with("[warn]") {
                                        palette.step1_amber
                                    } else if line.starts_with("[error]")
                                        || line.starts_with("[stderr]")
                                    {
                                        palette.danger
                                    } else if line.starts_with("[jump-server]") {
                                        palette.ok
                                    } else {
                                        palette.fg
                                    };
                                    ui.label(
                                        RichText::new(line)
                                            .font(egui::FontId::monospace(11.5))
                                            .color(color),
                                    );
                                }
                            }
                        });
                }
            });
    }

    /// Termius-style Right Inspector Panel ("Host Details") shown in the `Hosts (Terminal)` tab.
    fn render_host_details_panel(&mut self, ctx: &egui::Context) {
        if self.shell.sidebar_view != SidebarView::Hosts {
            return;
        }
        let palette = self.palette;
        let selected_host = self
            .shell
            .selected_connection()
            .filter(|c| c.protocol.is_terminal())
            .cloned()
            .or_else(|| {
                self.shell
                    .filtered_connections()
                    .first()
                    .copied()
                    .cloned()
            });

        SidePanel::right("termius_host_details")
            .resizable(false)
            .exact_width(292.0)
            .frame(
                Frame::NONE
                    .fill(Color32::from_rgb(0x18, 0x1B, 0x24))
                    .stroke(Stroke::new(1.0_f32, palette.border))
                    .inner_margin(Margin::symmetric(16, 14)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("Host Details")
                                .size(15.0)
                                .color(palette.fg)
                                .strong(),
                        );
                        ui.label(
                            RichText::new("Personal encrypted vault")
                                .size(11.0)
                                .color(palette.muted),
                        );
                    });

                    if let Some(host) = &selected_host {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if icon_button(
                                ui,
                                IconKind::Trash,
                                Vec2::splat(26.0),
                                14.0,
                                palette.muted,
                                Color32::TRANSPARENT,
                                Stroke::NONE,
                                CornerRadius::same(6),
                            )
                            .on_hover_text("Xoá Host")
                            .clicked()
                            {
                                self.delete_confirm_id = Some(host.id.clone());
                            }
                            if icon_button(
                                ui,
                                IconKind::Duplicate,
                                Vec2::splat(26.0),
                                14.0,
                                palette.muted,
                                Color32::TRANSPARENT,
                                Stroke::NONE,
                                CornerRadius::same(6),
                            )
                            .on_hover_text("Nhân bản Host")
                            .clicked()
                                && let Err(err) = self.shell.duplicate_connection(&host.id)
                            {
                                self.shell.status_toast = Some(format!("Lỗi: {err}"));
                            }
                            if ui
                                .add(
                                    Button::new(RichText::new("Sửa").size(12.0).color(palette.fg))
                                        .fill(Color32::from_rgb(0x28, 0x2D, 0x3A))
                                        .corner_radius(CornerRadius::same(6)),
                                )
                                .clicked()
                            {
                                let _ = self.shell.open_edit_connection_modal(&host.id);
                            }
                        });
                    }
                });

                ui.add_space(12.0);

                let Some(host) = selected_host else {
                    ui.add_space(24.0);
                    ui.label(
                        RichText::new("Chọn một Host hoặc bấm '+ NEW HOST' để tạo cấu hình SSH Terminal mới.")
                            .size(12.5)
                            .color(palette.muted),
                    );
                    return;
                };

                // Bottom pinned bright green Termius "Connect" button
                let connect_id = host.id.clone();
                let term_app_name = host.terminal.terminal_app.display_name();

                let body_h = (ui.available_height() - 56.0).max(120.0);
                ScrollArea::vertical()
                    .max_height(body_h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        // Address Card
                        Frame::NONE
                            .fill(Color32::from_rgb(0x20, 0x24, 0x30))
                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0x2D, 0x33, 0x44)))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::same(12))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new("Address")
                                        .size(11.5)
                                        .color(palette.muted)
                                        .strong(),
                                );
                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    paint_host_badge(ui, host.terminal.icon, 32.0);
                                    ui.add_space(6.0);
                                    ui.label(
                                        RichText::new(&host.terminal.host)
                                            .font(egui::FontId::monospace(13.0))
                                            .color(palette.fg)
                                            .strong(),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if ui.small_button("Copy").clicked() {
                                            ctx.copy_text(host.terminal.host.clone());
                                            self.shell.status_toast =
                                                Some("Đã copy địa chỉ Host".to_string());
                                        }
                                    });
                                });
                            });

                        ui.add_space(10.0);

                        // General Card
                        Frame::NONE
                            .fill(Color32::from_rgb(0x20, 0x24, 0x30))
                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0x2D, 0x33, 0x44)))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::same(12))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new("General")
                                        .size(11.5)
                                        .color(palette.muted)
                                        .strong(),
                                );
                                ui.add_space(6.0);
                                ui.label(
                                    RichText::new(&host.name)
                                        .size(14.0)
                                        .color(palette.fg)
                                        .strong(),
                                );
                                ui.add_space(6.0);
                                ui.horizontal_wrapped(|ui| {
                                    let (bg, fg) = env_pill_colors(host.environment);
                                    pill_badge(ui, host.environment.as_str(), bg, fg);
                                    for tag in &host.terminal.tags {
                                        pill_badge(
                                            ui,
                                            &format!("#{tag}"),
                                            Color32::from_rgb(0x2B, 0x31, 0x42),
                                            palette.muted,
                                        );
                                    }
                                });
                                ui.add_space(6.0);
                                ui.label(
                                    RichText::new(format!("Terminal: {term_app_name}"))
                                        .size(11.5)
                                        .color(palette.muted),
                                );
                            });

                        ui.add_space(10.0);

                        // SSH & Credentials Card
                        Frame::NONE
                            .fill(Color32::from_rgb(0x20, 0x24, 0x30))
                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0x2D, 0x33, 0x44)))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::same(12))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new("SSH on")
                                            .size(12.0)
                                            .color(palette.fg)
                                            .strong(),
                                    );
                                    pill_badge(
                                        ui,
                                        &host.terminal.port.to_string(),
                                        Color32::from_rgb(0x16, 0x1A, 0x24),
                                        palette.step2_sky,
                                    );
                                    ui.label(RichText::new("port").size(12.0).color(palette.muted));
                                });
                                ui.add_space(8.0);
                                ui.label(
                                    RichText::new("Credentials")
                                        .size(11.0)
                                        .color(palette.muted),
                                );
                                ui.add_space(4.0);

                                let user_disp = if host.terminal.username.trim().is_empty() {
                                    "(mặc định)".to_string()
                                } else {
                                    host.terminal.username.clone()
                                };
                                detail_kv_row(ui, "User", &user_disp, palette);

                                let key_disp = if host.terminal.private_key_path.trim().is_empty() {
                                    "(không dùng key)".to_string()
                                } else {
                                    host.terminal.private_key_path.clone()
                                };
                                detail_kv_row(ui, "Key", &key_disp, palette);

                                let pw_disp = if host.terminal.effective_password().is_empty() {
                                    "(chưa đặt)".to_string()
                                } else {
                                    "•••••••• (đã mã hóa)".to_string()
                                };
                                detail_kv_row(ui, "Password", &pw_disp, palette);

                                if host.terminal.jump_host.enabled {
                                    let jh = if host.terminal.jump_host_2.enabled {
                                        format!(
                                            "{}@{} -> {}@{}",
                                            host.terminal.jump_host.username,
                                            host.terminal.jump_host.host,
                                            host.terminal.jump_host_2.username,
                                            host.terminal.jump_host_2.host
                                        )
                                    } else {
                                        format!(
                                            "{}@{}",
                                            host.terminal.jump_host.username,
                                            host.terminal.jump_host.host
                                        )
                                    };
                                    detail_kv_row(ui, "Jump (-J)", &jh, palette);
                                }

                                ui.add_space(8.0);
                                let cmd = host.command_preview();
                                Frame::NONE
                                    .fill(Color32::from_rgb(0x13, 0x17, 0x22))
                                    .corner_radius(CornerRadius::same(6))
                                    .inner_margin(Margin::same(8))
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new(&cmd)
                                                .font(egui::FontId::monospace(11.0))
                                                .color(palette.step2_sky),
                                        );
                                        if ui.small_button("Copy lệnh SSH").clicked() {
                                            ctx.copy_text(cmd);
                                            self.shell.status_toast =
                                                Some("Đã copy lệnh SSH vào clipboard".to_string());
                                        }
                                    });
                            });
                    });

                ui.add_space(10.0);
                // Termius signature bright emerald-green Connect button
                if icon_text_button(
                    ui,
                    IconKind::Terminal,
                    Color32::WHITE,
                    "Connect (Mở Terminal)",
                    13.5,
                    Color32::WHITE,
                    Color32::from_rgb(0x16, 0xA3, 0x4A),
                    Stroke::new(1.0_f32, Color32::from_rgb(0x22, 0xC5, 0x5E)),
                    CornerRadius::same(8),
                    Vec2::new(ui.available_width(), 38.0),
                )
                .clicked()
                    && let Err(err) = self.shell.open_ssh_terminal(&connect_id)
                {
                    self.shell.status_toast = Some(format!("Lỗi mở Terminal: {err}"));
                }
            });
    }

    fn render_hosts_grid_panel(&mut self, ctx: &egui::Context) {
        let palette = self.palette;
        CentralPanel::default()
            .frame(
                Frame::NONE
                    .fill(Color32::from_rgb(0x14, 0x17, 0x1F))
                    .inner_margin(Margin::symmetric(20, 14)),
            )
            .show(ctx, |ui| {
                // === TERMIUS TOP QUICK-CONNECT & SEARCH BAR ===
                Frame::NONE
                    .fill(Color32::from_rgb(0x21, 0x26, 0x34))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0x30, 0x37, 0x4A)))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(12, 7))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            inline_icon(ui, IconKind::Search, 14.0, palette.muted);
                            let input_w = (ui.available_width() - 125.0).max(160.0);
                            let resp = ui.add(
                                TextEdit::singleline(&mut self.shell.search_query)
                                    .frame(false)
                                    .desired_width(input_w)
                                    .hint_text("Tìm host hoặc nhập ssh user@hostname..."),
                            );
                            let enter_pressed =
                                resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let can_quick = self.shell.search_query.contains('@')
                                    || self.shell.search_query.trim().starts_with("ssh ");
                                let connect_clicked = ui
                                    .add(
                                        Button::new(
                                            RichText::new("CONNECT")
                                                .size(11.5)
                                                .color(if can_quick {
                                                    Color32::WHITE
                                                } else {
                                                    palette.muted
                                                })
                                                .strong(),
                                        )
                                        .fill(if can_quick {
                                            Color32::from_rgb(0x16, 0xA3, 0x4A)
                                        } else {
                                            Color32::from_rgb(0x2A, 0x30, 0x40)
                                        })
                                        .corner_radius(CornerRadius::same(6))
                                        .min_size(Vec2::new(82.0, 26.0)),
                                    )
                                    .clicked();

                                if (connect_clicked || (enter_pressed && can_quick)) && can_quick {
                                    let q = self.shell.search_query.clone();
                                    if let Err(err) = self.shell.quick_connect_ssh(&q) {
                                        self.shell.status_toast = Some(format!("Lỗi: {err}"));
                                    }
                                }

                                if !self.shell.search_query.is_empty()
                                    && icon_button(
                                        ui,
                                        IconKind::Close,
                                        Vec2::splat(20.0),
                                        11.0,
                                        palette.muted,
                                        Color32::TRANSPARENT,
                                        Stroke::NONE,
                                        CornerRadius::same(4),
                                    )
                                    .clicked()
                                {
                                    self.shell.search_query.clear();
                                }
                            });
                        });
                    });

                ui.add_space(12.0);

                // === ACTION BAR: [+ NEW HOST] [Folder+] ===
                ui.horizontal(|ui| {
                    if icon_text_button(
                        ui,
                        IconKind::Plus,
                        Color32::WHITE,
                        "NEW HOST",
                        12.0,
                        Color32::WHITE,
                        Color32::from_rgb(0x16, 0xA3, 0x4A),
                        Stroke::NONE,
                        CornerRadius::same(8),
                        Vec2::new(108.0, 30.0),
                    )
                    .on_hover_text("Thêm cấu hình Host SSH Terminal mới (Cmd/Ctrl+N)")
                    .clicked()
                    {
                        self.shell
                            .open_new_connection_modal(ConnectionProtocol::SshTerminal);
                    }

                    if icon_button(
                        ui,
                        IconKind::FolderPlus,
                        Vec2::new(34.0, 30.0),
                        15.0,
                        palette.fg,
                        Color32::from_rgb(0x25, 0x2B, 0x3B),
                        Stroke::NONE,
                        CornerRadius::same(8),
                    )
                    .on_hover_text("Tạo thư mục nhóm Host")
                    .clicked()
                    {
                        self.shell.new_group_modal_open = true;
                        self.shell.new_group_name.clear();
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new("Nhấn đúp vào card để mở Terminal ngay")
                                .size(11.5)
                                .color(palette.muted),
                        );
                    });
                });

                if let Some(toast) = self.shell.status_toast.clone() {
                    ui.add_space(8.0);
                    Frame::NONE
                        .fill(Color32::from_rgb(0x1B, 0x26, 0x3B))
                        .stroke(Stroke::new(1.0_f32, palette.accent_sky))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(10, 5))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(toast).size(12.0).color(palette.fg));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if icon_button(
                                        ui,
                                        IconKind::Close,
                                        Vec2::splat(20.0),
                                        11.0,
                                        palette.muted,
                                        Color32::TRANSPARENT,
                                        Stroke::NONE,
                                        CornerRadius::same(4),
                                    )
                                    .clicked()
                                    {
                                        self.shell.status_toast = None;
                                    }
                                });
                            });
                        });
                }

                ui.add_space(14.0);

                let hosts: Vec<ConnectionProfile> = self
                    .shell
                    .filtered_connections()
                    .into_iter()
                    .cloned()
                    .collect();

                ui.label(
                    RichText::new(format!("Hosts ({})", hosts.len()))
                        .size(13.0)
                        .color(palette.fg)
                        .strong(),
                );
                ui.add_space(8.0);

                if hosts.is_empty() {
                    ui.add_space(36.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new("Chưa có SSH Host nào")
                                .size(15.0)
                                .color(palette.muted),
                        );
                        ui.add_space(8.0);
                        if icon_text_button(
                            ui,
                            IconKind::Plus,
                            Color32::WHITE,
                            "Tạo Host SSH mới",
                            12.5,
                            Color32::WHITE,
                            Color32::from_rgb(0x16, 0xA3, 0x4A),
                            Stroke::NONE,
                            CornerRadius::same(8),
                            Vec2::new(150.0, 34.0),
                        )
                        .clicked()
                        {
                            self.shell
                                .open_new_connection_modal(ConnectionProtocol::SshTerminal);
                        }
                    });
                    return;
                }

                let mut action_select: Option<String> = None;
                let mut action_connect: Option<String> = None;
                let mut action_edit: Option<String> = None;
                let mut action_duplicate: Option<String> = None;
                let mut action_delete: Option<String> = None;
                let mut action_copy: Option<String> = None;

                let avail_w = ui.available_width();
                let cols = if avail_w >= 660.0 {
                    3usize
                } else if avail_w >= 410.0 {
                    2usize
                } else {
                    1usize
                };
                let gap = 12.0;
                let card_w = ((avail_w - gap * ((cols as f32) - 1.0)) / (cols as f32)).max(190.0);

                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for row_chunk in hosts.chunks(cols) {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = gap;
                                for host in row_chunk {
                                    let is_selected = self
                                        .shell
                                        .state
                                        .selected_connection_id
                                        .as_deref()
                                        == Some(host.id.as_str());

                                    let resp = render_termius_host_card(
                                        ui,
                                        host,
                                        is_selected,
                                        card_w,
                                        &palette,
                                    );
                                    if resp.clicked() {
                                        action_select = Some(host.id.clone());
                                    }
                                    if resp.double_clicked() {
                                        action_select = Some(host.id.clone());
                                        action_connect = Some(host.id.clone());
                                    }
                                    resp.context_menu(|ui| {
                                        if ui.button("Mở Terminal (Connect)").clicked() {
                                            action_connect = Some(host.id.clone());
                                            ui.close_menu();
                                        }
                                        if ui.button("Chỉnh sửa").clicked() {
                                            action_edit = Some(host.id.clone());
                                            ui.close_menu();
                                        }
                                        if ui.button("Copy lệnh SSH").clicked() {
                                            action_copy = Some(host.command_preview());
                                            ui.close_menu();
                                        }
                                        if ui.button("Nhân bản").clicked() {
                                            action_duplicate = Some(host.id.clone());
                                            ui.close_menu();
                                        }
                                        ui.separator();
                                        if ui
                                            .button(RichText::new("Xoá").color(palette.danger))
                                            .clicked()
                                        {
                                            action_delete = Some(host.id.clone());
                                            ui.close_menu();
                                        }
                                    });
                                }
                            });
                            ui.add_space(10.0);
                        }
                    });

                if let Some(id) = action_select {
                    self.shell.select_connection(&id);
                }
                if let Some(cmd) = action_copy {
                    ctx.copy_text(cmd);
                    self.shell.status_toast = Some("Đã copy lệnh SSH vào clipboard".to_string());
                }
                if let Some(id) = action_connect
                    && let Err(err) = self.shell.open_ssh_terminal(&id)
                {
                    self.shell.status_toast = Some(format!("Lỗi mở Terminal: {err}"));
                }
                if let Some(id) = action_edit {
                    let _ = self.shell.open_edit_connection_modal(&id);
                }
                if let Some(id) = action_duplicate
                    && let Err(err) = self.shell.duplicate_connection(&id)
                {
                    self.shell.status_toast = Some(format!("Lỗi: {err}"));
                }
                if let Some(id) = action_delete {
                    self.delete_confirm_id = Some(id);
                }
            });
    }

    fn render_main_panel(&mut self, ctx: &egui::Context) {
        let palette = self.palette;
        CentralPanel::default()
            .frame(
                Frame::NONE
                    .fill(palette.main_bg)
                    .inner_margin(Margin::symmetric(18, 14)),
            )
            .show(ctx, |ui| {
                // === TOP TABLEPLUS TOOLBAR: [+ Tạo mới] [K8s+] [Folder+] [ Search bar ... ] ===
                ui.horizontal(|ui| {
                    if icon_text_button(
                        ui,
                        IconKind::Plus,
                        Color32::WHITE,
                        "Tạo mới",
                        12.5,
                        Color32::WHITE,
                        palette.accent_sky,
                        Stroke::NONE,
                        CornerRadius::same(16),
                        Vec2::new(92.0, 32.0),
                    )
                    .on_hover_text("Thêm kết nối SSH Tunnel mới (Cmd/Ctrl+N)")
                    .clicked()
                    {
                        self.shell
                            .open_new_connection_modal(ConnectionProtocol::SshTunnel);
                    }

                    let k8s_btn = Button::new(
                        RichText::new("K8s+")
                            .size(12.0)
                            .color(palette.step2_sky)
                            .strong(),
                    )
                    .fill(Color32::from_rgb(0x2B, 0x2B, 0x2F))
                    .corner_radius(CornerRadius::same(16))
                    .min_size(Vec2::new(48.0, 32.0));
                    if ui
                        .add(k8s_btn)
                        .on_hover_text("Thêm kết nối kubectl port-forward mới")
                        .clicked()
                    {
                        self.shell
                            .open_new_connection_modal(ConnectionProtocol::KubectlPortForward);
                    }

                    if icon_button(
                        ui,
                        IconKind::FolderPlus,
                        Vec2::new(36.0, 32.0),
                        16.0,
                        palette.fg,
                        Color32::from_rgb(0x2B, 0x2B, 0x2F),
                        Stroke::NONE,
                        CornerRadius::same(16),
                    )
                    .on_hover_text("Tạo thư mục nhóm kết nối")
                    .clicked()
                    {
                        self.shell.new_group_modal_open = true;
                        self.shell.new_group_name.clear();
                    }

                    ui.add_space(6.0);

                    // Rounded search input matching TablePlus's search pill
                    Frame::NONE
                        .fill(palette.search_bg)
                        .stroke(Stroke::new(1.0_f32, palette.border))
                        .corner_radius(CornerRadius::same(16))
                        .inner_margin(Margin::symmetric(12, 6))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                inline_icon(ui, IconKind::Search, 14.0, palette.muted);
                                let search_w = (ui.available_width() - 30.0).max(120.0);
                                ui.add(
                                    TextEdit::singleline(&mut self.shell.search_query)
                                        .frame(false)
                                        .desired_width(search_w)
                                        .hint_text("Tìm kết nối..."),
                                );
                                if !self.shell.search_query.is_empty()
                                    && icon_button(
                                        ui,
                                        IconKind::Close,
                                        Vec2::splat(18.0),
                                        11.0,
                                        palette.muted,
                                        Color32::TRANSPARENT,
                                        Stroke::NONE,
                                        CornerRadius::same(4),
                                    )
                                    .clicked()
                                {
                                    self.shell.search_query.clear();
                                }
                            });
                        });
                });

                // Optional toast banner
                if let Some(toast) = self.shell.status_toast.clone() {
                    ui.add_space(8.0);
                    Frame::NONE
                        .fill(Color32::from_rgb(0x1B, 0x26, 0x3B))
                        .stroke(Stroke::new(1.0_f32, palette.accent_sky))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(10, 5))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(toast).size(12.0).color(palette.fg));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if icon_button(
                                        ui,
                                        IconKind::Close,
                                        Vec2::splat(20.0),
                                        11.0,
                                        palette.muted,
                                        Color32::TRANSPARENT,
                                        Stroke::NONE,
                                        CornerRadius::same(4),
                                    )
                                    .clicked()
                                    {
                                        self.shell.status_toast = None;
                                    }
                                    if !self.shell.show_log_drawer
                                        && ui.small_button("Hiện log").clicked()
                                    {
                                        self.shell.show_log_drawer = true;
                                    }
                                });
                            });
                        });
                }

                ui.add_space(12.0);

                // === CONNECTION LIST ===
                let connections: Vec<ConnectionProfile> = self
                    .shell
                    .filtered_connections()
                    .into_iter()
                    .cloned()
                    .collect();

                if connections.is_empty() {
                    ui.add_space(40.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new("Không tìm thấy kết nối phù hợp")
                                .size(15.0)
                                .color(palette.muted),
                        );
                        ui.add_space(8.0);
                        if ui.button("+ Tạo kết nối mới").clicked() {
                            self.shell
                                .open_new_connection_modal(ConnectionProtocol::SshTunnel);
                        }
                    });
                } else {
                    let mut action_toggle: Option<String> = None;
                    let mut action_edit: Option<String> = None;
                    let mut action_duplicate: Option<String> = None;
                    let mut action_delete: Option<String> = None;
                    let mut action_select: Option<String> = None;
                    let mut action_copy_cmd: Option<String> = None;

                    ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            for conn in &connections {
                                let is_selected = self
                                    .shell
                                    .state
                                    .selected_connection_id
                                    .as_deref()
                                    == Some(conn.id.as_str());
                                let status = self.shell.tunnel_status(&conn.id);

                                let row_resp = render_connection_row(
                                    ui,
                                    conn,
                                    is_selected,
                                    &status,
                                    &palette,
                                    &mut action_toggle,
                                    &mut action_edit,
                                    &mut action_duplicate,
                                    &mut action_delete,
                                    &mut action_copy_cmd,
                                );

                                if row_resp.clicked() {
                                    action_select = Some(conn.id.clone());
                                }
                                if row_resp.double_clicked() {
                                    action_select = Some(conn.id.clone());
                                    action_toggle = Some(conn.id.clone());
                                }
                                row_resp.context_menu(|ui| {
                                    let toggle_lbl = if status.is_active() {
                                        "Ngắt kết nối"
                                    } else {
                                        "Kết nối ngay"
                                    };
                                    if ui.button(toggle_lbl).clicked() {
                                        action_toggle = Some(conn.id.clone());
                                        ui.close_menu();
                                    }
                                    if ui.button("Chỉnh sửa").clicked() {
                                        action_edit = Some(conn.id.clone());
                                        ui.close_menu();
                                    }
                                    if ui.button("Copy lệnh CLI").clicked() {
                                        action_copy_cmd = Some(conn.command_preview());
                                        ui.close_menu();
                                    }
                                    if ui.button("Nhân bản").clicked() {
                                        action_duplicate = Some(conn.id.clone());
                                        ui.close_menu();
                                    }
                                    ui.separator();
                                    if ui
                                        .button(RichText::new("Xoá").color(palette.danger))
                                        .clicked()
                                    {
                                        action_delete = Some(conn.id.clone());
                                        ui.close_menu();
                                    }
                                });

                                ui.add_space(4.0);
                            }
                        });

                    if let Some(id) = action_select {
                        self.shell.select_connection(&id);
                    }
                    if let Some(cmd) = action_copy_cmd {
                        ctx.copy_text(cmd);
                        self.shell.status_toast = Some("Đã copy lệnh CLI vào clipboard".to_string());
                    }
                    if let Some(id) = action_toggle
                        && let Err(err) = self.shell.toggle_tunnel(&id)
                    {
                        self.shell.status_toast = Some(format!("Lỗi: {err}"));
                    }
                    if let Some(id) = action_edit {
                        let _ = self.shell.open_edit_connection_modal(&id);
                    }
                    if let Some(id) = action_duplicate
                        && let Err(err) = self.shell.duplicate_connection(&id)
                    {
                        self.shell.status_toast = Some(format!("Lỗi: {err}"));
                    }
                    if let Some(id) = action_delete {
                        self.delete_confirm_id = Some(id);
                    }
                }
            });
    }

    fn render_popups(&mut self, ctx: &egui::Context) {
        let palette = self.palette;

        // 1. Add / Edit Connection Modal ("Chỉnh sửa kết nối")
        if self.shell.editor_modal.is_some() {
            let groups = self.shell.state.groups.clone();
            let saved_hosts = self.shell.state.connections.clone();
            let action = if let Some(form) = self.shell.editor_modal.as_mut() {
                render_connection_modal(ctx, form, &groups, &saved_hosts, &palette)
            } else {
                ModalAction::None
            };

            match action {
                ModalAction::None => {}
                ModalAction::Close => self.shell.close_editor_modal(),
                ModalAction::SaveOnly => {
                    if let Err(err) = self.shell.save_editor_modal(false) {
                        self.shell.status_toast = Some(format!("Lỗi lưu kết nối: {err}"));
                    }
                }
                ModalAction::SaveAndConnect => {
                    if let Err(err) = self.shell.save_editor_modal(true) {
                        self.shell.status_toast = Some(format!("Lỗi kết nối: {err}"));
                    }
                }
            }
        }

        // 2. New Group Modal
        if self.shell.new_group_modal_open {
            egui::Window::new("Tạo thư mục mới")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .fixed_size(Vec2::new(340.0, 120.0))
                .show(ctx, |ui| {
                    ui.label(RichText::new("Tên thư mục / dự án:").color(palette.muted));
                    ui.add(
                        TextEdit::singleline(&mut self.shell.new_group_name)
                            .desired_width(f32::INFINITY)
                            .hint_text("vd: Staging, Production, K8s..."),
                    );
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .add(
                                    Button::new(
                                        RichText::new("Tạo thư mục")
                                            .color(Color32::WHITE)
                                            .strong(),
                                    )
                                    .fill(palette.accent_sky),
                                )
                                .clicked()
                            {
                                let name = self.shell.new_group_name.clone();
                                if let Err(err) = self.shell.create_group(name) {
                                    self.shell.status_toast = Some(format!("Lỗi: {err}"));
                                }
                            }
                            if ui.button("Huỷ").clicked() {
                                self.shell.new_group_modal_open = false;
                            }
                        });
                    });
                });
        }

        // 3. Delete Confirmation Modal
        if let Some(target_id) = self.delete_confirm_id.clone() {
            let conn_name = self
                .shell
                .state
                .find_connection(&target_id)
                .map(|c| c.name.clone())
                .unwrap_or_else(|| target_id.clone());

            egui::Window::new("Xác nhận xoá")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .fixed_size(Vec2::new(360.0, 115.0))
                .show(ctx, |ui| {
                    ui.label(format!("Bạn có chắc muốn xoá kết nối '{conn_name}'?"));
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .add(
                                    Button::new(
                                        RichText::new("Xoá kết nối")
                                            .color(Color32::WHITE)
                                            .strong(),
                                    )
                                    .fill(Color32::from_rgb(0xB9, 0x1C, 0x1C)),
                                )
                                .clicked()
                            {
                                let _ = self.shell.delete_connection(&target_id);
                                self.delete_confirm_id = None;
                            }
                            if ui.button("Huỷ").clicked() {
                                self.delete_confirm_id = None;
                            }
                        });
                    });
                });
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_connection_row(
    ui: &mut Ui,
    conn: &ConnectionProfile,
    is_selected: bool,
    status: &TunnelStatus,
    palette: &AppPalette,
    action_toggle: &mut Option<String>,
    action_edit: &mut Option<String>,
    action_duplicate: &mut Option<String>,
    action_delete: &mut Option<String>,
    action_copy_cmd: &mut Option<String>,
) -> egui::Response {
    let fill = if is_selected {
        palette.row_selected
    } else {
        Color32::TRANSPARENT
    };

    let mut info_resp: Option<egui::Response> = None;

    let frame_resp = Frame::NONE
        .fill(fill)
        .stroke(match status {
            TunnelStatus::Running { .. } => Stroke::new(1.0_f32, Color32::from_rgb(0x1E, 0x5E, 0x3A)),
            TunnelStatus::Starting => Stroke::new(1.0_f32, Color32::from_rgb(0xB4, 0x53, 0x09)),
            _ if is_selected => Stroke::new(1.0_f32, palette.border),
            _ => Stroke::NONE,
        })
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(12, 9))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                // Clickable left area (service badge + title + subtitle) — does NOT overlap right buttons!
                let left_group = ui.horizontal(|ui| {
                    // Circular TablePlus Service Badge (Ms / Pg / K8 / ...)
                    paint_service_badge(ui, conn.service, 36.0);
                    ui.add_space(6.0);

                    // Middle: Title + Env Pill + Live Status Pill + Subtitle
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(&conn.name)
                                    .size(14.5)
                                    .color(palette.fg)
                                    .strong(),
                            );

                            let (env_bg, env_fg) = env_pill_colors(conn.environment);
                            pill_badge(ui, conn.environment.as_str(), env_bg, env_fg);

                            match status {
                                TunnelStatus::Running { local_port, .. } => {
                                    icon_pill_badge(
                                        ui,
                                        IconKind::DotFilled,
                                        &format!("Mở :{local_port}"),
                                        palette.ok_bg,
                                        palette.ok,
                                    );
                                }
                                TunnelStatus::Starting => {
                                    icon_pill_badge(
                                        ui,
                                        IconKind::Clock,
                                        "Đang nối lại...",
                                        Color32::from_rgb(0x45, 0x2B, 0x0F),
                                        palette.step1_amber,
                                    );
                                }
                                TunnelStatus::Error { .. } => {
                                    icon_pill_badge(
                                        ui,
                                        IconKind::DotFilled,
                                        "Lỗi",
                                        palette.danger_bg,
                                        palette.danger,
                                    );
                                }
                                _ => {}
                            }
                        });

                        ui.label(
                            RichText::new(conn.subtitle())
                                .size(12.0)
                                .color(palette.muted),
                        );
                    });
                });

                info_resp = Some(ui.interact(
                    left_group.response.rect,
                    ui.make_persistent_id(format!("row_info_{}", conn.id)),
                    Sense::click(),
                ));

                // Right action buttons (never overlapped by row click handler)
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    // Delete
                    if icon_button(
                        ui,
                        IconKind::Trash,
                        Vec2::new(26.0, 26.0),
                        14.0,
                        palette.muted,
                        Color32::TRANSPARENT,
                        Stroke::NONE,
                        CornerRadius::same(6),
                    )
                    .on_hover_text("Xoá kết nối")
                    .clicked()
                    {
                        *action_delete = Some(conn.id.clone());
                    }

                    // Duplicate
                    if icon_button(
                        ui,
                        IconKind::Duplicate,
                        Vec2::new(26.0, 26.0),
                        14.0,
                        palette.muted,
                        Color32::TRANSPARENT,
                        Stroke::NONE,
                        CornerRadius::same(6),
                    )
                    .on_hover_text("Nhân bản kết nối")
                    .clicked()
                    {
                        *action_duplicate = Some(conn.id.clone());
                    }

                    // Edit
                    if ui
                        .add(
                            Button::new(RichText::new("Sửa").size(12.0).color(palette.fg))
                                .fill(Color32::from_rgb(0x2E, 0x31, 0x38))
                                .corner_radius(CornerRadius::same(6)),
                        )
                        .clicked()
                    {
                        *action_edit = Some(conn.id.clone());
                    }

                    // Copy command
                    if ui
                        .add(
                            Button::new(RichText::new("Copy").size(12.0).color(palette.muted))
                                .fill(Color32::from_rgb(0x28, 0x2A, 0x30))
                                .corner_radius(CornerRadius::same(6)),
                        )
                        .on_hover_text("Copy lệnh CLI")
                        .clicked()
                    {
                        *action_copy_cmd = Some(conn.command_preview());
                    }

                    // Connect / Disconnect primary toggle button
                    let (btn_text, btn_fill, btn_fg) = if status.is_active() {
                        ("Ngắt", palette.danger_bg, palette.danger)
                    } else {
                        ("Kết nối", palette.accent_sky, Color32::WHITE)
                    };
                    if ui
                        .add(
                            Button::new(RichText::new(btn_text).size(12.0).color(btn_fg).strong())
                                .fill(btn_fill)
                                .corner_radius(CornerRadius::same(6))
                                .min_size(Vec2::new(66.0, 26.0)),
                        )
                        .clicked()
                    {
                        *action_toggle = Some(conn.id.clone());
                    }
                });
            });
        });

    let hover_rect = frame_resp.response.rect;
    if ui.rect_contains_pointer(hover_rect) && !is_selected {
        ui.painter().rect_stroke(
            hover_rect,
            CornerRadius::same(10),
            Stroke::new(1.0_f32, palette.border),
            egui::StrokeKind::Inside,
        );
    }
    info_resp.unwrap_or(frame_resp.response)
}

fn detail_kv_row(ui: &mut Ui, key: &str, value: &str, palette: AppPalette) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(format!("{key}:")).size(11.5).color(palette.muted));
        ui.label(
            RichText::new(value)
                .size(11.5)
                .color(palette.fg),
        );
    });
}

fn render_termius_host_card(
    ui: &mut Ui,
    host: &ConnectionProfile,
    is_selected: bool,
    width: f32,
    palette: &AppPalette,
) -> egui::Response {
    let bg = if is_selected {
        Color32::from_rgb(0x25, 0x2B, 0x3B)
    } else {
        Color32::from_rgb(0x1E, 0x22, 0x2E)
    };
    let border = if is_selected {
        Stroke::new(1.5_f32, Color32::from_rgb(0x22, 0xC5, 0x5E))
    } else {
        Stroke::new(1.0_f32, Color32::from_rgb(0x2B, 0x31, 0x42))
    };

    let frame = Frame::NONE
        .fill(bg)
        .stroke(border)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(width - 26.0);
            ui.set_min_height(46.0);
            ui.horizontal(|ui| {
                paint_host_badge(ui, host.terminal.icon, 36.0);
                ui.add_space(6.0);
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(&host.name)
                            .size(13.5)
                            .color(palette.fg)
                            .strong(),
                    );
                    let sub = if host.terminal.username.trim().is_empty() {
                        format!("ssh, {}", host.terminal.host)
                    } else {
                        format!("ssh, {}", host.terminal.username)
                    };
                    ui.label(RichText::new(sub).size(11.5).color(palette.muted));
                });
            });
        });

    let resp = ui.interact(
        frame.response.rect,
        ui.make_persistent_id(format!("termius_card_{}", host.id)),
        Sense::click(),
    );
    if resp.hovered() && !is_selected {
        ui.painter().rect_stroke(
            frame.response.rect,
            CornerRadius::same(10),
            Stroke::new(1.0_f32, Color32::from_rgb(0x47, 0x55, 0x69)),
            egui::StrokeKind::Inside,
        );
    }
    resp
}

impl eframe::App for JumpGuiApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.shell.poll_tunnels();
        self.handle_shortcuts(ctx);

        self.render_update_banner(ctx);
        self.render_sidebar(ctx);
        self.render_host_details_panel(ctx);
        self.render_log_drawer(ctx);
        if self.shell.sidebar_view == SidebarView::Hosts {
            self.render_hosts_grid_panel(ctx);
        } else {
            self.render_main_panel(ctx);
        }
        self.render_popups(ctx);

        if self.shell.tunnels.active_count() > 0 || self.updater.is_busy() {
            ctx.request_repaint_after(Duration::from_millis(350));
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        let _ = self.shell.store.save(&self.shell.state);
        self.shell.tunnels.stop_all();
    }
}
