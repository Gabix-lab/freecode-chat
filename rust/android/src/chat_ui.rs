//! A nyitott beszélgetés felülete: fejléc, üzenetlista, beviteli sáv, dialógusok.

use std::time::Duration;

use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{
    self, Align, Color32, CornerRadius, FontId, Layout, Margin, Pos2, Rect, ScrollArea, Sense,
    Stroke, TextWrapMode, Ui, Vec2,
};
use freecode_core::markdown::{self, Inline};
use freecode_core::models::{ChatRow, ToolRow};

use crate::chat::{ChatDialog, ChatState, DialogResult};
use crate::ime::{ime_field, FieldId, FieldOpts};
use crate::strings as s;
use crate::theme::{self, Btn, Icon};
use crate::{platform, App};

fn mono_format(size: f32, color: Color32) -> TextFormat {
    TextFormat {
        font_id: FontId::monospace(size),
        color,
        ..Default::default()
    }
}

fn prop_format(size: f32, color: Color32) -> TextFormat {
    TextFormat {
        font_id: FontId::proportional(size),
        color,
        ..Default::default()
    }
}

impl ChatState {
    pub fn chat_ui(&mut self, app: &mut App, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let has_panel = self.panel.is_some();

        egui::Panel::top("chat_header").show_separator_line(false)
            .frame(
                egui::Frame::new().fill(theme::BG).inner_margin(Margin {
                    left: 6,
                    right: 6,
                    top: 4,
                    bottom: 0,
                }),
            )
            .show(ui, |ui| {
                self.header_ui(app, ui);
            });

        if has_panel {
            egui::Panel::bottom("chat_panel").show_separator_line(false)
                .frame(
                    egui::Frame::new().fill(theme::BG).inner_margin(Margin {
                        left: 12,
                        right: 12,
                        top: 6,
                        bottom: 10,
                    }),
                )
                .show(ui, |ui| {
                    self.panel_ui(app, ui);
                });
        } else {
            egui::Panel::bottom("chat_composer").show_separator_line(false)
                .frame(
                    egui::Frame::new().fill(theme::BG).inner_margin(Margin {
                        left: 14,
                        right: 14,
                        top: 6,
                        bottom: 10,
                    }),
                )
                .show(ui, |ui| {
                    self.composer_ui(app, ui);
                });
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::BG))
            .show(ui, |ui| {
                self.list_ui(app, ui);
            });

