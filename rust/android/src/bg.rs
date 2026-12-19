//! Háttérfeladatok: tokio futásidejű hálózati kérések és eseménysávok.
//! A kész eredményeket `Ev` üzenetként küldik a felület felé.

use std::collections::HashMap;
use std::future::Future;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::OnceLock;
use std::time::Duration;

use freecode_core::cache;
use freecode_core::choice::{ChoiceForm, PendingPermission};
use freecode_core::events::RECONNECT_MS;
use freecode_core::models::{ApiError, MessagesPage, ServerEvent, SessionSummary};
use freecode_core::session_parser;
use serde_json::Value;
use tokio::sync::watch;

use crate::net;
use crate::platform;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PageKind {
    Initial,
    Tail(usize),
    Older,
    Fill,
    RefreshTail(usize),
}

pub enum Ev {
    Pair(Result<String, ApiError>),
    Resolve(Result<String, ApiError>),
    Sessions(Result<(Vec<SessionSummary>, HashMap<String, String>), ApiError>),
    ListStream(Option<ServerEvent>),
    ChatStream {
        session_id: String,
        event: Option<ServerEvent>,
    },
    ChatPage {
        session_id: String,
        kind: PageKind,
        result: Result<MessagesPage, ApiError>,
    },
    RunState {
        session_id: String,
        result: Result<Option<SessionSummary>, ApiError>,
    },
    Pending {
        session_id: String,
        forms: Result<Vec<ChoiceForm>, ApiError>,
        perms: Result<Vec<PendingPermission>, ApiError>,
    },
    PendingAgain {
        session_id: String,
    },
    Created {
        result: Result<SessionSummary, ApiError>,
        directory: String,
    },
    Sent {
        session_id: String,
        result: Result<(), ApiError>,
    },
    Interrupted {
        session_id: String,
        result: Result<(), ApiError>,
    },
    FormReplied {
        session_id: String,
        form_id: String,
        result: Result<(), ApiError>,
    },
    FormCancelled {
        session_id: String,
        form_id: String,
        result: Result<(), ApiError>,
    },
    PermReplied {
        session_id: String,
        request_id: String,
        result: Result<(), ApiError>,
    },
    Renamed {
        session_id: String,
        title: String,
        from_chat: bool,
        result: Result<(), ApiError>,
    },
    Deleted {
        session_id: String,
        from_chat: bool,
        result: Result<(), ApiError>,
    },
}

static RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
static TX: OnceLock<Sender<Ev>> = OnceLock::new();
static CTX: OnceLock<eframe::egui::Context> = OnceLock::new();

pub fn init(ctx: eframe::egui::Context) -> Receiver<Ev> {
    let (tx, rx) = mpsc::channel();
    let _ = TX.set(tx);
    let _ = CTX.set(ctx);
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .thread_name("freecode-net")
        .build();
    if let Ok(rt) = rt {
        let _ = RT.set(rt);
    }
    rx
}

pub fn post(ev: Ev) {
    if let Some(tx) = TX.get() {
        let _ = tx.send(ev);
    }
    if let Some(c) = CTX.get() {
        c.request_repaint();
    }
}

pub fn spawn<F>(fut: F)
where
    F: Future<Output = Ev> + Send + 'static,
{
    if let Some(rt) = RT.get() {
        rt.spawn(async move {
            let ev = fut.await;
            post(ev);
        });
    }
}

pub fn spawn_silent<F>(fut: F)
where
    F: Future<Output = ()> + Send + 'static,
{
    if let Some(rt) = RT.get() {
        rt.spawn(fut);
    }
}

// ----------------------------------------------------------------- kérések

pub fn spawn_pair(host: String, code: String) {
    spawn(async move {
        Ev::Pair(net::pair(&host, &code).await)
    });
}

pub fn spawn_resolve(host: String, token: String) {
    spawn(async move {
        Ev::Resolve(if token.trim().is_empty() {
            Err(ApiError::new(401, "Nincs mentett kapcsolat."))
        } else {
            net::resolve_base(&host, &token).await
        })
    });
}

