//! Beszélgetések képernyő: mappánkénti lista, keresés, szinkron, dialógusok.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use eframe::egui::{self, Align, Layout, Margin, Order, Rect, RichText, Sense, Stroke, Ui, Vec2};
use freecode_core::api as core_api;
use freecode_core::cache;
use freecode_core::events::{now_millis, SYNC_GAP_MS};
use freecode_core::models::{ServerEvent, SessionSummary};
use freecode_core::prefs::Prefs;
use freecode_core::session_groups::{self, SessionGroup};
use freecode_core::session_parser;

use crate::bg::{self, Ev, StreamScope};
use crate::ime::{ime_field, FieldId, FieldOpts};
use crate::platform;
use crate::strings as s;
use crate::theme::{self, Btn, Icon};
use crate::{App, Screen};

#[derive(Clone)]
pub enum SessDialog {
    None,
    Folder,
    Rename { session_id: String, original: String },
    Delete { session_id: String, title: String },
    Menu { session_id: String, title: String },
}

pub struct SessionsState {
    pub sessions: Vec<SessionSummary>,
    /// Ebben a futásban törölt beszélgetések: késve érkező vagy cache-elt
    /// listákból is kiszűrjük őket, ne jelenjenek meg fantomként.
    pub deleted: HashSet<String>,
    pub roots: HashMap<String, String>,
    pub query: String,
    pub loading: bool,
    pub reload_queued: bool,
    pub load_failed: bool,
    pub status_ok: bool,
    pub status_text: String,
    pub events_seen: bool,
    pub sync_due: Option<Instant>,
    pub last_sync_at: Option<Instant>,
    pub dialog: SessDialog,
    pub dialog_field: String,
    pub dialog_error: String,
    pub busy_action: bool,
    pub stale_dialog_ime: bool,
}

impl Default for SessionsState {
    fn default() -> Self {
        Self {
            sessions: Vec::new(),
            deleted: HashSet::new(),
            roots: HashMap::new(),
            query: String::new(),
            loading: false,
            reload_queued: false,
            load_failed: false,
            status_ok: true,
            status_text: String::new(),
            events_seen: false,
            sync_due: None,
            last_sync_at: None,
            dialog: SessDialog::None,
            dialog_field: String::new(),
            dialog_error: String::new(),
            busy_action: false,
            stale_dialog_ime: false,
        }
    }
}

impl SessionsState {
    pub fn new(_prefs: &Prefs) -> Self {
        Self::default()
    }
}

// --------------------------------------------------------------- logika

impl App {
    pub fn clear_list_shown(&mut self) {
        self.sess.sessions.clear();
        self.sess.deleted.clear();
        self.sess.roots.clear();
        self.sess.loading = false;
        self.sess.reload_queued = false;
        self.sess.load_failed = false;
        self.sess.sync_due = None;
        self.sess.events_seen = false;
        self.sess.dialog = SessDialog::None;
        self.sess.dialog_field.clear();
        self.sess.dialog_error.clear();
        self.sess.status_ok = true;
        self.sess.status_text.clear();
    }

    pub fn enter_sessions(&mut self) {
        crate::testinput::note("enter_sessions");
        self.ime.blur();
        self.chat_stream.stop();
        self.chat_epoch = self.chat_epoch.wrapping_add(1);
        self.chat = crate::chat::ChatState::default();
        self.screen = Screen::Sessions;
        if !self.prefs.is_paired() {
            self.enter_pairing();
            return;
        }
        self.sessions_apply_cache();
        self.sess.sync_due = None;
        self.sess.events_seen = false;
        self.sess.last_sync_at = None;
        self.sessions_load();
        self.list_stream.start(
            StreamScope::List,
            self.prefs.host.clone(),
            self.prefs.token.clone(),
            None,
        );
    }

    /// A beszélgetés törlése: azonnal kiveszük a listából és a cache-ből, és
    /// megjegyezzük, hogy későbbi listaválaszok se hozzák vissza.
    pub fn sess_note_deleted(&mut self, session_id: &str) {
        if session_id.trim().is_empty() {
            return;
        }
        self.sess.deleted.insert(session_id.to_string());
        self.sess.sessions.retain(|x| x.id != session_id);
        self.cache.remove(session_id);
    }

