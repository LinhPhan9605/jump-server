//! Native TablePlus-inspired Desktop GUI (`eframe` / `egui`) for JumpServer.

use std::time::Duration;

use eframe::egui::{
    self, Align, Button, CentralPanel, Color32, CornerRadius, Frame, Key, Layout, Margin,
    Modifiers, RichText, ScrollArea, Sense, SidePanel, Stroke, TextEdit, TopBottomPanel, Ui, Vec2,
};
use jump_core::{
    AppLanguage, ConnectionProfile, ConnectionProtocol, EnvironmentTag, TunnelStatus,
};
use jump_engine::{UpdateManager, UpdateState};
use jump_ui::{JumpAppShell, SidebarView};

use crate::font::setup_system_fonts;
use crate::i18n::tr;
use crate::icons::{IconKind, icon_button, icon_pill_badge, icon_text_button, inline_icon};
use crate::modal::{ModalAction, render_connection_modal};
use crate::theme::{
    AppPalette, apply_global_visuals, env_pill_colors, paint_host_badge,
    paint_service_square_badge, pill_badge,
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
        let lang = self.shell.language();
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
                            let msg = match lang {
                                AppLanguage::Vi => format!(
                                    "Phát hiện bản mới {version} — đang tự động tải về và xác minh SHA-256..."
                                ),
                                AppLanguage::En => format!(
                                    "New version {version} found — downloading and verifying SHA-256..."
                                ),
                            };
                            ui.label(RichText::new(msg).size(12.0).color(palette.fg));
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
                            let ready_msg = match lang {
                                AppLanguage::Vi => format!(
                                    "Đã tải sẵn JumpServer {version} — bấm cài đặt để cập nhật & khởi động lại."
                                ),
                                AppLanguage::En => format!(
                                    "JumpServer {version} is ready — click install to update & relaunch."
                                ),
                            };
                            ui.label(
                                RichText::new(ready_msg)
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
                                .on_hover_text(tr(lang, "Để sau", "Later"))
                                .clicked()
                                {
                                    dismiss = true;
                                }
                                if ui
                                    .add(
                                        Button::new(
                                            RichText::new(tr(
                                                lang,
                                                "Cài đặt & Khởi động lại",
                                                "Install & Relaunch",
                                            ))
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
                                    RichText::new(tr(lang, "Chi tiết", "Details"))
                                        .size(11.5)
                                        .color(palette.step2_sky),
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
                            self.shell.status_toast = Some(format!(
                                "{}: {err}",
                                tr(lang, "Lỗi cập nhật", "Update error")
                            ));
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
                        let inst_msg = match lang {
                            AppLanguage::Vi => {
                                format!("Đang cài đặt JumpServer {version} và khởi động lại...")
                            }
                            AppLanguage::En => {
                                format!("Installing JumpServer {version} and relaunching...")
                            }
                        };
                        ui.label(
                            RichText::new(inst_msg)
                                .size(12.0)
                                .color(palette.ok)
                                .strong(),
                        );
                    });
            }
            UpdateState::Error { message } => {
                let palette = self.palette;
                let mut dismiss = false;
                TopBottomPanel::top("jump_update_banner")
                    .frame(
                        Frame::NONE
                            .fill(Color32::from_rgb(0x36, 0x18, 0x1C))
                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0x7F, 0x29, 0x33)))
                            .inner_margin(Margin::symmetric(14, 7)),
                    )
                    .show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            inline_icon(ui, IconKind::DotFilled, 11.0, palette.danger);
                            let err_msg = format!(
                                "{}: {message}",
                                tr(lang, "Lỗi cập nhật", "Update error")
                            );
                            ui.label(RichText::new(err_msg).size(12.0).color(palette.fg));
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
                                .on_hover_text(tr(lang, "Đóng", "Dismiss"))
                                .clicked()
                                {
                                    dismiss = true;
                                }
                                ui.hyperlink_to(
                                    RichText::new(tr(lang, "Tải thủ công", "Manual download"))
                                        .size(11.5)
                                        .color(palette.step2_sky),
                                    jump_engine::updater::GITHUB_RELEASES_PAGE,
                                );
                            });
                        });
                    });
                if dismiss {
                    self.updater.dismiss_banner();
                }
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
        let lang = self.shell.language();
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
                    let needs_select = self
                        .shell
                        .selected_connection()
                        .is_none_or(|c| c.protocol.is_terminal());
                    if needs_select
                        && let Some(first_pf) = self
                            .shell
                            .state
                            .connections
                            .iter()
                            .find(|c| !c.protocol.is_terminal())
                            .map(|c| c.id.clone())
                    {
                        self.shell.select_connection(&first_pf);
                    }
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
                    &format!(
                        "{}  ({active_cnt})",
                        tr(lang, "Tunnel đang mở", "Active Tunnels")
                    ),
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
                    let needs_select = self
                        .shell
                        .selected_connection()
                        .is_none_or(|c| !self.shell.tunnel_status(&c.id).is_active());
                    if needs_select
                        && let Some(first_active) = self
                            .shell
                            .state
                            .connections
                            .iter()
                            .find(|c| self.shell.tunnel_status(&c.id).is_active())
                            .map(|c| c.id.clone())
                    {
                        self.shell.select_connection(&first_active);
                    }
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
                        RichText::new(format!(
                            "{} {}",
                            tr(lang, "Phiên bản", "Version"),
                            env!("CARGO_PKG_VERSION")
                        ))
                        .size(12.0)
                        .color(palette.muted),
                    );
                    ui.add_space(4.0);
                    match self.updater.state() {
                        UpdateState::Checking => {
                            ui.label(
                                RichText::new(tr(
                                    lang,
                                    "Đang kiểm tra bản mới...",
                                    "Checking for updates...",
                                ))
                                .size(11.0)
                                .color(palette.step2_sky),
                            );
                        }
                        UpdateState::Downloading { version } => {
                            ui.label(
                                RichText::new(format!(
                                    "{} {version}...",
                                    tr(lang, "Đang tải", "Downloading")
                                ))
                                .size(11.0)
                                .color(palette.step2_sky),
                            );
                        }
                        UpdateState::ReadyToInstall { version, .. } => {
                            if ui
                                .add(
                                    Button::new(
                                        RichText::new(format!(
                                            "{} {version}",
                                            tr(lang, "Cập nhật", "Update")
                                        ))
                                        .size(11.0)
                                        .color(Color32::WHITE)
                                        .strong(),
                                    )
                                    .fill(Color32::from_rgb(0x16, 0xA3, 0x4A))
                                    .corner_radius(CornerRadius::same(12)),
                                )
                                .on_hover_text(tr(
                                    lang,
                                    "Bản mới đã tải sẵn — nhấn để cài đặt & khởi động lại",
                                    "Update downloaded — click to install & relaunch",
                                ))
                                .clicked()
                            {
                                let _ = self.shell.store.save(&self.shell.state);
                                self.shell.tunnels.stop_all();
                                match self.updater.apply_staged_update_and_relaunch() {
                                    Ok(_) => {
                                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                    }
                                    Err(err) => {
                                        self.shell.status_toast = Some(format!(
                                            "{}: {err}",
                                            tr(lang, "Lỗi cập nhật", "Update error")
                                        ));
                                    }
                                }
                            }
                        }
                        UpdateState::UpToDate { .. } => {
                            ui.label(
                                RichText::new(tr(
                                    lang,
                                    "Đang dùng bản mới nhất",
                                    "Up to date",
                                ))
                                .size(11.0)
                                .color(palette.ok),
                            );
                        }
                        UpdateState::Error { message } => {
                            if ui
                                .add(
                                    Button::new(
                                        RichText::new(tr(
                                            lang,
                                            "Thử kiểm tra lại",
                                            "Retry check",
                                        ))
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
                                        RichText::new(tr(
                                            lang,
                                            "Kiểm tra cập nhật",
                                            "Check for updates",
                                        ))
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
                    let summary = match (lang, active > 0) {
                        (AppLanguage::Vi, true) => {
                            format!("{total} cấu hình • {active} cổng đang mở")
                        }
                        (AppLanguage::Vi, false) => format!("{total} cấu hình kết nối"),
                        (AppLanguage::En, true) => format!("{total} profiles • {active} active"),
                        (AppLanguage::En, false) => format!("{total} saved profiles"),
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
                    RichText::new(tr(lang, "MÔI TRƯỜNG", "ENVIRONMENT"))
                        .size(10.5)
                        .color(palette.muted)
                        .strong(),
                );
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    let all_env = self.shell.env_filter.is_none();
                    if ui
                        .add(
                            Button::new(RichText::new(tr(lang, "Tất cả", "All")).size(11.5))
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
                        RichText::new(tr(lang, "THƯ MỤC", "FOLDERS"))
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
                                .on_hover_text(tr(lang, "Xoá thư mục", "Delete folder"))
                                .clicked()
                                {
                                    let _ = self.shell.delete_group(&grp.id);
                                }
                            });
                        });
                    }
                }

                // Bottom TablePlus-style pill action button + Language Switcher + Vault Encryption indicator
                ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
                    ui.add_space(4.0);
                    let config_display = self.shell.store.path().display().to_string();
                    ui.horizontal(|ui| {
                        inline_icon(ui, IconKind::Lock, 13.0, palette.ok);
                        ui.label(
                            RichText::new(tr(
                                lang,
                                "Mã hóa ChaCha20-Poly1305",
                                "ChaCha20-Poly1305 Encrypted",
                            ))
                            .size(11.0)
                            .color(palette.ok),
                        )
                        .on_hover_text(match lang {
                            AppLanguage::Vi => {
                                format!("Tự động lưu & mã hóa tại:\n{config_display}")
                            }
                            AppLanguage::En => {
                                format!("Auto-saved & encrypted at:\n{config_display}")
                            }
                        });
                    });
                    ui.add_space(6.0);

                    if icon_text_button(
                        ui,
                        IconKind::Refresh,
                        palette.muted,
                        tr(lang, "Copy cấu hình JSON", "Copy JSON Config"),
                        12.5,
                        palette.fg,
                        Color32::from_rgb(0x2F, 0x2F, 0x33),
                        Stroke::new(1.0_f32, palette.border),
                        CornerRadius::same(18),
                        Vec2::new(ui.available_width(), 34.0),
                    )
                    .on_hover_text(match lang {
                        AppLanguage::Vi => {
                            format!("Copy JSON (đã ẩn mật khẩu)\nVault: {config_display}")
                        }
                        AppLanguage::En => {
                            format!("Copy JSON (passwords redacted)\nVault: {config_display}")
                        }
                    })
                    .clicked()
                        && let Ok(json) =
                            jump_engine::ConfigStore::export_pretty_json(&self.shell.state)
                    {
                        ctx.copy_text(json);
                        self.shell.status_toast = Some(
                            tr(
                                lang,
                                "Đã copy cấu hình JSON (đã ẩn mật khẩu) vào clipboard",
                                "Copied JSON config (passwords redacted) to clipboard",
                            )
                            .to_string(),
                        );
                    }

                    ui.add_space(6.0);
                    // Bilingual VI / EN segmented pill switcher
                    let seg_w = ((ui.available_width() - 6.0) * 0.5).max(80.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let vi_sel = lang == AppLanguage::Vi;
                        if ui
                            .add(
                                Button::new(
                                    RichText::new("Tiếng Việt")
                                        .size(11.5)
                                        .color(if vi_sel { Color32::WHITE } else { palette.muted })
                                        .strong(),
                                )
                                .fill(if vi_sel {
                                    palette.accent_sky
                                } else {
                                    Color32::from_rgb(0x2B, 0x2D, 0x35)
                                })
                                .corner_radius(CornerRadius::same(8))
                                .min_size(Vec2::new(seg_w, 26.0)),
                            )
                            .clicked()
                        {
                            self.shell.set_language(AppLanguage::Vi);
                        }
                        let en_sel = lang == AppLanguage::En;
                        if ui
                            .add(
                                Button::new(
                                    RichText::new("English")
                                        .size(11.5)
                                        .color(if en_sel { Color32::WHITE } else { palette.muted })
                                        .strong(),
                                )
                                .fill(if en_sel {
                                    palette.accent_sky
                                } else {
                                    Color32::from_rgb(0x2B, 0x2D, 0x35)
                                })
                                .corner_radius(CornerRadius::same(8))
                                .min_size(Vec2::new(seg_w, 26.0)),
                            )
                            .clicked()
                        {
                            self.shell.set_language(AppLanguage::En);
                        }
                    });

                    if self.shell.tunnels.active_count() > 0 {
                        ui.add_space(6.0);
                        if icon_text_button(
                            ui,
                            IconKind::Stop,
                            palette.danger,
                            tr(lang, "Dừng tất cả tunnel", "Stop all tunnels"),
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
        let lang = self.shell.language();
        let selected = self.shell.selected_connection().cloned();

        TopBottomPanel::bottom("tunnel_log_drawer")
            .resizable(true)
            .default_height(155.0)
            .min_height(100.0)
            .max_height(300.0)
            .frame(
                Frame::NONE
                    .fill(Color32::from_rgb(0x16, 0x19, 0x22))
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
                                    self.shell.status_toast = Some(format!(
                                        "{} 127.0.0.1:{local_port}",
                                        tr(lang, "Đã copy", "Copied")
                                    ));
                                }
                            }
                            TunnelStatus::Starting => {
                                icon_pill_badge(
                                    ui,
                                    IconKind::Clock,
                                    tr(lang, "Đang kết nối lại...", "Reconnecting..."),
                                    Color32::from_rgb(0x45, 0x2B, 0x0F),
                                    palette.step1_amber,
                                );
                            }
                            TunnelStatus::Error { .. } => {
                                icon_pill_badge(
                                    ui,
                                    IconKind::Close,
                                    tr(lang, "Lỗi", "Error"),
                                    palette.danger_bg,
                                    palette.danger,
                                );
                            }
                            _ => {
                                icon_pill_badge(
                                    ui,
                                    IconKind::DotHollow,
                                    tr(lang, "Chưa kết nối", "Disconnected"),
                                    Color32::from_rgb(0x2D, 0x2F, 0x36),
                                    palette.muted,
                                );
                            }
                        }

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.small_button(tr(lang, "Ẩn log", "Hide log")).clicked() {
                                self.shell.show_log_drawer = false;
                            }
                            if ui.small_button(tr(lang, "Xoá log", "Clear log")).clicked() {
                                self.shell.tunnels.clear_logs(&conn.id);
                            }
                            if ui.small_button(tr(lang, "Copy lệnh", "Copy command")).clicked() {
                                ctx.copy_text(conn.command_preview());
                                self.shell.status_toast = Some(
                                    tr(
                                        lang,
                                        "Đã copy lệnh vào clipboard",
                                        "Copied command to clipboard",
                                    )
                                    .to_string(),
                                );
                            }
                        });
                    } else {
                        ui.label(
                            RichText::new(tr(
                                lang,
                                "Chọn một kết nối để xem lệnh & log tunnel",
                                "Select a connection to inspect its command & tunnel logs",
                            ))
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
                                    RichText::new(tr(
                                        lang,
                                        "Nhấn 'Connect' (hoặc nhấn đúp vào card) để mở port tunnel.",
                                        "Click 'Connect' (or double-click a card) to start the tunnel.",
                                    ))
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
        let lang = self.shell.language();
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
                            .on_hover_text(tr(lang, "Xoá Host", "Delete Host"))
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
                            .on_hover_text(tr(lang, "Nhân bản Host", "Duplicate Host"))
                            .clicked()
                                && let Err(err) = self.shell.duplicate_connection(&host.id)
                            {
                                self.shell.status_toast =
                                    Some(format!("{}: {err}", tr(lang, "Lỗi", "Error")));
                            }
                            if ui
                                .add(
                                    Button::new(
                                        RichText::new(tr(lang, "Sửa", "Edit"))
                                            .size(12.0)
                                            .color(palette.fg),
                                    )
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
                        RichText::new(tr(
                            lang,
                            "Chọn một Host hoặc bấm '+ NEW HOST' để tạo cấu hình SSH Terminal mới.",
                            "Select a Host or click '+ NEW HOST' to create a new SSH Terminal profile.",
                        ))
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
                                            self.shell.status_toast = Some(
                                                tr(
                                                    lang,
                                                    "Đã copy địa chỉ Host",
                                                    "Copied Host address",
                                                )
                                                .to_string(),
                                            );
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
                                    tr(lang, "(mặc định)", "(default)").to_string()
                                } else {
                                    host.terminal.username.clone()
                                };
                                detail_kv_row(ui, "User", &user_disp, palette);

                                let key_disp = if host.terminal.private_key_path.trim().is_empty() {
                                    tr(lang, "(không dùng key)", "(no key)").to_string()
                                } else {
                                    host.terminal.private_key_path.clone()
                                };
                                detail_kv_row(ui, "Key", &key_disp, palette);

                                let pw_disp = if host.terminal.effective_password().is_empty() {
                                    tr(lang, "(chưa đặt)", "(not set)").to_string()
                                } else {
                                    tr(lang, "•••••••• (đã mã hóa)", "•••••••• (encrypted)")
                                        .to_string()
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
                                        if ui
                                            .small_button(tr(
                                                lang,
                                                "Copy lệnh SSH",
                                                "Copy SSH Command",
                                            ))
                                            .clicked()
                                        {
                                            ctx.copy_text(cmd);
                                            self.shell.status_toast = Some(
                                                tr(
                                                    lang,
                                                    "Đã copy lệnh SSH vào clipboard",
                                                    "Copied SSH command to clipboard",
                                                )
                                                .to_string(),
                                            );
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
                    tr(lang, "Connect (Mở Terminal)", "Connect (Open Terminal)"),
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
                    self.shell.status_toast = Some(format!(
                        "{}: {err}",
                        tr(lang, "Lỗi mở Terminal", "Failed to open Terminal")
                    ));
                }
            });
    }

    /// Termius-style Right Inspector Panel ("Tunnel Details") shown in `Port Forwarding` and `Tunnel đang mở` tabs.
    fn render_tunnel_details_panel(&mut self, ctx: &egui::Context) {
        if self.shell.sidebar_view == SidebarView::Hosts {
            return;
        }
        let palette = self.palette;
        let lang = self.shell.language();
        let is_active_view = self.shell.sidebar_view == SidebarView::ActiveTunnels;
        let selected_conn = self
            .shell
            .selected_connection()
            .filter(|c| {
                if is_active_view {
                    self.shell.tunnel_status(&c.id).is_active()
                } else {
                    !c.protocol.is_terminal()
                }
            })
            .cloned()
            .or_else(|| {
                self.shell
                    .filtered_connections()
                    .first()
                    .copied()
                    .cloned()
            });

        SidePanel::right("termius_tunnel_details")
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
                        let header_title = if is_active_view {
                            "Active Tunnel"
                        } else {
                            "Tunnel Details"
                        };
                        ui.label(
                            RichText::new(header_title)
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

                    if let Some(conn) = &selected_conn {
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
                            .on_hover_text(tr(lang, "Xoá kết nối", "Delete connection"))
                            .clicked()
                            {
                                self.delete_confirm_id = Some(conn.id.clone());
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
                            .on_hover_text(tr(lang, "Nhân bản kết nối", "Duplicate connection"))
                            .clicked()
                                && let Err(err) = self.shell.duplicate_connection(&conn.id)
                            {
                                self.shell.status_toast =
                                    Some(format!("{}: {err}", tr(lang, "Lỗi", "Error")));
                            }
                            if ui
                                .add(
                                    Button::new(
                                        RichText::new(tr(lang, "Sửa", "Edit"))
                                            .size(12.0)
                                            .color(palette.fg),
                                    )
                                    .fill(Color32::from_rgb(0x28, 0x2D, 0x3A))
                                    .corner_radius(CornerRadius::same(6)),
                                )
                                .clicked()
                            {
                                let _ = self.shell.open_edit_connection_modal(&conn.id);
                            }
                        });
                    }
                });

                ui.add_space(12.0);

                let Some(conn) = selected_conn else {
                    ui.add_space(24.0);
                    let empty_hint = if is_active_view {
                        tr(
                            lang,
                            "Chưa có tunnel nào đang mở. Chọn một kết nối ở tab Port Forwarding để khởi chạy.",
                            "No active tunnels yet. Select a connection in Port Forwarding to start one.",
                        )
                    } else {
                        tr(
                            lang,
                            "Chọn một Tunnel hoặc bấm '+ NEW TUNNEL' để tạo cấu hình Port Forwarding mới.",
                            "Select a Tunnel or click '+ NEW TUNNEL' to create a new Port Forwarding profile.",
                        )
                    };
                    ui.label(RichText::new(empty_hint).size(12.5).color(palette.muted));
                    return;
                };

                let status = self.shell.tunnel_status(&conn.id);
                let toggle_id = conn.id.clone();
                let bind_addr = match conn.protocol {
                    ConnectionProtocol::SshTunnel => {
                        if conn.ssh.local_bind_address.trim().is_empty() {
                            "127.0.0.1"
                        } else {
                            conn.ssh.local_bind_address.trim()
                        }
                    }
                    ConnectionProtocol::KubectlPortForward => {
                        if conn.kubectl.address.trim().is_empty() {
                            "127.0.0.1"
                        } else {
                            conn.kubectl.address.trim()
                        }
                    }
                    ConnectionProtocol::SshTerminal => "127.0.0.1",
                };
                let (endpoint_display, copy_endpoint) = match &status {
                    TunnelStatus::Running { local_port, .. } => (
                        format!("{bind_addr}:{local_port}"),
                        Some(format!("{bind_addr}:{local_port}")),
                    ),
                    _ => {
                        let port = conn.configured_local_port();
                        if port == 0 {
                            (format!("{bind_addr}:auto"), None)
                        } else {
                            (
                                format!("{bind_addr}:{port}"),
                                Some(format!("{bind_addr}:{port}")),
                            )
                        }
                    }
                };

                let body_h = (ui.available_height() - 56.0).max(120.0);
                ScrollArea::vertical()
                    .max_height(body_h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        // Local Endpoint Card (mirrors Address Card in Host Details)
                        Frame::NONE
                            .fill(Color32::from_rgb(0x20, 0x24, 0x30))
                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0x2D, 0x33, 0x44)))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::same(12))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new("Local Endpoint")
                                        .size(11.5)
                                        .color(palette.muted)
                                        .strong(),
                                );
                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    paint_service_square_badge(ui, conn.service, 32.0);
                                    ui.add_space(6.0);
                                    ui.label(
                                        RichText::new(&endpoint_display)
                                            .font(egui::FontId::monospace(12.5))
                                            .color(palette.fg)
                                            .strong(),
                                    );
                                    if let Some(ep) = &copy_endpoint {
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            if ui.small_button("Copy").clicked() {
                                                ctx.copy_text(ep.clone());
                                                self.shell.status_toast = Some(format!(
                                                    "{} {ep}",
                                                    tr(lang, "Đã copy", "Copied")
                                                ));
                                            }
                                        });
                                    }
                                });
                                ui.add_space(8.0);
                                match &status {
                                    TunnelStatus::Running { pid, local_port } => {
                                        let label = match lang {
                                            AppLanguage::Vi => {
                                                format!("Đang mở :{local_port} • PID {pid}")
                                            }
                                            AppLanguage::En => {
                                                format!("Active :{local_port} • PID {pid}")
                                            }
                                        };
                                        icon_pill_badge(
                                            ui,
                                            IconKind::DotFilled,
                                            &label,
                                            palette.ok_bg,
                                            palette.ok,
                                        );
                                    }
                                    TunnelStatus::Starting => {
                                        icon_pill_badge(
                                            ui,
                                            IconKind::Clock,
                                            tr(lang, "Đang kết nối lại...", "Reconnecting..."),
                                            Color32::from_rgb(0x45, 0x2B, 0x0F),
                                            palette.step1_amber,
                                        );
                                    }
                                    TunnelStatus::Error { message } => {
                                        icon_pill_badge(
                                            ui,
                                            IconKind::Close,
                                            tr(lang, "Lỗi kết nối", "Connection error"),
                                            palette.danger_bg,
                                            palette.danger,
                                        );
                                        if !message.trim().is_empty() {
                                            ui.add_space(4.0);
                                            ui.label(
                                                RichText::new(message)
                                                    .size(11.0)
                                                    .color(palette.danger),
                                            );
                                        }
                                    }
                                    TunnelStatus::Stopped => {
                                        icon_pill_badge(
                                            ui,
                                            IconKind::DotHollow,
                                            tr(lang, "Chưa kết nối", "Disconnected"),
                                            Color32::from_rgb(0x2D, 0x2F, 0x36),
                                            palette.muted,
                                        );
                                    }
                                }
                            });

                        ui.add_space(10.0);

                        // General Card (mirrors General Card in Host Details)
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
                                    RichText::new(&conn.name)
                                        .size(14.0)
                                        .color(palette.fg)
                                        .strong(),
                                );
                                ui.add_space(6.0);
                                ui.horizontal_wrapped(|ui| {
                                    let (bg, fg) = env_pill_colors(conn.environment);
                                    pill_badge(ui, conn.environment.as_str(), bg, fg);
                                    pill_badge(
                                        ui,
                                        conn.service.display_name(),
                                        Color32::from_rgb(0x2B, 0x31, 0x42),
                                        palette.muted,
                                    );
                                });
                                ui.add_space(6.0);
                                ui.label(
                                    RichText::new(format!(
                                        "Protocol: {}",
                                        conn.protocol.display_name()
                                    ))
                                    .size(11.5)
                                    .color(palette.muted),
                                );
                                if !conn.notes.trim().is_empty() {
                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new(conn.notes.trim())
                                            .size(11.5)
                                            .color(palette.muted),
                                    );
                                }
                            });

                        ui.add_space(10.0);

                        // Protocol / Forwarding Card (mirrors SSH on 22 port Card in Host Details)
                        Frame::NONE
                            .fill(Color32::from_rgb(0x20, 0x24, 0x30))
                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0x2D, 0x33, 0x44)))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::same(12))
                            .show(ui, |ui| {
                                let local_port_str = if conn.configured_local_port() == 0 {
                                    "auto".to_string()
                                } else {
                                    conn.configured_local_port().to_string()
                                };
                                let remote_port_str = conn.configured_remote_port().to_string();

                                match conn.protocol {
                                    ConnectionProtocol::SshTunnel => {
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new("SSH Tunnel")
                                                    .size(12.0)
                                                    .color(palette.fg)
                                                    .strong(),
                                            );
                                            pill_badge(
                                                ui,
                                                &format!(":{local_port_str} -> :{remote_port_str}"),
                                                Color32::from_rgb(0x16, 0x1A, 0x24),
                                                palette.step2_sky,
                                            );
                                        });
                                        ui.add_space(8.0);
                                        ui.label(
                                            RichText::new("Target & Credentials")
                                                .size(11.0)
                                                .color(palette.muted),
                                        );
                                        ui.add_space(4.0);

                                        detail_kv_row(
                                            ui,
                                            "Target",
                                            &format!(
                                                "{}:{}",
                                                conn.ssh.target_host, conn.ssh.target_port
                                            ),
                                            palette,
                                        );
                                        detail_kv_row(
                                            ui,
                                            "Remote",
                                            &format!(
                                                "{}:{}",
                                                conn.ssh.remote_host, conn.ssh.remote_port
                                            ),
                                            palette,
                                        );

                                        let user_disp = if conn.ssh.target_username.trim().is_empty()
                                        {
                                            tr(lang, "(mặc định)", "(default)").to_string()
                                        } else {
                                            conn.ssh.target_username.clone()
                                        };
                                        detail_kv_row(ui, "User", &user_disp, palette);

                                        let key_raw = conn.ssh.effective_private_key();
                                        let key_disp = if key_raw.is_empty() {
                                            tr(lang, "(không dùng key)", "(no key)")
                                        } else {
                                            key_raw
                                        };
                                        detail_kv_row(ui, "Key", key_disp, palette);

                                        let pw_disp = if conn.ssh.effective_target_password().is_empty()
                                        {
                                            tr(lang, "(chưa đặt)", "(not set)")
                                        } else {
                                            tr(lang, "•••••••• (đã mã hóa)", "•••••••• (encrypted)")
                                        };
                                        detail_kv_row(ui, "Password", pw_disp, palette);

                                        if conn.ssh.jump_host.enabled {
                                            let jh = if conn.ssh.jump_host_2.enabled {
                                                format!(
                                                    "{}@{} -> {}@{}",
                                                    conn.ssh.jump_host.username,
                                                    conn.ssh.jump_host.host,
                                                    conn.ssh.jump_host_2.username,
                                                    conn.ssh.jump_host_2.host
                                                )
                                            } else {
                                                format!(
                                                    "{}@{}",
                                                    conn.ssh.jump_host.username,
                                                    conn.ssh.jump_host.host
                                                )
                                            };
                                            detail_kv_row(ui, "Jump (-J)", &jh, palette);
                                        }
                                    }
                                    ConnectionProtocol::KubectlPortForward => {
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new("kubectl")
                                                    .size(12.0)
                                                    .color(palette.fg)
                                                    .strong(),
                                            );
                                            pill_badge(
                                                ui,
                                                &format!(":{local_port_str} -> :{remote_port_str}"),
                                                Color32::from_rgb(0x16, 0x1A, 0x24),
                                                palette.step2_sky,
                                            );
                                        });
                                        ui.add_space(8.0);
                                        ui.label(
                                            RichText::new("Kubernetes Target")
                                                .size(11.0)
                                                .color(palette.muted),
                                        );
                                        ui.add_space(4.0);

                                        detail_kv_row(
                                            ui,
                                            "Namespace",
                                            &conn.kubectl.namespace,
                                            palette,
                                        );
                                        detail_kv_row(
                                            ui,
                                            "Resource",
                                            &conn.kubectl.resource,
                                            palette,
                                        );
                                        detail_kv_row(ui, "Bind", bind_addr, palette);
                                        if !conn.kubectl.context.trim().is_empty() {
                                            detail_kv_row(
                                                ui,
                                                "Context",
                                                conn.kubectl.context.trim(),
                                                palette,
                                            );
                                        }
                                    }
                                    ConnectionProtocol::SshTerminal => {}
                                }

                                ui.add_space(8.0);
                                let cmd = conn.command_preview();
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
                                        if ui
                                            .small_button(tr(
                                                lang,
                                                "Copy lệnh CLI",
                                                "Copy CLI Command",
                                            ))
                                            .clicked()
                                        {
                                            ctx.copy_text(cmd);
                                            self.shell.status_toast = Some(
                                                tr(
                                                    lang,
                                                    "Đã copy lệnh CLI vào clipboard",
                                                    "Copied CLI command to clipboard",
                                                )
                                                .to_string(),
                                            );
                                        }
                                    });
                            });
                    });

                ui.add_space(10.0);
                // Bottom pinned Connect / Stop Tunnel button matching Host Details CTA
                let (btn_icon, btn_label, btn_fill, btn_stroke) = if status.is_active() {
                    (
                        IconKind::Stop,
                        tr(lang, "Ngắt kết nối (Stop Tunnel)", "Disconnect (Stop Tunnel)"),
                        Color32::from_rgb(0xB9, 0x1C, 0x1C),
                        Stroke::new(1.0_f32, Color32::from_rgb(0xEF, 0x44, 0x44)),
                    )
                } else {
                    (
                        IconKind::Database,
                        tr(lang, "Connect (Mở Tunnel)", "Connect (Start Tunnel)"),
                        Color32::from_rgb(0x16, 0xA3, 0x4A),
                        Stroke::new(1.0_f32, Color32::from_rgb(0x22, 0xC5, 0x5E)),
                    )
                };
                if icon_text_button(
                    ui,
                    btn_icon,
                    Color32::WHITE,
                    btn_label,
                    13.5,
                    Color32::WHITE,
                    btn_fill,
                    btn_stroke,
                    CornerRadius::same(8),
                    Vec2::new(ui.available_width(), 38.0),
                )
                .clicked()
                    && let Err(err) = self.shell.toggle_tunnel(&toggle_id)
                {
                    self.shell.status_toast = Some(format!("{}: {err}", tr(lang, "Lỗi", "Error")));
                }
            });
    }

    fn render_hosts_grid_panel(&mut self, ctx: &egui::Context) {
        let palette = self.palette;
        let lang = self.shell.language();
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
                                    .hint_text(tr(
                                        lang,
                                        "Tìm host hoặc nhập ssh user@hostname...",
                                        "Search hosts or type ssh user@hostname...",
                                    )),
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
                                        self.shell.status_toast =
                                            Some(format!("{}: {err}", tr(lang, "Lỗi", "Error")));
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
                    .on_hover_text(tr(
                        lang,
                        "Thêm cấu hình Host SSH Terminal mới (Cmd/Ctrl+N)",
                        "Create a new SSH Terminal Host (Cmd/Ctrl+N)",
                    ))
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
                    .on_hover_text(tr(lang, "Tạo thư mục nhóm Host", "Create a new folder"))
                    .clicked()
                    {
                        self.shell.new_group_modal_open = true;
                        self.shell.new_group_name.clear();
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(tr(
                                lang,
                                "Nhấn đúp vào card để mở Terminal ngay",
                                "Double-click a card to open Terminal",
                            ))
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
                            RichText::new(tr(lang, "Chưa có SSH Host nào", "No SSH Hosts yet"))
                                .size(15.0)
                                .color(palette.muted),
                        );
                        ui.add_space(8.0);
                        if icon_text_button(
                            ui,
                            IconKind::Plus,
                            Color32::WHITE,
                            tr(lang, "Tạo Host SSH mới", "New SSH Host"),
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
                            ui.horizontal_top(|ui| {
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
                                        if ui
                                            .button(tr(
                                                lang,
                                                "Mở Terminal (Connect)",
                                                "Open Terminal (Connect)",
                                            ))
                                            .clicked()
                                        {
                                            action_connect = Some(host.id.clone());
                                            ui.close_menu();
                                        }
                                        if ui.button(tr(lang, "Chỉnh sửa", "Edit")).clicked() {
                                            action_edit = Some(host.id.clone());
                                            ui.close_menu();
                                        }
                                        if ui
                                            .button(tr(lang, "Copy lệnh SSH", "Copy SSH Command"))
                                            .clicked()
                                        {
                                            action_copy = Some(host.command_preview());
                                            ui.close_menu();
                                        }
                                        if ui.button(tr(lang, "Nhân bản", "Duplicate")).clicked() {
                                            action_duplicate = Some(host.id.clone());
                                            ui.close_menu();
                                        }
                                        ui.separator();
                                        if ui
                                            .button(
                                                RichText::new(tr(lang, "Xoá", "Delete"))
                                                    .color(palette.danger),
                                            )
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
                    self.shell.status_toast = Some(
                        tr(
                            lang,
                            "Đã copy lệnh SSH vào clipboard",
                            "Copied SSH command to clipboard",
                        )
                        .to_string(),
                    );
                }
                if let Some(id) = action_connect
                    && let Err(err) = self.shell.open_ssh_terminal(&id)
                {
                    self.shell.status_toast = Some(format!(
                        "{}: {err}",
                        tr(lang, "Lỗi mở Terminal", "Failed to open Terminal")
                    ));
                }
                if let Some(id) = action_edit {
                    let _ = self.shell.open_edit_connection_modal(&id);
                }
                if let Some(id) = action_duplicate
                    && let Err(err) = self.shell.duplicate_connection(&id)
                {
                    self.shell.status_toast = Some(format!("{}: {err}", tr(lang, "Lỗi", "Error")));
                }
                if let Some(id) = action_delete {
                    self.delete_confirm_id = Some(id);
                }
            });
    }

    fn render_tunnels_grid_panel(&mut self, ctx: &egui::Context) {
        let palette = self.palette;
        let lang = self.shell.language();
        let is_active_view = self.shell.sidebar_view == SidebarView::ActiveTunnels;

        CentralPanel::default()
            .frame(
                Frame::NONE
                    .fill(Color32::from_rgb(0x14, 0x17, 0x1F))
                    .inner_margin(Margin::symmetric(20, 14)),
            )
            .show(ctx, |ui| {
                // === TERMIUS-STYLE TOP SEARCH BAR ===
                Frame::NONE
                    .fill(Color32::from_rgb(0x21, 0x26, 0x34))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0x30, 0x37, 0x4A)))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(12, 7))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            inline_icon(ui, IconKind::Search, 14.0, palette.muted);
                            let input_w = (ui.available_width() - 125.0).max(160.0);
                            let hint = if is_active_view {
                                tr(
                                    lang,
                                    "Tìm tunnel đang mở theo tên, host, port...",
                                    "Search active tunnels by name, host, port...",
                                )
                            } else {
                                tr(
                                    lang,
                                    "Tìm port forwarding theo tên, host, port...",
                                    "Search port forwarding by name, host, port...",
                                )
                            };
                            ui.add(
                                TextEdit::singleline(&mut self.shell.search_query)
                                    .frame(false)
                                    .desired_width(input_w)
                                    .hint_text(hint),
                            );

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let log_on = self.shell.show_log_drawer;
                                if ui
                                    .add(
                                        Button::new(
                                            RichText::new(if log_on {
                                                tr(lang, "ẨN LOG", "HIDE LOG")
                                            } else {
                                                tr(lang, "XEM LOG", "SHOW LOG")
                                            })
                                            .size(11.0)
                                            .color(if log_on {
                                                palette.step2_sky
                                            } else {
                                                palette.muted
                                            })
                                            .strong(),
                                        )
                                        .fill(Color32::from_rgb(0x2A, 0x30, 0x40))
                                        .corner_radius(CornerRadius::same(6))
                                        .min_size(Vec2::new(76.0, 26.0)),
                                    )
                                    .on_hover_text(tr(
                                        lang,
                                        "Bật / tắt khung terminal log tunnel ở đáy",
                                        "Toggle bottom tunnel terminal log drawer",
                                    ))
                                    .clicked()
                                {
                                    self.shell.show_log_drawer = !self.shell.show_log_drawer;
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

                // === ACTION BAR (mirrors [+ NEW HOST] [Folder+] + hint) ===
                ui.horizontal(|ui| {
                    if icon_text_button(
                        ui,
                        IconKind::Plus,
                        Color32::WHITE,
                        "NEW TUNNEL",
                        12.0,
                        Color32::WHITE,
                        Color32::from_rgb(0x16, 0xA3, 0x4A),
                        Stroke::NONE,
                        CornerRadius::same(8),
                        Vec2::new(122.0, 30.0),
                    )
                    .on_hover_text(tr(
                        lang,
                        "Thêm cấu hình SSH Port Forwarding mới (Cmd/Ctrl+N)",
                        "Create a new SSH Port Forwarding profile (Cmd/Ctrl+N)",
                    ))
                    .clicked()
                    {
                        self.shell
                            .open_new_connection_modal(ConnectionProtocol::SshTunnel);
                    }

                    if !is_active_view {
                        if ui
                            .add(
                                Button::new(
                                    RichText::new("K8s+")
                                        .size(12.0)
                                        .color(palette.step2_sky)
                                        .strong(),
                                )
                                .fill(Color32::from_rgb(0x25, 0x2B, 0x3B))
                                .corner_radius(CornerRadius::same(8))
                                .min_size(Vec2::new(50.0, 30.0)),
                            )
                            .on_hover_text(tr(
                                lang,
                                "Thêm kết nối kubectl port-forward mới",
                                "Create a new kubectl port-forward profile",
                            ))
                            .clicked()
                        {
                            self.shell
                                .open_new_connection_modal(ConnectionProtocol::KubectlPortForward);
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
                        .on_hover_text(tr(lang, "Tạo thư mục nhóm kết nối", "Create a new folder"))
                        .clicked()
                        {
                            self.shell.new_group_modal_open = true;
                            self.shell.new_group_name.clear();
                        }
                    } else if self.shell.tunnels.active_count() > 0
                        && icon_text_button(
                            ui,
                            IconKind::Stop,
                            palette.danger,
                            tr(lang, "Dừng tất cả", "Stop all"),
                            12.0,
                            palette.danger,
                            palette.danger_bg,
                            Stroke::new(1.0_f32, palette.danger),
                            CornerRadius::same(8),
                            Vec2::new(108.0, 30.0),
                        )
                        .clicked()
                    {
                        self.shell.stop_all_tunnels();
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let hint_txt = if is_active_view {
                            tr(
                                lang,
                                "Nhấn đúp vào card để ngắt tunnel",
                                "Double-click a card to stop tunnel",
                            )
                        } else {
                            tr(
                                lang,
                                "Nhấn đúp vào card để kết nối / ngắt tunnel",
                                "Double-click a card to connect / disconnect",
                            )
                        };
                        ui.label(RichText::new(hint_txt).size(11.5).color(palette.muted));
                    });
                });

                // Optional toast banner (identical to Hosts)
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

                let connections: Vec<ConnectionProfile> = self
                    .shell
                    .filtered_connections()
                    .into_iter()
                    .cloned()
                    .collect();

                let section_title = if is_active_view {
                    format!(
                        "{} ({})",
                        tr(lang, "Tunnel đang mở", "Active Tunnels"),
                        connections.len()
                    )
                } else {
                    format!("Port Forwarding ({})", connections.len())
                };
                ui.label(
                    RichText::new(section_title)
                        .size(13.0)
                        .color(palette.fg)
                        .strong(),
                );
                ui.add_space(8.0);

                if connections.is_empty() {
                    ui.add_space(36.0);
                    ui.vertical_centered(|ui| {
                        let empty_msg = if is_active_view {
                            tr(lang, "Chưa có tunnel nào đang mở", "No active tunnels")
                        } else {
                            tr(
                                lang,
                                "Chưa có kết nối Port Forwarding nào",
                                "No Port Forwarding profiles yet",
                            )
                        };
                        ui.label(RichText::new(empty_msg).size(15.0).color(palette.muted));
                        ui.add_space(8.0);
                        if is_active_view {
                            if icon_text_button(
                                ui,
                                IconKind::Database,
                                Color32::WHITE,
                                tr(lang, "Mở Port Forwarding", "Go to Port Forwarding"),
                                12.5,
                                Color32::WHITE,
                                Color32::from_rgb(0x16, 0xA3, 0x4A),
                                Stroke::NONE,
                                CornerRadius::same(8),
                                Vec2::new(172.0, 34.0),
                            )
                            .clicked()
                            {
                                self.shell.sidebar_view = SidebarView::Connections;
                            }
                        } else if icon_text_button(
                            ui,
                            IconKind::Plus,
                            Color32::WHITE,
                            tr(lang, "Tạo SSH Tunnel mới", "New SSH Tunnel"),
                            12.5,
                            Color32::WHITE,
                            Color32::from_rgb(0x16, 0xA3, 0x4A),
                            Stroke::NONE,
                            CornerRadius::same(8),
                            Vec2::new(160.0, 34.0),
                        )
                        .clicked()
                        {
                            self.shell
                                .open_new_connection_modal(ConnectionProtocol::SshTunnel);
                        }
                    });
                    return;
                }

                let mut action_select: Option<String> = None;
                let mut action_toggle: Option<String> = None;
                let mut action_edit: Option<String> = None;
                let mut action_duplicate: Option<String> = None;
                let mut action_delete: Option<String> = None;
                let mut action_copy_cmd: Option<String> = None;
                let mut action_copy_endpoint: Option<String> = None;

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
                        for row_chunk in connections.chunks(cols) {
                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing.x = gap;
                                for conn in row_chunk {
                                    let is_selected = self
                                        .shell
                                        .state
                                        .selected_connection_id
                                        .as_deref()
                                        == Some(conn.id.as_str());
                                    let status = self.shell.tunnel_status(&conn.id);

                                    let resp = render_termius_tunnel_card(
                                        ui,
                                        conn,
                                        is_selected,
                                        &status,
                                        card_w,
                                        &palette,
                                    );
                                    if resp.clicked() {
                                        action_select = Some(conn.id.clone());
                                    }
                                    if resp.double_clicked() {
                                        action_select = Some(conn.id.clone());
                                        action_toggle = Some(conn.id.clone());
                                    }
                                    resp.context_menu(|ui| {
                                        let toggle_lbl = if status.is_active() {
                                            tr(lang, "Ngắt kết nối", "Disconnect")
                                        } else {
                                            tr(lang, "Kết nối ngay", "Connect")
                                        };
                                        if ui.button(toggle_lbl).clicked() {
                                            action_toggle = Some(conn.id.clone());
                                            ui.close_menu();
                                        }
                                        if ui.button(tr(lang, "Chỉnh sửa", "Edit")).clicked() {
                                            action_edit = Some(conn.id.clone());
                                            ui.close_menu();
                                        }
                                        if let TunnelStatus::Running { local_port, .. } = &status {
                                            if ui.button("Copy endpoint").clicked() {
                                                action_copy_endpoint =
                                                    Some(format!("127.0.0.1:{local_port}"));
                                                ui.close_menu();
                                            }
                                        } else if conn.configured_local_port() > 0
                                            && ui.button("Copy endpoint").clicked()
                                        {
                                            action_copy_endpoint = Some(format!(
                                                "127.0.0.1:{}",
                                                conn.configured_local_port()
                                            ));
                                            ui.close_menu();
                                        }
                                        if ui
                                            .button(tr(lang, "Copy lệnh CLI", "Copy CLI Command"))
                                            .clicked()
                                        {
                                            action_copy_cmd = Some(conn.command_preview());
                                            ui.close_menu();
                                        }
                                        if ui.button(tr(lang, "Nhân bản", "Duplicate")).clicked() {
                                            action_duplicate = Some(conn.id.clone());
                                            ui.close_menu();
                                        }
                                        ui.separator();
                                        if ui
                                            .button(
                                                RichText::new(tr(lang, "Xoá", "Delete"))
                                                    .color(palette.danger),
                                            )
                                            .clicked()
                                        {
                                            action_delete = Some(conn.id.clone());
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
                if let Some(ep) = action_copy_endpoint {
                    ctx.copy_text(ep.clone());
                    self.shell.status_toast =
                        Some(format!("{} {ep}", tr(lang, "Đã copy", "Copied")));
                }
                if let Some(cmd) = action_copy_cmd {
                    ctx.copy_text(cmd);
                    self.shell.status_toast = Some(
                        tr(
                            lang,
                            "Đã copy lệnh CLI vào clipboard",
                            "Copied CLI command to clipboard",
                        )
                        .to_string(),
                    );
                }
                if let Some(id) = action_toggle
                    && let Err(err) = self.shell.toggle_tunnel(&id)
                {
                    self.shell.status_toast = Some(format!("{}: {err}", tr(lang, "Lỗi", "Error")));
                }
                if let Some(id) = action_edit {
                    let _ = self.shell.open_edit_connection_modal(&id);
                }
                if let Some(id) = action_duplicate
                    && let Err(err) = self.shell.duplicate_connection(&id)
                {
                    self.shell.status_toast = Some(format!("{}: {err}", tr(lang, "Lỗi", "Error")));
                }
                if let Some(id) = action_delete {
                    self.delete_confirm_id = Some(id);
                }
            });
    }

    fn render_popups(&mut self, ctx: &egui::Context) {
        let palette = self.palette;
        let lang = self.shell.language();

        // 1. Add / Edit Connection Modal
        if self.shell.editor_modal.is_some() {
            let groups = self.shell.state.groups.clone();
            let saved_hosts = self.shell.state.connections.clone();
            let action = if let Some(form) = self.shell.editor_modal.as_mut() {
                render_connection_modal(ctx, form, &groups, &saved_hosts, &palette, lang)
            } else {
                ModalAction::None
            };

            match action {
                ModalAction::None => {}
                ModalAction::Close => self.shell.close_editor_modal(),
                ModalAction::SaveOnly => {
                    if let Err(err) = self.shell.save_editor_modal(false) {
                        self.shell.status_toast = Some(format!(
                            "{}: {err}",
                            tr(lang, "Lỗi lưu kết nối", "Failed to save connection")
                        ));
                    }
                }
                ModalAction::SaveAndConnect => {
                    if let Err(err) = self.shell.save_editor_modal(true) {
                        self.shell.status_toast = Some(format!(
                            "{}: {err}",
                            tr(lang, "Lỗi kết nối", "Connection error")
                        ));
                    }
                }
            }
        }

        // 2. New Group Modal
        if self.shell.new_group_modal_open {
            egui::Window::new(tr(lang, "Tạo thư mục mới", "New Folder"))
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .fixed_size(Vec2::new(340.0, 120.0))
                .show(ctx, |ui| {
                    ui.label(
                        RichText::new(tr(lang, "Tên thư mục / dự án:", "Folder / project name:"))
                            .color(palette.muted),
                    );
                    ui.add(
                        TextEdit::singleline(&mut self.shell.new_group_name)
                            .desired_width(f32::INFINITY)
                            .hint_text(tr(
                                lang,
                                "vd: Staging, Production, K8s...",
                                "e.g. Staging, Production, K8s...",
                            )),
                    );
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .add(
                                    Button::new(
                                        RichText::new(tr(lang, "Tạo thư mục", "Create Folder"))
                                            .color(Color32::WHITE)
                                            .strong(),
                                    )
                                    .fill(palette.accent_sky),
                                )
                                .clicked()
                            {
                                let name = self.shell.new_group_name.clone();
                                if let Err(err) = self.shell.create_group(name) {
                                    self.shell.status_toast =
                                        Some(format!("{}: {err}", tr(lang, "Lỗi", "Error")));
                                }
                            }
                            if ui.button(tr(lang, "Huỷ", "Cancel")).clicked() {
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

            egui::Window::new(tr(lang, "Xác nhận xoá", "Confirm Delete"))
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .fixed_size(Vec2::new(360.0, 115.0))
                .show(ctx, |ui| {
                    let confirm_msg = match lang {
                        AppLanguage::Vi => format!("Bạn có chắc muốn xoá kết nối '{conn_name}'?"),
                        AppLanguage::En => {
                            format!("Are you sure you want to delete '{conn_name}'?")
                        }
                    };
                    ui.label(confirm_msg);
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .add(
                                    Button::new(
                                        RichText::new(tr(lang, "Xoá kết nối", "Delete"))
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
                            if ui.button(tr(lang, "Huỷ", "Cancel")).clicked() {
                                self.delete_confirm_id = None;
                            }
                        });
                    });
                });
        }
    }
}

fn render_termius_tunnel_card(
    ui: &mut Ui,
    conn: &ConnectionProfile,
    is_selected: bool,
    status: &TunnelStatus,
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
        match status {
            TunnelStatus::Running { .. } => {
                Stroke::new(1.2_f32, Color32::from_rgb(0x1E, 0x6E, 0x42))
            }
            TunnelStatus::Starting => Stroke::new(1.2_f32, Color32::from_rgb(0xB4, 0x53, 0x09)),
            TunnelStatus::Error { .. } => Stroke::new(1.2_f32, palette.danger),
            TunnelStatus::Stopped => Stroke::new(1.0_f32, Color32::from_rgb(0x2B, 0x31, 0x42)),
        }
    };

    let sub = match conn.protocol {
        ConnectionProtocol::SshTunnel => {
            let local_str = match status {
                TunnelStatus::Running { local_port, .. } => format!(":{local_port}"),
                _ if conn.ssh.local_port == 0 => "auto".to_string(),
                _ => format!(":{}", conn.ssh.local_port),
            };
            format!("ssh, {local_str} -> :{}", conn.ssh.remote_port)
        }
        ConnectionProtocol::KubectlPortForward => {
            let local_str = match status {
                TunnelStatus::Running { local_port, .. } => format!(":{local_port}"),
                _ if conn.kubectl.local_port == 0 => "auto".to_string(),
                _ => format!(":{}", conn.kubectl.local_port),
            };
            format!("k8s, {local_str} -> :{}", conn.kubectl.remote_port)
        }
        ConnectionProtocol::SshTerminal => format!("ssh, {}", conn.terminal.host),
    };

    let frame = Frame::NONE
        .fill(bg)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(width - 26.0);
            ui.set_min_height(46.0);
            ui.horizontal(|ui| {
                paint_service_square_badge(ui, conn.service, 36.0);
                ui.add_space(6.0);
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(&conn.name)
                                .size(13.5)
                                .color(palette.fg)
                                .strong(),
                        );
                        match status {
                            TunnelStatus::Running { .. } => {
                                inline_icon(ui, IconKind::DotFilled, 9.0, palette.ok);
                            }
                            TunnelStatus::Starting => {
                                inline_icon(ui, IconKind::Clock, 10.0, palette.step1_amber);
                            }
                            TunnelStatus::Error { .. } => {
                                inline_icon(ui, IconKind::DotFilled, 9.0, palette.danger);
                            }
                            TunnelStatus::Stopped => {}
                        }
                    });
                    ui.label(RichText::new(sub).size(11.5).color(palette.muted));
                });
            });
        });

    let resp = ui.interact(
        frame.response.rect,
        ui.make_persistent_id(format!("termius_tunnel_card_{}", conn.id)),
        Sense::click(),
    );
    let active_border = if resp.hovered() && !is_selected {
        Stroke::new(1.0_f32, Color32::from_rgb(0x47, 0x55, 0x69))
    } else {
        border
    };
    ui.painter().rect_stroke(
        frame.response.rect,
        CornerRadius::same(10),
        active_border,
        egui::StrokeKind::Inside,
    );
    resp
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
    let active_border = if resp.hovered() && !is_selected {
        Stroke::new(1.0_f32, Color32::from_rgb(0x47, 0x55, 0x69))
    } else {
        border
    };
    ui.painter().rect_stroke(
        frame.response.rect,
        CornerRadius::same(10),
        active_border,
        egui::StrokeKind::Inside,
    );
    resp
}

