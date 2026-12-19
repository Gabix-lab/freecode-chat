//! Kérdés- és engedélypanel a chat alján.

use eframe::egui::{self, Align, Layout, Margin, Sense, Stroke, StrokeKind, Ui, Vec2};
use freecode_core::choice::{self, ChoiceField, ChoiceForm, PendingPermission};
use serde_json::Value;

use crate::chat::{BusyKind, ChatState, Panel};
use crate::ime::{code_box, ime_field, FieldId, FieldOpts};
use crate::strings as s;
use crate::theme::{self, Btn, Icon};
use crate::{platform, App};

enum PanelAction {
    None,
    Submit,
    Cancel,
    Reply(&'static str),
}

impl ChatState {
    pub fn panel_ui(&mut self, app: &mut App, ui: &mut Ui) {
        let Some(panel) = self.panel.clone() else {
            return;
        };
        let mut action = PanelAction::None;
        let _ = egui::Frame::new()
            .fill(theme::SURFACE)
            .stroke(Stroke::new(1.0, theme::ACCENT_DIM))
            .corner_radius(theme::cr(18))
            .inner_margin(Margin {
                left: 14,
                right: 14,
                top: 12,
                bottom: 10,
            })
            .show(ui, |ui| {
                ui.set_width(ui.available_width().max(60.0));
                match &panel {
                    Panel::Form(form) => self.form_panel_inner(app, ui, form, &mut action),
                    Panel::Permission(req) => self.perm_panel_inner(ui, req, &mut action),
                }
            });
        match action {
            PanelAction::None => {}
            PanelAction::Submit => self.submit_form(app),
            PanelAction::Cancel => self.cancel_form(app),
            PanelAction::Reply(decision) => self.reply_permission(app, decision),
        }
    }