    /// Az app újra előtérbe került: a folyamok újraindítása és frissítés.
    pub fn on_app_visible(&mut self) {
        if !self.prefs.is_paired() {
            return;
        }
        match self.screen {
            Screen::Sessions => {
                self.sess.events_seen = false;
                self.sess.sync_due = None;
                self.sess.last_sync_at = None;
                if !self.list_stream.is_running() {
                    self.list_stream.start(
                        StreamScope::List,
                        self.prefs.host.clone(),
                        self.prefs.token.clone(),
                        None,
                    );
                }
                self.sessions_load();
            }
            Screen::Chat => {
                self.with_chat(|chat, app| chat.resume(app));
            }
            Screen::Pairing => {}
        }
    }

    fn sessions_apply_cache(&mut self) {
        if !self.sess.sessions.is_empty() {
            return;
        }
        if let Some(snapshot) = cache::load_list(&self.cache_dir) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&snapshot.sessions_raw) {
                let mut sessions = session_parser::parse_sessions(&v);
                sessions.retain(|x| !self.sess.deleted.contains(&x.id));
                if !sessions.is_empty() {
                    self.sess.sessions = sessions;
                }
            }
            let roots = session_parser::parse_project_roots(&snapshot.roots_raw);
            if !roots.is_empty() {
                self.sess.roots = roots;
            }
        }
    }

    pub fn sessions_load(&mut self) {
        if !self.prefs.is_paired() {
            return;
        }
        if self.sess.loading {
            self.sess.reload_queued = true;
            return;
        }
        self.sess.loading = true;
        bg::spawn_sessions(
            self.prefs.host.clone(),
            self.prefs.token.clone(),
            self.cache_dir.clone(),
            self.sess.deleted.iter().cloned().collect(),
        );
    }

    pub fn sessions_schedule_sync(&mut self) {
        if self.screen != Screen::Sessions {
            return;
        }
        if self.sess.sync_due.is_some() {
            return;
        }
        let now = Instant::now();
        let gap = Duration::from_millis(SYNC_GAP_MS as u64);
        let due = match self.sess.last_sync_at {
            Some(last) if last + gap > now => last + gap,
            _ => now,
        };
        self.sess.sync_due = Some(due);
    }

    pub fn sessions_tick(&mut self, now: Instant) {
        if self.screen != Screen::Sessions {
            self.sess.sync_due = None;
            return;
        }
        if let Some(due) = self.sess.sync_due {
            if now >= due {
                self.sess.sync_due = None;
                self.sess.last_sync_at = Some(now);
                self.sessions_load();
            }
        }
    }

    pub fn handle_sessions_loaded(
        &mut self,
        result: Result<(Vec<SessionSummary>, HashMap<String, String>), freecode_core::models::ApiError>,
    ) {
        self.sess.loading = false;
        match result {
            Ok((mut sessions, roots)) => {
                if !roots.is_empty() {
                    self.sess.roots = roots;
                }
                sessions.retain(|x| !self.sess.deleted.contains(&x.id));
                self.sess.sessions = sessions;
                self.sess.load_failed = false;
                self.sess.status_ok = true;
                self.sess.status_text = core_api::connection_label(&self.prefs.host);
            }
            Err(e) => {
                self.sess.load_failed = true;
                self.sess.status_ok = false;
                self.sess.status_text = if e.message.trim().is_empty() {
                    s::CONN_ERROR.to_string()
                } else {
                    e.message.clone()
                };
                if e.status == 401 {
                    self.open_pairing_after_unauthorized();
                    return;
                }
            }
        }
        if self.sess.reload_queued {
            self.sess.reload_queued = false;
            if self.screen == Screen::Sessions {
                self.sessions_load();
            }
        }
    }

    pub fn handle_list_stream(&mut self, event: Option<ServerEvent>) {
        if self.screen != Screen::Sessions {
            return;
        }
        match event {
            None => {
                self.sess.events_seen = false;
                if self.prefs.is_paired() {
                    self.sessions_schedule_sync();
                }
            }
            Some(ev) => {
                if ev.event_type == "server.connected" {
                    if self.sess.events_seen {
                        self.sessions_schedule_sync();
                    }
                    self.sess.events_seen = true;
                    return;
                }
                self.sess.events_seen = true;
                let id = ev.session_id.clone();
                match ev.event_type.as_str() {
                    "session.renamed" => {
                        let new_title = crate::net::data_str(ev.data.as_ref(), "title");
                        if !id.is_empty() && !new_title.trim().is_empty() {
                            for item in self.sess.sessions.iter_mut() {
                                if item.id == id {
                                    item.title = new_title.clone();
                                    break;
                                }
                            }
                        }
                    }
                    "session.deleted" => {
                        if !id.is_empty() {
                            self.sess_note_deleted(&id);
                        }
                    }
                    _ => {}
                }
                self.sessions_schedule_sync();
            }
        }
    }

    fn sess_chosen_directory(&self) -> String {
        let saved = self.prefs.new_chat_dir.trim();
        if !saved.is_empty() {
            return saved.to_string();
        }
        self.sess
            .sessions
            .iter()
            .filter(|x| !x.directory.trim().is_empty())
            .max_by_key(|x| x.updated_at)
            .map(|x| x.directory.clone())
            .unwrap_or_default()
    }

    fn sess_recent_dirs(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut sorted: Vec<&SessionSummary> = self.sess.sessions.iter().collect();
        sorted.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        for item in sorted {
            let d = item.directory.trim();
            if d.is_empty() || out.iter().any(|x| x == d) {
                continue;
            }
            out.push(d.to_string());
            if out.len() >= 5 {
                break;
            }
        }
        out
    }

    pub fn sess_new_chat(&mut self) {
        self.ime.blur();
        let dir = self.prefs.new_chat_dir.trim().to_string();
        if dir.is_empty() {
            self.sess.dialog = SessDialog::Folder;
            self.sess.dialog_field = self.sess_chosen_directory();
            self.sess.dialog_error.clear();
        } else {
            self.sess_create(dir);
        }
    }

    fn sess_create(&mut self, directory: String) {
        if self.sess.busy_action || !self.prefs.is_paired() {
            return;
        }
        self.sess.busy_action = true;
        let template = self
            .sess
            .sessions
            .iter()
            .filter(|x| !x.agent.trim().is_empty() || !x.model_id.trim().is_empty())
            .max_by_key(|x| x.updated_at)
            .cloned();
        bg::spawn_create(
            self.prefs.host.clone(),
            self.prefs.token.clone(),
            s::NEW_CHAT.to_string(),
            directory,
            template,
        );
    }

    fn sess_close_dialog(&mut self) {
        self.ime.blur();
        self.sess.dialog = SessDialog::None;
        self.sess.dialog_field.clear();
        self.sess.dialog_error.clear();
    }

    fn folder_confirm(&mut self) {
        if self.sess.busy_action {
            return;
        }
        let dir = normalize_folder(&self.sess.dialog_field);
        if dir.is_empty() {
            self.sess.dialog_error = s::ERR_FOLDER_MISSING.to_string();
            return;
        }
        if !valid_folder(&dir) {
            self.sess.dialog_error = s::ERR_FOLDER_INVALID.to_string();
            return;
        }
        self.prefs.new_chat_dir = dir.clone();
        platform::save_prefs(&self.prefs);
        self.sess_close_dialog();
        self.sess_create(dir);
    }

    fn sess_rename_confirm(&mut self, session_id: &str, original: &str) {
        if self.sess.busy_action {
            return;
        }
        let title = self.sess.dialog_field.trim().to_string();
        if title.is_empty() {
            self.sess.dialog_error = s::ERR_TITLE_MISSING.to_string();
            return;
        }
        if title == original {
            self.sess_close_dialog();
            return;
        }
        self.sess_close_dialog();
        self.sess.busy_action = true;
        bg::spawn_rename(
            self.prefs.host.clone(),
            self.prefs.token.clone(),
            session_id.to_string(),
            title,
            false,
        );
    }

    fn sess_delete_confirm(&mut self, session_id: &str) {
        if self.sess.busy_action {
            return;
        }
        self.sess_close_dialog();
        self.sess.busy_action = true;
        bg::spawn_delete(
            self.prefs.host.clone(),
            self.prefs.token.clone(),
            session_id.to_string(),
            false,
        );
    }

    pub fn handle_sessions_action_event(&mut self, ev: Ev) {
        match ev {
            Ev::Created { result, directory } => {
                self.sess.busy_action = false;
                match result {
                    Ok(sess) => {
                        self.prefs.new_chat_dir = directory;
                        let key = session_groups::key_for(&sess.directory, &sess.project_id);
                        self.prefs.set_group_collapsed(&key, false);
                        platform::save_prefs(&self.prefs);
                        if !self.sess.sessions.iter().any(|x| x.id == sess.id) {
                            self.sess.sessions.insert(0, sess.clone());
                        }
                        crate::testinput::note("open_created");
                        self.open_chat(sess);
                    }
                    Err(e) => {
                        if e.status == 401 {
                            self.open_pairing_after_unauthorized();
                        } else {
                            let msg = if e.message.trim().is_empty() {
                                s::CREATE_FAILED.to_string()
                            } else {
                                e.message
                            };
                            self.toast(msg);
                        }
                    }
                }
            }
            Ev::Renamed {
                session_id,
                title,
                from_chat,
                result,
            } => {
                self.sess.busy_action = false;
                self.chat.busy_action = false;
                match result {
                    Ok(()) => {
                        for item in self.sess.sessions.iter_mut() {
                            if item.id == session_id {
                                item.title = title.clone();
                            }
                        }
                        if from_chat && self.chat.session_id == session_id {
                            self.chat.title = title;
                        }
                        self.toast(s::CHAT_RENAMED);
                    }
                    Err(e) => {
                        if e.status == 401 {
                            self.open_pairing_after_unauthorized();
                        } else {
                            let msg = if e.message.trim().is_empty() {
                                s::RENAME_FAILED.to_string()
                            } else {
                                e.message
                            };
                            self.toast(msg);
                        }
                    }
                }
            }
            Ev::Deleted {
                session_id,
                from_chat,
                result,
            } => {
                self.sess.busy_action = false;
                self.chat.busy_action = false;
                match result {
                    Ok(()) => {
                        self.sess_note_deleted(&session_id);
                        self.toast(s::CHAT_DELETED);
                        if from_chat {
                            self.enter_sessions();
                        }
                    }
                    Err(e) => {
                        if e.status == 401 {
                            self.open_pairing_after_unauthorized();
                            return;
                        }
                        if from_chat && e.status == 404 {
                            self.sess_note_deleted(&session_id);
                            self.enter_sessions();
                            return;
                        }
                        let msg = if e.message.trim().is_empty() {
                            s::DELETE_FAILED.to_string()
                        } else {
                            e.message
                        };
                        self.toast(msg);
                    }
                }
            }
            _ => {}
        }
    }
}

