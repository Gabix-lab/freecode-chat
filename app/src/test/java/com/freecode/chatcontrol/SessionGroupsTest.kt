package com.freecode.chatcontrol

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** A mappánkénti csoportosítás logikáját ellenőrzi eszköz nélkül. */
class SessionGroupsTest {

    private fun session(
        id: String,
        directory: String,
        updatedAt: Long,
        title: String = id
    ) = SessionSummary(
        id = id,
        title = title,
        directory = directory,
        updatedAt = updatedAt,
        running = false
    )

    @Test
    fun `mappankent csoportosit, a legfrissebb csoport elol`() {
        val groups = SessionGroups.from(
            listOf(
                session("a", "C:\\projektek\\Alfa", 100),
                session("b", "C:\\projektek\\Beta", 300),
                session("c", "C:\\projektek\\Alfa", 200)
            )
        )

        assertEquals(2, groups.size)
        assertEquals("Beta", groups[0].name)
        assertEquals(1, groups[0].sessions.size)
        assertEquals("Alfa", groups[1].name)
        assertEquals(listOf("c", "a"), groups[1].sessions.map { it.id })
    }

    @Test
    fun `a csoporton belul a legfrissebb beszelgetes van elol`() {
        val groups = SessionGroups.from(
            listOf(
                session("regi", "C:\\projekt", 10),
                session("uj", "C:\\projekt", 90),
                session("kozep", "C:\\projekt", 50)
            )
        )

        assertEquals(listOf("uj", "kozep", "regi"), groups.single().sessions.map { it.id })
        assertEquals(90, groups.single().updatedAt)
    }

    @Test
    fun `a perjel es a zaro elvalaszto nem szakitja szet a csoportot`() {
        val groups = SessionGroups.from(
            listOf(
                session("a", "C:/Users/User/projekt", 10),
                session("b", "C:\\Users\\User\\projekt\\", 20),
                session("c", "C:\\Users\\User\\projekt", 30)
            )
        )

        assertEquals(1, groups.size)
        assertEquals(3, groups.single().sessions.size)
        assertEquals("projekt", groups.single().name)
        assertEquals("C:\\Users\\User", groups.single().parent)
    }

    @Test
    fun `mappa nelkuli beszelgetesek kulon csoportba kerulnek`() {
        val groups = SessionGroups.from(
            listOf(
                session("a", "", 10),
                session("b", "   ", 20),
                session("c", "C:\\projekt", 30)
            ),
            unfiledName = "Nincs mappa"
        )

        assertEquals(2, groups.size)
        assertEquals("C:\\projekt", groups[0].key)
        assertEquals("projekt", groups[0].name)
        val unfiled = groups.last()
        assertEquals("Nincs mappa", unfiled.name)
        assertEquals("", unfiled.parent)
        assertEquals(SessionGroups.UNFILED_KEY, unfiled.key)
        assertEquals(2, unfiled.sessions.size)
    }

    @Test
    fun `nev es szulomappa a teljes utvonalbol`() {
        assertEquals("projekt", SessionGroups.nameOf("C:\\Users\\User\\Documents\\projekt"))
        assertEquals("C:\\Users\\User\\Documents", SessionGroups.parentOf("C:\\Users\\User\\Documents\\projekt"))
        assertEquals("C:\\", SessionGroups.parentOf("C:\\projekt"))
        assertEquals("C:", SessionGroups.nameOf("C:\\"))
        assertEquals("", SessionGroups.parentOf("C:\\"))
        assertTrue(SessionGroups.parentOf("projekt").isEmpty())
    }

    @Test
    fun `ures lista ures csoportlistat ad`() {
        assertTrue(SessionGroups.from(emptyList()).isEmpty())
    }
}
