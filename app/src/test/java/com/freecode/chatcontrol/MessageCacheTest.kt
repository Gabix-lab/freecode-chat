package com.freecode.chatcontrol

import androidx.test.core.app.ApplicationProvider
import android.content.Context
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/**
 * A beszélgetés-gyorsítótár ellenőrzése: a betöltött üzenetek megmaradnak,
 * újranyitáskor nem törlődnek, és törléskor eltűnnek.
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [30])
class MessageCacheTest {

    private val context: Context = ApplicationProvider.getApplicationContext()

    private fun message(id: String, text: String) = JSONObject()
        .put("id", id)
        .put("type", "user")
        .put("text", text)

    @Test
    fun `a betoltott beszelgetes megmarad es visszatoltodik`() {
        val id = "ses_cache_test_1"
        MessageCache.clear(context)

        val messages = listOf(message("m1", "elso"), message("m2", "masodik"))
        MessageCache.save(context, id, messages, olderCursor = "cursor-1")

        val cached = MessageCache.load(context, id)
        assertNotNull(cached)
        assertEquals(listOf("m1", "m2"), cached!!.messages.map { it.optString("id") })
        assertEquals("masodik", cached.messages[1].optString("text"))
        assertEquals("cursor-1", cached.olderCursor)
        assertTrue(cached.savedAt > 0L)
    }

    @Test
    fun `a lemezen is megmarad, nem csak a memoriaban`() {
        val id = "ses_cache_test_2"
        MessageCache.clear(context)

        MessageCache.save(context, id, listOf(message("a", "szoveg")), null)
        // Újraindítás után a memória üres; ilyenkor a lemezről kell jönnie.
        MessageCache.clearMemory()

        val cached = MessageCache.load(context, id)
        assertNotNull(cached)
        assertEquals("szoveg", cached!!.messages.single().optString("text"))
        assertNull(cached.olderCursor)
    }

    @Test
    fun `torles utan nem jon vissza`() {
        val id = "ses_cache_test_3"
        MessageCache.clear(context)

        MessageCache.save(context, id, listOf(message("x", "torolni")), null)
        MessageCache.remove(context, id)

        assertNull(MessageCache.load(context, id))
    }

    @Test
    fun `ures beszelgetest nem mentunk, hogy ne irja felul a jot`() {
        val id = "ses_cache_test_4"
        MessageCache.clear(context)

        MessageCache.save(context, id, listOf(message("elso", "megvan")), null)
        MessageCache.save(context, id, emptyList(), null)

        val cached = MessageCache.load(context, id)
        assertNotNull(cached)
        assertEquals("megvan", cached!!.messages.single().optString("text"))
    }

    @Test
    fun `a hatterben mentett beszelgetes is megmarad a lemezen`() {
        val id = "ses_cache_test_5"
        MessageCache.clear(context)

        MessageCache.save(context, id, listOf(message("b", "hatterszal")), null, background = true)
        // A memóriában azonnal elérhető.
        assertEquals("hatterszal", MessageCache.loadMemory(id)!!.messages.single().optString("text"))

        // A lemezre írás kicsit később fejeződik be.
        MessageCache.clearMemory()
        var cached: CachedChat? = null
        for (i in 0 until 50) {
            cached = MessageCache.load(context, id)
            if (cached != null) break
            Thread.sleep(20)
        }
        assertNotNull("A háttérben mentett fájl nem jelent meg", cached)
        assertEquals("hatterszal", cached!!.messages.single().optString("text"))
    }

    @Test
    fun `a torles a hatterben futo mentest is felulirja`() {
        val id = "ses_cache_test_6"
        MessageCache.clear(context)

        MessageCache.save(context, id, listOf(message("c", "torlendo")), null, background = true)
        MessageCache.remove(context, id)
        Thread.sleep(150)

        assertNull(MessageCache.load(context, id))
    }
}
