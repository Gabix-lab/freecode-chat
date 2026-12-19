//! A szerver eseményeinek köre, amelyekre feliratkozunk, és a futáshoz
//! tartozó időzítési állandók.

/// A beszélgetéslistát érintő események (nem tartalmazza a szöveg- és
/// gondolatfolyamokat). Így az élő szinkron kevés adatot használ.
pub const LIST_TYPES: &[&str] = &[
    "session.created",
    "session.renamed",
    "session.moved",
    "session.metadata.updated",
    "session.archived",
    "session.unarchived",
    "session.deleted",
    "session.forked",
    "session.inbox.enqueued",
    "session.inbox.delivered",
    "session.inbox.cancelled",
    "session.inbox.delivery.changed",
    "session.execution.started",
    "session.execution.succeeded",
    "session.execution.failed",
    "session.execution.interrupted",
    "session.status",
    "session.idle",
    "session.retry.scheduled",
    "project.updated",
    "worktree.updated",
    "worktree.resolved",
];

/// A nyitott chat eseményei. A gondolatfolyam (reasoning.delta) nélkül
/// kevesebb adat jön, a válasz szövegét viszont tokenenként (delta) kapjuk.
pub const CHAT_EVENT_TYPES: &[&str] = &[
    "session.execution.started",
    "session.execution.succeeded",
    "session.execution.failed",
    "session.execution.interrupted",
    "session.inbox.enqueued",
    "session.inbox.delivered",
    "session.inbox.cancelled",
    "session.inbox.delivery.changed",
    "session.step.started",
    "session.step.first-token",
    "session.step.streamed",
    "session.step.ended",
    "session.step.failed",
    "session.text.started",
    "session.text.delta",
    "session.text.ended",
    "session.tool.called",
    "session.tool.progress",
    "session.tool.success",
    "session.tool.failed",
    "session.status",
    "session.retry.scheduled",
    "session.metadata.updated",
    "session.permissions",
    "session.renamed",
    "session.moved",
    "session.deleted",
    "session.idle",
    "form.created",
    "form.replied",
    "form.cancelled",
    "permission.asked",
    "permission.replied",
];

/// Ennyi üzenetet töltünk le a chat megnyitásakor.
pub const INITIAL_LIMIT: usize = 16;
/// Frissítéskor csak a legutóbbi pár üzenetet kérjük le.
pub const TAIL_LIMIT: usize = 2;
pub const POLL_TAIL_LIMIT: usize = 2;
/// Egy „korábbi üzenetek” kattintás ennyit tölt be.
pub const OLDER_LIMIT: usize = 20;
/// Ennél régebbi gyorsítótárnál több üzenetet kérünk le nyitáskor.
pub const CACHE_FRESH_MS: i64 = 10 * 60 * 1000;
/// Ennél többet nem tartunk a memóriában.
pub const MAX_KEPT: usize = 3000;
/// Ha kevés sor látszik, ennyi extra adagot töltünk be induláskor.
pub const FILL_PAGES: u32 = 1;
pub const MIN_ROWS_FOR_SCREEN: usize = 5;
/// Az élő delták kirajzolásának összevonási ideje.
pub const LIVE_RENDER_MS: u64 = 40;
/// Válasz közben a biztonsági lekérdezés ritmusa.
pub const POLL_BUSY_MS: u64 = 6000;
/// Ha az eseménysáv áll, ennyit várunk két próba között.
pub const POLL_RETRY_MS: u64 = 30_000;
pub const IDLE_MS: u64 = 60_000;
pub const RECONNECT_MS: u64 = 10_000;
pub const WAIT_FALLBACK_MS: i64 = 60_000;
/// Lista eseményváltozások összevonása.
pub const SYNC_GAP_MS: i64 = 120;

/// Milliszekundumos időpont most (a rendszerórától).
pub fn now_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}
