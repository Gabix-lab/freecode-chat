//! Párosítás képernyő: üdvözlés, cím és kód, siker.

use std::time::{Duration, Instant};

use eframe::egui::{self, Stroke, Ui, Vec2};
use freecode_core::api as core_api;

use crate::bg::{self, Ev};
use crate::ime::{ime_field, FieldId, FieldOpts};
use crate::platform;
use crate::strings as s;
use crate::theme::{self, Btn, Icon};
use crate::{App, Screen};

#[derive(Clone, PartialEq, Eq)]
pub enum PairFlow {
    Idle,
    Pairing { host: String },
    Resolving { host: String },
    Success,
}

pub struct PairingState {
    pub show_welcome: bool,
    pub host: String,
    pub code: String,
    pub host_error: String,
    pub code_error: String,
    pub error: String,
    pub help_open: bool,
    pub busy: bool,
    pub flow: PairFlow,
    pub success_at: Option<Instant>,
    pub auto_run: bool,
}

impl PairingState {
    pub fn new(prefs: &freecode_core::prefs::Prefs) -> Self {
        Self {
            show_welcome: !prefs.is_paired(),
            host: prefs.prefill_host(),
            code: String::new(),
            host_error: String::new(),
            code_error: String::new(),
            error: String::new(),
            help_open: false,
            busy: false,
            flow: PairFlow::Idle,
            success_at: None,
            auto_run: prefs.auto_run_commands,
        }
    }

    pub fn success(&self) -> bool {
        self.flow == PairFlow::Success
    }
}

impl App {
    pub fn enter_pairing(&mut self) {
        crate::testinput::note("enter_pairing");
        self.list_stream.stop();
        self.chat_stream.stop();
        self.ime.blur();
        self.screen = Screen::Pairing;
        self.pair = PairingState::new(&self.prefs);
    }

    pub fn open_pairing_after_unauthorized(&mut self) {
        self.prefs.clear_pairing();
        platform::save_prefs(&self.prefs);
        self.cache.clear();
        self.cache.clear_memory();
        freecode_core::cache::clear_list(&self.cache_dir);
        self.chat_epoch = self.chat_epoch.wrapping_add(1);
        self.chat = crate::chat::ChatState::default();
        self.sess = crate::sessions::SessionsState::new(&self.prefs);
        self.clear_list_shown();
        self.enter_pairing();
    }

    pub fn pair_go_sessions(&mut self) {
        if self.pair.flow == PairFlow::Success {
            self.pair.flow = PairFlow::Idle;
            self.pair.success_at = None;
            self.enter_sessions();
        }
    }

    fn pair_paste_host(&mut self) {
        let clip = platform::clipboard_get();
        if clip.trim().is_empty() {
            self.pair.error = s::PASTE_EMPTY.to_string();
            return;
        }
        let host = freecode_core::prefs::extract_host(&clip);
        if host.trim().is_empty() {
            self.pair.error = s::PASTE_NO_HOST.to_string();
            return;
        }
        let code = freecode_core::prefs::extract_code(&clip);
        self.pair.host = host.clone();
        self.ime.set_active_text(&FieldId::Host, &host);
        if !code.trim().is_empty() {
            self.pair.code = code.clone();
            self.ime.set_active_text(&FieldId::Code, &code);
        }
        self.pair.error.clear();
        self.pair.host_error.clear();
        self.pair.code_error.clear();
    }

    fn pair_paste_code(&mut self) {
        let clip = platform::clipboard_get();
        if clip.trim().is_empty() {
            self.pair.error = s::PASTE_EMPTY.to_string();
            return;
        }
        let code = freecode_core::prefs::extract_code(&clip);
        if code.trim().is_empty() {
            self.pair.error = s::PASTE_NO_CODE.to_string();
            return;
        }
        if self.pair.host.trim().is_empty() {
            let host = freecode_core::prefs::extract_host(&clip);
            if !host.trim().is_empty() {
                self.pair.host = host.clone();
                self.ime.set_active_text(&FieldId::Host, &host);
            }
        }
        self.pair.code = code.clone();
        self.ime.set_active_text(&FieldId::Code, &code);
        self.pair.error.clear();
        self.pair.host_error.clear();
        self.pair.code_error.clear();
    }

