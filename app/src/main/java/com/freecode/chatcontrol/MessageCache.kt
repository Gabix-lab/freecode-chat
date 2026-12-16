package com.freecode.chatcontrol

import android.content.Context
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.security.MessageDigest

/** Egy beszélgetés elmentett állapota: a betöltött üzenetek és a folytatási kurzor. */
data class CachedChat(
    val messages: List<JSONObject>,
    val olderCursor: String?,
    /** Mikor mentettük el (ez alapján döntjük el, mennyit kérjünk le). */
    val savedAt: Long = 0L
)

/**
 * A már betöltött beszélgetések gyorsítótára.
 *
 * A cél, hogy egy beszélgetés újranyitásakor ne törlődjön ki és ne
 * töltődjön le újra minden: azonnal a korábban betöltött üzenetek
 * jelennek meg, a háttérben pedig csak a legutóbbi pár üzenetet kérjük
 * le. A gyorsítótár memóriában és a telefonon is megmarad, így az app
 * újraindítása után is azonnal látszik a tartalom.
 *
 * A fájlok a saját (belső) gyorsítótár-mappában vannak, és összesen
 * néhány MB-ot foglalnak; a legrégebben használt beszélgetések fájlja
 * törlődik, ha sok gyűlne össze.
 */
object MessageCache {

    private const val VERSION = 1
    private const val DIR_NAME = "chat_cache"

    /** Ennyi beszélgetés marad a lemezen; a legrégebben használt törlődik. */
    private const val MAX_FILES = 15

    /** A gyorsítótár összes mérete; e fölött a legrégebbi fájlok mennek. */
    private const val MAX_BYTES = 12L * 1024 * 1024

    /** Memóriában ennyi beszélgetést tartunk gyorsan elérhetően. */
    private const val MAX_MEMORY = 6

