package com.freecode.chatcontrol

/**
 * A szerver eseményeinek azon köre, amelyek a beszélgetéslistát érintik.
 *
 * Szándékosan nem tartalmazza a szöveg- és gondolatfolyamokat (delta):
 * a lista csak akkor változik, ha új, átnevezett, törölt vagy más mappába
 * tett beszélgetés van, illetve ha egy futás elindul vagy véget ér. Így
 * az élő szinkron kevés adatot használ, mégis azonnal frissül.
 */
object SyncEvents {

    val LIST_TYPES = listOf(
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
        "worktree.resolved"
    )
}
