package com.freecode.chatcontrol

import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/**
 * A chat-sor építő ellenőrzése: a szerverről jött üzenetekből ugyanazt a
 * sorlistát adja, mint a régi feldolgozás, és az élő szöveg csak az érintett
 * buborékot építi újra.
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [30])
class ChatRowBuilderTest {

    private fun user(id: String, text: String) = JSONObject()
        .put("id", id)
        .put("type", "user")
        .put("text", text)

    private fun assistant(id: String, text: String, tool: String? = null): JSONObject {
        val content = JSONArray()
        if (text.isNotEmpty()) content.put(JSONObject().put("type", "text").put("text", text))
        if (tool != null) {
            content.put(
                JSONObject()
                    .put("type", "tool")
                    .put("name", tool)
                    .put("state", JSONObject().put("status", "completed"))
            )
        }
        return JSONObject()
            .put("id", id)
            .put("type", "assistant")
            .put("content", content)
    }

    private fun idle(id: String, outcome: String, error: String? = null): JSONObject {
        val obj = JSONObject().put("id", id).put("type", "idle").put("outcome", outcome)
        if (error != null) {
            obj.put("error", JSONObject().put("message", error))
        }
        return obj
    }

    private fun sample(): List<JSONObject> = listOf(
        user("u1", "Szia"),
        assistant("a1", "Első válasz", "shell"),
        user("u2", "Még egy kérdés"),
        assistant("a2", "Második válasz"),
        idle("i1", "failed", "Elszállt a futás")
    )

    @Test
    fun `ugyanazt a sorlistat adja mint a szerver feldolgozo`() {
        val raw = sample()
        val builder = ChatRowBuilder()
        builder.setMessages(raw)

        val expected = SessionParser.parseMessagesFromList(raw)
        assertEquals(expected, builder.rows())
    }

    @Test
    fun `fordított sorrendben is ugyanazt adja`() {
        val raw = sample().reversed()
        val builder = ChatRowBuilder()
        builder.setMessages(raw, newestFirst = true)

        assertEquals(SessionParser.parseMessagesFromList(raw, newestFirst = true), builder.rows())
    }

    @Test
    fun `az elo szoveg csak az erintett buborekot frissiti`() {
        val raw = sample()
        val builder = ChatRowBuilder()
        builder.setMessages(raw)

        val base = builder.rows()
        val live = builder.rows(mapOf("a2" to mapOf(0 to "Élő szöveg")))

        // Az első kérdés sora ugyanaz a példány marad (nem épül újra).
        assertSame(base[0], live[0])
        val first = live[1] as ChatRow.Assistant
        assertSame(base[1], first)
        assertEquals("Élő szöveg", (live[3] as ChatRow.Assistant).texts.single())
        // A hibaüzenet a végén marad.
        assertTrue(live.last() is ChatRow.Notice)
    }

    @Test
    fun `az elo szoveg a regi szerver szoveg helyett jelenik meg es az eszkoz megmarad`() {
        val raw = listOf(user("u1", "Szia"), assistant("a1", "Régi részlet", "shell"))
        val builder = ChatRowBuilder()
        builder.setMessages(raw)

        val live = builder.rows(mapOf("a1" to mapOf(0 to "Most már teljes válasz.")))
        val reply = live[1] as ChatRow.Assistant
        assertEquals(listOf("Most már teljes válasz."), reply.texts)
        assertEquals(1, reply.tools.size)
        assertEquals("shell", reply.tools[0].name)
    }

    @Test
    fun `a meg nem jelent valasz a lista vegere kerul`() {
        val raw = listOf(user("u1", "Szia"))
        val builder = ChatRowBuilder()
        builder.setMessages(raw)

        val live = builder.rows(mapOf("m-new" to mapOf(0 to "Éppen írom")))
        assertEquals(2, live.size)
        val reply = live[1] as ChatRow.Assistant
        assertEquals("m-new", reply.key)
        assertEquals(listOf("Éppen írom"), reply.texts)
    }

    @Test
    fun `üres élő válasz nem jelenít meg üres buborékot`() {
        val builder = ChatRowBuilder()
        builder.setMessages(listOf(user("u1", "Szia")))
        val live = builder.rows(mapOf("m-new" to mapOf(0 to "   ")))
        assertEquals(1, live.size)
        assertNull(live.firstOrNull { it is ChatRow.Assistant })
    }
}