    fn panel_header_ui(&self, ui: &mut Ui, badge: &str) {
        ui.horizontal(|ui| {
            ui.add(
                egui::Label::new(theme::bold(badge, 11.0, theme::ACCENT)).selectable(false),
            );
            if !self.note.is_empty() {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add(
                        egui::Label::new(theme::body(self.note.clone(), 11.0, theme::ERROR))
                            .wrap()
                            .selectable(false),
                    );
                });
            }
        });
    }

    fn form_panel_inner(
        &mut self,
        app: &mut App,
        ui: &mut Ui,
        form: &ChoiceForm,
        action: &mut PanelAction,
    ) {
        self.panel_header_ui(ui, s::PANEL_FORM_BADGE);
        ui.add_space(4.0);
        let title = if form.title.trim().is_empty() {
            s::PANEL_DEFAULT_TITLE.to_string()
        } else {
            form.title.clone()
        };
        ui.add(egui::Label::new(theme::bold(title, 16.0, theme::TEXT_PRIMARY)).wrap().selectable(false));

        let max_h = (ui.ctx().content_rect().height() / 3.0).clamp(150.0, 300.0);
        let visible = choice::visible_fields(form, &self.answers);
        let mut scroll = egui::ScrollArea::vertical()
            .id_salt("panel_scroll")
            .max_height(max_h)
            .auto_shrink([false, true])
            .content_margin(Margin {
                left: 0,
                right: 4,
                top: 0,
                bottom: 0,
            });
        if self.panel_scroll_to_top {
            scroll = scroll.vertical_scroll_offset(0.0);
            self.panel_scroll_to_top = false;
        }
        let out = scroll.show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for field in &form.fields {
                if field.hidden || !visible.contains(&field.key) {
                    continue;
                }
                self.form_field_ui(app, ui, field);
            }
            ui.add_space(2.0);
        });
        let content_h = out.content_size.y;
        let viewport_h = out.inner_rect.height();
        let off = out.state.clamped_offset().y;
        let remaining = content_h - viewport_h - off;
        if viewport_h > 0.0 && remaining > viewport_h / 4.0 {
            ui.vertical_centered(|ui| {
                ui.add(
                    egui::Label::new(theme::body(s::PANEL_SCROLL_MORE, 11.0, theme::TEXT_MUTED))
                        .selectable(false),
                );
            });
        }

        ui.add_space(10.0);
        let busy = self.busy;
        let enabled = busy.is_none();
        let submit_text = if busy == Some(BusyKind::Send) {
            s::PANEL_BUSY_SEND
        } else {
            s::PANEL_SUBMIT
        };
        let cancel_text = if busy == Some(BusyKind::Cancel) {
            s::PANEL_BUSY_CANCEL
        } else {
            s::CANCEL
        };
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if theme::btn(
                ui,
                submit_text,
                Btn::accent(40.0).font(14.0).enabled(enabled),
            )
            .clicked()
            {
                *action = PanelAction::Submit;
            }
            let cancel = Btn {
                height: 36.0,
                font_size: 13.0,
                ..Btn::pill(theme::SURFACE_HIGH, theme::TEXT_SECONDARY)
            }
            .enabled(enabled);
            if theme::btn(ui, cancel_text, cancel).clicked() {
                *action = PanelAction::Cancel;
            }
        });
    }

    fn form_field_ui(&mut self, app: &mut App, ui: &mut Ui, field: &ChoiceField) {
        let key = field.key.clone();
        ui.add_space(10.0);
        let title = if field.title.trim().is_empty() {
            key.as_str()
        } else {
            field.title.as_str()
        };
        let label_text = if field.required {
            format!("{title} *")
        } else {
            title.to_string()
        };
        let label_color = if self.field_errors.contains_key(&key) {
            theme::ERROR
        } else {
            theme::TEXT_PRIMARY
        };
        ui.add(
            egui::Label::new(theme::bold(label_text, 13.5, label_color))
                .wrap()
                .selectable(false),
        );
        if !field.description.trim().is_empty() {
            ui.add_space(2.0);
            ui.add(
                egui::Label::new(theme::body(
                    field.description.clone(),
                    11.5,
                    theme::TEXT_MUTED,
                ))
                .wrap()
                .selectable(false),
            );
        }
        ui.add_space(6.0);

        let mut changed = false;
        match field.field_type.as_str() {
            "boolean" => {
                let cur = self.answers.get(&key).cloned().unwrap_or(Value::Null);
                let selected = match &cur {
                    Value::Bool(b) => Some(*b),
                    Value::String(t) if t.eq_ignore_ascii_case("true") => Some(true),
                    Value::String(t) if t.eq_ignore_ascii_case("false") => Some(false),
                    _ => None,
                };
                for (val, text) in [(true, s::PANEL_YES), (false, s::PANEL_NO)] {
                    if option_row(ui, text, "", selected == Some(val), true) {
                        self.answers.insert(key.clone(), Value::Bool(val));
                        changed = true;
                    }
                }
            }
            "multiselect" => {
                let mut selected: Vec<String> = match self.answers.get(&key) {
                    Some(Value::Array(a)) => a
                        .iter()
                        .filter_map(|v| v.as_str().map(|x| x.to_string()))
                        .collect(),
                    _ => Vec::new(),
                };
                for opt in &field.options {
                    let on = selected.iter().any(|v| v == &opt.value);
                    if option_row(ui, &opt.label, &opt.description, on, false) {
                        if on {
                            selected.retain(|v| v != &opt.value);
                        } else {
                            selected.push(opt.value.clone());
                        }
                        self.answers.insert(
                            key.clone(),
                            Value::Array(
                                selected.iter().cloned().map(Value::String).collect(),
                            ),
                        );
                        changed = true;
                    }
                }
                if field.custom {
                    ui.add_space(5.0);
                    let id = FieldId::FormText {
                        key: key.clone(),
                        custom: true,
                    };
                    let opts = FieldOpts::small(s::PANEL_OTHER_MULTI).size(13.0);
                    let text = self.custom_multi.entry(key.clone()).or_default();
                    let prev = text.clone();
                    let _ = ime_field(ui, &mut app.ime, &id, text, &opts);
                    if *text != prev {
                        let tokens: Vec<String> = text
                            .split(|c| c == ',' || c == ';')
                            .map(|t| t.trim().to_string())
                            .filter(|t| !t.is_empty())
                            .collect();
                        let mut base: Vec<String> = selected
                            .iter()
                            .filter(|v| field.options.iter().any(|o| &o.value == *v))
                            .cloned()
                            .collect();
                        for t in tokens {
                            if !base.contains(&t) {
                                base.push(t);
                            }
                        }
                        self.answers.insert(
                            key.clone(),
                            Value::Array(base.into_iter().map(Value::String).collect()),
                        );
                        changed = true;
                    }
                }
            }
            "number" | "integer" => {
                let id = FieldId::FormText {
                    key: key.clone(),
                    custom: false,
                };
                let range = match (field.min_value, field.max_value) {
                    (Some(a), Some(b)) => format!(
                        " ({}–{})",
                        choice::format_number(a),
                        choice::format_number(b)
                    ),
                    (Some(a), None) => format!(" (min {})", choice::format_number(a)),
                    (None, Some(b)) => format!(" (max {})", choice::format_number(b)),
                    _ => String::new(),
                };
                let hint = if field.placeholder.trim().is_empty() {
                    format!("{}{}", s::PANEL_NUMBER, range)
                } else {
                    field.placeholder.clone()
                };
                let opts = FieldOpts::small(&hint).size(13.5);
                let text = self.custom_single.entry(key.clone()).or_default();
                let prev = text.clone();
                let _ = ime_field(ui, &mut app.ime, &id, text, &opts);
                if *text != prev {
                    let t = text.trim().to_string();
                    self.answers.insert(key.clone(), Value::String(t));
                    changed = true;
                }
            }
            "external" => {
                let b = Btn {
                    height: 36.0,
                    font_size: 12.5,
                    ..Btn::pill(theme::SURFACE_HIGH, theme::ACCENT)
                };
                if theme::btn(ui, s::PANEL_OPEN, b).clicked() && !field.url.trim().is_empty() {
                    platform::open_url(&field.url);
                }
            }
            _ => {
                if !field.options.is_empty() {
                    let cur = self
                        .answers
                        .get(&key)
                        .and_then(|v| v.as_str().map(|x| x.to_string()))
                        .unwrap_or_default();
                    let custom_id = FieldId::FormText {
                        key: key.clone(),
                        custom: true,
                    };
                    for opt in &field.options {
                        let on = cur == opt.value;
                        if option_row(ui, &opt.label, &opt.description, on, true) {
                            self.answers
                                .insert(key.clone(), Value::String(opt.value.clone()));
                            self.custom_single.insert(key.clone(), String::new());
                            app.ime.set_active_text(&custom_id, "");
                            changed = true;
                        }
                    }
                    if field.custom {
                        ui.add_space(5.0);
                        let opts = FieldOpts::small(s::PANEL_OTHER_SINGLE).size(13.0);
                        let text = self.custom_single.entry(key.clone()).or_default();
                        let prev = text.clone();
                        let _ = ime_field(ui, &mut app.ime, &custom_id, text, &opts);
                        if *text != prev {
                            let t = text.trim().to_string();
                            self.answers.insert(
                                key.clone(),
                                if t.is_empty() {
                                    Value::Null
                                } else {
                                    Value::String(t)
                                },
                            );
                            changed = true;
                        }
                    }
                } else {
                    let id = FieldId::FormText {
                        key: key.clone(),
                        custom: false,
                    };
                    let hint = if !field.placeholder.trim().is_empty() {
                        field.placeholder.clone()
                    } else if !field.title.trim().is_empty() {
                        field.title.clone()
                    } else {
                        s::PANEL_ANSWER.to_string()
                    };
                    let opts = FieldOpts::single(&hint).size(13.5);
                    let text = self.custom_single.entry(key.clone()).or_default();
                    let prev = text.clone();
                    let _ = ime_field(ui, &mut app.ime, &id, text, &opts);
                    if *text != prev {
                        let t = text.trim().to_string();
                        self.answers.insert(key.clone(), Value::String(t));
                        changed = true;
                    }
                }
            }
        }
        if changed {
            self.field_errors.remove(&key);
            self.note.clear();
        }
        if let Some(msg) = self.field_errors.get(&key).cloned() {
            ui.add_space(4.0);
            ui.add(
                egui::Label::new(theme::body(msg, 11.0, theme::ERROR))
                    .wrap()
                    .selectable(false),
            );
        }
    }

    fn perm_panel_inner(
        &mut self,
        ui: &mut Ui,
        req: &PendingPermission,
        action: &mut PanelAction,
    ) {
        self.panel_header_ui(ui, s::PANEL_PERMISSION_BADGE);
        ui.add_space(4.0);
        ui.add(
            egui::Label::new(theme::bold(
                choice::permission_title(req),
                16.0,
                theme::TEXT_PRIMARY,
            ))
            .wrap()
            .selectable(false),
        );
        ui.add_space(2.0);
        let sub = if req.message.trim().is_empty() {
            s::PANEL_PERMISSION_SUBTITLE.to_string()
        } else {
            req.message.clone()
        };
        ui.add(
            egui::Label::new(theme::body(sub, 12.5, theme::TEXT_SECONDARY))
                .wrap()
                .selectable(false),
        );
        if !req.resources.is_empty() {
            ui.add_space(10.0);
            let text = req
                .resources
                .iter()
                .map(|r| format!("• {r}"))
                .collect::<Vec<_>>()
                .join("\n");
            code_box(ui, &text, 6);
        }
        ui.add_space(10.0);
        let busy = self.busy;
        let enabled = busy.is_none();
        let once_text = if busy == Some(BusyKind::Send) {
            s::PANEL_BUSY_SEND
        } else {
            s::PANEL_ONCE
        };
        let reject_text = if busy == Some(BusyKind::Reject) {
            s::PANEL_BUSY_REJECT
        } else {
            s::PANEL_REJECT
        };
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if theme::btn(ui, once_text, Btn::accent(40.0).font(14.0).enabled(enabled)).clicked() {
                *action = PanelAction::Reply("once");
            }
            if !req.save.is_empty() {
                let always = Btn {
                    height: 36.0,
                    font_size: 13.0,
                    ..Btn::pill(theme::SURFACE_HIGH, theme::TEXT_PRIMARY)
                }
                .enabled(enabled);
                if theme::btn(ui, s::PANEL_ALWAYS, always).clicked() {
                    *action = PanelAction::Reply("always");
                }
            }
            let reject = Btn {
                height: 36.0,
                font_size: 13.0,
                ..Btn::pill(theme::SURFACE_HIGH, theme::ERROR)
            }
            .enabled(enabled);
            if theme::btn(ui, reject_text, reject).clicked() {
                *action = PanelAction::Reply("reject");
            }
        });
    }
}

