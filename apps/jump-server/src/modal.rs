//! "Chỉnh sửa kết nối" modal dialog faithfully modeled after the dark navy reference UI,
//! supporting both SSH Tunnel (-J ProxyJump / -L Local Forward) and `kubectl port-forward`.

use eframe::egui::{
    self, Align, Button, Color32, ComboBox, CornerRadius, Frame, Id, Layout, Margin, Modal,
    RichText, ScrollArea, Stroke, TextEdit, Ui, Vec2,
};
use jump_core::{
    AppLanguage, ConnectionGroup, ConnectionProfile, ConnectionProtocol, EnvironmentTag,
    HostIconKind, ServiceKind, TerminalApp,
};
use jump_ui::ConnectionEditorForm;

use crate::i18n::tr;
use crate::icons::{IconKind, icon_button, icon_text_button, inline_icon};
use crate::theme::{AppPalette, styled_input_frame, toggle_switch};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModalAction {
    None,
    Close,
    SaveOnly,
    SaveAndConnect,
}

pub fn render_connection_modal(
    ctx: &egui::Context,
    form: &mut ConnectionEditorForm,
    groups: &[ConnectionGroup],
    saved_hosts: &[ConnectionProfile],
    palette: &AppPalette,
    lang: AppLanguage,
) -> ModalAction {
    let screen = ctx.screen_rect();
    let mut action = ModalAction::None;
    let modal_width = (screen.width() - 64.0).clamp(620.0, 820.0);
    let body_max_height = (screen.height() - 190.0).clamp(280.0, 560.0);

    let title_text = if form.editing_id.is_some() {
        tr(lang, "Chỉnh sửa kết nối", "Edit Connection")
    } else {
        tr(lang, "Thêm kết nối mới", "New Connection")
    };

    let modal = Modal::new(Id::new("connection_editor_modal"))
        .backdrop_color(Color32::from_rgba_unmultiplied(4, 8, 18, 185))
        .frame(
            Frame::NONE
                .fill(palette.modal_bg)
                .stroke(Stroke::new(1.2_f32, palette.modal_border))
                .corner_radius(CornerRadius::same(14))
                .inner_margin(Margin::same(0)),
        );

    let _modal_resp = modal.show(ctx, |ui| {
        ui.set_width(modal_width);

        // === TOP HEADER BAR ===
        Frame::NONE
            .fill(Color32::from_rgb(0x11, 0x1A, 0x2E))
            .corner_radius(CornerRadius {
                nw: 14,
                ne: 14,
                sw: 0,
                se: 0,
            })
            .inner_margin(Margin::symmetric(20, 14))
            .show(ui, |ui| {
                ui.set_width(modal_width - 40.0);
                ui.horizontal(|ui| {
                    inline_icon(ui, IconKind::Database, 18.0, palette.step2_sky);
                    ui.label(
                        RichText::new(title_text)
                            .size(17.0)
                            .color(palette.fg)
                            .strong(),
                    );

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon_button(
                            ui,
                            IconKind::Close,
                            Vec2::splat(26.0),
                            14.0,
                            palette.muted,
                            Color32::TRANSPARENT,
                            Stroke::NONE,
                            CornerRadius::same(6),
                        )
                        .clicked()
                        {
                            action = ModalAction::Close;
                        }
                        ui.add_space(10.0);

                        let (eye_icon, eye_label) = if form.show_passwords {
                            (IconKind::EyeOff, tr(lang, "Ẩn mật khẩu", "Hide passwords"))
                        } else {
                            (IconKind::Eye, tr(lang, "Hiện mật khẩu", "Show passwords"))
                        };
                        if icon_text_button(
                            ui,
                            eye_icon,
                            palette.muted,
                            eye_label,
                            12.5,
                            palette.muted,
                            Color32::TRANSPARENT,
                            Stroke::NONE,
                            CornerRadius::same(6),
                            Vec2::new(122.0, 26.0),
                        )
                        .clicked()
                        {
                            form.show_passwords = !form.show_passwords;
                        }
                    });
                });
            });

        ui.painter().hline(
            ui.max_rect().x_range(),
            ui.cursor().top(),
            Stroke::new(1.0_f32, palette.modal_border),
        );

        // === SCROLLABLE FORM BODY ===
        ScrollArea::vertical()
            .max_height(body_max_height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                Frame::NONE
                    .inner_margin(Margin::symmetric(20, 16))
                    .show(ui, |ui| {
                        ui.set_width(modal_width - 48.0);
                        render_auto_parse_card(ui, form, palette, lang);
                        ui.add_space(14.0);
                        render_primary_info_row(ui, form, palette, lang);
                        ui.add_space(10.0);
                        render_secondary_info_row(ui, form, groups, palette, lang);
                        ui.add_space(14.0);

                        match form.protocol {
                            ConnectionProtocol::SshTerminal => {
                                render_terminal_host_section(ui, form, saved_hosts, palette, lang);
                            }
                            ConnectionProtocol::SshTunnel => {
                                render_ssh_section(ui, form, saved_hosts, palette, lang);
                            }
                            ConnectionProtocol::KubectlPortForward => {
                                render_kubectl_section(ui, form, palette, lang);
                            }
                        }

                        ui.add_space(12.0);
                        render_live_preview_card(ui, form, palette, lang);

                        if let Some(err) = &form.validation_error {
                            ui.add_space(10.0);
                            Frame::NONE
                                .fill(palette.danger_bg)
                                .stroke(Stroke::new(1.0_f32, palette.danger))
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::symmetric(12, 8))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        inline_icon(ui, IconKind::Warning, 14.0, palette.danger);
                                        ui.label(
                                            RichText::new(err)
                                                .color(palette.danger)
                                                .size(12.5),
                                        );
                                    });
                                });
                        }
                    });
            });

        // === STICKY FOOTER ===
        ui.painter().hline(
            ui.max_rect().x_range(),
            ui.cursor().top(),
            Stroke::new(1.0_f32, palette.modal_border),
        );
        Frame::NONE
            .fill(Color32::from_rgb(0x11, 0x1A, 0x2E))
            .corner_radius(CornerRadius {
                nw: 0,
                ne: 0,
                sw: 14,
                se: 14,
            })
            .inner_margin(Margin::symmetric(20, 12))
            .show(ui, |ui| {
                ui.set_width(modal_width - 40.0);
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let (primary_label, primary_bg) = if form.protocol.is_terminal() {
                            (
                                tr(lang, "Lưu & Mở Terminal", "Save & Open Terminal"),
                                Color32::from_rgb(0x16, 0xA3, 0x4A),
                            )
                        } else {
                            (
                                tr(lang, "Lưu & Kết nối ngay", "Save & Connect"),
                                palette.accent_sky,
                            )
                        };
                        let connect_btn = Button::new(
                            RichText::new(primary_label)
                                .color(Color32::WHITE)
                                .size(13.0)
                                .strong(),
                        )
                        .fill(primary_bg)
                        .corner_radius(CornerRadius::same(8))
                        .min_size(Vec2::new(152.0, 34.0));
                        if ui.add(connect_btn).clicked() {
                            action = ModalAction::SaveAndConnect;
                        }

                        ui.add_space(8.0);
                        let save_btn = Button::new(
                            RichText::new(tr(lang, "Lưu lại", "Save"))
                                .color(palette.fg)
                                .size(13.0)
                                .strong(),
                        )
                        .fill(Color32::from_rgb(0x27, 0x33, 0x4A))
                        .stroke(Stroke::new(1.0_f32, palette.modal_border))
                        .corner_radius(CornerRadius::same(8))
                        .min_size(Vec2::new(86.0, 34.0));
                        if ui.add(save_btn).clicked() {
                            action = ModalAction::SaveOnly;
                        }

                        ui.add_space(10.0);
                        if ui
                            .add(
                                Button::new(
                                    RichText::new(tr(lang, "Huỷ", "Cancel"))
                                        .color(palette.muted)
                                        .size(13.0),
                                )
                                .frame(false)
                                .min_size(Vec2::new(56.0, 34.0)),
                            )
                            .clicked()
                        {
                            action = ModalAction::Close;
                        }
                    });
                });
            });
    });

    action
}

