//! Freecode Chat - natív Rust (eframe/egui) Android felület.

mod bg;
mod chat;
mod chat_panel;
mod chat_ui;
mod ime;
mod net;
mod pairing;
mod platform;
mod sessions;
mod strings;
mod testinput;
mod theme;

use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, Order, Pos2, Rect, Stroke, Ui, UiBuilder};
use freecode_core::cache::MessageCache;
use freecode_core::models::{ServerEvent, SessionSummary};
use freecode_core::prefs::Prefs;

use crate::bg::{Ev, StreamCtl};
use crate::chat::ChatState;
use crate::ime::ImeState;
use crate::pairing::PairingState;
use crate::sessions::SessionsState;
use crate::strings as s;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Pairing,
    Sessions,
    Chat,
}

pub struct App {
    pub screen: Screen,
    pub prefs: Prefs,
    pub cache_dir: PathBuf,
    pub cache: MessageCache,
    pub ime: ImeState,
    pub list_stream: StreamCtl,
    pub chat_stream: StreamCtl,
    pub pair: PairingState,
    pub sess: SessionsState,
    pub chat: ChatState,
    /// Ha a chat állapotát a ui/logika közben kívülről kicserélik (pl. visszalépés
    /// a listára), a generáció nő, és a félretett példány nem íródik vissza.
    pub chat_epoch: u64,
    /// Az app ablaka előtérben van-e (a legutóbb látott állapot).
    pub visible: bool,
    pub ev_rx: Receiver<Ev>,
    toast_text: String,
    toast_until: Option<Instant>,
    ime_px: i32,
    inset_top_px: i32,
    inset_bottom_px: i32,
    pending_open: String,
    pending_send: String,
    pending_send_at: Option<Instant>,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::apply(&cc.egui_ctx);
        testinput::install(&cc.egui_ctx);
        let ev_rx = bg::init(cc.egui_ctx.clone());
        let prefs = platform::load_prefs();
        let dir_str = platform::files_dir();
        let cache_dir = if dir_str.trim().is_empty() {
            std::env::temp_dir()
        } else {
            PathBuf::from(dir_str)
        };
        let cache = MessageCache::new(&cache_dir);
        let pair = PairingState::new(&prefs);
        let sess = SessionsState::new(&prefs);
        let mut app = Self {
            screen: Screen::Pairing,
            prefs,
            cache_dir,
            cache,
            ime: ImeState::new(),
            list_stream: StreamCtl::new(),
            chat_stream: StreamCtl::new(),
            pair,
            sess,
            chat: ChatState::default(),
            chat_epoch: 0,
            visible: true,
            ev_rx,
            toast_text: String::new(),
            toast_until: None,
            ime_px: 0,
            inset_top_px: 0,
            inset_bottom_px: 0,
            pending_open: platform::launch_extra("open_session").trim().to_string(),
            pending_send: platform::launch_extra("send_text").trim().to_string(),
            pending_send_at: None,
        };
        testinput::note(format!(
            "new paired={} open={:?} send={:?}",
            app.prefs.is_paired(),
            app.pending_open,
            app.pending_send
        ));
        if app.prefs.is_paired() {
            app.enter_sessions();
        } else {
            app.enter_pairing();
        }
        app
    }

    pub fn usable_rect(&self, ctx: &egui::Context) -> Rect {
        let mut r = ctx.content_rect();
        let ppp = ctx.pixels_per_point().max(0.5);
        let top = (self.inset_top_px as f32 / ppp).max(0.0);
        if top > 0.0 {
            r.min.y += top;
        }
        let bottom_px = self.ime_px.max(self.inset_bottom_px);
        let bottom = (bottom_px as f32 / ppp).max(0.0);
        if bottom > 0.0 {
            r.max.y = (r.max.y - bottom).max(r.min.y + 80.0);
        }
        r
    }

    pub fn toast(&mut self, msg: impl Into<String>) {
        self.toast_text = msg.into();
        self.toast_until = Some(Instant::now() + Duration::from_millis(2200));
    }

    pub fn open_chat(&mut self, sess: SessionSummary) {
        self.chat_epoch = self.chat_epoch.wrapping_add(1);
        let mut chat = std::mem::take(&mut self.chat);
        chat.open_chat(self, sess);
        self.chat = chat;
    }

    pub fn chat_tick(&mut self, now: Instant) -> Option<Instant> {
        let epoch = self.chat_epoch;
        let mut chat = std::mem::take(&mut self.chat);
        let next = chat.tick(self, now);
        if self.chat_epoch == epoch {
            self.chat = chat;
        }
        next
    }

    fn with_chat<R>(&mut self, f: impl FnOnce(&mut ChatState, &mut App) -> R) -> R {
        let epoch = self.chat_epoch;
        let mut chat = std::mem::take(&mut self.chat);
        let r = f(&mut chat, self);
        if self.chat_epoch == epoch {
            self.chat = chat;
        }
        r
    }

    fn handle_event(&mut self, ev: Ev) {
        match ev {
            Ev::Pair(_) | Ev::Resolve(_) => self.handle_pairing_event(ev),
            Ev::Sessions(result) => self.handle_sessions_loaded(result),
            Ev::ListStream(event) => self.sess_handle_list_stream(event),
            Ev::Created { .. } | Ev::Renamed { .. } | Ev::Deleted { .. } => {
                self.handle_sessions_action_event(ev);
            }
            Ev::ChatStream { session_id, event } => {
                if self.chat.session_id == session_id {
                    self.with_chat(|chat, app| chat.on_stream_event(app, event));
                }
            }
            Ev::ChatPage {
                session_id,
                kind,
                result,
            } => {
                if self.chat.session_id == session_id {
                    self.with_chat(|chat, app| chat.on_page(app, kind, result));
                }
            }
            Ev::RunState { session_id, result } => {
                self.with_chat(|chat, app| chat.on_run_state(app, &session_id, result));
            }
            Ev::Pending {
                session_id,
                forms,
                perms,
            } => {
                self.with_chat(|chat, app| chat.on_pending(app, &session_id, forms, perms));
            }
            Ev::PendingAgain { session_id } => {
                self.with_chat(|chat, app| chat.on_pending_again(app, &session_id));
            }
            Ev::Sent { session_id, result } => {
                self.with_chat(|chat, app| chat.on_sent(app, &session_id, result));
            }
            Ev::Interrupted { session_id, result } => {
                self.with_chat(|chat, app| chat.on_interrupted(app, &session_id, result));
            }
            Ev::FormReplied {
                session_id,
                form_id,
                result,
            } => {
                if self.chat.session_id == session_id {
                    self.with_chat(|chat, app| chat.on_form_replied(app, &form_id, result, false));
                }
            }
            Ev::FormCancelled {
                session_id,
                form_id,
                result,
            } => {
                if self.chat.session_id == session_id {
                    self.with_chat(|chat, app| chat.on_form_replied(app, &form_id, result, true));
                }
            }
            Ev::PermReplied {
                session_id,
                request_id,
                result,
            } => {
                if self.chat.session_id == session_id {
                    self.with_chat(|chat, app| chat.on_perm_replied(app, &request_id, result));
                }
            }
        }
    }

    fn sess_handle_list_stream(&mut self, event: Option<ServerEvent>) {
        self.handle_list_stream(event);
    }

    fn toast_ui(&mut self, ctx: &egui::Context, usable: Rect) {
        if self.toast_until.is_none() || self.toast_text.is_empty() {
            return;
        }
        let text = self.toast_text.clone();
        let max_w = (usable.width() - 40.0).max(120.0);
        let est = text.chars().count() as f32 * 7.6 + 40.0;
        let w = est.min(max_w);
        let pos = Pos2::new(usable.center().x - w / 2.0, usable.bottom() - 78.0);
        let _ = egui::Area::new(egui::Id::unique("toast"))
            .order(Order::Foreground)
            .fixed_pos(pos)
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(Color32::from_rgb(0x2A, 0x2E, 0x38))
                    .stroke(Stroke::new(1.0, theme::STROKE))
                    .corner_radius(theme::cr(16))
                    .inner_margin(egui::Margin {
                        left: 16,
                        right: 16,
                        top: 9,
                        bottom: 9,
                    })
                    .show(ui, |ui| {
                        ui.set_max_width((w - 32.0).max(60.0));
                        ui.add(
                            egui::Label::new(theme::body(text, 13.5, theme::TEXT_PRIMARY))
                                .wrap()
                                .selectable(false),
                        );
                    });
            });
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let now = Instant::now();
        let _ = self.ime.poll();
        while let Ok(ev) = self.ev_rx.try_recv() {
            self.handle_event(ev);
        }
        // Előtérbe visszatérés: a folyamok a háttérben leálltak, ilyenkor
        // újraindítjuk őket és frissen lekérjük a listát (ne maradjon fantom).
        let visible = platform::app_visible();
        if visible != self.visible {
            self.visible = visible;
            if visible {
                self.on_app_visible();
            }
        }
        if !self.visible {
            ctx.request_repaint_after(Duration::from_millis(600));
        }
        // A billentyűzet magassága (képpontban) csak nyitott IME mellett kell.
        if self.ime.active.is_some()
            || self.ime.kb_visible
            || self.ime.watch_frames > 0
            || self.ime_px != 0
        {
            self.ime_px = platform::ime_height();
        }
        let top = platform::status_bar_height();
        let bottom = platform::nav_bar_height();
        if top != self.inset_top_px || bottom != self.inset_bottom_px {
            self.inset_top_px = top;
            self.inset_bottom_px = bottom;
            ctx.request_repaint();
        }

        // Teszt-injektáló csatorna: parancsok feldolgozása és gesztusok léptetése.
        let next_input = testinput::tick(self, ctx, now);

        self.sessions_tick(now);
        // Indító extra: megadott beszélgetés megnyitása a lista betöltése után.
        if !self.pending_open.is_empty()
            && self.screen == Screen::Sessions
            && !self.sess.loading
        {
            let id = std::mem::take(&mut self.pending_open);
            if let Some(sess) = self.sess.sessions.iter().find(|x| x.id == id).cloned() {
                testinput::note("open_pending");
                self.open_chat(sess);
                if !self.pending_send.is_empty() {
                    self.pending_send_at = Some(now + Duration::from_millis(1500));
                }
            }
        }
        if let Some(at) = self.pending_send_at {
            if now >= at && self.screen == Screen::Chat && !self.chat.loading_messages {
                self.pending_send_at = None;
                let text = std::mem::take(&mut self.pending_send);
                if !text.is_empty() {
                    let mut chat = std::mem::take(&mut self.chat);
                    chat.send(self, &text);
                    self.chat = chat;
                }
            } else {
                ctx.request_repaint_after(Duration::from_millis(150));
            }
        }
        let next_chat = if self.screen == Screen::Chat {
            self.chat_tick(now)
        } else {
            None
        };

        if let Some(until) = self.toast_until {
            if Instant::now() >= until {
                self.toast_until = None;
                self.toast_text.clear();
            } else {
                ctx.request_repaint_after(until.saturating_duration_since(Instant::now()));
            }
        }
        if let Some(due) = next_chat {
            let wait = due.saturating_duration_since(Instant::now());
            ctx.request_repaint_after(wait);
        }
        if let Some(at) = next_input {
            let wait = at.saturating_duration_since(Instant::now());
            ctx.request_repaint_after(wait);
        }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let usable = self.usable_rect(&ctx);
        let screen = self.screen;
        ui.scope_builder(UiBuilder::new().max_rect(usable), |ui| match screen {
            Screen::Pairing => self.pairing_ui(ui),
            Screen::Sessions => self.sessions_ui(ui),
            Screen::Chat => {
                let epoch = self.chat_epoch;
                let mut chat = std::mem::take(&mut self.chat);
                chat.chat_ui(self, ui);
                if self.chat_epoch == epoch {
                    self.chat = chat;
                }
            }
        });
        self.toast_ui(&ctx, usable);
        self.ime.end_frame(&ctx);
        let _ = s::APP_NAME;
    }
}

fn make_options(app: android_activity::AndroidApp) -> eframe::NativeOptions {
    eframe::NativeOptions {
        android_app: Some(app),
        viewport: egui::ViewportBuilder::default().with_title("Freecode Chat"),
        ..Default::default()
    }
}

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: android_activity::AndroidApp) {
    platform::init(&app);
    let options = make_options(app);
    let _ = eframe::run_native(
        "Freecode Chat",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    );
}
