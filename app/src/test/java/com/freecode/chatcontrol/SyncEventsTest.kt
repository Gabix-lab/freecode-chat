package com.freecode.chatcontrol

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * A lista élő szinkronjának eseményköre: a látható változásokat követi,
 * a szöveg- és gondolatfolyamokat viszont nem kéri (adatforgalom).
 */
class SyncEventsTest {

    @Test
    fun `a lista esemenyei tartalmazzak a valtozasokat`() {
        val types = SyncEvents.LIST_TYPES
        val needed = listOf(
            "session.created",
            "session.renamed",
            "session.deleted",
            "session.execution.started",
            "session.idle",
            "session.status",
            "project.updated"
        )
        for (type in needed) {
            assertTrue("hiányzik: $type", type in types)
        }
    }

    @Test
    fun `a lista nem keri a szoveg- es gondolatfolyamokat`() {
        val types = SyncEvents.LIST_TYPES
        assertFalse(types.any { it.endsWith(".delta") })
        assertFalse(types.any { it.startsWith("session.tool.") })
    }
}