fn render_auto_parse_card(
    ui: &mut Ui,
    form: &mut ConnectionEditorForm,
    palette: &AppPalette,
    lang: AppLanguage,
) {
    Frame::NONE
        .fill(palette.modal_card_bg)
        .stroke(Stroke::new(1.0_f32, palette.modal_border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                inline_icon(ui, IconKind::Terminal, 15.0, palette.step2_sky);
                ui.label(
                    RichText::new(tr(
                        lang,
                        "Dán lệnh SSH hoặc kubectl để tự động điền (nếu có)",
                        "Paste an SSH or kubectl command to auto-fill (optional)",
                    ))
                    .color(palette.fg)
                    .size(12.5)
                    .strong(),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_text_button(
                        ui,
                        IconKind::Sparkle,
                        Color32::WHITE,
                        tr(lang, "Phân tích lệnh", "Parse Command"),
                        12.0,
                        Color32::WHITE,
                        palette.accent_sky,
                        Stroke::NONE,
                        CornerRadius::same(7),
                        Vec2::new(126.0, 28.0),
                    )
                    .clicked()
                    {
                        let _ = form.apply_pasted_command();
                    }
                });
            });

            ui.add_space(8.0);
            styled_input_frame(palette).show(ui, |ui| {
                let edit = TextEdit::singleline(&mut form.paste_command_input)
                    .frame(false)
                    .font(egui::FontId::monospace(12.5))
                    .desired_width(f32::INFINITY)
                    .hint_text(tr(
                        lang,
                        "ssh -i ./example-key -J user@jump target@ip -L 3307:127.0.0.1:3306 -N  hoặc  kubectl port-forward -n ns pod/postgres-0 5433:5432",
                        "ssh -i ./example-key -J user@jump target@ip -L 3307:127.0.0.1:3306 -N  or  kubectl port-forward -n ns pod/postgres-0 5433:5432",
                    ));
                let resp = ui.add(edit);
                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    let _ = form.apply_pasted_command();
                }
            });

            if let Some(feedback) = &form.parse_feedback {
                ui.add_space(6.0);
                match feedback {
                    Ok(ok_msg) => {
                        ui.horizontal(|ui| {
                            inline_icon(ui, IconKind::Check, 13.0, palette.ok);
                            ui.label(RichText::new(ok_msg).color(palette.ok).size(12.0));
                        });
                    }
                    Err(err_msg) => {
                        ui.horizontal(|ui| {
                            inline_icon(ui, IconKind::Warning, 13.0, palette.danger);
                            ui.label(RichText::new(err_msg).color(palette.danger).size(12.0));
                        });
                    }
                }
            }
        });
}

/// Row 1 (matches screenshot layout): `Tên kết nối *` (~64%) | `Loại Database` (~36%).
fn render_primary_info_row(
    ui: &mut Ui,
    form: &mut ConnectionEditorForm,
    palette: &AppPalette,
    lang: AppLanguage,
) {
    let total_w = ui.available_width();
    let name_w = (total_w * 0.63).max(260.0);
    let db_w = (total_w - name_w - 12.0).max(160.0);

    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.set_width(name_w);
            field_label(ui, tr(lang, "Tên kết nối *", "Connection Name *"), palette);
            styled_input_frame(palette).show(ui, |ui| {
                ui.add(
                    TextEdit::singleline(&mut form.name)
                        .frame(false)
                        .desired_width(f32::INFINITY)
                        .hint_text(tr(
                            lang,
                            "vd: MySQL Staging, Postgres Dev...",
                            "e.g. MySQL Staging, Postgres Dev...",
                        )),
                );
            });
        });

        ui.add_space(12.0);
        ui.vertical(|ui| {
            ui.set_width(db_w);
            field_label(ui, tr(lang, "Loại Database", "Service Type"), palette);
            ComboBox::from_id_salt("modal_service_kind")
                .width(db_w)
                .selected_text(form.service.display_name())
                .show_ui(ui, |ui| {
                    for kind in ServiceKind::all() {
                        if ui
                            .selectable_value(&mut form.service, *kind, kind.display_name())
                            .changed()
                        {
                            if form.remote_port_str.trim().is_empty() {
                                form.remote_port_str = kind.default_remote_port().to_string();
                            }
                            if form.k8s_remote_port_str.trim().is_empty() {
                                form.k8s_remote_port_str = kind.default_remote_port().to_string();
                            }
                        }
                    }
                });
        });
    });
}

