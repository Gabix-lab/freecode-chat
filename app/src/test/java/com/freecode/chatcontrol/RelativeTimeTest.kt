package com.freecode.chatcontrol

import org.junit.Assert.assertEquals
import org.junit.Test
import java.time.LocalDate
import java.time.ZoneId

/** A lista időfeliratának ellenőrzése („Most”, percek, órák, napok, dátum). */
class RelativeTimeTest {

    private val now = 1_800_000_000_000L

    private fun ago(millis: Long): String = RelativeTime.format(now - millis, now)

    @Test
    fun `egy percen belul Most jelenik meg`() {
        assertEquals("Most", ago(0))
        assertEquals("Most", ago(30_000))
        assertEquals("Most", ago(59_999))
    }

    @Test
    fun `jovobeli idopontnal is Most jelenik meg`() {
        assertEquals("Most", RelativeTime.format(now + 5_000, now))
    }

    @Test
    fun `egy perc utan normalis magyar alak`() {
        assertEquals("1 perccel ezelőtt", ago(60_000))
        assertEquals("1 perccel ezelőtt", ago(119_999))
        assertEquals("2 perccel ezelőtt", ago(120_000))
        assertEquals("59 perccel ezelőtt", ago(59 * 60_000L))
    }

    @Test
    fun `orak es napok`() {
        assertEquals("1 órával ezelőtt", ago(60 * 60_000L))
        assertEquals("5 órával ezelőtt", ago(5 * 60 * 60_000L))
        assertEquals("1 nappal ezelőtt", ago(24 * 60 * 60_000L))
        assertEquals("6 nappal ezelőtt", ago(6 * 24 * 60 * 60_000L))
    }

    @Test
    fun `egy het utan datum`() {
        val date = LocalDate.of(2026, 12, 1)
        val at = date.atStartOfDay(ZoneId.systemDefault()).toInstant().toEpochMilli()
        val now = at + 8 * 24 * 60 * 60_000L

        assertEquals("2026. 12. 01.", RelativeTime.format(at, now))
    }

    @Test
    fun `ismeretlen idopont ures`() {
        assertEquals("", RelativeTime.format(0L, now))
        assertEquals("", RelativeTime.format(-5L, now))
    }
}