        self.dialog_ui(app, &ctx);
    }

    fn header_ui(&mut self, app: &mut App, ui: &mut Ui) {
        let mut back = false;
        let mut rename = false;
        let mut delete = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if theme::icon_btn(ui, Icon::Back, 42.0, theme::TEXT_PRIMARY).clicked() {
                back = true;
            }
            let title_w = (ui.available_width() - 42.0 * 3.0 - 6.0).max(60.0);
            ui.allocate_ui_with_layout(
                Vec2::new(title_w, 44.0),
                Layout::top_down(Align::LEFT),
                |ui| {
                    ui.set_width(title_w);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.add_space(4.0);
                    let title = if self.title.trim().is_empty() {
                        s::FREECODE
                    } else {
                        self.title.as_str()
                    };
                    ui.add(
                        egui::Label::new(theme::bold(title, 16.0, theme::TEXT_PRIMARY))
                            .truncate()
                            .selectable(false),
                    );
                    let dir = if self.directory.trim().is_empty() {
                        " "
                    } else {
                        self.directory.as_str()
                    };
                    ui.add(
                        egui::Label::new(theme::body(dir, 11.0, theme::TEXT_MUTED))
                            .truncate()
                            .selectable(false),
                    );
                },
            );
            let dot_color = if self.connected {
                theme::OK
            } else {
                theme::ERROR
            };
            ui.allocate_ui_with_layout(
                Vec2::new(12.0, 44.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    theme::dot(ui, dot_color, 7.0);
                },
            );
            if theme::icon_btn(ui, Icon::Rename, 42.0, theme::TEXT_SECONDARY).clicked() {
                rename = true;
            }
            if theme::icon_btn(ui, Icon::Delete, 42.0, theme::TEXT_SECONDARY).clicked() {
                delete = true;
            }
        });
        // Alsó elválasztó vonal.
        let w = ui.available_width();
        let (line_rect, _) = ui.allocate_exact_size(Vec2::new(w, 1.0), Sense::hover());
        ui.painter().rect_filled(line_rect, theme::cr(0), theme::STROKE);

        if back {
            app.enter_sessions();
        } else if rename {
            self.open_rename_dialog();
        } else if delete {
            self.open_delete_dialog();
        }
    }

    fn composer_ui(&mut self, app: &mut App, ui: &mut Ui) {
        let mut send_clicked = false;
        let mut stop_clicked = false;
        if self.running {
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let mut b = Btn::pill(theme::a(theme::ERROR, 0.14), theme::ERROR).font(12.0);
                    b.height = 34.0;
                    if theme::btn(ui, s::STOP, b).clicked() {
                        stop_clicked = true;
                    }
                });
            });
            ui.add_space(4.0);
        }
        let avail = ui.available_width();
        let btn_size = 46.0;
        let field_w = (avail - btn_size - 8.0).max(80.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.with_layout(Layout::left_to_right(Align::BOTTOM), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let mut opts = FieldOpts::single(s::CHAT_HINT)
                    .size(15.0)
                    .multiline()
                    .width(field_w);
                opts.fill = theme::SURFACE_HIGH;
                opts.radius = 24;
                opts.pad = Vec2::new(16.0, 12.0);
                opts.min_height = 48.0;
                opts.max_text_height = 128.0;
                let _ = ime_field(
                    ui,
                    &mut app.ime,
                    &FieldId::Composer,
                    &mut self.composer,
                    &opts,
                );
                let has_text = !self.composer.trim().is_empty();
                let (rect, resp) = ui.allocate_exact_size(Vec2::splat(btn_size), Sense::click());
                if ui.is_rect_visible(rect) {
                    let p = ui.painter();
                    let fill = if has_text {
                        if resp.is_pointer_button_down_on() {
                            theme::a(theme::ACCENT, 0.85)
                        } else {
                            theme::ACCENT
                        }
                    } else {
                        theme::a(theme::ACCENT, 0.45)
                    };
                    p.circle_filled(rect.center(), btn_size / 2.0, fill);
                    theme::paint_icon(
                        p,
                        rect.center() + Vec2::new(-1.0, 0.0),
                        20.0,
                        Icon::Send,
                        theme::BG,
                    );
                }
                if resp.clicked() && has_text {
                    send_clicked = true;
                }
            });
        });
        if stop_clicked {
            self.stop_run(app);
        }
        if send_clicked {
            let text = self.composer.clone();
            self.send(app, &text);
        }
    }

    fn copy_text(&mut self, app: &mut App, text: &str) {
        if text.is_empty() {
            return;
        }
        platform::clipboard_set(text);
        app.toast(s::COPIED);
    }

    fn list_ui(&mut self, app: &mut App, ui: &mut Ui) {
        let mut display: Vec<ChatRow> = self.rows.clone();
        if self.awaiting_reply && !self.session_gone {
            display.push(ChatRow::Typing);
        }
        let waiting_panel = self.panel.is_some();
        if display.is_empty() && !waiting_panel {
            let h = ui.available_height();
            ui.add_space((h * 0.22).max(30.0));
            ui.horizontal(|ui| {
                ui.add_space(44.0);
                ui.vertical(|ui| {
                    let w = (ui.available_width() - 44.0).max(100.0);
                    ui.set_width(w);
                    ui.vertical_centered(|ui| {
                        let (rect, _) =
                            ui.allocate_exact_size(Vec2::splat(52.0), Sense::hover());
                        ui.painter().circle_stroke(
                            rect.center(),
                            22.0,
                            Stroke::new(3.0, theme::STROKE),
                        );
                        ui.add_space(10.0);
                        ui.add(
                            egui::Label::new(theme::bold(
                                s::CHAT_EMPTY_TITLE,
                                16.0,
                                theme::TEXT_SECONDARY,
                            ))
                            .wrap()
                            .selectable(false),
                        );
                        ui.add_space(6.0);
                        ui.add(
                            egui::Label::new(theme::body(s::CHAT_EMPTY_BODY, 13.0, theme::TEXT_MUTED))
                                .wrap()
                                .selectable(false),
                        );
                    });
                });
            });
            return;
        }

        let do_scroll_bottom = self.scroll_to_bottom;
        let scroll = ScrollArea::vertical()
            .id_salt("chat_scroll")
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .content_margin(Margin {
                left: 14,
                right: 14,
                top: 12,
                bottom: 10,
            });
        self.scroll_to_bottom = false;

        let mut copy_text: Option<String> = None;
        let mut load_older = false;
        let time = ui.input(|i| i.time);
        let show_older_pill =
            self.loading_older || (self.older_cursor.is_some() && !self.raw_messages.is_empty());
        let loading_older = self.loading_older;

        let out = scroll.show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            if show_older_pill {
                ui.vertical_centered(|ui| {
                    let label = if loading_older {
                        s::OLDER_LOADING
                    } else {
                        s::OLDER_MESSAGES
                    };
                    let mut b = Btn::pill(theme::SURFACE_HIGH, theme::TEXT_SECONDARY).font(12.0);
                    b.height = 34.0;
                    if theme::btn(ui, label, b).clicked() && !loading_older {
                        load_older = true;
                    }
                });
                ui.add_space(6.0);
            }
            for row in &display {
                match row {
                    ChatRow::User { text, .. } => {
                        if user_row_ui(ui, text) {
                            copy_text = Some(text.clone());
                        }
                    }
                    ChatRow::Assistant { texts, tools, .. } => {
                        let combined = texts.join("\n\n");
                        if let Some(button) = assistant_row_ui(ui, texts, tools) {
                            if button || !combined.trim().is_empty() {
                                copy_text = Some(combined);
                            }
                        }
                    }
                    ChatRow::Notice { text, is_error, .. } => {
                        notice_row_ui(ui, text, *is_error);
                    }
                    ChatRow::Typing => {
                        typing_row_ui(ui, time);
                    }
                }
            }
            ui.add_space(4.0);
            if do_scroll_bottom {
                // A tartalom a keret végén a látható terület aljára ugrik (animáció nélkül).
                ui.scroll_to_cursor_animation(
                    Some(Align::BOTTOM),
                    egui::style::ScrollAnimation::none(),
                );
            }
        });

        let max_y = (out.content_size.y - out.inner_rect.height()).max(0.0);
        let off_y = out.state.clamped_offset().y;
        self.show_jump = max_y > 0.0 && (max_y - off_y) > 260.0;

        // Lebegő „ugrás a legutolsó üzenetre” gomb.
        if self.show_jump {
            let panel_rect = ui.max_rect();
            let center = Pos2::new(panel_rect.center().x, panel_rect.bottom() - 30.0);
            let hit = Rect::from_center_size(center, Vec2::splat(46.0));
            let resp = ui.interact(hit, egui::Id::unique("chat_jump"), Sense::click());
            let p = ui.painter();
            p.circle_filled(center + Vec2::new(0.0, 2.0), 20.0, Color32::from_black_alpha(70));
            p.circle_filled(center, 20.0, theme::SURFACE_HIGH);
            p.circle_stroke(center, 20.0, Stroke::new(1.0, theme::STROKE));
            theme::paint_icon(
                p,
                center,
                18.0,
                Icon::ArrowDown,
                if resp.is_pointer_button_down_on() {
                    theme::ACCENT
                } else {
                    theme::TEXT_PRIMARY
                },
            );
            if resp.clicked() {
                self.scroll_to_bottom = true;
            }
        }

        if load_older {
            self.load_older(app);
        }
        if let Some(text) = copy_text {
            self.copy_text(app, &text);
        }
    }

    fn dialog_ui(&mut self, app: &mut App, ctx: &egui::Context) {
        let dlg = self.dialog;
        if dlg == ChatDialog::None {
            return;
        }
        let width = (ctx.content_rect().width() - 48.0).clamp(220.0, 430.0);
        let mut result = DialogResult::None;
        let busy = self.busy_action;
        let title_text = if self.title.trim().is_empty() {
            s::FREECODE.to_string()
        } else {
            self.title.clone()
        };
        let _ = egui::Modal::new(egui::Id::unique("chat_dialog"))
            .frame(
                egui::Frame::new()
                    .fill(theme::SURFACE)
                    .stroke(Stroke::new(1.0, theme::STROKE))
                    .corner_radius(theme::cr(18))
                    .inner_margin(Margin::same(18)),
            )
            .show(ctx, |ui| {
                ui.set_width(width);
                match dlg {
                    ChatDialog::Rename => {
                        ui.add(
                            egui::Label::new(theme::bold(s::RENAME_CHAT, 18.0, theme::TEXT_PRIMARY))
                                .selectable(false),
                        );
                        ui.add_space(6.0);
                        ui.add(
                            egui::Label::new(theme::body(
                                s::RENAME_NOTE,
                                12.5,
                                theme::TEXT_SECONDARY,
                            ))
                            .wrap()
                            .selectable(false),
                        );
                        ui.add_space(10.0);
                        let opts = FieldOpts::single(s::RENAME_FIELD).size(14.5);
                        let _ = ime_field(
                            ui,
                            &mut app.ime,
                            &FieldId::Rename,
                            &mut self.dialog_field,
                            &opts,
                        );
                        if !self.dialog_error.is_empty() {
                            ui.add_space(6.0);
                            ui.add(
                                egui::Label::new(theme::body(
                                    self.dialog_error.clone(),
                                    12.5,
                                    theme::ERROR,
                                ))
                                .wrap()
                                .selectable(false),
                            );
                        }
                        ui.add_space(14.0);
                        ui.horizontal(|ui| {
                            let bw = ((ui.available_width() - 10.0) / 2.0).max(80.0);
                            if theme::btn(ui, s::CANCEL, Btn::outline(44.0).width(bw).font(15.0))
                                .clicked()
                            {
                                result = DialogResult::Close;
                            }
                            if theme::btn(
                                ui,
                                s::SAVE,
                                Btn::accent(44.0).width(bw).font(15.0).enabled(!busy),
                            )
                            .clicked()
                            {
                                result = DialogResult::Rename(self.dialog_field.clone());
                            }
                        });
                    }
                    ChatDialog::Delete => {
                        ui.add(
                            egui::Label::new(theme::bold(
                                s::DELETE_CHAT,
                                18.0,
                                theme::TEXT_PRIMARY,
                            ))
                            .selectable(false),
                        );
                        ui.add_space(8.0);
                        ui.add(
                            egui::Label::new(theme::body(
                                s::delete_chat_confirm(&title_text),
                                14.0,
                                theme::TEXT_SECONDARY,
                            ))
                            .wrap()
                            .selectable(false),
                        );
                        ui.add_space(16.0);
                        ui.horizontal(|ui| {
                            let bw = ((ui.available_width() - 10.0) / 2.0).max(80.0);
                            if theme::btn(ui, s::CANCEL, Btn::outline(44.0).width(bw).font(15.0))
                                .clicked()
                            {
                                result = DialogResult::Close;
                            }
                            let del = Btn {
                                fill: theme::a(theme::ERROR, 0.16),
                                stroke: None,
                                text_color: theme::ERROR,
                                radius: 14,
                                height: 44.0,
                                width: Some(bw),
                                font_size: 15.0,
                                bold: true,
                                enabled: !busy,
                            };
                            if theme::btn(ui, s::DELETE, del).clicked() {
                                result = DialogResult::Delete;
                            }
                        });
                    }
                    ChatDialog::None => {}
                }
            });
        if !matches!(result, DialogResult::None) {
            self.handle_dialog_result(app, result);
        }
    }
}