/// Row 2: Protocol selector (`SSH Tunnel` | `Kubernetes port-forward`) + `Môi trường` + `Thư mục`.
fn render_secondary_info_row(
    ui: &mut Ui,
    form: &mut ConnectionEditorForm,
    groups: &[ConnectionGroup],
    palette: &AppPalette,
    lang: AppLanguage,
) {
    ui.horizontal(|ui| {
        for proto in [
            ConnectionProtocol::SshTerminal,
            ConnectionProtocol::SshTunnel,
            ConnectionProtocol::KubectlPortForward,
        ] {
            let selected = form.protocol == proto;
            let fill = if selected {
                if proto.is_terminal() {
                    Color32::from_rgb(0x16, 0xA3, 0x4A)
                } else {
                    palette.accent_sky
                }
            } else {
                palette.modal_card_bg
            };
            let text_color = if selected {
                Color32::WHITE
            } else {
                palette.muted
            };
            let label = match proto {
                ConnectionProtocol::SshTerminal => "SSH Terminal",
                ConnectionProtocol::SshTunnel => "SSH Tunnel (-L)",
                ConnectionProtocol::KubectlPortForward => "Kubernetes",
            };
            let btn = Button::new(RichText::new(label).color(text_color).size(12.0).strong())
                .fill(fill)
                .stroke(Stroke::new(
                    1.0_f32,
                    if selected {
                        if proto.is_terminal() {
                            Color32::from_rgb(0x22, 0xC5, 0x5E)
                        } else {
                            palette.accent_sky_hover
                        }
                    } else {
                        palette.modal_border
                    },
                ))
                .corner_radius(CornerRadius::same(7))
                .min_size(Vec2::new(108.0, 28.0));
            if ui.add(btn).clicked() {
                form.protocol = proto;
            }
        }

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let no_folder = tr(lang, "Không có thư mục", "No folder");
            let current_group_name = form
                .group_id
                .as_deref()
                .and_then(|gid| groups.iter().find(|g| g.id == gid))
                .map(|g| g.name.as_str())
                .unwrap_or(no_folder);
            ComboBox::from_id_salt("modal_group_select")
                .width(132.0)
                .selected_text(current_group_name)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut form.group_id, None, no_folder);
                    for grp in groups {
                        ui.selectable_value(
                            &mut form.group_id,
                            Some(grp.id.clone()),
                            grp.name.as_str(),
                        );
                    }
                });

            ui.add_space(6.0);
            ComboBox::from_id_salt("modal_env_tag")
                .width(114.0)
                .selected_text(form.environment.as_str())
                .show_ui(ui, |ui| {
                    for env in EnvironmentTag::all() {
                        ui.selectable_value(&mut form.environment, *env, env.as_str());
                    }
                });
        });
    });
}