impl eframe::App for JumpGuiApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.shell.poll_tunnels();
        self.handle_shortcuts(ctx);

        self.render_update_banner(ctx);
        self.render_sidebar(ctx);
        self.render_host_details_panel(ctx);
        self.render_tunnel_details_panel(ctx);
        self.render_log_drawer(ctx);
        if self.shell.sidebar_view == SidebarView::Hosts {
            self.render_hosts_grid_panel(ctx);
        } else {
            self.render_tunnels_grid_panel(ctx);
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

#[cfg(test)]
mod tests {
    use super::*;
    use jump_core::{ConnectionProfile, TunnelStatus};

    #[test]
    fn tunnel_and_host_cards_align_vertically_across_columns() {
        let ctx = egui::Context::default();
        let palette = AppPalette::dark();
        let mut tunnel_rects = Vec::new();
        let mut host_rects = Vec::new();

        let t1 = ConnectionProfile::new_ssh_default("t1");
        let t2 = ConnectionProfile::new_ssh_default("t2");
        let t3 = ConnectionProfile::new_ssh_default("t3");
        let h1 = ConnectionProfile::new_terminal_default("h1");
        let h2 = ConnectionProfile::new_terminal_default("h2");
        let h3 = ConnectionProfile::new_terminal_default("h3");

        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    for (idx, conn) in [&t1, &t2, &t3].into_iter().enumerate() {
                        let status = if idx == 1 {
                            TunnelStatus::Running {
                                local_port: 3308,
                                pid: 1234,
                            }
                        } else {
                            TunnelStatus::Stopped
                        };
                        let resp = render_termius_tunnel_card(
                            ui,
                            conn,
                            idx == 0,
                            &status,
                            240.0,
                            &palette,
                        );
                        tunnel_rects.push(resp.rect);
                    }
                });

                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    for (idx, host) in [&h1, &h2, &h3].into_iter().enumerate() {
                        let resp = render_termius_host_card(
                            ui,
                            host,
                            idx == 0,
                            240.0,
                            &palette,
                        );
                        host_rects.push(resp.rect);
                    }
                });
            });
        });

        assert_eq!(tunnel_rects.len(), 3);
        for (i, rect) in tunnel_rects.iter().enumerate().skip(1) {
            assert!(
                (rect.top() - tunnel_rects[0].top()).abs() < 0.01,
                "tunnel card {i} top {} != card 0 top {}",
                rect.top(),
                tunnel_rects[0].top()
            );
            assert!(
                (rect.bottom() - tunnel_rects[0].bottom()).abs() < 0.01,
                "tunnel card {i} bottom {} != card 0 bottom {}",
                rect.bottom(),
                tunnel_rects[0].bottom()
            );
        }

        assert_eq!(host_rects.len(), 3);
        for (i, rect) in host_rects.iter().enumerate().skip(1) {
            assert!(
                (rect.top() - host_rects[0].top()).abs() < 0.01,
                "host card {i} top {} != card 0 top {}",
                rect.top(),
                host_rects[0].top()
            );
            assert!(
                (rect.bottom() - host_rects[0].bottom()).abs() < 0.01,
                "host card {i} bottom {} != card 0 bottom {}",
                rect.bottom(),
                host_rects[0].bottom()
            );
        }
    }
}