pub fn spawn_sessions(host: String, token: String, cache_dir: PathBuf, deleted: Vec<String>) {
    spawn(async move {
        let api = net::Api::new(&host, &token);
        let s_fut = api.list_sessions_raw(100);
        let r_fut = async {
            api.list_project_roots_raw().await.unwrap_or_default()
        };
        let (s_res, r_raw) = tokio::join!(s_fut, r_fut);
        let result = match s_res {
            Ok(s_raw) => {
                let parsed = tokio::task::spawn_blocking(move || {
                    let parsed = serde_json::from_str::<Value>(&s_raw);
                    let mut value = parsed.as_ref().ok().cloned();
                    if !deleted.is_empty() {
                        if let Some(arr) = value.as_mut().and_then(|v| v.get_mut("data")).and_then(|d| d.as_array_mut()) {
                            arr.retain(|s| {
                                let id = s.get("id").and_then(|x| x.as_str()).unwrap_or("");
                                !deleted.iter().any(|d| d == id)
                            });
                        }
                    }
                    let sessions = match &value {
                        Some(v) => session_parser::parse_sessions(v),
                        None => Vec::new(),
                    };
                    let roots = session_parser::parse_project_roots(&r_raw);
                    let saved = match (parsed.is_err(), deleted.is_empty(), &value) {
                        (false, false, Some(v)) => v.to_string(),
                        _ => s_raw,
                    };
                    let _ = cache::save_list(&cache_dir, &saved, &r_raw);
                    (sessions, roots)
                })
                .await;
                match parsed {
                    Ok(pair) => Ok(pair),
                    Err(_) => Err(ApiError::new(0, "Hiba a lista feldolgozásakor.")),
                }
            }
            Err(e) => Err(e),
        };
        Ev::Sessions(result)
    });
}

pub fn spawn_chat_page(host: String, token: String, session_id: String, kind: PageKind) {
    spawn(async move {
        let api = net::Api::new(&host, &token);
        let result = match kind {
            PageKind::Initial => api.message_page(&session_id, freecode_core::events::INITIAL_LIMIT, Some("desc"), None).await,
            PageKind::Tail(n) | PageKind::RefreshTail(n) => {
                api.message_page(&session_id, n.max(1), Some("desc"), None).await
            }
            PageKind::Older => {
                let _ = &session_id;
                Err(ApiError::new(500, "Hiányzó kurzor."))
            }
            PageKind::Fill => Err(ApiError::new(500, "Hiányzó kurzor.")),
        };
        Ev::ChatPage {
            session_id,
            kind,
            result,
        }
    });
}

pub fn spawn_chat_older(host: String, token: String, session_id: String, cursor: String, fill: bool) {
    spawn(async move {
        let api = net::Api::new(&host, &token);
        let result = api
            .message_page(&session_id, freecode_core::events::OLDER_LIMIT, None, Some(&cursor))
            .await;
        Ev::ChatPage {
            session_id,
            kind: if fill { PageKind::Fill } else { PageKind::Older },
            result,
        }
    });
}

pub fn spawn_run_state(host: String, token: String, session_id: String) {
    spawn(async move {
        let api = net::Api::new(&host, &token);
        let result = api.session_info(&session_id).await;
        Ev::RunState { session_id, result }
    });
}

/// A parancsok automatikus futtatásának érvényesítése a beszélgetésen.
pub fn spawn_policy(host: String, token: String, session_id: String, allow: bool) {
    spawn_silent(async move {
        let api = net::Api::new(&host, &token);
        if let Ok(Some(info)) = api.session_info(&session_id).await {
            if info.allow_all != allow {
                let _ = api.set_auto_run(&session_id, allow).await;
            }
        }
    });
}

pub fn spawn_pending(host: String, token: String, session_id: String) {
    spawn(async move {
        let api = net::Api::new(&host, &token);
        let forms_fut = api.pending_forms(&session_id);
        let perms_fut = api.pending_permissions(&session_id);
        let (forms, perms) = tokio::join!(forms_fut, perms_fut);
        Ev::Pending {
            session_id,
            forms,
            perms,
        }
    });
}

/// Az auto-run miatt „mindig” válaszok elküldése után rövid szünettel újra kérünk.
pub fn spawn_pending_again(session_id: String) {
    spawn(async move {
        tokio::time::sleep(Duration::from_millis(500)).await;
        Ev::PendingAgain { session_id }
    });
}

pub fn spawn_create(host: String, token: String, title: String, directory: String, template: Option<SessionSummary>) {
    spawn(async move {
        let api = net::Api::new(&host, &token);
        let result = api.create_session(&title, &directory, template.as_ref()).await;
        Ev::Created { result, directory }
    });
}

pub fn spawn_send(host: String, token: String, session_id: String, text: String) {
    spawn(async move {
        let api = net::Api::new(&host, &token);
        let result = api.send_prompt(&session_id, &text).await;
        Ev::Sent { session_id, result }
    });
}

pub fn spawn_interrupt(host: String, token: String, session_id: String) {
    spawn(async move {
        let api = net::Api::new(&host, &token);
        let result = api.interrupt(&session_id).await;
        Ev::Interrupted { session_id, result }
    });
}

pub fn spawn_form_reply(host: String, token: String, session_id: String, form_id: String, answer: Value) {
    spawn(async move {
        let api = net::Api::new(&host, &token);
        let result = api.reply_form(&session_id, &form_id, &answer).await;
        Ev::FormReplied {
            session_id,
            form_id,
            result,
        }
    });
}