fn render_terminal_host_section(
    ui: &mut Ui,
    form: &mut ConnectionEditorForm,
    saved_hosts: &[ConnectionProfile],
    palette: &AppPalette,
    lang: AppLanguage,
) {
    Frame::NONE
        .fill(Color32::from_rgb(0x10, 0x1A, 0x2C))
        .stroke(Stroke::new(1.0_f32, palette.modal_border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(tr(
                        lang,
                        "THÔNG TIN SSH HOST (MỞ TERMINAL TRỰC TIẾP)",
                        "SSH HOST DETAILS (DIRECT TERMINAL)",
                    ))
                    .color(Color32::from_rgb(0x4A, 0xDE, 0x80))
                    .size(12.0)
                    .strong(),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(tr(lang, "Dùng Jump Host (-J)", "Use Jump Host (-J)"))
                            .color(palette.fg)
                            .size(12.5),
                    );
                    toggle_switch(ui, &mut form.term_jump_enabled, palette.accent_sky_hover);
                });
            });

            ui.add_space(10.0);
            if form.term_jump_enabled {
                let hop1 = if form.term_jump_host.trim().is_empty() {
                    "<Jump 1>"
                } else {
                    form.term_jump_host.trim()
                };
                let dst = if form.term_host.trim().is_empty() {
                    tr(lang, "<Máy đích>", "<Target>")
                } else {
                    form.term_host.trim()
                };
                let route_text = if form.term_jump2_enabled {
                    let hop2 = if form.term_jump2_host.trim().is_empty() {
                        "<Jump 2>"
                    } else {
                        form.term_jump2_host.trim()
                    };
                    match lang {
                        AppLanguage::Vi => format!(
                            "Lộ trình: Máy bạn -> Jump 1 ({hop1}) -> Jump 2 ({hop2}) -> Máy đích ({dst})"
                        ),
                        AppLanguage::En => format!(
                            "Route: Local -> Jump 1 ({hop1}) -> Jump 2 ({hop2}) -> Target ({dst})"
                        ),
                    }
                } else {
                    match lang {
                        AppLanguage::Vi => {
                            format!("Lộ trình: Máy bạn -> Jump 1 ({hop1}) -> Máy đích ({dst})")
                        }
                        AppLanguage::En => {
                            format!("Route: Local -> Jump 1 ({hop1}) -> Target ({dst})")
                        }
                    }
                };
                Frame::NONE
                    .fill(Color32::from_rgb(0x16, 0x24, 0x3B))
                    .stroke(Stroke::new(1.0_f32, palette.accent_sky))
                    .corner_radius(CornerRadius::same(7))
                    .inner_margin(Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(route_text)
                                .size(11.5)
                                .color(palette.step2_sky)
                                .strong(),
                        );
                    });
                ui.add_space(8.0);
            }
            let w = ui.available_width();
            let host_w = (w * 0.48).max(200.0);
            let port_w = (w * 0.16).max(80.0);
            let user_w = (w - host_w - port_w - 16.0).max(120.0);

            let host_label = if form.term_jump_enabled {
                tr(
                    lang,
                    "Máy đích cuối cùng — Target Host / IP *",
                    "Final Destination — Target Host / IP *",
                )
            } else {
                "Address (Host / IP) *"
            };
            ui.horizontal(|ui| {
                labeled_input(
                    ui,
                    host_label,
                    &mut form.term_host,
                    if form.term_jump_enabled {
                        tr(lang, "10.0.1.30 (IP nội bộ máy đích)", "10.0.1.30 (internal target IP)")
                    } else {
                        "203.0.113.10"
                    },
                    host_w,
                    false,
                    palette,
                );
                ui.add_space(8.0);
                labeled_input(
                    ui,
                    "SSH Port",
                    &mut form.term_port_str,
                    "22",
                    port_w,
                    false,
                    palette,
                );
                ui.add_space(8.0);
                labeled_input(
                    ui,
                    "Username",
                    &mut form.term_username,
                    "ubuntu",
                    user_w,
                    false,
                    palette,
                );
            });

            ui.add_space(8.0);
            let half_w = (w - 8.0) * 0.5;
            ui.horizontal(|ui| {
                labeled_input(
                    ui,
                    tr(lang, "Mật khẩu SSH (mã hóa an toàn)", "SSH Password (encrypted)"),
                    &mut form.term_password,
                    if form.term_use_shared_jump_password {
                        tr(lang, "(Đang dùng mật khẩu Jump Host)", "(Using Jump Host password)")
                    } else {
                        tr(lang, "(tuỳ chọn nếu dùng Private Key)", "(optional if using Private Key)")
                    },
                    half_w,
                    !form.show_passwords,
                    palette,
                );
                ui.add_space(8.0);
                labeled_key_input(
                    ui,
                    "Private Key (-i)",
                    &mut form.term_private_key,
                    "~/.ssh/id_rsa",
                    half_w,
                    palette,
                    lang,
                );
            });

            ui.add_space(8.0);
            let third_w = (w - 16.0) / 3.0;
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(third_w);
                    field_label(ui, tr(lang, "Biểu tượng Host", "Host Icon"), palette);
                    ComboBox::from_id_salt("modal_host_icon")
                        .width(third_w)
                        .selected_text(form.term_icon.display_name())
                        .show_ui(ui, |ui| {
                            for icon in HostIconKind::all() {
                                ui.selectable_value(&mut form.term_icon, *icon, icon.display_name());
                            }
                        });
                });
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    ui.set_width(third_w);
                    field_label(ui, tr(lang, "Ứng dụng Terminal", "Terminal App"), palette);
                    ComboBox::from_id_salt("modal_terminal_app")
                        .width(third_w)
                        .selected_text(form.term_app.display_name())
                        .show_ui(ui, |ui| {
                            for app in TerminalApp::all() {
                                ui.selectable_value(&mut form.term_app, *app, app.display_name());
                            }
                        });
                });
                ui.add_space(8.0);
                labeled_input(
                    ui,
                    tr(lang, "Tags (cách nhau dấu phẩy)", "Tags (comma-separated)"),
                    &mut form.term_tags_str,
                    "linux, vps, web",
                    third_w,
                    false,
                    palette,
                );
            });

            if form.term_jump_enabled {
                ui.add_space(12.0);
                Frame::NONE
                    .fill(palette.modal_card_bg)
                    .stroke(Stroke::new(1.0_f32, palette.modal_border))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::same(12))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("JUMP HOST 1 / BASTION (-J)")
                                    .color(palette.step1_amber)
                                    .size(11.5)
                                    .strong(),
                            );
                            render_saved_host_picker(
                                ui,
                                "term_pick_jump1",
                                saved_hosts,
                                lang,
                                &mut form.term_jump_host,
                                &mut form.term_jump_port_str,
                                &mut form.term_jump_username,
                                &mut form.term_jump_password,
                                &mut form.term_jump_private_key,
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(
                                    RichText::new(tr(
                                        lang,
                                        "Dùng chung mật khẩu Jump",
                                        "Share Jump password",
                                    ))
                                    .color(palette.muted)
                                    .size(11.5),
                                );
                                toggle_switch(
                                    ui,
                                    &mut form.term_use_shared_jump_password,
                                    palette.accent_sky_hover,
                                );
                            });
                        });
                        ui.add_space(8.0);
                        let jw = ui.available_width();
                        let jhost_w = (jw * 0.44).max(170.0);
                        let jport_w = (jw * 0.16).max(76.0);
                        let juser_w = (jw - jhost_w - jport_w - 16.0).max(110.0);
                        ui.horizontal(|ui| {
                            labeled_input(
                                ui,
                                "Jump Host 1 / IP",
                                &mut form.term_jump_host,
                                "203.0.113.10",
                                jhost_w,
                                false,
                                palette,
                            );
                            ui.add_space(8.0);
                            labeled_input(
                                ui,
                                "Port",
                                &mut form.term_jump_port_str,
                                "22",
                                jport_w,
                                false,
                                palette,
                            );
                            ui.add_space(8.0);
                            labeled_input(
                                ui,
                                "Username",
                                &mut form.term_jump_username,
                                "jump_user",
                                juser_w,
                                false,
                                palette,
                            );
                        });
                        ui.add_space(8.0);
                        let jhalf = (jw - 8.0) * 0.5;
                        ui.horizontal(|ui| {
                            labeled_input(
                                ui,
                                tr(lang, "Mật khẩu Jump 1", "Jump 1 Password"),
                                &mut form.term_jump_password,
                                tr(lang, "(tuỳ chọn)", "(optional)"),
                                jhalf,
                                !form.show_passwords,
                                palette,
                            );
                            ui.add_space(8.0);
                            labeled_key_input(
                                ui,
                                tr(lang, "Private Key Jump 1 (tuỳ chọn)", "Jump 1 Private Key (optional)"),
                                &mut form.term_jump_private_key,
                                "~/.ssh/id_rsa",
                                jhalf,
                                palette,
                                lang,
                            );
                        });

                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            toggle_switch(ui, &mut form.term_jump2_enabled, palette.step1_amber);
                            ui.label(
                                RichText::new(tr(
                                    lang,
                                    "Thêm Jump Host 2 (Jump qua 2 server: Jump 1 -> Jump 2 -> Target)",
                                    "Add Jump Host 2 (2-hop chain: Jump 1 -> Jump 2 -> Target)",
                                ))
                                .color(palette.fg)
                                .size(12.0)
                                .strong(),
                            );
                        });

                        if form.term_jump2_enabled {
                            ui.add_space(8.0);
                            ui.separator();
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(tr(
                                        lang,
                                        "JUMP HOST 2 (TRẠM TRUNG GIAN THỨ 2)",
                                        "JUMP HOST 2 (SECOND INTERMEDIATE HOP)",
                                    ))
                                    .color(palette.step1_amber)
                                    .size(11.5)
                                    .strong(),
                                );
                                render_saved_host_picker(
                                    ui,
                                    "term_pick_jump2",
                                    saved_hosts,
                                    lang,
                                    &mut form.term_jump2_host,
                                    &mut form.term_jump2_port_str,
                                    &mut form.term_jump2_username,
                                    &mut form.term_jump2_password,
                                    &mut form.term_jump2_private_key,
                                );
                            });
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                labeled_input(
                                    ui,
                                    "Jump Host 2 / IP",
                                    &mut form.term_jump2_host,
                                    "198.51.100.20",
                                    jhost_w,
                                    false,
                                    palette,
                                );
                                ui.add_space(8.0);
                                labeled_input(
                                    ui,
                                    "Port",
                                    &mut form.term_jump2_port_str,
                                    "22",
                                    jport_w,
                                    false,
                                    palette,
                                );
                                ui.add_space(8.0);
                                labeled_input(
                                    ui,
                                    "Username",
                                    &mut form.term_jump2_username,
                                    "jump2_user",
                                    juser_w,
                                    false,
                                    palette,
                                );
                            });
                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                labeled_input(
                                    ui,
                                    tr(lang, "Mật khẩu Jump 2", "Jump 2 Password"),
                                    &mut form.term_jump2_password,
                                    tr(lang, "(tuỳ chọn)", "(optional)"),
                                    jhalf,
                                    !form.show_passwords,
                                    palette,
                                );
                                ui.add_space(8.0);
                                labeled_key_input(
                                    ui,
                                    tr(lang, "Private Key Jump 2 (tuỳ chọn)", "Jump 2 Private Key (optional)"),
                                    &mut form.term_jump2_private_key,
                                    "~/.ssh/id_rsa",
                                    jhalf,
                                    palette,
                                    lang,
                                );
                            });
                        }
                    });
            }

            ui.add_space(8.0);
            egui::CollapsingHeader::new(
                RichText::new(tr(
                    lang,
                    "Tuỳ chọn nâng cao (Startup Command, Working Dir, Extra Flags)",
                    "Advanced Options (Startup Command, Working Dir, Extra Flags)",
                ))
                .size(11.5)
                .color(palette.muted),
            )
            .id_salt("term_advanced_opts")
            .default_open(false)
            .show(ui, |ui| {
                ui.add_space(4.0);
                labeled_input(
                    ui,
                    tr(
                        lang,
                        "Lệnh chạy tự động sau khi vào server (Startup Command)",
                        "Startup Command (run after login)",
                    ),
                    &mut form.term_startup_command,
                    tr(lang, "vd: cd /var/www && ls -la", "e.g. cd /var/www && ls -la"),
                    w,
                    false,
                    palette,
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    labeled_input(
                        ui,
                        tr(lang, "Thư mục local (Working Dir)", "Local Working Directory"),
                        &mut form.term_working_dir,
                        tr(lang, "(tuỳ chọn)", "(optional)"),
                        half_w,
                        false,
                        palette,
                    );
                    ui.add_space(8.0);
                    labeled_input(
                        ui,
                        tr(lang, "Tham số SSH bổ sung", "Extra SSH Arguments"),
                        &mut form.term_extra_args_str,
                        tr(lang, "vd: -A", "e.g. -A"),
                        half_w,
                        false,
                        palette,
                    );
                });
            });
        });
}