    fn pair_connect(&mut self) {
        if self.pair.busy {
            return;
        }
        self.pair.host_error.clear();
        self.pair.code_error.clear();
        self.pair.error.clear();
        let raw_host = self.pair.host.trim().to_string();
        if raw_host.is_empty() {
            self.pair.host_error = s::ERR_HOST_MISSING.to_string();
            return;
        }
        let host = core_api::normalize_host(&raw_host);
        let code = self.pair.code.trim().to_string();
        self.ime.blur();
        self.prefs.last_host = host.clone();
        platform::save_prefs(&self.prefs);
        if code.is_empty() {
            if self.prefs.is_paired() {
                self.pair.busy = true;
                self.pair.flow = PairFlow::Resolving { host: host.clone() };
                let token = self.prefs.token.clone();
                bg::spawn_resolve(host, token);
            } else {
                self.pair.code_error = s::ERR_CODE_MISSING.to_string();
            }
            return;
        }
        self.pair.busy = true;
        self.pair.flow = PairFlow::Pairing { host: host.clone() };
        bg::spawn_pair(host, code);
    }

    fn pair_disconnect(&mut self) {
        self.prefs.clear_pairing();
        platform::save_prefs(&self.prefs);
        self.cache.clear();
        self.cache.clear_memory();
        freecode_core::cache::clear_list(&self.cache_dir);
        self.sess = crate::sessions::SessionsState::new(&self.prefs);
        self.clear_list_shown();
        self.chat_epoch = self.chat_epoch.wrapping_add(1);
        self.chat = crate::chat::ChatState::default();
        self.pair = PairingState::new(&self.prefs);
        self.pair.show_welcome = false;
        self.toast(s::DISCONNECT);
    }

    pub fn handle_pairing_event(&mut self, ev: Ev) {
        match ev {
            Ev::Pair(result) => {
                let host = match &self.pair.flow {
                    PairFlow::Pairing { host } => host.clone(),
                    _ => String::new(),
                };
                self.pair.busy = false;
                match result {
                    Ok(token) => {
                        self.prefs.save_pairing(&host, &token);
                        platform::save_prefs(&self.prefs);
                        self.pair.code.clear();
                        self.pair.code_error.clear();
                        self.pair.host_error.clear();
                        self.pair.error.clear();
                        self.pair.flow = PairFlow::Success;
                        self.pair.success_at = Some(Instant::now());
                        self.pair.code.clear();
                    }
                    Err(e) => {
                        self.pair.flow = PairFlow::Idle;
                        self.pair.error = pairing_error(&e);
                    }
                }
            }
            Ev::Resolve(result) => {
                self.pair.busy = false;
                match result {
                    Ok(base) => {
                        let host = core_api::normalize_host(&base);
                        let token = self.prefs.token.clone();
                        self.prefs.save_pairing(&host, &token);
                        platform::save_prefs(&self.prefs);
                        self.pair.host_error.clear();
                        self.pair.code_error.clear();
                        self.pair.error.clear();
                        self.pair.flow = PairFlow::Success;
                        self.pair.success_at = Some(Instant::now());
                    }
                    Err(e) => {
                        self.pair.flow = PairFlow::Idle;
                        self.pair.error = pairing_error(&e);
                    }
                }
            }
            _ => {}
        }
    }