// ------------------------------------------------------------------ sorok

fn user_row_ui(ui: &mut Ui, text: &str) -> bool {
    ui.add_space(4.0);
    let mut long_touch = false;
    let full_w = ui.available_width();
    let max_bubble = (310.0_f32).min(full_w * 0.82).max(80.0);
    let inner_max = (max_bubble - 32.0).max(40.0);
    ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
        let out = egui::Frame::new()
            .fill(theme::USER_BUBBLE)
            .corner_radius(CornerRadius {
                nw: 18,
                ne: 4,
                sw: 18,
                se: 18,
            })
            .inner_margin(Margin {
                left: 16,
                right: 16,
                top: 12,
                bottom: 12,
            })
            .show(ui, |ui| {
                ui.set_max_width(inner_max);
                ui.add(
                    egui::Label::new(theme::body(text.to_owned(), 15.0, theme::TEXT_PRIMARY))
                        .wrap()
                        .selectable(false),
                );
            });
        let resp = out.response.interact(Sense::click());
        if resp.long_touched() {
            long_touch = true;
        }
    });
    ui.add_space(10.0);
    long_touch
}

/// Visszaad: `Some(true)` = a Másolás gombra kattintottak, `Some(false)` = hosszú érintés.
fn assistant_row_ui(ui: &mut Ui, texts: &[String], tools: &[ToolRow]) -> Option<bool> {
    let mut result: Option<bool> = None;
    let mut copy_rect: Option<Rect> = None;
    let full_w = ui.available_width();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
        {
            let p = ui.painter();
            p.circle_filled(rect.center(), 13.0, theme::ACCENT_DIM);
            theme::center_text(p, rect.center(), "F", 13.0, theme::ACCENT);
        }
        let bubble_w = (full_w - 26.0 - 8.0).max(80.0);
        let inner_w = (bubble_w - 28.0).max(40.0);
        let out = egui::Frame::new()
            .fill(theme::SURFACE_HIGH)
            .corner_radius(CornerRadius {
                nw: 4,
                ne: 18,
                sw: 18,
                se: 18,
            })
            .inner_margin(Margin {
                left: 14,
                right: 14,
                top: 10,
                bottom: 10,
            })
            .show(ui, |ui| {
                // A Frame a szülő (vízszintes) layoutját örökli, ezért a
                // buborék tartalmát külön, felülről lefelé rendezzük.
                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    ui.set_width(inner_w);
                    let mut has_body = false;
                    for text in texts {
                        if text.trim().is_empty() {
                            continue;
                        }
                        if has_body {
                            ui.add_space(8.0);
                        }
                        has_body = true;
                        markdown_ui(ui, text);
                    }
                    if !tools.is_empty() {
                        if has_body {
                            ui.add_space(8.0);
                        }
                        let hidden = tools.len().saturating_sub(4);
                        if hidden > 0 {
                            ui.add(
                                egui::Label::new(theme::body(
                                    s::older_tools(hidden),
                                    11.0,
                                    theme::TEXT_MUTED,
                                ))
                                .wrap()
                                .selectable(false),
                            );
                        }
                        for tool in tools.iter().skip(hidden) {
                            ui.add_space(6.0);
                            tool_chip_ui(ui, tool);
                        }
                        if tools.iter().any(|t| t.is_running()) {
                            ui.ctx().request_repaint_after(Duration::from_millis(90));
                        }
                    }
                    let combined = texts.join("\n\n");
                    if !combined.trim().is_empty() {
                        ui.add_space(4.0);
                        let (clicked, rect) = copy_button(ui);
                        copy_rect = Some(rect);
                        if clicked {
                            result = Some(true);
                        }
                    }
                });
            });
        if result.is_none() {
            // A hosszú nyomás területe ne fedje a Másolás gombot, különben a
            // buborék „elnyelné” a gomb kattintását (a később regisztrált
            // widget számít felül).
            let mut hit_rect = out.response.rect;
            if let Some(cr) = copy_rect {
                hit_rect.max.y = (cr.min.y - 4.0).max(hit_rect.min.y);
            }
            if hit_rect.is_positive()
                && ui
                    .interact(hit_rect, out.response.id.with("long_press"), Sense::click())
                    .long_touched()
            {
                result = Some(false);
            }
        }
    });
    ui.add_space(10.0);
    result
}