fn option_row(ui: &mut Ui, label: &str, description: &str, selected: bool, radio: bool) -> bool {
    ui.add_space(5.0);
    let fill = if selected {
        theme::ACCENT_DIM
    } else {
        theme::SURFACE_HIGH
    };
    let stroke = if selected {
        Stroke::new(1.5, theme::ACCENT)
    } else {
        Stroke::new(1.0, theme::STROKE)
    };
    let fg = if selected {
        theme::ACCENT
    } else {
        theme::TEXT_PRIMARY
    };
    let out = egui::Frame::new()
        .fill(fill)
        .stroke(stroke)
        .corner_radius(theme::cr(12))
        .inner_margin(Margin {
            left: 13,
            right: 13,
            top: 11,
            bottom: 11,
        })
        .show(ui, |ui| {
            let w = ui.available_width().max(40.0);
            ui.set_width(w);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                let p = ui.painter();
                if radio {
                    p.circle_stroke(
                        r.center(),
                        7.0,
                        Stroke::new(
                            1.5,
                            if selected {
                                theme::ACCENT
                            } else {
                                theme::TEXT_MUTED
                            },
                        ),
                    );
                    if selected {
                        p.circle_filled(r.center(), 3.6, theme::ACCENT);
                    }
                } else {
                    p.rect_filled(
                        r,
                        theme::cr(4),
                        if selected {
                            theme::ACCENT
                        } else {
                            theme::SURFACE
                        },
                    );
                    p.rect_stroke(
                        r,
                        theme::cr(4),
                        Stroke::new(
                            1.0,
                            if selected {
                                theme::ACCENT
                            } else {
                                theme::STROKE
                            },
                        ),
                        StrokeKind::Inside,
                    );
                    if selected {
                        theme::paint_icon(p, r.center(), 12.0, Icon::Check, theme::BG);
                    }
                }
                ui.vertical(|ui| {
                    ui.add(
                        egui::Label::new(theme::body(label.to_owned(), 13.5, fg))
                            .wrap()
                            .selectable(false),
                    );
                    if !description.trim().is_empty() {
                        ui.add(
                            egui::Label::new(theme::body(
                                description.to_owned(),
                                11.5,
                                theme::TEXT_MUTED,
                            ))
                            .wrap()
                            .selectable(false),
                        );
                    }
                });
            });
        });
    out.response.interact(Sense::click()).clicked()
}
