//! Teszt-injektáló csatorna: a telefonon egy csak helyi (127.0.0.1) TCP porton
//! figyelünk, és az `adb forward`-on keresztül küldött parancsokat valódi
//! érintés-/görgetés-/szövegbeviteli eseményekké alakítjuk.
//!
//! Azért kell, mert a MIUI (nem rootolt telefonon) letiltja az
//! `adb shell input tap`-ot (`INJECT_EVENTS`). Így a felületet az app saját
//! eseményfolyamán keresztül lehet vezérelni.
//!
//! Protokoll (soronként egy parancs, a válasz `ok ...` vagy `err ...`):
//!   tap X Y                 – koppintás képernyő-képpontban (screencap koordináta)
//!   long X Y [ms]           – hosszú nyomás (alapból 1000 ms)
//!   drag X0 Y0 X1 Y1 [ms]   – húzás/görgetés (alapból 350 ms)
//!   text SZÖVEG             – beszúrás az aktív szövegmezőbe (\\n, \\t, \\\\ escape)
//!   settext SZÖVEG          – az aktív mező tartalmának cseréje
//!   clear                   – az aktív mező törlése
//!   info                    – állapot (nézet, ppp, képernyő, aktív mező)

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{self, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Event, Modifiers, PointerButton, Pos2, TouchDeviceId, TouchId, TouchPhase,
};

use crate::ime::FieldId;
use crate::App;

/// Alapértelmezett helyi port (az `adb forward tcp:47123 tcp:47123` ehhez köt).
pub const DEFAULT_PORT: u16 = 47123;

const TOUCH_DEVICE: TouchDeviceId = TouchDeviceId(0x6672_6565); // "free"
const TOUCH_ID: TouchId = TouchId(1);

struct Incoming {
    line: String,
    reply: Sender<String>,
}

enum Phase {
    Press,
    Move,
    Release,
}

struct Step {
    at: Instant,
    phase: Phase,
    pos: Pos2,
}

struct Gesture {
    steps: VecDeque<Step>,
}

struct State {
    incoming: VecDeque<Incoming>,
    out_events: Vec<Event>,
    gestures: Vec<Gesture>,
    notes: VecDeque<String>,
}

static STATE: OnceLock<Mutex<State>> = OnceLock::new();

fn state() -> &'static Mutex<State> {
    STATE.get_or_init(|| {
        Mutex::new(State {
            incoming: VecDeque::new(),
            out_events: Vec::new(),
            gestures: Vec::new(),
            notes: VecDeque::new(),
        })
    })
}

/// Rövid diagnosztikai napló (az `info` válaszban jelenik meg).
pub fn note(msg: impl Into<String>) {
    if let Ok(mut st) = state().lock() {
        if st.notes.len() >= 16 {
            st.notes.pop_front();
        }
        st.notes.push_back(msg.into());
    }
}

/// Az egui plugin, ami a sorba tett eseményeket a nyers bemenetbe fűzi.
struct InjectPlugin;

impl egui::Plugin for InjectPlugin {
    fn debug_name(&self) -> &'static str {
        "freecode_test_input"
    }

    fn input_hook(&mut self, _ctx: &egui::Context, input: &mut egui::RawInput) {
        if let Ok(mut st) = state().lock() {
            if !st.out_events.is_empty() {
                input.events.append(&mut st.out_events);
            }
        }
    }
}

/// A plugin és a TCP-figyelő elindítása. Az `App::new` hívja egyszer.
pub fn install(ctx: &egui::Context) {
    ctx.add_plugin(InjectPlugin);

    let port = std::env::var("FREECODE_TEST_INPUT_PORT")
        .ok()
        .and_then(|v| v.trim().parse::<u16>().ok())
        .or_else(|| crate::platform::launch_extra("input_port").trim().parse::<u16>().ok())
        .unwrap_or(DEFAULT_PORT);
    let ctx_for_listener = ctx.clone();
    let _ = std::thread::Builder::new()
        .name("testinput-listener".to_string())
        .spawn(move || listen(port, ctx_for_listener));
}