fn notice_row_ui(ui: &mut Ui, text: &str, is_error: bool) {
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.add_space(24.0);
        ui.vertical(|ui| {
            let w = (ui.available_width() - 24.0).max(60.0);
            ui.set_width(w);
            ui.vertical_centered(|ui| {
                let color = if is_error {
                    theme::ERROR
                } else {
                    theme::TEXT_MUTED
                };
                ui.add(
                    egui::Label::new(theme::body(text.to_owned(), 12.0, color))
                        .wrap()
                        .selectable(false),
                );
            });
        });
    });
    ui.add_space(12.0);
}

fn typing_row_ui(ui: &mut Ui, time: f64) {
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
        {
            let p = ui.painter();
            p.circle_filled(rect.center(), 13.0, theme::ACCENT_DIM);
            theme::center_text(p, rect.center(), "F", 13.0, theme::ACCENT);
        }
        let _ = egui::Frame::new()
            .fill(theme::SURFACE_HIGH)
            .corner_radius(CornerRadius {
                nw: 4,
                ne: 18,
                sw: 18,
                se: 18,
            })
            .inner_margin(Margin {
                left: 14,
                right: 16,
                top: 10,
                bottom: 10,
            })
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.add(
                        egui::Label::new(theme::body(s::THINKING_BUBBLE, 13.5, theme::TEXT_SECONDARY))
                            .selectable(false),
                    );
                    ui.add_space(8.0);
                    let step = ((time * 1000.0 / 420.0) as i64).rem_euclid(4);
                    let (r, _) = ui.allocate_exact_size(Vec2::new(24.0, 16.0), Sense::hover());
                    let p = ui.painter();
                    for k in 0..3i64 {
                        let lit = k < step;
                        let cx = r.left() + 4.0 + k as f32 * 8.0;
                        p.circle_filled(
                            Pos2::new(cx, r.center().y),
                            2.4,
                            if lit {
                                theme::ACCENT
                            } else {
                                theme::a(theme::ACCENT, 0.35)
                            },
                        );
                    }
                });
            });
        ui.ctx().request_repaint_after(Duration::from_millis(140));
    });
    ui.add_space(10.0);
}