pub fn normalize_folder(raw: &str) -> String {
    let mut s = raw.trim().trim_matches('"').trim().to_string();
    s = s.replace('/', "\\");
    while s.len() > 3 && s.ends_with('\\') {
        s.pop();
    }
    s
}

pub fn valid_folder(path: &str) -> bool {
    let b = path.as_bytes();
    if b.len() >= 4 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\' {
        return true;
    }
    if let Some(rest) = path.strip_prefix("\\\\") {
        let first = rest.chars().next();
        return matches!(first, Some(c) if c != '\\');
    }
    path.starts_with('/') && path.len() > 1
}

// ------------------------------------------------------------------- UI

impl App {
    pub fn sessions_ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        egui::Panel::top("sessions_header").show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(theme::BG)
                    .inner_margin(Margin {
                        left: 16,
                        right: 16,
                        top: 10,
                        bottom: 8,
                    }),
            )
            .show(ui, |ui| {
                self.sessions_header_ui(ui);
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::BG))
            .show(ui, |ui| {
                self.sessions_list_ui(ui);
            });

        self.sessions_fab_ui(&ctx);
        self.sessions_dialog_ui(&ctx);
    }

    fn sessions_header_ui(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            theme::label(ui, s::SESSIONS_TITLE, 23.0, theme::TEXT_PRIMARY);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if theme::btn(ui, s::SETTINGS, Btn::outline(34.0).font(13.0)).clicked() {
                    self.ime.blur();
                    self.enter_pairing();
                }
            });
        });
        ui.horizontal(|ui| {
            let refresh_size = 42.0;
            let clear_size = if self.sess.query.is_empty() { 0.0 } else { 38.0 };
            let field_w = (ui.available_width() - refresh_size - clear_size - 8.0).max(80.0);
            let opts = FieldOpts::single(s::SEARCH_SESSIONS).size(14.0).width(field_w);
            let _ = ime_field(ui, &mut self.ime, &FieldId::Search, &mut self.sess.query, &opts);
            if !self.sess.query.is_empty() {
                if theme::icon_btn(ui, Icon::Close, 38.0, theme::TEXT_SECONDARY).clicked() {
                    self.sess.query.clear();
                    self.ime.set_active_text(&FieldId::Search, "");
                }
            }
            if theme::icon_btn(ui, Icon::Refresh, 42.0, theme::TEXT_SECONDARY).clicked() {
                self.ime.blur();
                self.sessions_load();
            }
        });
        ui.horizontal(|ui| {
            let color = if self.sess.status_ok { theme::OK } else { theme::ERROR };
            theme::dot(ui, color, 9.0);
            let text = if self.sess.status_text.is_empty() {
                core_api::connection_label(&self.prefs.host)
            } else {
                self.sess.status_text.clone()
            };
            let resp = ui.add(
                egui::Label::new(theme::body(text, theme::FONT_SMALL, theme::TEXT_SECONDARY))
                    .wrap()
                    .selectable(false),
            );
            if resp.interact(Sense::click()).clicked() {
                self.ime.blur();
                self.enter_pairing();
            }
        });
    }

    fn sessions_list_ui(&mut self, ui: &mut Ui) {
        let query_raw = self.sess.query.trim().to_string();
        let query = query_raw.to_lowercase();
        let filtered: Vec<SessionSummary> = if query.is_empty() {
            self.sess.sessions.clone()
        } else {
            self.sess
                .sessions
                .iter()
                .filter(|x| {
                    x.title.to_lowercase().contains(&query)
                        || x.directory.to_lowercase().contains(&query)
                })
                .cloned()
                .collect()
        };

        if filtered.is_empty() {
            let msg = if !query_raw.is_empty() {
                s::empty_search(&query_raw)
            } else if self.sess.load_failed {
                s::EMPTY_OFFLINE.to_string()
            } else {
                s::EMPTY_SESSIONS.to_string()
            };
            ui.add_space(60.0);
            ui.horizontal(|ui| {
                ui.add_space(28.0);
                ui.vertical(|ui| {
                    ui.set_width((ui.available_width() - 28.0).max(100.0));
                    ui.vertical_centered(|ui| {
                        ui.add(egui::Label::new(theme::body(msg, 15.0, theme::TEXT_SECONDARY)).wrap());
                    });
                });
            });
            return;
        }

        let groups = session_groups::from(&filtered, &self.sess.roots, s::GROUP_UNFILED);
        // A csoportfejlécek helye a ragasztott fejléc kiszámításához.
        let mut header_rects: Vec<Rect> = Vec::new();
        let now_ms = now_millis();
        let is_search = !query.is_empty();
        let mut open_request: Option<SessionSummary> = None;
        let mut menu_request: Option<(String, String)> = None;
        let mut toggle_request: Option<String> = None;

        let scroll = egui::ScrollArea::vertical()
            .id_salt("sessions_list")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                ui.horizontal(|ui| {
                    ui.add_space(14.0);
                    ui.vertical(|ui| {
                        let content_w = (ui.available_width() - 14.0).max(80.0);
                        ui.set_width(content_w);
                        ui.add_space(6.0);
                        for group in &groups {
                            let collapsed = !is_search && self.prefs.is_group_collapsed(&group.key);
                            let rect = group_header_ui(ui, group, collapsed);
                            header_rects.push(rect);
                            if !collapsed {
                                for item in &group.sessions {
                                    let resp = session_card_ui(ui, item, now_ms);
                                    if resp.long_touched() {
                                        menu_request = Some((item.id.clone(), item.title.clone()));
                                    } else if resp.clicked() {
                                        open_request = Some(item.clone());
                                    }
                                    ui.add_space(2.0);
                                }
                            }
                            ui.add_space(4.0);
                        }
                        ui.add_space(70.0);
                    });
                });
            });

        // Ragasztott csoportfejléc, ha egy fejléc elgörgetett a lista teteje fölé.
        if let Some(sticky_idx) = header_rects
            .iter()
            .rposition(|r| r.top() < scroll.inner_rect.top() - 0.5 && r.bottom() > scroll.inner_rect.top() - 300.0)
        {
            // Csak akkor ragasztunk, ha a fejléc ténylegesen ki van görgetve felülre.
            let r = header_rects[sticky_idx];
            let need_sticky = r.top() < scroll.inner_rect.top() - 0.5;
            if need_sticky && sticky_idx < groups.len() {
                let group = &groups[sticky_idx];
                let collapsed = !is_search && self.prefs.is_group_collapsed(&group.key);
                let sticky_rect = Rect::from_min_size(
                    egui::pos2(scroll.inner_rect.left() + 14.0, scroll.inner_rect.top()),
                    Vec2::new((scroll.inner_rect.width() - 28.0).max(80.0), r.height()),
                );
                let area_resp = egui::Area::new(egui::Id::unique("sticky_group_header"))
                    .order(Order::Foreground)
                    .fixed_pos(sticky_rect.min)
                    .show(&ui.ctx().clone(), |ui| {
                        ui.set_width(sticky_rect.width());
                        egui::Frame::new()
                            .fill(theme::BG)
                            .inner_margin(Margin::same(0))
                            .show(ui, |ui| {
                                group_header_inner(ui, group, collapsed, false);
                            });
                    });
                let click = ui.interact(sticky_rect, egui::Id::unique("sticky_group_hit"), Sense::click());
                if click.clicked() || area_resp.response.interact(Sense::click()).clicked() {
                    toggle_request = Some(group.key.clone());
                }
            }
        }

        if let Some((id, title)) = menu_request {
            self.ime.blur();
            self.sess.dialog_field.clear();
            self.sess.dialog_error.clear();
            self.sess.dialog = SessDialog::Menu { session_id: id, title };
        } else if let Some(sess) = open_request {
            crate::testinput::note("open_card");
            self.open_chat(sess);
        } else if let Some(key) = toggle_request {
            if !is_search {
                let collapsed_now = self.prefs.is_group_collapsed(&key);
                self.prefs.set_group_collapsed(&key, !collapsed_now);
                platform::save_prefs(&self.prefs);
            }
        }
    }

    fn sessions_fab_ui(&mut self, ctx: &egui::Context) {
        if !matches!(self.sess.dialog, SessDialog::None) {
            return;
        }
        let usable = self.usable_rect(ctx);
        let label = s::NEW_CHAT;
        let fab_w = (label.chars().count() as f32 * 8.2 + 78.0).max(178.0);
        let pos = egui::pos2(usable.right() - 16.0 - fab_w, usable.bottom() - 18.0 - 50.0);
        let resp = egui::Area::new(egui::Id::unique("sessions_fab"))
            .order(Order::Foreground)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(fab_w, 50.0), Sense::click());
                if ui.is_rect_visible(rect) {
                    let p = ui.painter();
                    p.rect_filled(rect.translate(Vec2::new(0.0, 3.0)), theme::cr(25), theme::a(theme::BG, 0.55));
                    p.rect_filled(rect, theme::cr(25), theme::ACCENT);
                    let ic = egui::pos2(rect.left() + 26.0, rect.center().y);
                    theme::paint_icon(p, ic, 17.0, Icon::Plus, theme::BG);
                    p.text(
                        egui::pos2(rect.left() + 44.0, rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        label,
                        egui::FontId::proportional(15.0),
                        theme::BG,
                    );
                }
                resp
            })
            .inner;
        if resp.long_touched() {
            self.ime.blur();
            self.sess.dialog = SessDialog::Folder;
            self.sess.dialog_field = self.sess_chosen_directory();
            self.sess.dialog_error.clear();
        } else if resp.clicked() {
            self.sess_new_chat();
        }
    }

    fn sessions_dialog_ui(&mut self, ctx: &egui::Context) {
        let dlg = self.sess.dialog.clone();
        if matches!(dlg, SessDialog::None) {
            return;
        }
        let width = (ctx.content_rect().width() - 48.0).clamp(220.0, 430.0);
        let modal = egui::Modal::new(egui::Id::unique("sess_dialog"))
            .frame(
                egui::Frame::new()
                    .fill(theme::SURFACE)
                    .stroke(Stroke::new(1.0, theme::STROKE))
                    .corner_radius(theme::cr(18))
                    .inner_margin(Margin::same(18)),
            )
            .show(ctx, |ui| {
                ui.set_width(width);
                match &dlg {
                    SessDialog::Folder => self.dialog_folder_ui(ui),
                    SessDialog::Rename { session_id, original } => {
                        let sid = session_id.clone();
                        let orig = original.clone();
                        self.dialog_rename_ui(ui, &sid, &orig);
                    }
                    SessDialog::Delete { session_id, title } => {
                        let sid = session_id.clone();
                        let t = title.clone();
                        self.dialog_delete_ui(ui, &sid, &t);
                    }
                    SessDialog::Menu { session_id, title } => {
                        let sid = session_id.clone();
                        let t = title.clone();
                        self.dialog_menu_ui(ui, &sid, &t);
                    }
                    SessDialog::None => {}
                }
            });
        if modal.should_close() && !matches!(self.sess.dialog, SessDialog::None) {
            self.sess_close_dialog();
        }
    }

    fn dialog_folder_ui(&mut self, ui: &mut Ui) {
        theme::label(ui, s::CHOOSE_FOLDER, 18.0, theme::TEXT_PRIMARY);
        ui.add_space(2.0);
        ui.add(egui::Label::new(theme::body(s::FOLDER_BODY, 13.0, theme::TEXT_SECONDARY)).wrap());
        ui.add_space(6.0);
        let _ = ime_field(
            ui,
            &mut self.ime,
            &FieldId::Folder,
            &mut self.sess.dialog_field,
            &FieldOpts::small(s::FOLDER_FIELD),
        );
        ui.add(egui::Label::new(theme::body(s::FOLDER_EXAMPLE, 11.5, theme::TEXT_MUTED)).wrap());
        if !self.sess.dialog_error.is_empty() {
            theme::label(ui, &self.sess.dialog_error, 12.5, theme::ERROR);
        }
        let recent = self.sess_recent_dirs();
        if !recent.is_empty() {
            ui.add_space(2.0);
            theme::label(ui, s::FOLDER_RECENT, 12.0, theme::TEXT_MUTED);
            for dir in recent {
                let resp = ui.add(
                    egui::Label::new(theme::body(dir.clone(), 13.0, theme::ACCENT))
                        .wrap()
                        .selectable(false),
                );
                if resp.interact(Sense::click()).clicked() {
                    self.sess.dialog_field = dir.clone();
                    self.ime.set_active_text(&FieldId::Folder, &dir);
                    self.sess.dialog_error.clear();
                }
            }
        }
        ui.add_space(4.0);
        let avail = ui.available_width();
        let bw = (avail - 10.0) / 2.0;
        ui.horizontal(|ui| {
            if theme::btn(ui, s::CANCEL, Btn::outline(46.0).width(bw).font(14.0)).clicked() {
                self.sess_close_dialog();
            }
            if theme::btn(
                ui,
                s::CREATE,
                Btn::accent(46.0).width(bw).font(14.0).enabled(!self.sess.busy_action),
            )
            .clicked()
            {
                self.folder_confirm();
            }
        });
    }

    fn dialog_rename_ui(&mut self, ui: &mut Ui, session_id: &str, original: &str) {
        theme::label(ui, s::RENAME_CHAT, 18.0, theme::TEXT_PRIMARY);
        ui.add_space(2.0);
        let _ = ime_field(
            ui,
            &mut self.ime,
            &FieldId::Rename,
            &mut self.sess.dialog_field,
            &FieldOpts::single(s::RENAME_FIELD).size(15.0),
        );
        ui.add(egui::Label::new(theme::body(s::RENAME_NOTE, 12.0, theme::TEXT_MUTED)).wrap());
        if !self.sess.dialog_error.is_empty() {
            theme::label(ui, &self.sess.dialog_error, 12.5, theme::ERROR);
        }
        ui.add_space(6.0);
        let avail = ui.available_width();
        let bw = (avail - 10.0) / 2.0;
        ui.horizontal(|ui| {
            if theme::btn(ui, s::CANCEL, Btn::outline(46.0).width(bw).font(14.0)).clicked() {
                self.sess_close_dialog();
            }
            if theme::btn(ui, s::SAVE, Btn::accent(46.0).width(bw).font(14.0)).clicked() {
                self.sess_rename_confirm(session_id, original);
            }
        });
    }

    fn dialog_delete_ui(&mut self, ui: &mut Ui, session_id: &str, title: &str) {
        theme::label(ui, s::DELETE_CHAT, 18.0, theme::TEXT_PRIMARY);
        ui.add_space(4.0);
        ui.add(
            egui::Label::new(theme::body(
                s::delete_chat_confirm(if title.trim().is_empty() { s::FREECODE } else { title }),
                14.0,
                theme::TEXT_SECONDARY,
            ))
            .wrap(),
        );
        ui.add_space(10.0);
        let avail = ui.available_width();
        let bw = (avail - 10.0) / 2.0;
        ui.horizontal(|ui| {
            if theme::btn(ui, s::CANCEL, Btn::outline(46.0).width(bw).font(14.0)).clicked() {
                self.sess_close_dialog();
            }
            let mut b = Btn::accent(46.0).width(bw).font(14.0);
            b.fill = theme::ERROR;
            if theme::btn(ui, s::DELETE, b).clicked() {
                self.sess_delete_confirm(session_id);
            }
        });
    }

    fn dialog_menu_ui(&mut self, ui: &mut Ui, session_id: &str, title: &str) {
        ui.add(egui::Label::new(theme::body(title.to_string(), 14.0, theme::TEXT_SECONDARY)).wrap());
        ui.add_space(4.0);
        if theme::btn(ui, s::RENAME_CHAT, Btn::outline(46.0).full().font(15.0)).clicked() {
            self.ime.blur();
            self.sess.dialog_field = title.to_string();
            self.sess.dialog_error.clear();
            self.sess.dialog = SessDialog::Rename {
                session_id: session_id.to_string(),
                original: title.to_string(),
            };
        }
        let mut del = Btn::outline(46.0).full().font(15.0);
        del.text_color = theme::ERROR;
        if theme::btn(ui, s::DELETE_CHAT, del).clicked() {
            self.ime.blur();
            self.sess.dialog_error.clear();
            self.sess.dialog = SessDialog::Delete {
                session_id: session_id.to_string(),
                title: title.to_string(),
            };
        }
        if theme::btn(ui, s::CANCEL, Btn::outline(46.0).full().font(15.0)).clicked() {
            self.sess_close_dialog();
        }
    }
}