fn listen(port: u16, ctx: egui::Context) {
    let listener = match TcpListener::bind(("127.0.0.1", port)) {
        Ok(l) => l,
        Err(_) => return,
    };
    for stream in listener.incoming() {
        let Ok(stream) = stream else { continue };
        let ctx = ctx.clone();
        let _ = std::thread::Builder::new()
            .name("testinput-conn".to_string())
            .spawn(move || serve_conn(stream, ctx));
    }
}

fn serve_conn(stream: TcpStream, ctx: egui::Context) {
    let _ = stream.set_nodelay(true);
    let Ok(reader_stream) = stream.try_clone() else { return };
    let mut reader = BufReader::new(reader_stream);
    let mut writer = stream;
    let mut line = String::new();
    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {}
            Err(_) => break,
        }
        let text = line.trim_end_matches(['\r', '\n']).trim();
        if text.is_empty() {
            continue;
        }
        let (tx, rx) = mpsc::channel::<String>();
        let queued = {
            match state().lock() {
                Ok(mut st) => {
                    st.incoming.push_back(Incoming {
                        line: text.to_string(),
                        reply: tx,
                    });
                    true
                }
                Err(_) => false,
            }
        };
        let response = if !queued {
            "err state".to_string()
        } else {
            // A feldolgozás a következő frame `logic` lépésében történik.
            ctx.request_repaint();
            match rx.recv_timeout(Duration::from_secs(4)) {
                Ok(r) => r,
                Err(_) => "err timeout".to_string(),
            }
        };
        if writeln!(writer, "{response}").is_err() {
            break;
        }
        let _ = writer.flush();
    }
}

/// A sorba állított parancsok feldolgozása és a gesztusok léptetése.
/// Az `App::logic` hívja minden frame-ben. Visszaadja, mikor esedékes a
/// következő lépés (repaint-időzítéshez).
pub fn tick(app: &mut App, ctx: &egui::Context, now: Instant) -> Option<Instant> {
    let ppp = ctx.pixels_per_point().max(0.5);

    // Beérkezett parancsok.
    let incoming: Vec<Incoming> = match state().lock() {
        Ok(mut st) => st.incoming.drain(..).collect(),
        Err(_) => Vec::new(),
    };
    for item in incoming {
        let reply = handle_command(app, ctx, ppp, now, &item.line);
        let _ = item.reply.send(reply);
    }

    // Futó gesztusok léptetése.
    let mut next_due: Option<Instant> = None;
    let mut need_repaint = false;
    if let Ok(mut st) = state().lock() {
        let gestures = std::mem::take(&mut st.gestures);
        let mut remaining = Vec::with_capacity(gestures.len());
        for mut g in gestures {
            while let Some(step) = g.steps.front() {
                if step.at > now + Duration::from_millis(2) {
                    break;
                }
                let step = g.steps.pop_front().unwrap();
                emit_step(&mut st.out_events, &step);
                need_repaint = true;
            }
            if let Some(next) = g.steps.front() {
                // A hosszú nyomás érzékeléséhez (egui `long_touched`) a nyomvatartás
                // alatt is kellenek frame-ek, ezért 50 ms-onként ébresztünk.
                let wake = next.at.min(now + Duration::from_millis(50));
                next_due = Some(match next_due {
                    Some(cur) => cur.min(wake),
                    None => wake,
                });
                remaining.push(g);
            }
        }
        st.gestures = remaining;
    }
    if need_repaint {
        ctx.request_repaint();
    } else if let Some(at) = next_due {
        ctx.request_repaint_after(at.saturating_duration_since(Instant::now()));
    }
    next_due
}

fn parse_f32(tok: Option<&str>) -> Option<f32> {
    tok?.parse::<f32>().ok().filter(|v| v.is_finite())
}

fn parse_u64(tok: Option<&str>) -> Option<u64> {
    tok?.parse::<u64>().ok()
}

fn pt(x: f32, y: f32, ppp: f32) -> Pos2 {
    Pos2::new(x / ppp, y / ppp)
}

fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => out.push('\r'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn split_cmd(line: &str) -> (&str, &str) {
    let trimmed = line.trim_start();
    match trimmed.find(char::is_whitespace) {
        Some(idx) => (&trimmed[..idx], &trimmed[idx..]),
        None => (trimmed, ""),
    }
}

fn handle_command(app: &mut App, ctx: &egui::Context, ppp: f32, now: Instant, line: &str) -> String {
    let (cmd, rest) = split_cmd(line);
    let cmd_l = cmd.to_ascii_lowercase();
    let tokens: Vec<&str> = rest.split_whitespace().collect();
    // A `text`/`settext` után a szöveg a parancs utáni első elválasztótól
    // kezdődik (a további szóközök már a szöveg részei).
    let payload = rest
        .strip_prefix(' ')
        .or_else(|| rest.strip_prefix('\t'))
        .unwrap_or(rest);
    match cmd_l.as_str() {
        "tap" | "click" => {
            let (Some(x), Some(y)) = (parse_f32(tokens.first().copied()), parse_f32(tokens.get(1).copied())) else {
                return "err usage: tap X Y".to_string();
            };
            schedule_tap(pt(x, y, ppp), Duration::from_millis(60), now);
            "ok".to_string()
        }
        "long" | "longpress" => {
            let (Some(x), Some(y)) = (parse_f32(tokens.first().copied()), parse_f32(tokens.get(1).copied())) else {
                return "err usage: long X Y [ms]".to_string();
            };
            let hold = parse_u64(tokens.get(2).copied()).unwrap_or(1000).clamp(900, 30000);
            schedule_tap(pt(x, y, ppp), Duration::from_millis(hold), now);
            "ok".to_string()
        }
        "drag" | "swipe" => {
            let (Some(x0), Some(y0), Some(x1), Some(y1)) = (
                parse_f32(tokens.first().copied()),
                parse_f32(tokens.get(1).copied()),
                parse_f32(tokens.get(2).copied()),
                parse_f32(tokens.get(3).copied()),
            ) else {
                return "err usage: drag X0 Y0 X1 Y1 [ms]".to_string();
            };
            let ms = parse_u64(tokens.get(4).copied()).unwrap_or(350).clamp(80, 10000);
            schedule_drag(pt(x0, y0, ppp), pt(x1, y1, ppp), ms, now);
            "ok".to_string()
        }
        "text" => apply_text(app, &unescape(payload), false),
        "settext" => apply_text(app, &unescape(payload), true),
        "clear" => apply_text(app, "", true),
        "info" => format!("ok {}", info_string(app, ctx, ppp)),
        "rows" => rows_debug(app),
        other => format!("err unknown command: {other}"),
    }
}

fn apply_text(app: &mut App, text: &str, replace: bool) -> String {
    let Some(id) = app.ime.active.clone() else {
        return "err no_field (koppints egy szovegmezore)".to_string();
    };
    let new_text = if replace {
        text.to_string()
    } else {
        let mut t = app.ime.text.clone();
        t.push_str(text);
        t
    };
    app.ime.set_active_text(&id, &new_text);
    // A mező a következő frame-ben átveszi az `ime.text`-et.
    format!("ok len={}", new_text.chars().count())
}

fn field_name(id: &FieldId) -> String {
    match id {
        FieldId::Host => "host".to_string(),
        FieldId::Code => "code".to_string(),
        FieldId::Search => "search".to_string(),
        FieldId::Composer => "composer".to_string(),
        FieldId::Folder => "folder".to_string(),
        FieldId::Rename => "rename".to_string(),
        FieldId::FormText { key, custom } => {
            format!("form:{}{}", key, if *custom { ":custom" } else { "" })
        }
    }
}

fn info_string(app: &App, ctx: &egui::Context, ppp: f32) -> String {
    let r = ctx.content_rect();
    let usable = app.usable_rect(ctx);
    let screen = match app.screen {
        crate::Screen::Pairing => "pairing",
        crate::Screen::Sessions => "sessions",
        crate::Screen::Chat => "chat",
    };
    let active = app
        .ime
        .active
        .as_ref()
        .map(field_name)
        .unwrap_or_else(|| "none".to_string());
    let log = match state().lock() {
        Ok(st) => st.notes.iter().cloned().collect::<Vec<_>>().join("|"),
        Err(_) => String::new(),
    };
    format!(
        "screen={screen} view={:.0}x{:.0} px={:.0}x{:.0} ppp={:.2} usable={:.0},{:.0},{:.0},{:.0} active={} text_len={} ime_px={} top_px={} bottom_px={} rows={} raw={} running={} awaiting={} loading={} panel={} sid={} log={}",
        r.width(),
        r.height(),
        r.width() * ppp,
        r.height() * ppp,
        ppp,
        usable.min.x,
        usable.min.y,
        usable.max.x,
        usable.max.y,
        active,
        app.ime.text.chars().count(),
        app.ime_px,
        app.inset_top_px,
        app.inset_bottom_px,
        app.chat.rows.len(),
        app.chat.raw_messages.len(),
        app.chat.running,
        app.chat.awaiting_reply,
        app.chat.loading_messages,
        app.chat.panel.is_some(),
        app.chat.session_id,
        log,
    )
}

/// A megjelenített sorok tartalmának rövid kiírása (hibakereséshez).
fn rows_debug(app: &App) -> String {
    let c = &app.chat;
    let mut out = format!(
        "ok pending_text={:?} known={} live={:?} raw={}",
        c.pending_text,
        c.known_assistant_keys.len(),
        c.live.ids(),
        c.raw_messages.len()
    );
    for (i, row) in c.rows.iter().enumerate() {
        out.push('\n');
        match row {
            freecode_core::models::ChatRow::User { key, text } => {
                out.push_str(&format!("{i} U key={key} len={} text={:?}", text.chars().count(), text.chars().take(40).collect::<String>()));
            }
            freecode_core::models::ChatRow::Assistant { key, texts, tools } => {
                out.push_str(&format!("{i} A key={key} texts={} tools={}", texts.len(), tools.len()));
                for t in texts {
                    out.push_str(&format!(" t(len={}, {:?})", t.chars().count(), t.chars().take(30).collect::<String>()));
                }
                for t in tools.iter().rev().take(5).rev() {
                    out.push_str(&format!(" [{}:{}:d{}]", t.name, t.status, t.detail.chars().count()));
                }
            }
            freecode_core::models::ChatRow::Notice { key, text, is_error } => {
                out.push_str(&format!("{i} N key={key} err={is_error} len={}", text.chars().count()));
            }
            freecode_core::models::ChatRow::Typing => out.push_str(&format!("{i} T")),
        }
    }
    out
}

fn schedule_tap(pos: Pos2, hold: Duration, now: Instant) {
    let mut steps = VecDeque::new();
    steps.push_back(Step {
        at: now,
        phase: Phase::Press,
        pos,
    });
    steps.push_back(Step {
        at: now + hold,
        phase: Phase::Release,
        pos,
    });
    if let Ok(mut st) = state().lock() {
        st.gestures.push(Gesture { steps });
    }
}

fn schedule_drag(from: Pos2, to: Pos2, ms: u64, now: Instant) {
    let duration = Duration::from_millis(ms);
    let steps_count = (ms / 16).max(2);
    let mut steps = VecDeque::new();
    steps.push_back(Step {
        at: now,
        phase: Phase::Press,
        pos: from,
    });
    for i in 1..=steps_count {
        let t = i as f32 / steps_count as f32;
        let p = Pos2::new(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t);
        let at = now + Duration::from_millis((ms as f32 * t) as u64);
        steps.push_back(Step {
            at,
            phase: Phase::Move,
            pos: p,
        });
    }
    steps.push_back(Step {
        at: now + duration + Duration::from_millis(40),
        phase: Phase::Release,
        pos: to,
    });
    if let Ok(mut st) = state().lock() {
        st.gestures.push(Gesture { steps });
    }
}

fn emit_step(out: &mut Vec<Event>, step: &Step) {
    let pos = step.pos;
    match step.phase {
        Phase::Press => {
            out.push(Event::Touch {
                device_id: TOUCH_DEVICE,
                id: TOUCH_ID,
                phase: TouchPhase::Start,
                pos,
                force: None,
            });
            out.push(Event::PointerMoved(pos));
            out.push(Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            });
        }
        Phase::Move => {
            out.push(Event::Touch {
                device_id: TOUCH_DEVICE,
                id: TOUCH_ID,
                phase: TouchPhase::Move,
                pos,
                force: None,
            });
            out.push(Event::PointerMoved(pos));
        }
        Phase::Release => {
            out.push(Event::Touch {
                device_id: TOUCH_DEVICE,
                id: TOUCH_ID,
                phase: TouchPhase::End,
                pos,
                force: None,
            });
            out.push(Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::default(),
            });
            out.push(Event::PointerGone);
        }
    }
}