    private val memory = object : LinkedHashMap<String, CachedChat>(8, 0.75f, true) {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<String, CachedChat>?): Boolean =
            size > MAX_MEMORY
    }

    /**
     * A fájlműveletek egyetlen háttérszálon futnak, így az írások sorrendje
     * megmarad, és a főszál nem vár a lemezre.
     */
    private val fileExecutor = java.util.concurrent.Executors.newSingleThreadExecutor { runnable ->
        Thread(runnable, "freecode-cache").apply { isDaemon = true }
    }

    /**
     * Beszélgetésenkénti verziószám: minden mentés és törlés növeli. Egy
     * korábban sorba állított írás csak akkor fut le, ha azóta nem történt
     * újabb mentés, törlés vagy teljes ürítés.
     */
    private val tokenLock = Any()
    private val tokens = HashMap<String, Long>()

    /** Csak a memóriában lévő példány (gyors, fájlolvasás nélkül); ha nincs, null. */
    fun loadMemory(sessionId: String): CachedChat? {
        if (sessionId.isBlank()) return null
        return memory[sessionId]
    }

    /** A korábban elmentett állapot, ha van; különben null. */
    fun load(context: Context, sessionId: String): CachedChat? {
        if (sessionId.isBlank()) return null
        memory[sessionId]?.let { return it }

        val file = fileFor(context, sessionId)
        if (!file.isFile) return null

        val cached = runCatching { read(file) }.getOrNull()
        if (cached == null || cached.messages.isEmpty()) {
            file.delete()
            return null
        }
        memory[sessionId] = cached
        // A legutóbbi használat ideje dönti el, melyik fájl maradjon meg.
        file.setLastModified(System.currentTimeMillis())
        return cached
    }

    /**
     * Elmenti a beszélgetés jelenlegi állapotát. Üres listát nem mentünk,
     * hogy egy hibás betöltés ne írja felül a jó gyorsítótárat.
     *
     * [background] = true esetén a memória azonnal frissül, a fájlba írás
     * pedig egy háttérszálon történik, hogy a főszál ne akadjon meg.
     * Sorban álló írások közül csak a legfrissebb készül el, és a törölt
     * beszélgetés fájlja sem jelenik meg újra.
     */
    fun save(
        context: Context,
        sessionId: String,
        messages: List<JSONObject>,
        olderCursor: String?,
        background: Boolean = false
    ) {
        if (sessionId.isBlank() || messages.isEmpty()) return

        val snapshot = CachedChat(messages.toList(), olderCursor, System.currentTimeMillis())
        memory[sessionId] = snapshot
        val token = synchronized(tokenLock) {
            val next = (tokens[sessionId] ?: 0L) + 1L
            tokens[sessionId] = next
            next
        }
        val appContext = context.applicationContext
        val write = {
            val current = synchronized(tokenLock) { tokens[sessionId] == token }
            if (current) runCatching { writeFile(appContext, sessionId, snapshot) }
        }
        if (background) {
            fileExecutor.execute { write() }
        } else {
            write()
        }
    }

    private fun writeFile(context: Context, sessionId: String, snapshot: CachedChat) {
        val file = fileFor(context, sessionId)
        file.parentFile?.mkdirs()
        file.writeText(encode(snapshot))
        file.setLastModified(System.currentTimeMillis())
        prune(file.parentFile)
    }

    /** A beszélgetés törlésekor a gyorsítótár is törlődik. */
    fun remove(context: Context, sessionId: String) {
        memory.remove(sessionId)
        synchronized(tokenLock) {
            tokens[sessionId] = (tokens[sessionId] ?: 0L) + 1L
        }
        runCatching { fileFor(context, sessionId).delete() }
        fileExecutor.execute {
            runCatching { fileFor(context, sessionId).delete() }
        }
    }

    /** Minden gyorsítótár törlése (pl. kapcsolat törlésekor). */
    fun clear(context: Context) {
        memory.clear()
        synchronized(tokenLock) {
            for (key in tokens.keys) tokens[key] = (tokens[key] ?: 0L) + 1L
        }
        runCatching { dirFor(context).deleteRecursively() }
        fileExecutor.execute {
            runCatching { dirFor(context).deleteRecursively() }
        }
    }

    /** Csak a memóriabeli példányok eldobása (teszthez / újraindítás után). */
    internal fun clearMemory() {
        memory.clear()
    }

    // --- belső ---

    private fun dirFor(context: Context) = File(context.cacheDir, DIR_NAME)

    private fun fileFor(context: Context, sessionId: String): File {
        val digest = MessageDigest.getInstance("SHA-1")
            .digest(sessionId.toByteArray(Charsets.UTF_8))
            .joinToString("") { "%02x".format(it) }
        return File(dirFor(context), "$digest.json")
    }

    private fun encode(cached: CachedChat): String {
        val root = JSONObject()
        root.put("v", VERSION)
        root.put("cursor", cached.olderCursor.orEmpty())
        root.put("savedAt", cached.savedAt)
        val array = JSONArray()
        cached.messages.forEach { array.put(it) }
        root.put("messages", array)
        return root.toString()
    }

    private fun read(file: File): CachedChat? {
        val root = JSONObject(file.readText())
        if (root.optInt("v", 0) != VERSION) return null
        val cursor = root.optString("cursor").takeIf { it.isNotBlank() }
        val savedAt = root.optLong("savedAt", 0L)
        val array = root.optJSONArray("messages") ?: return null
        val messages = ArrayList<JSONObject>(array.length())
        for (i in 0 until array.length()) {
            array.optJSONObject(i)?.let { messages.add(it) }
        }
        return CachedChat(messages, cursor, savedAt)
    }

    /** Régi vagy túl nagy gyorsítótár-fájlok törlése, hogy ne hízzon el. */
    private fun prune(dir: File?) {
        if (dir == null) return
        val files = dir.listFiles { f -> f.isFile && f.name.endsWith(".json") } ?: return

        var total = files.sumOf { it.length() }
        val byAge = files.sortedBy { it.lastModified() }
        var index = 0
        while (byAge.size - index > MAX_FILES || total > MAX_BYTES) {
            if (index >= byAge.size) break
            total -= byAge[index].length()
            byAge[index].delete()
            index++
        }
    }
}