/// Csoportfejléc kirajzolása; visszaadja a képernyőn elfoglalt területet.
fn group_header_ui(ui: &mut Ui, group: &SessionGroup, collapsed: bool) -> Rect {
    let resp = egui::Frame::new()
        .fill(theme::BG)
        .inner_margin(Margin {
            left: 0,
            right: 0,
            top: 6,
            bottom: 4,
        })
        .show(ui, |ui| {
            group_header_inner(ui, group, collapsed, true);
        });
    resp.response.rect
}

fn group_header_inner(ui: &mut Ui, group: &SessionGroup, collapsed: bool, with_spacer: bool) {
    let running = group.sessions.iter().any(|x| x.running);
    let resp = ui
        .horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
            theme::paint_icon(ui.painter(), r.center(), 17.0, Icon::Folder, theme::ACCENT);
            ui.add(
                egui::Label::new(theme::bold(group.name.clone(), 14.5, theme::TEXT_PRIMARY))
                    .truncate()
                    .selectable(false),
            );
            let count = group.sessions.len().to_string();
            let (fg, bgc) = if running {
                (theme::ACCENT, theme::ACCENT_DIM)
            } else {
                (theme::TEXT_SECONDARY, theme::SURFACE_HIGH)
            };
            theme::pill_badge(ui, &count, fg, bgc);
            if with_spacer {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let icon = if collapsed { Icon::ChevronRight } else { Icon::ChevronDown };
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
                    theme::paint_icon(ui.painter(), r.center(), 14.0, icon, theme::TEXT_MUTED);
                });
            }
        })
        .response
        .interact(Sense::click());
    if !group.parent.is_empty() {
        ui.add(egui::Label::new(theme::body(group.parent.clone(), 11.5, theme::TEXT_MUTED)).truncate().selectable(false));
    }
    // A kattintást a hívó kezeli a terület alapján; itt csak a hover visszajelzés.
    let _ = resp;
}

