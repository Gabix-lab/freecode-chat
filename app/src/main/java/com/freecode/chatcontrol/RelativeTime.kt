package com.freecode.chatcontrol

import java.time.Instant
import java.time.ZoneId
import java.util.Locale

/**
 * A beszélgetéslistában látszó idő magyar szövege.
 *
 * Az Android beépített relatív ideje „0 perccel ezelőtt” formát ad, ami
 * zavaró. Itt az egy percen belüli friss beszélgetés „Most”, az ennél
 * régebbiek pedig természetes magyar alakban jelennek meg
 * („1 perccel ezelőtt”, „3 órával ezelőtt”, „2 nappal ezelőtt”), egy hét
 * után pedig a dátum.
 *
 * Tiszta függvény, hogy eszköz nélkül is tesztelhető legyen.
 */
object RelativeTime {

    private const val MINUTE = 60_000L
    private const val HOUR = 60 * MINUTE
    private const val DAY = 24 * HOUR

    /**
     * [updatedAt] időpont szövege a [now] pillanathoz képest.
     * Ismeretlen (0) időpontnál üres szöveg; jövőbeli időpontnál „Most”.
     */
    fun format(updatedAt: Long, now: Long = System.currentTimeMillis()): String {
        if (updatedAt <= 0L) return ""

        val diff = now - updatedAt
        // Egy percen belül (vagy enyhe óraeltérésnél) még „Most” történt.
        if (diff < MINUTE) return "Most"

        if (diff < HOUR) {
            val minutes = diff / MINUTE
            return if (minutes == 1L) "1 perccel ezelőtt" else "$minutes perccel ezelőtt"
        }

        if (diff < DAY) {
            val hours = diff / HOUR
            return if (hours == 1L) "1 órával ezelőtt" else "$hours órával ezelőtt"
        }

        if (diff < 7 * DAY) {
            val days = diff / DAY
            return if (days == 1L) "1 nappal ezelőtt" else "$days nappal ezelőtt"
        }

        return dateOf(updatedAt)
    }

    /** A helyi idő szerinti dátum, pl. 2026. 12. 09. */
    private fun dateOf(millis: Long): String {
        val date = Instant.ofEpochMilli(millis)
            .atZone(ZoneId.systemDefault())
            .toLocalDate()
        return String.format(
            Locale.ROOT,
            "%04d. %02d. %02d.",
            date.year,
            date.monthValue,
            date.dayOfMonth
        )
    }
}