fn render_ssh_section(
    ui: &mut Ui,
    form: &mut ConnectionEditorForm,
    saved_hosts: &[ConnectionProfile],
    palette: &AppPalette,
    lang: AppLanguage,
) {
    Frame::NONE
        .fill(Color32::from_rgb(0x10, 0x1A, 0x2C))
        .stroke(Stroke::new(1.0_f32, palette.modal_border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            // Top toggle row matching reference screenshot:
            // [O] Bật SSH Tunnel            [O] Dùng Jump Host (-J ProxyJump)
            ui.horizontal(|ui| {
                toggle_switch(ui, &mut form.ssh_enabled, palette.accent_sky_hover);
                ui.label(
                    RichText::new(tr(lang, "Bật SSH Tunnel", "Enable SSH Tunnel"))
                        .color(palette.fg)
                        .size(13.0)
                        .strong(),
                );

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(tr(
                            lang,
                            "Dùng Jump Host (-J ProxyJump)",
                            "Use Jump Host (-J ProxyJump)",
                        ))
                        .color(palette.fg)
                        .size(13.0),
                    );
                    toggle_switch(ui, &mut form.jump_enabled, palette.accent_sky_hover);
                });
            });

            if form.jump_enabled {
                ui.add_space(12.0);
                // === STEP 1: JUMP HOST (-J) ===
                Frame::NONE
                    .fill(palette.modal_card_bg)
                    .stroke(Stroke::new(1.0_f32, palette.modal_border))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::same(14))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(tr(
                                    lang,
                                    "BƯỚC 1: JUMP HOST 1 (-J)",
                                    "STEP 1: JUMP HOST 1 (-J)",
                                ))
                                .color(palette.step1_amber)
                                .size(12.0)
                                .strong(),
                            );
                            render_saved_host_picker(
                                ui,
                                "ssh_pick_jump1",
                                saved_hosts,
                                lang,
                                &mut form.jump_host,
                                &mut form.jump_port_str,
                                &mut form.jump_username,
                                &mut form.jump_password,
                                &mut form.jump_private_key,
                            );
                        });
                        ui.add_space(8.0);

                        let w = ui.available_width();
                        let host_w = (w * 0.44).max(180.0);
                        let port_w = (w * 0.16).max(80.0);
                        let user_w = (w - host_w - port_w - 16.0).max(120.0);

                        ui.horizontal(|ui| {
                            labeled_input(
                                ui,
                                "Jump Host 1 / IP",
                                &mut form.jump_host,
                                "203.0.113.10",
                                host_w,
                                false,
                                palette,
                            );
                            ui.add_space(8.0);
                            labeled_input(
                                ui,
                                "Port",
                                &mut form.jump_port_str,
                                "22",
                                port_w,
                                false,
                                palette,
                            );
                            ui.add_space(8.0);
                            labeled_input(
                                ui,
                                "Username",
                                &mut form.jump_username,
                                "jump_user",
                                user_w,
                                false,
                                palette,
                            );
                        });

                        ui.add_space(8.0);
                        let half_w = (w - 8.0) * 0.5;
                        ui.horizontal(|ui| {
                            labeled_input(
                                ui,
                                tr(lang, "Mật khẩu Jump 1", "Jump 1 Password"),
                                &mut form.jump_password,
                                tr(lang, "(tuỳ chọn)", "(optional)"),
                                half_w,
                                !form.show_passwords,
                                palette,
                            );
                            ui.add_space(8.0);
                            labeled_key_input(
                                ui,
                                tr(lang, "Private Key Jump 1 (tuỳ chọn)", "Jump 1 Private Key (optional)"),
                                &mut form.jump_private_key,
                                "~/.ssh/id_rsa",
                                half_w,
                                palette,
                                lang,
                            );
                        });

                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            toggle_switch(ui, &mut form.jump2_enabled, palette.step1_amber);
                            ui.label(
                                RichText::new(tr(
                                    lang,
                                    "Thêm Jump Host 2 (Jump qua 2 server)",
                                    "Add Jump Host 2 (2-hop jump chain)",
                                ))
                                .color(palette.fg)
                                .size(12.0)
                                .strong(),
                            );
                        });

                        if form.jump2_enabled {
                            ui.add_space(8.0);
                            ui.separator();
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(tr(
                                        lang,
                                        "JUMP HOST 2 (TRẠM TRUNG GIAN THỨ 2)",
                                        "JUMP HOST 2 (SECOND INTERMEDIATE HOP)",
                                    ))
                                    .color(palette.step1_amber)
                                    .size(11.5)
                                    .strong(),
                                );
                                render_saved_host_picker(
                                    ui,
                                    "ssh_pick_jump2",
                                    saved_hosts,
                                    lang,
                                    &mut form.jump2_host,
                                    &mut form.jump2_port_str,
                                    &mut form.jump2_username,
                                    &mut form.jump2_password,
                                    &mut form.jump2_private_key,
                                );
                            });
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                labeled_input(
                                    ui,
                                    "Jump Host 2 / IP",
                                    &mut form.jump2_host,
                                    "198.51.100.20",
                                    host_w,
                                    false,
                                    palette,
                                );
                                ui.add_space(8.0);
                                labeled_input(
                                    ui,
                                    "Port",
                                    &mut form.jump2_port_str,
                                    "22",
                                    port_w,
                                    false,
                                    palette,
                                );
                                ui.add_space(8.0);
                                labeled_input(
                                    ui,
                                    "Username",
                                    &mut form.jump2_username,
                                    "jump2_user",
                                    user_w,
                                    false,
                                    palette,
                                );
                            });
                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                labeled_input(
                                    ui,
                                    tr(lang, "Mật khẩu Jump 2", "Jump 2 Password"),
                                    &mut form.jump2_password,
                                    tr(lang, "(tuỳ chọn)", "(optional)"),
                                    half_w,
                                    !form.show_passwords,
                                    palette,
                                );
                                ui.add_space(8.0);
                                labeled_key_input(
                                    ui,
                                    tr(lang, "Private Key Jump 2 (tuỳ chọn)", "Jump 2 Private Key (optional)"),
                                    &mut form.jump2_private_key,
                                    "~/.ssh/id_rsa",
                                    half_w,
                                    palette,
                                    lang,
                                );
                            });
                        }
                    });
            }

            ui.add_space(12.0);
            // === STEP 2: TARGET SSH SERVER & PORT FORWARDING (-L) ===
            Frame::NONE
                .fill(palette.modal_card_bg)
                .stroke(Stroke::new(1.0_f32, palette.modal_border))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(14))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(tr(
                                lang,
                                "BƯỚC 2: TARGET SSH SERVER & PORT FORWARDING (-L)",
                                "STEP 2: TARGET SSH SERVER & PORT FORWARDING (-L)",
                            ))
                            .color(palette.step2_sky)
                            .size(12.0)
                            .strong(),
                        );
                        if form.jump_enabled {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(
                                    RichText::new(tr(
                                        lang,
                                        "Dùng chung mật khẩu Jump Host",
                                        "Share Jump Host password",
                                    ))
                                    .color(palette.muted)
                                    .size(12.0),
                                );
                                toggle_switch(
                                    ui,
                                    &mut form.use_shared_jump_password,
                                    palette.accent_sky_hover,
                                );
                            });
                        }
                    });
                    ui.add_space(8.0);

                    let w = ui.available_width();
                    let host_w = (w * 0.44).max(180.0);
                    let port_w = (w * 0.16).max(80.0);
                    let user_w = (w - host_w - port_w - 16.0).max(120.0);

                    ui.horizontal(|ui| {
                        labeled_input(
                            ui,
                            "Target Host / IP",
                            &mut form.target_host,
                            "10.0.1.20",
                            host_w,
                            false,
                            palette,
                        );
                        ui.add_space(8.0);
                        labeled_input(
                            ui,
                            "Port",
                            &mut form.target_port_str,
                            "22",
                            port_w,
                            false,
                            palette,
                        );
                        ui.add_space(8.0);
                        labeled_input(
                            ui,
                            "Username",
                            &mut form.target_username,
                            "app_user",
                            user_w,
                            false,
                            palette,
                        );
                    });

                    ui.add_space(8.0);
                    let half_w = (w - 8.0) * 0.5;
                    ui.horizontal(|ui| {
                        labeled_input(
                            ui,
                            tr(lang, "Mật khẩu Target SSH", "Target SSH Password"),
                            &mut form.target_password,
                            if form.use_shared_jump_password {
                                tr(lang, "(Đang dùng mật khẩu Jump Host)", "(Using Jump Host password)")
                            } else {
                                tr(lang, "(tuỳ chọn nếu dùng Private Key)", "(optional if using Private Key)")
                            },
                            half_w,
                            !form.show_passwords,
                            palette,
                        );
                        ui.add_space(8.0);
                        labeled_input(
                            ui,
                            tr(lang, "Local Port (0 = tự động)", "Local Port (0 = auto)"),
                            &mut form.local_port_str,
                            "3307",
                            half_w,
                            false,
                            palette,
                        );
                    });

                    ui.add_space(8.0);
                    if form.ssh_enabled {
                        let third_w = (w - 16.0) / 3.0;
                        ui.horizontal(|ui| {
                            labeled_input(
                                ui,
                                "Remote DB Host",
                                &mut form.remote_host,
                                "127.0.0.1",
                                third_w,
                                false,
                                palette,
                            );
                            ui.add_space(8.0);
                            labeled_input(
                                ui,
                                "Remote DB Port",
                                &mut form.remote_port_str,
                                "3306",
                                third_w,
                                false,
                                palette,
                            );
                            ui.add_space(8.0);
                            labeled_key_input(
                                ui,
                                "Private Key (-i)",
                                &mut form.private_key_path,
                                "./example-key",
                                third_w,
                                palette,
                                lang,
                            );
                        });
                    } else {
                        labeled_key_input(
                            ui,
                            "Private Key (-i)",
                            &mut form.private_key_path,
                            "./example-key",
                            w,
                            palette,
                            lang,
                        );
                    }

                    ui.add_space(8.0);
                    egui::CollapsingHeader::new(
                        RichText::new(tr(
                            lang,
                            "Tuỳ chọn SSH nâng cao (Working Dir, Extra Flags, -N)",
                            "Advanced SSH Options (Working Dir, Extra Flags, -N)",
                        ))
                        .size(11.5)
                        .color(palette.muted),
                    )
                    .id_salt("ssh_advanced_opts")
                    .default_open(false)
                    .show(ui, |ui| {
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            labeled_input(
                                ui,
                                tr(
                                    lang,
                                    "Thư mục làm việc (cho đường dẫn key tương đối)",
                                    "Working Directory (for relative key paths)",
                                ),
                                &mut form.working_dir,
                                tr(lang, "(tuỳ chọn, vd: /Users/me/keys)", "(optional, e.g. /Users/me/keys)"),
                                half_w,
                                false,
                                palette,
                            );
                            ui.add_space(8.0);
                            labeled_input(
                                ui,
                                tr(lang, "Tham số SSH bổ sung", "Extra SSH Arguments"),
                                &mut form.ssh_extra_args_str,
                                tr(lang, "vd: -o StrictHostKeyChecking=no", "e.g. -o StrictHostKeyChecking=no"),
                                half_w,
                                false,
                                palette,
                            );
                        });
                        ui.add_space(6.0);
                        ui.checkbox(
                            &mut form.no_remote_command,
                            RichText::new(tr(
                                lang,
                                "Thêm cờ -N (Chỉ forward port, không mở shell từ xa)",
                                "Add -N flag (Forward ports only, no remote shell)",
                            ))
                            .color(palette.muted)
                            .size(12.0),
                        );
                    });
                });
        });
}