fn tool_chip_ui(ui: &mut Ui, tool: &ToolRow) {
    let err = tool.is_error();
    let running = tool.is_running();
    let fg = if err {
        theme::ERROR
    } else {
        theme::TEXT_SECONDARY
    };
    let text = if tool.detail.trim().is_empty() {
        tool.name.clone()
    } else {
        format!("{} · {}", tool.name, tool.detail)
    };
    let _ = egui::Frame::new()
        .fill(theme::SURFACE)
        .stroke(Stroke::new(1.0, theme::STROKE))
        .corner_radius(theme::cr(19))
        .inner_margin(Margin {
            left: 10,
            right: 10,
            top: 4,
            bottom: 4,
        })
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (r, _) = ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
                let p = ui.painter();
                if err {
                    theme::paint_icon(p, r.center(), 13.0, Icon::Warn, theme::ERROR);
                } else if running {
                    let phase = (ui.input(|i| i.time) * 1.6).fract() as f32;
                    theme::paint_spinner(p, r.center(), 5.0, theme::ACCENT, phase);
                } else {
                    theme::paint_icon(p, r.center(), 13.0, Icon::Check, theme::OK);
                }
                ui.add(
                    egui::Label::new(theme::body(text, 11.5, fg))
                        .wrap()
                        .selectable(false),
                );
            });
        });
}