    pub fn pairing_ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::BG))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("pairing_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let margin = 24.0;
                        let avail = (ui.available_width() - margin * 2.0).max(100.0);
                        ui.add_space(14.0);
                        ui.horizontal(|ui| {
                            ui.add_space(margin);
                            ui.vertical(|ui| {
                                ui.set_width(avail);
                                if self.pair.success() {
                                    self.pair_success_ui(ui);
                                } else if self.pair.show_welcome {
                                    self.pair_welcome_ui(ui);
                                } else {
                                    self.pair_form_ui(ui);
                                }
                            });
                        });
                        ui.add_space(24.0);
                    });
            });
        if self.pair.busy {
            ctx.request_repaint_after(Duration::from_millis(80));
        }
    }

    fn pair_welcome_ui(&mut self, ui: &mut Ui) {
        // Címer: akcentus négyzet a nevével.
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(64.0), egui::Sense::hover());
        ui.painter().rect_filled(rect, theme::cr(18), theme::ACCENT_DIM);
        theme::center_text(ui.painter(), rect.center(), "F", 34.0, theme::ACCENT);
        ui.add_space(16.0);
        theme::label(ui, s::WELCOME_TITLE, 26.0, theme::TEXT_PRIMARY);
        ui.add_space(2.0);
        ui.add(egui::Label::new(theme::body(s::WELCOME_BODY, 15.0, theme::TEXT_SECONDARY)).wrap());
        ui.add_space(14.0);
        let steps = [
            (s::STEP1_TITLE, s::STEP1_BODY),
            (s::STEP2_TITLE, s::STEP2_BODY),
            (s::STEP3_TITLE, s::STEP3_BODY),
        ];
        for (i, (title, body)) in steps.iter().enumerate() {
            theme::card(ui, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(28.0), egui::Sense::hover());
                    ui.painter().circle_filled(r.center(), 14.0, theme::ACCENT_DIM);
                    theme::center_text(ui.painter(), r.center(), &(i + 1).to_string(), 14.0, theme::ACCENT);
                    ui.add_space(2.0);
                    ui.vertical(|ui| {
                        ui.add(egui::Label::new(theme::bold(*title, 15.0, theme::TEXT_PRIMARY)).wrap());
                        ui.add_space(2.0);
                        ui.add(egui::Label::new(theme::body(*body, 13.5, theme::TEXT_SECONDARY)).wrap());
                    });
                });
            });
            ui.add_space(8.0);
        }
        ui.add_space(6.0);
        if theme::btn(ui, s::WELCOME_START, Btn::accent(50.0).full()).clicked() {
            self.pair.show_welcome = false;
            self.ime.focus(FieldId::Host, &self.pair.host.clone(), false);
        }
        ui.add_space(10.0);
        ui.add(egui::Label::new(theme::body(s::WELCOME_NOTE, theme::FONT_TINY, theme::TEXT_MUTED)).wrap());
    }

    fn pair_form_ui(&mut self, ui: &mut Ui) {
        let paired = self.prefs.is_paired();
        let busy = self.pair.busy;
        theme::label(ui, s::FORM_TITLE, 24.0, theme::TEXT_PRIMARY);
        ui.add_space(2.0);
        ui.add(egui::Label::new(theme::body(s::FORM_BODY, 14.0, theme::TEXT_SECONDARY)).wrap());
        ui.add_space(10.0);

        // Cím mező.
        theme::label(ui, s::FIELD_HOST, 13.5, theme::TEXT_PRIMARY);
        let _ = ime_field(
            ui,
            &mut self.ime,
            &FieldId::Host,
            &mut self.pair.host,
            &FieldOpts::single(s::HINT_HOST),
        );
        if !self.pair.host_error.is_empty() {
            theme::label(ui, &self.pair.host_error, theme::FONT_SMALL, theme::ERROR);
        }
        ui.add_space(6.0);
        theme::label(ui, s::FIELD_CODE, 13.5, theme::TEXT_PRIMARY);
        let _ = ime_field(
            ui,
            &mut self.ime,
            &FieldId::Code,
            &mut self.pair.code,
            &FieldOpts::single(s::HINT_CODE),
        );
        if !self.pair.code_error.is_empty() {
            theme::label(ui, &self.pair.code_error, theme::FONT_SMALL, theme::ERROR);
        }
        ui.add_space(6.0);
        let paste_host = theme::btn(
            ui,
            s::PASTE_HOST,
            Btn::outline(44.0).full().font(14.0).enabled(!busy),
        );
        if paste_host.clicked() && !busy {
            self.pair_paste_host();
        }
        let paste_code = theme::btn(
            ui,
            s::PASTE_CODE,
            Btn::outline(44.0).full().font(14.0).enabled(!busy),
        );
        if paste_code.clicked() && !busy {
            self.pair_paste_code();
        }
        ui.add_space(6.0);

        // Auto-run kapcsoló.
        let avail = ui.available_width();
        ui.horizontal(|ui| {
            let toggle_w = 48.0;
            let label_w = (avail - toggle_w - 12.0).max(60.0);
            ui.allocate_ui_with_layout(
                Vec2::new(label_w, 26.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.add(egui::Label::new(theme::body(s::AUTO_RUN_SHORT, 14.0, theme::TEXT_PRIMARY)).wrap());
                },
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let resp = theme::toggle(ui, self.pair.auto_run);
                if resp.clicked() && !busy {
                    self.pair.auto_run = !self.pair.auto_run;
                    self.prefs.auto_run_commands = self.pair.auto_run;
                    platform::save_prefs(&self.prefs);
                    crate::testinput::note(format!("toggle_auto_run={}", self.pair.auto_run));
                }
            });
        });
        ui.add(egui::Label::new(theme::body(s::AUTO_RUN_SHORT_NOTE, theme::FONT_TINY, theme::TEXT_MUTED)).wrap());
        ui.add_space(6.0);

        if !self.pair.error.is_empty() {
            egui::Frame::new()
                .fill(theme::a(theme::ERROR, 0.12))
                .stroke(Stroke::new(1.0, theme::a(theme::ERROR, 0.5)))
                .corner_radius(theme::cr(12))
                .inner_margin(egui::Margin::same(12))
                .show(ui, |ui| {
                    ui.add(egui::Label::new(theme::body(&self.pair.error, 13.5, theme::ERROR)).wrap());
                });
            ui.add_space(4.0);
        }

        let connect_label = if busy { s::CONNECTING } else { s::CONNECT };
        if theme::btn(ui, connect_label, Btn::accent(50.0).full().enabled(!busy)).clicked() && !busy {
            self.pair_connect();
        }
        if busy {
            ui.horizontal(|ui| {
                ui.add_space(4.0);
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), egui::Sense::hover());
                let phase = ctx_time(ui) * 1.4;
                theme::paint_spinner(ui.painter(), rect.center(), 7.0, theme::ACCENT, phase);
                theme::label(ui, s::CONNECTING, theme::FONT_SMALL, theme::TEXT_SECONDARY);
            });
        }
        ui.add_space(8.0);

        let help_label = if self.pair.help_open { s::HELP_HIDE } else { s::HELP_SHOW };
        if theme::btn(ui, help_label, Btn::outline(44.0).full().font(14.0).enabled(!busy)).clicked() {
            self.pair.help_open = !self.pair.help_open;
        }
        if self.pair.help_open {
            ui.add_space(4.0);
            egui::Frame::new()
                .fill(theme::SURFACE)
                .stroke(Stroke::new(1.0, theme::STROKE))
                .corner_radius(theme::cr(14))
                .inner_margin(egui::Margin::same(14))
                .show(ui, |ui| {
                    ui.add(egui::Label::new(theme::body(s::HELP_BODY, 13.0, theme::TEXT_SECONDARY)).wrap());
                });
        }
        if paired {
            ui.add_space(10.0);
            let mut b = Btn::outline(46.0).full().font(14.0).enabled(!busy);
            b.text_color = theme::ERROR;
            if theme::btn(ui, s::DISCONNECT, b).clicked() && !busy {
                self.pair_disconnect();
            }
        }
    }

    fn pair_success_ui(&mut self, ui: &mut Ui) {
        ui.add_space(40.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 96.0), egui::Sense::hover());
        let c = egui::pos2(rect.center().x, rect.center().y);
        ui.painter().circle_filled(c, 44.0, theme::a(theme::ACCENT, 0.18));
        ui.painter().circle_stroke(c, 44.0, Stroke::new(2.0, theme::ACCENT));
        theme::paint_icon(ui.painter(), c, 40.0, Icon::Check, theme::ACCENT);
        ui.add_space(16.0);
        theme::label_center(ui, s::SUCCESS_TITLE, 26.0, theme::TEXT_PRIMARY);
        ui.add_space(6.0);
        theme::label_center(ui, s::SUCCESS_BODY, 15.0, theme::TEXT_SECONDARY);
        ui.add_space(22.0);
        if theme::btn(ui, s::SUCCESS_BUTTON, Btn::accent(50.0).full()).clicked() {
            self.pair_go_sessions();
        }
    }
}

/// A párosítási hiba emberi szövege.
pub fn pairing_error(e: &freecode_core::models::ApiError) -> String {
    match e.status {
        400 | 401 | 404 => s::ERR_BAD_CODE.to_string(),
        0 => s::ERR_UNREACHABLE.to_string(),
        _ => {
            if e.message.trim().is_empty() {
                s::CONN_ERROR.to_string()
            } else {
                e.message.clone()
            }
        }
    }
}

fn ctx_time(ui: &Ui) -> f32 {
    ui.input(|i| i.time) as f32
}