fn render_kubectl_section(
    ui: &mut Ui,
    form: &mut ConnectionEditorForm,
    palette: &AppPalette,
    lang: AppLanguage,
) {
    Frame::NONE
        .fill(palette.modal_card_bg)
        .stroke(Stroke::new(1.0_f32, palette.modal_border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.label(
                RichText::new("KUBERNETES PORT-FORWARD (kubectl port-forward)")
                    .color(palette.step2_sky)
                    .size(12.0)
                    .strong(),
            );
            ui.add_space(10.0);

            let w = ui.available_width();
            let half_w = (w - 8.0) * 0.5;
            let third_w = (w - 16.0) / 3.0;

            ui.horizontal(|ui| {
                labeled_input(
                    ui,
                    "Namespace (-n)",
                    &mut form.k8s_namespace,
                    "my-app-dev",
                    half_w,
                    false,
                    palette,
                );
                ui.add_space(8.0);
                labeled_input(
                    ui,
                    tr(
                        lang,
                        "Resource (pod/... hoặc svc/...)",
                        "Resource (pod/... or svc/...)",
                    ),
                    &mut form.k8s_resource,
                    "pod/postgres-0",
                    half_w,
                    false,
                    palette,
                );
            });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                labeled_input(
                    ui,
                    tr(lang, "Local Port (0 = tự động)", "Local Port (0 = auto)"),
                    &mut form.k8s_local_port_str,
                    "5433",
                    third_w,
                    false,
                    palette,
                );
                ui.add_space(8.0);
                labeled_input(
                    ui,
                    "Remote Port (Container)",
                    &mut form.k8s_remote_port_str,
                    "5432",
                    third_w,
                    false,
                    palette,
                );
                ui.add_space(8.0);
                labeled_input(
                    ui,
                    "Bind Address",
                    &mut form.k8s_address,
                    "127.0.0.1",
                    third_w,
                    false,
                    palette,
                );
            });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                labeled_input(
                    ui,
                    tr(lang, "Kube Context (tuỳ chọn)", "Kube Context (optional)"),
                    &mut form.k8s_context,
                    tr(lang, "(mặc định theo kubeconfig)", "(default from kubeconfig)"),
                    half_w,
                    false,
                    palette,
                );
                ui.add_space(8.0);
                labeled_key_input(
                    ui,
                    tr(lang, "Kubeconfig Path (tuỳ chọn)", "Kubeconfig Path (optional)"),
                    &mut form.k8s_kubeconfig,
                    "~/.kube/config",
                    half_w,
                    palette,
                    lang,
                );
            });
        });
}