/// A „Másolás” gomb: visszaadja, hogy rákattintottak-e (vagy hosszan
/// megnyomták), és a gomb területét.
fn copy_button(ui: &mut Ui) -> (bool, Rect) {
    let font = FontId::proportional(11.5);
    let g = ui
        .painter()
        .layout_no_wrap(s::COPY_MESSAGE.to_owned(), font, theme::TEXT_MUTED);
    let w = g.size().x + 30.0;
    let h = 26.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let color = if resp.is_pointer_button_down_on() {
            theme::TEXT_SECONDARY
        } else {
            theme::TEXT_MUTED
        };
        theme::paint_icon(
            p,
            Pos2::new(rect.left() + 9.0, rect.center().y),
            13.0,
            Icon::Copy,
            color,
        );
        p.galley(
            Pos2::new(
                rect.left() + 21.0,
                rect.center().y - g.size().y / 2.0,
            ),
            g,
            color,
        );
    }
    (resp.clicked() || resp.long_touched(), rect)
}

fn markdown_ui(ui: &mut Ui, source: &str) {
    let sections = markdown::parse(source);
    for (i, sec) in sections.iter().enumerate() {
        if i > 0 {
            let gap = if sec.code || sections[i - 1].code {
                8.0
            } else {
                4.0
            };
            ui.add_space(gap);
        }
        if sec.code {
            let _ = egui::Frame::new()
                .fill(theme::CODE_BG)
                .stroke(Stroke::new(1.0, theme::STROKE))
                .corner_radius(theme::cr(10))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    let w = ui.available_width().max(40.0);
                    ui.set_width(w);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(sec.text.clone())
                                .font(FontId::monospace(12.5))
                                .color(theme::TEXT_PRIMARY),
                        )
                        .wrap()
                        .selectable(false),
                    );
                });
        } else {
            let wrap_w = ui.available_width().max(40.0);
            let mut job = LayoutJob::default();
            job.wrap.max_width = wrap_w;
            for span in &sec.spans {
                match span {
                    Inline::Text(t) => {
                        job.append(t, 0.0, prop_format(theme::FONT_BODY, theme::TEXT_PRIMARY));
                    }
                    Inline::Bold(t) => {
                        job.append(t, 0.0, prop_format(theme::FONT_BODY, Color32::WHITE));
                    }
                    Inline::Code(t) => {
                        let mut fmt = mono_format(13.5, Color32::from_rgb(0xD8, 0xCF, 0xFF));
                        fmt.background = theme::CODE_BG;
                        fmt.background_margin = Margin {
                            left: 2,
                            right: 2,
                            top: 1,
                            bottom: 1,
                        };
                        fmt.background_corner_radius = theme::cr(4);
                        job.append(t, 0.0, fmt);
                    }
                }
            }
            if !job.text.is_empty() {
                ui.add(
                    egui::Label::new(job)
                        .wrap_mode(TextWrapMode::Wrap)
                        .selectable(false),
                );
            }
        }
    }
}