fn session_card_ui(ui: &mut Ui, item: &SessionSummary, now_ms: i64) -> egui::Response {
    let inner = egui::Frame::new()
        .fill(theme::SURFACE)
        .stroke(Stroke::new(1.0, theme::STROKE))
        .corner_radius(theme::cr(18))
        .inner_margin(Margin {
            left: 16,
            right: 16,
            top: 13,
            bottom: 12,
        })
        .show(ui, |ui| {
            ui.set_width((ui.available_width()).max(60.0));
            ui.add(
                egui::Label::new(theme::body(
                    if item.title.trim().is_empty() { s::FREECODE } else { item.title.as_str() },
                    15.5,
                    theme::TEXT_PRIMARY,
                ))
                .wrap()
                .selectable(false),
            );
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.add(
                    egui::Label::new(theme::body(
                        freecode_core::relative_time::format(item.updated_at, now_ms),
                        theme::FONT_SMALL,
                        theme::TEXT_SECONDARY,
                    ))
                    .selectable(false),
                );
                if item.running {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        theme::pill_badge(ui, s::RUNNING_BADGE, theme::ACCENT, theme::ACCENT_DIM);
                    });
                }
            });
        });
    inner.response.interact(Sense::click())
}

#[allow(dead_code)]
fn unused_rich() -> RichText {
    RichText::new("")
}