fn render_live_preview_card(
    ui: &mut Ui,
    form: &ConnectionEditorForm,
    palette: &AppPalette,
    lang: AppLanguage,
) {
    let preview = form.live_command_preview();
    Frame::NONE
        .fill(palette.modal_input_bg)
        .stroke(Stroke::new(1.0_f32, palette.modal_border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(tr(lang, "Lệnh thực thi:", "Command preview:"))
                        .color(palette.muted)
                        .size(11.5)
                        .strong(),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .small_button(RichText::new("Copy").size(11.0).color(palette.step2_sky))
                        .clicked()
                    {
                        ui.ctx().copy_text(preview.clone());
                    }
                });
            });
            ui.label(
                RichText::new(preview)
                    .font(egui::FontId::monospace(12.0))
                    .color(palette.step2_sky),
            );
        });
}

#[allow(clippy::too_many_arguments)]
fn render_saved_host_picker(
    ui: &mut Ui,
    id_salt: &str,
    saved_hosts: &[ConnectionProfile],
    lang: AppLanguage,
    host: &mut String,
    port_str: &mut String,
    username: &mut String,
    password: &mut String,
    private_key: &mut String,
) {
    let terminal_hosts: Vec<&ConnectionProfile> = saved_hosts
        .iter()
        .filter(|c| c.protocol.is_terminal() && !c.terminal.host.trim().is_empty())
        .collect();
    if terminal_hosts.is_empty() {
        return;
    }
    ComboBox::from_id_salt(id_salt)
        .width(175.0)
        .selected_text(tr(lang, "Chọn từ Host có sẵn...", "Pick from saved Hosts..."))
        .show_ui(ui, |ui| {
            for h in terminal_hosts {
                let label = format!("{} ({})", h.name, h.terminal.host);
                if ui.selectable_label(false, label).clicked() {
                    *host = h.terminal.host.clone();
                    *port_str = h.terminal.port.to_string();
                    *username = h.terminal.username.clone();
                    *password = h.terminal.effective_password().to_string();
                    *private_key = h.terminal.private_key_path.clone();
                }
            }
        });
}