pub fn spawn_form_cancel(host: String, token: String, session_id: String, form_id: String) {
    spawn(async move {
        let api = net::Api::new(&host, &token);
        let result = api.cancel_form(&session_id, &form_id).await;
        Ev::FormCancelled {
            session_id,
            form_id,
            result,
        }
    });
}

pub fn spawn_permission_reply(host: String, token: String, session_id: String, request_id: String, decision: &'static str) {
    spawn(async move {
        let api = net::Api::new(&host, &token);
        let result = api.reply_permission(&session_id, &request_id, decision).await;
        Ev::PermReplied {
            session_id,
            request_id,
            result,
        }
    });
}

pub fn spawn_rename(host: String, token: String, session_id: String, title: String, from_chat: bool) {
    spawn(async move {
        let api = net::Api::new(&host, &token);
        let result = api.rename_session(&session_id, &title).await;
        Ev::Renamed {
            session_id,
            title,
            from_chat,
            result,
        }
    });
}

pub fn spawn_delete(host: String, token: String, session_id: String, from_chat: bool) {
    spawn(async move {
        let api = net::Api::new(&host, &token);
        let result = api.delete_session(&session_id).await;
        Ev::Deleted {
            session_id,
            from_chat,
            result,
        }
    });
}

// ------------------------------------------------------------- eseménysávok

#[derive(Clone, Copy)]
pub enum StreamScope {
    List,
    Chat,
}

pub struct StreamCtl {
    cancel: Option<watch::Sender<bool>>,
    pub running: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
}

impl StreamCtl {
    pub fn new() -> Self {
        Self {
            cancel: None,
            running: None,
        }
    }

    pub fn is_running(&self) -> bool {
        self.running
            .as_ref()
            .map(|r| r.load(std::sync::atomic::Ordering::Relaxed))
            .unwrap_or(false)
    }

    pub fn stop(&mut self) {
        if let Some(tx) = self.cancel.take() {
            let _ = tx.send(true);
        }
        self.running = None;
    }

    pub fn start(&mut self, scope: StreamScope, host: String, token: String, session_id: Option<String>) {
        self.stop();
        let (tx, rx) = watch::channel(false);
        let running = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
        self.cancel = Some(tx);
        self.running = Some(running.clone());
        let rt = match RT.get() {
            Some(r) => r,
            None => return,
        };
        rt.spawn(async move {
            run_stream(scope, host, token, session_id, rx, running).await;
        });
    }
}

async fn run_stream(
    scope: StreamScope,
    host: String,
    token: String,
    session_id: Option<String>,
    mut cancel: watch::Receiver<bool>,
    running: std::sync::Arc<std::sync::atomic::AtomicBool>,
) {
    let types: &[&str] = match scope {
        StreamScope::List => freecode_core::events::LIST_TYPES,
        StreamScope::Chat => freecode_core::events::CHAT_EVENT_TYPES,
    };
    let sid = session_id.unwrap_or_default();
    macro_rules! emit {
        ($ev:expr) => {{
            match scope {
                StreamScope::List => post(Ev::ListStream($ev)),
                StreamScope::Chat => post(Ev::ChatStream {
                    session_id: sid.clone(),
                    event: $ev,
                }),
            }
        }};
    }
    loop {
        if *cancel.borrow() || !platform::app_visible() {
            break;
        }
        let (etx, mut erx) = tokio::sync::mpsc::unbounded_channel::<ServerEvent>();
        let fut = net::stream_events(&host, &token, types, etx);
        tokio::pin!(fut);
        let mut tick = tokio::time::interval(Duration::from_secs(2));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        tick.tick().await;
        loop {
            tokio::select! {
                _ = &mut fut => break,
                ev = erx.recv() => {
                    if let Some(e) = ev {
                        emit!(Some(e));
                    }
                }
                _ = tick.tick() => {
                    if !platform::app_visible() {
                        running.store(false, std::sync::atomic::Ordering::Relaxed);
                        return;
                    }
                }
                changed = cancel.changed() => {
                    if changed.is_err() || *cancel.borrow() {
                        running.store(false, std::sync::atomic::Ordering::Relaxed);
                        return;
                    }
                }
            }
        }
        while let Ok(e) = erx.try_recv() {
            emit!(Some(e));
        }
        if *cancel.borrow() {
            break;
        }
        emit!(None);
        // Újracsatlakozás előtti várakozás (vagy leállítás).
        tokio::select! {
            _ = tokio::time::sleep(Duration::from_millis(RECONNECT_MS)) => {}
            changed = cancel.changed() => {
                if changed.is_err() || *cancel.borrow() {
                    break;
                }
            }
        }
    }
    running.store(false, std::sync::atomic::Ordering::Relaxed);
}
