//! Nyitott beszélgetés: üzenetek, élő stream, szinkron, kérdés- és
//! engedélypanel. Ez a fájl a logikát tartalmazza, a felület a `chat_ui.rs`-ben van.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use freecode_core::cache::CachedChat;
use freecode_core::chat_row_builder::ChatRowBuilder;
use freecode_core::choice::{self, ChoiceForm, PendingPermission};
use freecode_core::events::*;
use freecode_core::live_stream::LiveStream;
use freecode_core::models::{ApiError, ChatRow, MessagesPage, ServerEvent, SessionSummary};
use freecode_core::session_parser;
use serde_json::Value;

use crate::bg::{self, PageKind, StreamScope};
use crate::ime::FieldId;
use crate::strings as s;
use crate::{App, Screen};

#[derive(Clone)]
pub enum Panel {
    Form(ChoiceForm),
    Permission(PendingPermission),
}

impl Panel {
    pub fn is_some(&self) -> bool {
        true
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BusyKind {
    Send,
    Cancel,
    Reject,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum ChatDialog {
    #[default]
    None,
    Rename,
    Delete,
}

pub enum DialogResult {
    None,
    Close,
    Rename(String),
    Delete,
}

#[derive(Default)]
pub struct ChatState {
    pub session_id: String,
    pub title: String,
    pub directory: String,
    pub rows: Vec<ChatRow>,
    pub raw_messages: Vec<Value>,
    pub row_builder: ChatRowBuilder,
    pub rows_dirty: bool,
    pub older_cursor: Option<String>,
    pub running: bool,
    pub loading_messages: bool,
    pub loading_older: bool,
    pub refresh_queued: bool,
    pub refresh_again: bool,
    pub refresh_at: Option<Instant>,
    pub last_refresh_at: Option<Instant>,
    pub live: LiveStream,
    pub live_render_at: Option<Instant>,
    pub active_assistant_id: String,
    pub awaiting_reply: bool,
    pub awaiting_since: i64,
    pub awaiting_until: Option<Instant>,
    pub known_assistant_keys: HashSet<String>,
    pub pending_text: Option<String>,
    pub session_gone: bool,
    pub events_alive: bool,
    pub suppressed_choices: HashSet<String>,
    pub commands_policy: HashMap<String, bool>,
    pub pending_loading: bool,
    pub pending_after: Option<Instant>,
    pub panel: Option<Panel>,
    pub answers: HashMap<String, Value>,
    pub custom_single: HashMap<String, String>,
    pub custom_multi: HashMap<String, String>,
    pub field_errors: HashMap<String, String>,
    pub note: String,
    pub busy: Option<BusyKind>,
    pub dialog: ChatDialog,
    pub dialog_field: String,
    pub dialog_error: String,
    pub dialog_orig: String,
    pub busy_action: bool,
    pub scroll_to_bottom: bool,
    pub show_jump: bool,
    pub poll_at: Option<Instant>,
    pub connected: bool,
    pub composer: String,
    pub fill_tries: u32,
    pub panel_scroll_to_top: bool,
}

fn value_id(v: &Value) -> String {
    v.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string()
}

fn instant_after(now: Instant, ms: u64) -> Instant {
    now + Duration::from_millis(ms)
}

impl ChatState {
    // ------------------------------------------------------------ megnyitás

    pub fn open_chat(&mut self, app: &mut App, sess: SessionSummary) {
        crate::testinput::note(format!("open_chat:{}", sess.id));
        *self = ChatState::default();
        self.session_id = sess.id.clone();
        self.title = sess.title.clone();
        self.directory = sess.directory.clone();
        self.running = sess.running;
        app.screen = Screen::Chat;
        app.ime.blur();
        app.chat_stream.start(
            StreamScope::Chat,
            app.prefs.host.clone(),
            app.prefs.token.clone(),
            Some(sess.id.clone()),
        );
        self.apply_commands_policy(app);
        self.refresh_pending(app);

        let cached = app
            .cache
            .load_memory(&self.session_id)
            .or_else(|| app.cache.load(&self.session_id))
            .filter(|c| !c.messages.is_empty());
        if let Some(c) = cached {
            self.apply_cached_chat(app, c);
        } else {
            self.load_initial(app);
        }
    }

    fn apply_cached_chat(&mut self, app: &mut App, cached: CachedChat) {
        self.raw_messages = cached.messages;
        self.older_cursor = cached.older_cursor;
        self.rows_dirty = true;
        self.render(app);
        self.scroll_to_bottom = true;
        let stale = now_millis() - cached.saved_at > CACHE_FRESH_MS;
        self.refresh_tail(app, if stale { INITIAL_LIMIT } else { TAIL_LIMIT });
    }

    fn save_cache(&mut self, app: &mut App) {
        if self.session_id.is_empty() || self.raw_messages.is_empty() {
            return;
        }
        let snap = self.live.snapshot().cloned();
        let messages = session_parser::apply_live(&self.raw_messages, snap.as_ref());
        app.cache
            .save(&self.session_id, &messages, self.older_cursor.as_deref());
    }

    fn load_initial(&mut self, app: &mut App) {
        if self.session_gone {
            return;
        }
        if self.loading_messages {
            self.refresh_queued = true;
            return;
        }
        self.loading_messages = true;
        bg::spawn_chat_page(
            app.prefs.host.clone(),
            app.prefs.token.clone(),
            self.session_id.clone(),
            PageKind::Initial,
        );
    }

    fn refresh_tail(&mut self, app: &mut App, limit: usize) {
        if self.session_gone {
            return;
        }
        if self.loading_messages {
            self.refresh_queued = true;
            return;
        }
        self.loading_messages = true;
        let kind = if limit == TAIL_LIMIT {
            PageKind::RefreshTail(TAIL_LIMIT)
        } else {
            PageKind::Tail(limit)
        };
        bg::spawn_chat_page(
            app.prefs.host.clone(),
            app.prefs.token.clone(),
            self.session_id.clone(),
            kind,
        );
    }

    fn flush_queued_refresh(&mut self, app: &mut App, now: Instant) {
        if !self.refresh_queued {
            return;
        }
        self.refresh_queued = false;
        self.schedule_refresh(app, 0, now);
    }

    // ------------------------------------------------------- oldalak kezelése

    pub fn on_page(&mut self, app: &mut App, kind: PageKind, result: Result<MessagesPage, ApiError>) {
        let now = Instant::now();
        match kind {
            PageKind::Initial => {
                self.loading_messages = false;
                self.handle_initial(app, result);
            }
            PageKind::Tail(_) | PageKind::RefreshTail(_) => {
                self.loading_messages = false;
                self.handle_tail(app, result);
            }
            PageKind::Older => {
                self.loading_older = false;
                self.handle_older(app, result, false);
            }
            PageKind::Fill => {
                self.handle_older(app, result, true);
            }
        }
        self.flush_queued_refresh(app, now);
    }

    fn handle_initial(&mut self, app: &mut App, result: Result<MessagesPage, ApiError>) {
        match result {
            Ok(page) => {
                self.raw_messages = page.messages;
                self.rows_dirty = true;
                self.older_cursor = page.older_cursor;
                self.connected = true;
                self.reconcile_live();
                self.render(app);
                self.scroll_to_bottom = true;
                self.save_cache(app);
                self.fill_screen(app);
            }
            Err(e) => {
                self.connected = false;
                if e.status == 404 {
                    self.session_gone = true;
                    app.cache.remove(&self.session_id);
                } else if e.status == 401 {
                    app.open_pairing_after_unauthorized();
                    return;
                }
                let message = if e.status == 404 {
                    s::SESSION_GONE_NOTICE.to_string()
                } else if e.message.trim().is_empty() {
                    s::CONN_ERROR.to_string()
                } else {
                    e.message
                };
                self.rows = vec![ChatRow::Notice {
                    key: "err".to_string(),
                    text: message,
                    is_error: true,
                }];
                self.awaiting_reply = false;
                self.running = false;
            }
        }
    }

    fn handle_tail(&mut self, app: &mut App, result: Result<MessagesPage, ApiError>) {
        match result {
            Ok(page) => {
                self.merge_newest(&page.messages);
                self.connected = true;
                self.reconcile_live();
                self.render(app);
                if !self.awaiting_reply && !self.running {
                    self.save_cache(app);
                }
            }
            Err(e) => {
                self.connected = false;
                if e.status == 404 {
                    self.session_gone = true;
                    app.cache.remove(&self.session_id);
                    self.rows = vec![ChatRow::Notice {
                        key: "err".to_string(),
                        text: s::SESSION_GONE_NOTICE.to_string(),
                        is_error: true,
                    }];
                    self.awaiting_reply = false;
                    self.running = false;
                } else if e.status == 401 {
                    app.open_pairing_after_unauthorized();
                }
            }
        }
    }

    fn handle_older(&mut self, app: &mut App, result: Result<MessagesPage, ApiError>, fill: bool) {
        match result {
            Ok(page) => {
                self.connected = true;
                self.older_cursor = page.older_cursor;
                if !page.messages.is_empty() {
                    let mut merged = page.messages;
                    merged.extend(std::mem::take(&mut self.raw_messages));
                    self.raw_messages = merged;
                    self.rows_dirty = true;
                    while self.raw_messages.len() > MAX_KEPT {
                        self.raw_messages.remove(0);
                    }
                    self.render(app);
                    self.save_cache(app);
                }
                if fill {
                    self.fill_screen(app);
                }
            }
            Err(e) => {
                if e.status == 401 {
                    app.open_pairing_after_unauthorized();
                    return;
                }
                if e.status == 404 {
                    self.session_gone = true;
                    app.cache.remove(&self.session_id);
                    self.rows = vec![ChatRow::Notice {
                        key: "err".to_string(),
                        text: s::SESSION_GONE_NOTICE.to_string(),
                        is_error: true,
                    }];
                } else {
                    self.connected = false;
                }
            }
        }
    }

    fn merge_newest(&mut self, items: &[Value]) {
        if items.is_empty() {
            return;
        }
        let mut by_id: HashMap<String, usize> = HashMap::with_capacity(self.raw_messages.len() * 2);
        for (i, m) in self.raw_messages.iter().enumerate() {
            by_id.insert(value_id(m), i);
        }
        for m in items {
            let id = value_id(m);
            match by_id.get(&id).copied() {
                Some(i) => self.raw_messages[i] = m.clone(),
                None => {
                    by_id.insert(id, self.raw_messages.len());
                    self.raw_messages.push(m.clone());
                }
            }
        }
        self.rows_dirty = true;
        while self.raw_messages.len() > MAX_KEPT {
            self.raw_messages.remove(0);
        }
    }

    fn reconcile_live(&mut self) {
        if self.live.is_empty() {
            return;
        }
        let Some(snapshot) = self.live.snapshot().cloned() else {
            return;
        };
        let mut removals: Vec<String> = Vec::new();
        let mut sets: Vec<(String, u32, String)> = Vec::new();
        for (id, blocks) in &snapshot {
            let Some(msg) = self.raw_messages.iter().find(|m| value_id(m) == *id) else {
                continue;
            };
            if msg.get("type").and_then(|v| v.as_str()) != Some("assistant") {
                continue;
            }
            let Some(content) = msg.get("content").and_then(|v| v.as_array()) else {
                continue;
            };
            let mut stored: Vec<String> = Vec::new();
            for part in content {
                if part.get("type").and_then(|v| v.as_str()) == Some("text") {
                    let t = part
                        .get("text")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .trim();
                    if !t.is_empty() {
                        stored.push(t.to_string());
                    }
                }
            }
            if stored.is_empty() {
                continue;
            }
            let live_blocks: Vec<(u32, String)> = blocks
                .iter()
                .map(|(k, v)| (*k, v.trim().to_string()))
                .filter(|(_, v)| !v.is_empty())
                .collect();
            if live_blocks.is_empty() {
                continue;
            }
            if stored.len() == live_blocks.len() {
                if stored
                    .iter()
                    .zip(live_blocks.iter())
                    .all(|(a, (_, b))| a == b)
                {
                    removals.push(id.clone());
                    continue;
                }
                for (index, (ordinal, live_text)) in live_blocks.iter().enumerate() {
                    let server_text = &stored[index];
                    if server_text.len() > live_text.len()
                        && server_text.starts_with(live_text.as_str())
                    {
                        sets.push((id.clone(), *ordinal, server_text.clone()));
                    }
                }
            }
        }
        for id in removals {
            self.live.remove(&id);
        }
        for (id, ord, text) in sets {
            self.live.set_text(&id, ord, &text);
        }
        self.rows_dirty = true;
    }

    // -------------------------------------------------------------- megjelenés

    fn assistant_keys(&self) -> HashSet<String> {
        self.rows
            .iter()
            .filter_map(|r| match r {
                ChatRow::Assistant { key, .. } => Some(key.clone()),
                _ => None,
            })
            .collect()
    }

    fn merge_optimistic(&mut self, fetched: Vec<ChatRow>, live_ids: &[String]) -> Vec<ChatRow> {
        let Some(pending) = self.pending_text.clone() else {
            return fetched;
        };
        let already = fetched
            .iter()
            .rev()
            .find_map(|r| match r {
                ChatRow::User { text, .. } => Some(text.trim() == pending.trim()),
                _ => None,
            })
            .unwrap_or(false);
        if already {
            self.pending_text = None;
            return fetched;
        }
        let mut insert_at = fetched.len();
        while insert_at > 0 {
            match &fetched[insert_at - 1] {
                ChatRow::Assistant { key, .. } if live_ids.iter().any(|x| x == key) => {
                    insert_at -= 1;
                }
                _ => break,
            }
        }
        let mut result = Vec::with_capacity(fetched.len() + 1);
        result.extend(fetched.iter().take(insert_at).cloned());
        result.push(ChatRow::User {
            key: "pending".to_string(),
            text: pending,
        });
        result.extend(fetched.iter().skip(insert_at).cloned());
        result
    }

    pub fn render(&mut self, _app: &mut App) {
        if self.rows_dirty {
            self.row_builder.set_messages(&self.raw_messages, false);
            self.rows_dirty = false;
        }
        let live_ids = self.live.ids();
        let snap = self.live.snapshot().cloned();
        let built = self.row_builder.rows(snap.as_ref());
        let rows = self.merge_optimistic(built, &live_ids);
        if self.awaiting_reply {
            let has_new = rows.iter().any(|r| match r {
                ChatRow::Assistant { key, .. } => !self.known_assistant_keys.contains(key),
                _ => false,
            });
            if has_new {
                self.awaiting_reply = false;
                self.awaiting_until = None;
            }
        }
        self.rows = rows;
    }

    fn mark_running(&mut self) {
        self.running = true;
        if !self.awaiting_reply {
            self.awaiting_since = now_millis();
            self.known_assistant_keys = self.assistant_keys();
            self.awaiting_reply = true;
            self.awaiting_until = Some(Instant::now() + Duration::from_millis(WAIT_FALLBACK_MS as u64));
        }
    }

    fn start_waiting(&mut self) {
        self.awaiting_reply = true;
        self.awaiting_since = now_millis();
        self.known_assistant_keys = self.assistant_keys();
        self.awaiting_until = Some(Instant::now() + Duration::from_millis(WAIT_FALLBACK_MS as u64));
    }

    fn end_waiting(&mut self) {
        self.awaiting_reply = false;
        self.awaiting_until = None;
    }

    // ----------------------------------------------------------- ütemezés/tick

    fn schedule_refresh(&mut self, _app: &mut App, min_gap_ms: u64, now: Instant) {
        if self.session_gone {
            return;
        }
        if self.refresh_at.is_some() {
            self.refresh_again = true;
            return;
        }
        let due = match self.last_refresh_at {
            Some(last) => (last + Duration::from_millis(min_gap_ms)).max(now),
            None => now,
        };
        self.refresh_at = Some(due);
    }

    fn schedule_live_render(&mut self, now: Instant) {
        if self.live_render_at.is_none() {
            self.live_render_at = Some(instant_after(now, LIVE_RENDER_MS));
        }
    }

    /// Az app újra előtérbe került: az eseménysáv újraindítása és frissítés.
    pub fn resume(&mut self, app: &mut App) {
        if self.session_id.is_empty() {
            return;
        }
        self.events_alive = false;
        self.poll_at = None;
        if !app.chat_stream.is_running() {
            app.chat_stream.start(
                crate::bg::StreamScope::Chat,
                app.prefs.host.clone(),
                app.prefs.token.clone(),
                Some(self.session_id.clone()),
            );
        }
        if self.session_gone {
            return;
        }
        self.refresh_run_state(app);
        self.refresh_pending(app);
        if self.raw_messages.is_empty() {
            self.load_initial(app);
        } else {
            self.refresh_tail(app, TAIL_LIMIT);
        }
    }

    pub fn tick(&mut self, app: &mut App, now: Instant) -> Option<Instant> {
        if self.session_id.is_empty() {
            return None;
        }
        if let Some(at) = self.live_render_at {
            if now >= at {
                self.live_render_at = None;
                self.render(app);
            }
        }
        if let Some(at) = self.refresh_at {
            if now >= at {
                self.refresh_at = None;
                if self.raw_messages.is_empty() {
                    self.load_initial(app);
                } else {
                    self.refresh_tail(app, TAIL_LIMIT);
                }
                self.last_refresh_at = Some(now);
                if self.refresh_again {
                    self.refresh_again = false;
                    self.schedule_refresh(app, 0, now);
                }
            }
        }
        if let Some(at) = self.pending_after {
            if now >= at {
                self.pending_after = None;
                self.refresh_pending(app);
            }
        }
        if let Some(at) = self.awaiting_until {
            if now >= at {
                self.awaiting_until = None;
                if self.awaiting_reply && !self.running {
                    self.awaiting_reply = false;
                }
            }
        }
        // Biztonsági lekérdezés: álló eseménysávnál ritka, válasz közben sűrűbb.
        let busy = self.running || self.awaiting_reply;
        if self.poll_at.is_none() {
            let wait = if self.events_alive && !busy {
                IDLE_MS
            } else if busy {
                POLL_BUSY_MS
            } else {
                POLL_RETRY_MS
            };
            self.poll_at = Some(instant_after(now, wait));
        }
        if let Some(at) = self.poll_at {
            if now >= at {
                self.poll_at = None;
                if !self.events_alive {
                    if !self.session_gone {
                        self.refresh_tail(app, POLL_TAIL_LIMIT);
                        self.refresh_run_state(app);
                        self.refresh_pending(app);
                    }
                } else if busy {
                    self.refresh_tail(app, POLL_TAIL_LIMIT);
                }
            }
        }
        self.next_deadline(now)
    }

    pub fn next_deadline(&self, now: Instant) -> Option<Instant> {
        let mut best: Option<Instant> = None;
        let mut consider = |t: Option<Instant>| {
            if let Some(t) = t {
                best = Some(match best {
                    Some(b) if b < t => b,
                    _ => t,
                });
            }
        };
        let mut relay = |t: Option<Instant>| {
            if let Some(t) = t {
                if t <= now {
                    consider(Some(now));
                } else {
                    consider(Some(t));
                }
            }
        };
        relay(self.live_render_at);
        relay(self.refresh_at);
        relay(self.pending_after);
        relay(self.poll_at);
        relay(self.awaiting_until);
        best
    }

    // -------------------------------------------------------------- események

    pub fn on_stream_event(&mut self, app: &mut App, event: Option<ServerEvent>) {
        let now = Instant::now();
        let Some(ev) = event else {
            self.events_alive = false;
            self.schedule_refresh(app, 0, now);
            return;
        };
        self.events_alive = true;
        if ev.session_id != self.session_id {
            return;
        }
        let data = ev.data.as_ref();
        match ev.event_type.as_str() {
            "session.text.delta" => {
                let id = net::data_str(data, "assistantMessageID");
                let ordinal = net::data_int(data, "ordinal", 0).max(0) as u32;
                let delta = net::data_str(data, "delta");
                if !id.trim().is_empty() && !delta.is_empty() {
                    self.live.delta(&id, ordinal, &delta);
                    if self.active_assistant_id.is_empty() {
                        self.active_assistant_id = id;
                    }
                    self.running = true;
                    if self.awaiting_reply {
                        self.awaiting_reply = false;
                        self.awaiting_until = None;
                    }
                    self.schedule_live_render(now);
                }
            }
            "session.text.started" => {
                let id = net::data_str(data, "assistantMessageID");
                if !id.trim().is_empty() {
                    self.active_assistant_id = id;
                }
                self.running = true;
            }
            "session.text.ended" => {
                let id = net::data_str(data, "assistantMessageID");
                let ordinal = net::data_int(data, "ordinal", 0).max(0) as u32;
                let text = net::data_str(data, "text");
                if !id.trim().is_empty() && !text.is_empty() {
                    self.live.set_text(&id, ordinal, &text);
                    self.schedule_live_render(now);
                }
                self.schedule_refresh(app, 200, now);
            }
            "session.step.started" | "session.step.first-token" => {
                let id = net::data_str(data, "assistantMessageID");
                if !id.trim().is_empty() {
                    self.active_assistant_id = id;
                }
                self.mark_running();
                self.schedule_refresh(app, 150, now);
            }
            "session.execution.started" | "session.inbox.enqueued" | "session.inbox.delivered" => {
                self.mark_running();
                self.schedule_refresh(app, 150, now);
            }
            "session.step.streamed"
            | "session.step.ended"
            | "session.tool.called"
            | "session.tool.success"
            | "session.tool.failed"
            | "session.tool.progress" => {
                self.running = true;
                self.schedule_refresh(app, 200, now);
            }
            "session.execution.succeeded"
            | "session.execution.failed"
            | "session.execution.interrupted"
            | "session.idle" => {
                self.running = false;
                self.awaiting_reply = false;
                self.awaiting_until = None;
                self.active_assistant_id.clear();
                self.schedule_refresh(app, 0, now);
            }
            "session.renamed" => {
                let new_title = net::data_str(data, "title");
                if !new_title.trim().is_empty() && new_title != self.title {
                    self.title = new_title.clone();
                    for item in app.sess.sessions.iter_mut() {
                        if item.id == self.session_id {
                            item.title = new_title.clone();
                        }
                    }
                }
            }
            "session.moved" => {
                let dir = data
                    .and_then(|d| d.get("location"))
                    .and_then(|l| l.get("directory"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                if !dir.trim().is_empty() && dir != self.directory {
                    self.directory = dir;
                }
                self.schedule_refresh(app, 100, now);
            }
            "session.deleted" => {
                self.handle_session_deleted(app);
            }
            "session.status" => {
                let st = data
                    .and_then(|d| d.get("status"))
                    .and_then(|s| s.get("type"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                match st {
                    "idle" => {
                        self.running = false;
                        self.awaiting_reply = false;
                        self.awaiting_until = None;
                        self.active_assistant_id.clear();
                        self.schedule_refresh(app, 0, now);
                    }
                    "busy" | "retry" => {
                        self.mark_running();
                        self.schedule_refresh(app, 0, now);
                    }
                    _ => {}
                }
            }
            "session.retry.scheduled" | "session.step.failed" => {
                self.mark_running();
                self.schedule_refresh(app, 150, now);
            }
            "session.inbox.cancelled"
            | "session.inbox.delivery.changed"
            | "session.metadata.updated"
            | "session.permissions" => {
                self.schedule_refresh(app, 100, now);
            }
            "form.created"
            | "form.replied"
            | "form.cancelled"
            | "permission.asked"
            | "permission.replied" => {
                self.refresh_pending(app);
            }
            _ => {}
        }
    }

    fn handle_session_deleted(&mut self, app: &mut App) {
        self.session_gone = true;
        self.live.clear();
        self.running = false;
        self.awaiting_reply = false;
        self.awaiting_until = None;
        self.active_assistant_id.clear();
        self.older_cursor = None;
        app.cache.remove(&self.session_id);
        self.rows = vec![ChatRow::Notice {
            key: "deleted".to_string(),
            text: s::SESSION_DELETED_NOTICE.to_string(),
            is_error: true,
        }];
        self.rows_dirty = false;
        self.panel = None;
        self.pending_text = None;
    }

    pub fn on_run_state(
        &mut self,
        _app: &mut App,
        session_id: &str,
        result: Result<Option<SessionSummary>, ApiError>,
    ) {
        if session_id != self.session_id || self.session_gone {
            return;
        }
        if let Ok(Some(info)) = result {
            if info.running != self.running {
                self.running = info.running;
            }
            if !info.title.trim().is_empty() {
                self.title = info.title;
            }
            if !info.directory.trim().is_empty() {
                self.directory = info.directory;
            }
        }
    }

    pub fn refresh_run_state(&mut self, app: &mut App) {
        if self.session_gone {
            return;
        }
        bg::spawn_run_state(
            app.prefs.host.clone(),
            app.prefs.token.clone(),
            self.session_id.clone(),
        );
    }

    // ------------------------------------------------------------ kérdéspanel

    pub fn refresh_pending(&mut self, app: &mut App) {
        if self.pending_loading || self.session_id.is_empty() || self.session_gone {
            return;
        }
        self.pending_loading = true;
        bg::spawn_pending(
            app.prefs.host.clone(),
            app.prefs.token.clone(),
            self.session_id.clone(),
        );
    }

    pub fn on_pending(
        &mut self,
        app: &mut App,
        session_id: &str,
        forms: Result<Vec<ChoiceForm>, ApiError>,
        perms: Result<Vec<PendingPermission>, ApiError>,
    ) {
        if session_id != self.session_id {
            return;
        }
        self.pending_loading = false;
        let now = Instant::now();
        for status in [perms.as_ref().err(), forms.as_ref().err()]
            .into_iter()
            .flatten()
            .map(|e| e.status)
        {
            if status == 401 {
                app.open_pairing_after_unauthorized();
                return;
            }
        }
        let all_permissions = perms.unwrap_or_default();
        let permissions: Vec<PendingPermission> = all_permissions
            .into_iter()
            .filter(|p| !self.suppressed_choices.contains(&p.id))
            .collect();

        if !permissions.is_empty() && app.prefs.auto_run_commands {
            for request in &permissions {
                self.suppressed_choices.insert(request.id.clone());
                bg::spawn_permission_reply(
                    app.prefs.host.clone(),
                    app.prefs.token.clone(),
                    self.session_id.clone(),
                    request.id.clone(),
                    "always",
                );
            }
            bg::spawn_pending_again(self.session_id.clone());
            self.schedule_refresh(app, 250, now);
            return;
        }

        if !permissions.is_empty() {
            let request = permissions[0].clone();
            let same = matches!(&self.panel, Some(Panel::Permission(p)) if p.id == request.id);
            if !same {
                self.show_permission(request);
            }
            return;
        }

        let all_forms = forms.unwrap_or_default();
        let forms: Vec<ChoiceForm> = all_forms
            .into_iter()
            .filter(|f| !self.suppressed_choices.contains(&f.id))
            .collect();
        if !forms.is_empty() {
            let form = forms[0].clone();
            let same = matches!(&self.panel, Some(Panel::Form(f)) if f.id == form.id);
            if !same {
                self.show_form(form);
            }
        } else if self.panel.is_some() {
            self.panel = None;
            self.busy = None;
            self.note.clear();
        }
    }

    pub fn on_pending_again(&mut self, app: &mut App, session_id: &str) {
        if session_id != self.session_id {
            return;
        }
        self.pending_loading = false;
        self.refresh_pending(app);
    }

    fn show_form(&mut self, form: ChoiceForm) {
        self.answers = choice::initial_answers(&form);
        self.custom_single.clear();
        self.custom_multi.clear();
        // A mező saját szövegei a kezdeti értékekből.
        for field in &form.fields {
            if field.hidden {
                continue;
            }
            let val = self.answers.get(&field.key).cloned().unwrap_or(Value::Null);
            match field.field_type.as_str() {
                "number" | "integer" => {
                    let text = match &val {
                        Value::Null => String::new(),
                        Value::String(t) => t.clone(),
                        other => other.to_string(),
                    };
                    self.custom_single.insert(field.key.clone(), text);
                }
                "multiselect" => {
                    let mut extra: Vec<String> = Vec::new();
                    if let Value::Array(items) = &val {
                        for item in items {
                            if let Some(t) = item.as_str() {
                                if t.trim().is_empty() {
                                    continue;
                                }
                                if !field.options.iter().any(|o| o.value == t) {
                                    extra.push(t.to_string());
                                }
                            }
                        }
                    }
                    if !extra.is_empty() {
                        let joined = extra.join(", ");
                        self.custom_multi.insert(field.key.clone(), joined);
                    } else {
                        self.custom_multi.insert(field.key.clone(), String::new());
                    }
                }
                "boolean" | "external" => {}
                _ => {
                    if field.options.is_empty() {
                        let text = match &val {
                            Value::Null => String::new(),
                            Value::String(t) => t.clone(),
                            other => other.to_string(),
                        };
                        self.custom_single.insert(field.key.clone(), text);
                    } else {
                        let is_option = field
                            .options
                            .iter()
                            .any(|o| choice::matches(&val, &Value::String(o.value.clone())));
                        let text = if is_option {
                            String::new()
                        } else {
                            match &val {
                                Value::Null => String::new(),
                                Value::String(t) => t.clone(),
                                other => other.to_string(),
                            }
                        };
                        if !text.is_empty() {
                            // Egyéni érték: az „Egyéb” opciót jelöljük.
                            self.answers.insert(
                                field.key.clone(),
                                Value::String(String::new()),
                            );
                            self.custom_single.insert(field.key.clone(), text);
                        }
                    }
                }
            }
        }
        self.panel = Some(Panel::Form(form));
        self.field_errors.clear();
        self.note.clear();
        self.busy = None;
        self.panel_scroll_to_top = true;
    }

    fn show_permission(&mut self, request: PendingPermission) {
        self.panel = Some(Panel::Permission(request));
        self.answers.clear();
        self.custom_single.clear();
        self.custom_multi.clear();
        self.field_errors.clear();
        self.note.clear();
        self.busy = None;
        self.panel_scroll_to_top = true;
    }

    /// A látható mezők jelenlegi értékei alapján összeállított válasz.
    pub fn submit_form(&mut self, app: &mut App) {
        let Some(Panel::Form(form)) = self.panel.clone() else {
            return;
        };
        if self.busy.is_some() {
            return;
        }
        let visible = choice::visible_fields(&form, &self.answers);
        match choice::build_answer(&form, &self.answers, &visible) {
            Ok(answer) => {
                self.field_errors.clear();
                self.note.clear();
                self.busy = Some(BusyKind::Send);
                bg::spawn_form_reply(
                    app.prefs.host.clone(),
                    app.prefs.token.clone(),
                    self.session_id.clone(),
                    form.id.clone(),
                    answer,
                );
            }
            Err(v) => {
                self.field_errors = v.field_errors;
                self.note = v.note;
                self.panel_scroll_to_top = true;
            }
        }
    }

    pub fn cancel_form(&mut self, app: &mut App) {
        let Some(Panel::Form(form)) = self.panel.clone() else {
            return;
        };
        if self.busy.is_some() {
            return;
        }
        self.busy = Some(BusyKind::Cancel);
        bg::spawn_form_cancel(
            app.prefs.host.clone(),
            app.prefs.token.clone(),
            self.session_id.clone(),
            form.id.clone(),
        );
    }

    pub fn reply_permission(&mut self, app: &mut App, decision: &'static str) {
        let Some(Panel::Permission(req)) = self.panel.clone() else {
            return;
        };
        if self.busy.is_some() {
            return;
        }
        self.busy = Some(if decision == "reject" {
            BusyKind::Reject
        } else {
            BusyKind::Send
        });
        bg::spawn_permission_reply(
            app.prefs.host.clone(),
            app.prefs.token.clone(),
            self.session_id.clone(),
            req.id.clone(),
            decision,
        );
    }

    pub fn on_form_replied(
        &mut self,
        app: &mut App,
        form_id: &str,
        result: Result<(), ApiError>,
        cancelled: bool,
    ) {
        let now = Instant::now();
        match result {
            Ok(()) => {
                self.suppressed_choices.insert(form_id.to_string());
                self.panel = None;
                self.busy = None;
                self.note.clear();
                if !cancelled {
                    self.start_waiting();
                }
                self.schedule_refresh(app, 400, now);
                self.pending_after = Some(instant_after(now, 700));
            }
            Err(e) => {
                self.busy = None;
                if e.status == 401 {
                    app.open_pairing_after_unauthorized();
                } else if e.status == 404 || e.status == 409 {
                    self.suppressed_choices.insert(form_id.to_string());
                    self.panel = None;
                    self.schedule_refresh(app, 300, now);
                } else {
                    self.note = if e.message.trim().is_empty() {
                        if cancelled {
                            s::PANEL_ERR_CANCEL.to_string()
                        } else {
                            s::PANEL_ERR_SEND.to_string()
                        }
                    } else {
                        e.message
                    };
                }
            }
        }
    }

    pub fn on_perm_replied(
        &mut self,
        app: &mut App,
        request_id: &str,
        result: Result<(), ApiError>,
    ) {
        let now = Instant::now();
        match result {
            Ok(()) => {
                self.suppressed_choices.insert(request_id.to_string());
                self.panel = None;
                self.busy = None;
                self.note.clear();
                self.schedule_refresh(app, 400, now);
                self.pending_after = Some(instant_after(now, 700));
            }
            Err(e) => {
                self.busy = None;
                if e.status == 401 {
                    app.open_pairing_after_unauthorized();
                } else if e.status == 404 || e.status == 409 {
                    self.suppressed_choices.insert(request_id.to_string());
                    self.panel = None;
                    self.schedule_refresh(app, 300, now);
                } else {
                    self.note = if e.message.trim().is_empty() {
                        s::PANEL_ERR_SEND.to_string()
                    } else {
                        e.message
                    };
                }
            }
        }
    }

    // ------------------------------------------------------------ küldés/stop

    pub fn send(&mut self, app: &mut App, raw: &str) {
        let text = raw.trim().to_string();
        if text.is_empty() || self.session_gone || self.session_id.is_empty() {
            return;
        }
        self.composer.clear();
        app.ime
            .set_active_text(&FieldId::Composer, "");
        self.pending_text = Some(text.clone());
        self.rows.push(ChatRow::User {
            key: "pending".to_string(),
            text: text.clone(),
        });
        self.scroll_to_bottom = true;
        self.start_waiting();
        bg::spawn_send(
            app.prefs.host.clone(),
            app.prefs.token.clone(),
            self.session_id.clone(),
            text,
        );
    }

    pub fn stop_run(&mut self, app: &mut App) {
        if self.session_id.is_empty() {
            return;
        }
        bg::spawn_interrupt(
            app.prefs.host.clone(),
            app.prefs.token.clone(),
            self.session_id.clone(),
        );
    }

    pub fn on_sent(&mut self, app: &mut App, session_id: &str, result: Result<(), ApiError>) {
        if session_id != self.session_id {
            return;
        }
        let now = Instant::now();
        match result {
            Ok(()) => self.schedule_refresh(app, 250, now),
            Err(e) => {
                if e.status == 401 {
                    app.open_pairing_after_unauthorized();
                    return;
                }
                self.end_waiting();
                self.pending_text = None;
                let text = if e.message.trim().is_empty() {
                    s::SENDING_FAILED.to_string()
                } else {
                    e.message
                };
                self.rows.push(ChatRow::Notice {
                    key: format!("err{}", now_millis()),
                    text,
                    is_error: true,
                });
                self.scroll_to_bottom = true;
            }
        }
    }

    pub fn on_interrupted(&mut self, app: &mut App, session_id: &str, _result: Result<(), ApiError>) {
        if session_id != self.session_id {
            return;
        }
        self.end_waiting();
        self.running = false;
        self.schedule_refresh(app, 200, Instant::now());
    }

    fn apply_commands_policy(&mut self, app: &mut App) {
        let sid = self.session_id.clone();
        if sid.is_empty() {
            return;
        }
        let allow = app.prefs.auto_run_commands;
        if self.commands_policy.get(&sid) == Some(&allow) {
            return;
        }
        self.commands_policy.insert(sid.clone(), allow);
        bg::spawn_policy(
            app.prefs.host.clone(),
            app.prefs.token.clone(),
            sid,
            allow,
        );
    }

    pub fn load_older(&mut self, app: &mut App) {
        if self.loading_older || self.loading_messages || self.session_gone {
            return;
        }
        let Some(cursor) = self.older_cursor.clone() else {
            return;
        };
        self.loading_older = true;
        bg::spawn_chat_older(
            app.prefs.host.clone(),
            app.prefs.token.clone(),
            self.session_id.clone(),
            cursor,
            false,
        );
    }

    fn fill_screen(&mut self, app: &mut App) {
        if self.fill_tries >= FILL_PAGES || self.session_gone {
            return;
        }
        if self.rows.len() >= MIN_ROWS_FOR_SCREEN {
            return;
        }
        let Some(cursor) = self.older_cursor.clone() else {
            return;
        };
        self.fill_tries += 1;
        bg::spawn_chat_older(
            app.prefs.host.clone(),
            app.prefs.token.clone(),
            self.session_id.clone(),
            cursor,
            true,
        );
    }

    // ------------------------------------------------ átnevezés/törlés dialógus

    pub fn open_rename_dialog(&mut self) {
        if self.busy_action || self.session_gone {
            return;
        }
        self.dialog = ChatDialog::Rename;
        self.dialog_field = self.title.clone();
        self.dialog_orig = self.title.clone();
        self.dialog_error.clear();
    }

    pub fn open_delete_dialog(&mut self) {
        if self.busy_action || self.session_gone {
            return;
        }
        self.dialog = ChatDialog::Delete;
        self.dialog_error.clear();
    }

    pub fn handle_dialog_result(&mut self, app: &mut App, res: DialogResult) {
        match res {
            DialogResult::None => {}
            DialogResult::Close => {
                app.ime.blur();
                self.dialog = ChatDialog::None;
                self.dialog_error.clear();
            }
            DialogResult::Rename(new_title) => {
                let t = new_title.trim().to_string();
                if t.is_empty() {
                    self.dialog_error = s::ERR_TITLE_MISSING.to_string();
                    return;
                }
                if t == self.title {
                    app.ime.blur();
                    self.dialog = ChatDialog::None;
                    return;
                }
                app.ime.blur();
                self.dialog = ChatDialog::None;
                self.busy_action = true;
                bg::spawn_rename(
                    app.prefs.host.clone(),
                    app.prefs.token.clone(),
                    self.session_id.clone(),
                    t,
                    true,
                );
            }
            DialogResult::Delete => {
                app.ime.blur();
                self.dialog = ChatDialog::None;
                self.busy_action = true;
                bg::spawn_delete(
                    app.prefs.host.clone(),
                    app.prefs.token.clone(),
                    self.session_id.clone(),
                    true,
                );
            }
        }
    }
}

use crate::net;