fn field_label(ui: &mut Ui, label: &str, palette: &AppPalette) {
    ui.label(RichText::new(label).color(palette.muted).size(12.0));
    ui.add_space(2.0);
}

fn labeled_input(
    ui: &mut Ui,
    label: &str,
    value: &mut String,
    hint: &str,
    width: f32,
    password: bool,
    palette: &AppPalette,
) {
    ui.vertical(|ui| {
        ui.set_width(width);
        field_label(ui, label, palette);
        styled_input_frame(palette).show(ui, |ui| {
            let edit = TextEdit::singleline(value)
                .frame(false)
                .password(password)
                .desired_width(f32::INFINITY)
                .hint_text(hint);
            ui.add(edit);
        });
    });
}

/// Private key / file path input with a side `🔑` picker button (matches reference screenshot).
fn labeled_key_input(
    ui: &mut Ui,
    label: &str,
    value: &mut String,
    hint: &str,
    width: f32,
    palette: &AppPalette,
    lang: AppLanguage,
) {
    ui.vertical(|ui| {
        ui.set_width(width);
        field_label(ui, label, palette);
        ui.horizontal(|ui| {
            let input_w = (width - 38.0).max(80.0);
            styled_input_frame(palette).show(ui, |ui| {
                ui.set_width(input_w - 16.0);
                ui.add(
                    TextEdit::singleline(value)
                        .frame(false)
                        .desired_width(f32::INFINITY)
                        .hint_text(hint),
                );
            });
            let picker_prompt = tr(lang, "Chọn tập tin Private Key", "Select Private Key File");
            if icon_button(
                ui,
                IconKind::Key,
                Vec2::new(30.0, 29.0),
                15.0,
                palette.fg,
                Color32::from_rgb(0x1E, 0x29, 0x3B),
                Stroke::new(1.0_f32, palette.modal_border),
                CornerRadius::same(7),
            )
            .on_hover_text(picker_prompt)
            .clicked()
                && let Some(chosen) = pick_file_dialog(picker_prompt)
            {
                *value = chosen;
            }
        });
    });
}

fn pick_file_dialog(prompt: &str) -> Option<String> {
    #[cfg(target_os = "macos")]
    {
        let script = format!(
            "try\n\
             set sshDir to POSIX file (POSIX path of (path to home folder) & \".ssh\")\n\
             POSIX path of (choose file with prompt \"{prompt}\" default location sshDir with invisibles)\n\
             on error\n\
             POSIX path of (choose file with prompt \"{prompt}\" with invisibles)\n\
             end try"
        );
        let output = std::process::Command::new("osascript")
            .args(["-e", &script])
            .output()
            .ok()?;
        if output.status.success() {
            let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !path.is_empty() {
                return Some(path);
            }
        }
        None
    }
    #[cfg(target_os = "linux")]
    {
        let home_ssh = std::env::var("HOME")
            .map(|h| format!("{h}/.ssh/"))
            .unwrap_or_else(|_| "/".to_string());
        if let Ok(out) = std::process::Command::new("zenity")
            .args([
                "--file-selection",
                "--title",
                prompt,
                "--filename",
                &home_ssh,
            ])
            .output()
            && out.status.success()
        {
            let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !path.is_empty() {
                return Some(path);
            }
        }
        if let Ok(out) = std::process::Command::new("kdialog")
            .args(["--getopenfilename", &home_ssh])
            .output()
            && out.status.success()
        {
            let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !path.is_empty() {
                return Some(path);
            }
        }
        None
    }
    #[cfg(target_os = "windows")]
    {
        let ps = format!(
            "Add-Type -AssemblyName System.Windows.Forms; \
             $d = New-Object System.Windows.Forms.OpenFileDialog; \
             $d.Title = '{}'; \
             $ssh = Join-Path $env:USERPROFILE '.ssh'; \
             if (Test-Path $ssh) {{ $d.InitialDirectory = $ssh }}; \
             if ($d.ShowDialog() -eq 'OK') {{ Write-Output $d.FileName }}",
            prompt.replace('\'', "''")
        );
        let output = std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", &ps])
            .output()
            .ok()?;
        if output.status.success() {
            let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !path.is_empty() {
                return Some(path);
            }
        }
        None
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    {
        let _ = prompt;
        None
    }
}
