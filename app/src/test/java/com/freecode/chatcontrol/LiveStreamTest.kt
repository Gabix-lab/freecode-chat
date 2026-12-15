package com.freecode.chatcontrol

import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/**
 * Az élő (tokenenként érkező) válasz összegyűjtése és a megjelenítésbe
 * illesztése: a delták összeállnak, a szerver szövege nem duplázódik, és a
 * még nem mentett válasz is azonnal megjelenik.
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [30])
class LiveStreamTest {

    @Test
    fun `a deltak blokkonkent sorrendben allnak ossze`() {
        val live = LiveStream()
        live.delta("m1", 1, "második ")
        live.delta("m1", 0, "Első ")
        live.delta("m1", 0, "mondat.")
        live.delta("m1", 1, "blokk.")

        val snap = live.snapshot()!!
        assertEquals("Első mondat.", snap["m1"]!![0])
        assertEquals("második blokk.", snap["m1"]!![1])
    }

    @Test
    fun `a lezart szoveg felulirja a deltakat es a torles eltunteti`() {
        val live = LiveStream()
        live.delta("m1", 0, "részlet")
        live.setText("m1", 0, "Végleges szöveg.")
        assertEquals("Végleges szöveg.", live.snapshot()!!["m1"]!![0])

        live.remove("m1")
        assertTrue(live.isEmpty())
        assertNull(live.snapshot())
    }

    private fun assistantMessage(id: String, text: String, toolName: String = "shell"): JSONObject {
        val content = JSONArray()
        if (text.isNotEmpty()) {
            content.put(JSONObject().put("type", "text").put("text", text))
        }
        content.put(
            JSONObject()
                .put("type", "tool")
                .put("name", toolName)
                .put("state", JSONObject().put("status", "completed"))
        )
        return JSONObject()
            .put("id", id)
            .put("type", "assistant")
            .put("content", content)
    }

    private fun userMessage(id: String, text: String) = JSONObject()
        .put("id", id)
        .put("type", "user")
        .put("text", text)

    @Test
    fun `az elo szoveg a szerver regi szovege helyett jelenik meg`() {
        val raw = listOf(
            userMessage("u1", "Szia"),
            assistantMessage("m1", "Régi részlet")
        )
        val rows = SessionParser.parseMessagesFromList(
            raw,
            liveTexts = mapOf("m1" to mapOf(0 to "Most már teljes válasz."))
        )

        assertEquals(2, rows.size)
        val reply = rows[1] as ChatRow.Assistant
        assertEquals(listOf("Most már teljes válasz."), reply.texts)
        // Az eszközhívás megmarad az élő szöveg mellett is.
        assertEquals(1, reply.tools.size)
        assertEquals("shell", reply.tools[0].name)
    }

    @Test
    fun `a meg nem jelent valasz kulon buborekkent a lista vegere kerul`() {
        val raw = listOf(userMessage("u1", "Szia"))
        val rows = SessionParser.parseMessagesFromList(
            raw,
            liveTexts = mapOf("m-new" to mapOf(0 to "Éppen írom"))
        )

        assertEquals(2, rows.size)
        assertTrue(rows[0] is ChatRow.User)
        val reply = rows[1] as ChatRow.Assistant
        assertEquals("m-new", reply.key)
        assertEquals(listOf("Éppen írom"), reply.texts)
    }

    @Test
    fun `az elo szoveg bekerul a gyorsitotarba mentett uzenetekbe`() {
        val raw = listOf(userMessage("u1", "Szia"), assistantMessage("m1", ""))
        val patched = SessionParser.applyLive(
            raw,
            mapOf("m1" to mapOf(0 to "Kész válasz."))
        )

        val rows = SessionParser.parseMessagesFromList(patched)
        val reply = rows[1] as ChatRow.Assistant
        assertEquals(listOf("Kész válasz."), reply.texts)
    }
}
