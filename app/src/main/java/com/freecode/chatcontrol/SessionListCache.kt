package com.freecode.chatcontrol

import android.content.Context
import org.json.JSONObject
import java.io.File

/**
 * A beszélgetéslista és a projektgyökerek utolsó ismert állapota.
 *
 * A lista megnyitásakor azonnal a mentett tartalom jelenik meg, közben a
 * friss adatok a háttérben töltődnek be – így nincs üres képernyő és várakozás.
 */
object SessionListCache {

    private const val FILE_NAME = "sessions_cache.json"
    private const val VERSION = 1

    data class Snapshot(
        val sessionsRaw: String,
        val rootsRaw: String,
        val savedAt: Long
    )

    fun load(context: Context): Snapshot? {
        val file = File(context.cacheDir, FILE_NAME)
        if (!file.isFile) return null
        return runCatching {
            val root = JSONObject(file.readText())
            if (root.optInt("v", 0) != VERSION) return null
            val sessions = root.optString("sessions")
            if (sessions.isBlank()) return null
            Snapshot(
                sessionsRaw = sessions,
                rootsRaw = root.optString("roots"),
                savedAt = root.optLong("savedAt", 0L)
            )
        }.getOrNull()
    }

    fun save(context: Context, sessionsRaw: String, rootsRaw: String) {
        if (sessionsRaw.isBlank()) return
        runCatching {
            val root = JSONObject()
                .put("v", VERSION)
                .put("savedAt", System.currentTimeMillis())
                .put("sessions", sessionsRaw)
                .put("roots", rootsRaw)
            File(context.cacheDir, FILE_NAME).writeText(root.toString())
        }
    }

    fun clear(context: Context) {
        runCatching { File(context.cacheDir, FILE_NAME).delete() }
    }
}
