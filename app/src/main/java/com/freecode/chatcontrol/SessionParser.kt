package com.freecode.chatcontrol

import org.json.JSONArray
import org.json.JSONObject

/** Egy beszélgetés a bal oldali listához. */
data class SessionSummary(
    val id: String,
    val title: String,
    val directory: String,
    val updatedAt: Long,
    val running: Boolean,
    /** A beszélgetés engedélyszabálya mindent enged (nincs külön engedélykérés). */
    val allowAll: Boolean = false,
    /** A gépen beállított ügynök és modell; új beszélgetésnél ezt adjuk át. */
    val agent: String = "",
    val modelProvider: String = "",
    val modelId: String = "",
    /** A projekt azonosítója a gépen; ez köti a beszélgetést a gyökérmappához. */
    val projectID: String = ""
)

/** Egy eszközhívás összefoglalója a chatben. */
data class ToolRow(
    val name: String,
    val status: String,
    val detail: String
) {
    val isRunning: Boolean get() = status == "running" || status == "streaming"
    val isError: Boolean get() = status == "error"
}

/** A chatben megjelenő sorok. */
sealed class ChatRow {
    abstract val key: String

    data class User(
        override val key: String,
        val text: String
    ) : ChatRow()

    data class Assistant(
        override val key: String,
        val texts: MutableList<String> = mutableListOf(),
        val tools: MutableList<ToolRow> = mutableListOf()
    ) : ChatRow() {
        val isEmpty: Boolean get() = texts.isEmpty() && tools.isEmpty()
    }

    data class Notice(
        override val key: String,
        val text: String,
        val isError: Boolean = false
    ) : ChatRow()

    /** A válaszra váró, animált sor a lista alján. */
    data class Typing(
        override val key: String = "typing"
    ) : ChatRow()
}

object SessionParser {

    fun parseSessions(json: JSONObject): List<SessionSummary> {
        val data = json.optJSONArray("data") ?: JSONArray()
        val result = ArrayList<SessionSummary>(data.length())
        for (i in 0 until data.length()) {
            val s = data.optJSONObject(i) ?: continue
            val time = s.optJSONObject("time") ?: JSONObject()
            val busy = time.optLong("busy", 0L)
            val idle = time.optLong("idle", 0L)
            val dir = s.optJSONObject("location")?.optString("directory").orEmpty()
            val model = s.optJSONObject("model")
            result.add(
                SessionSummary(
                    id = s.optString("id"),
                    title = s.optString("title").ifBlank { "Névtelen beszélgetés" },
                    directory = dir,
                    updatedAt = time.optLong("updated", time.optLong("created", 0L)),
                    running = busy > idle,
                    allowAll = isAllowAll(s.opt("permissions")),
                    agent = s.optString("agent"),
                    modelProvider = model?.optString("providerID").orEmpty(),
                    modelId = model?.optString("id").orEmpty(),
                    projectID = s.optString("projectID")
                )
            )
        }
        return result
    }

    /** Igaz, ha a szabálylista gyakorlatilag mindent enged. */
    fun isAllowAll(permissions: Any?): Boolean {
        val rules = when (permissions) {
            is JSONArray -> permissions
            is JSONObject -> JSONArray().put(permissions)
            else -> return false
        }
        if (rules.length() == 0) return false
        var hasWildcardAllow = false
        for (i in 0 until rules.length()) {
            val rule = rules.optJSONObject(i) ?: return false
            val effect = rule.optString("effect")
            if (effect != "allow") return false
            val action = rule.optString("action")
            val resource = rule.optString("resource")
            if (action == "*" && resource == "*") hasWildcardAllow = true
        }
        return hasWildcardAllow
    }

    fun parseMessagesFromList(items: List<JSONObject>, newestFirst: Boolean = false): List<ChatRow> {
        val json = JSONObject().put("data", JSONArray(items))
        return parseMessages(json, newestFirst)
    }

    /**
     * A szolgáltatás üzenetlistáját emberi olvasásra szánt sorokká alakítja.
     * [newestFirst] esetén a lista legújabb elöl van, ezért fordítva dolgozzuk fel.
     */
    fun parseMessages(json: JSONObject, newestFirst: Boolean = false): List<ChatRow> {
        val data = json.optJSONArray("data") ?: JSONArray()
        val indices = if (newestFirst) (data.length() - 1 downTo 0).toList() else (0 until data.length()).toList()
        val rows = ArrayList<ChatRow>()
        var current: ChatRow.Assistant? = null

        fun flush() {
            current?.let { if (!it.isEmpty) rows.add(it) }
            current = null
        }

        for (i in indices) {
            val m = data.optJSONObject(i) ?: continue
            when (m.optString("type")) {
                "user" -> {
                    flush()
                    val text = m.optString("text")
                    if (text.isNotBlank()) {
                        rows.add(ChatRow.User(m.optString("id"), text))
                    }
                }

                "assistant" -> {
                    val entry = current ?: ChatRow.Assistant(m.optString("id")).also { current = it }
                    val content = m.optJSONArray("content") ?: JSONArray()
                    for (c in 0 until content.length()) {
                        val part = content.optJSONObject(c) ?: continue
                        when (part.optString("type")) {
                            "text" -> {
                                val t = part.optString("text").trim()
                                if (t.isNotEmpty()) entry.texts.add(t)
                            }

                            "tool" -> {
                                val state = part.optJSONObject("state") ?: JSONObject()
                                entry.tools.add(
                                    ToolRow(
                                        name = part.optString("name", "tool"),
                                        status = state.optString("status", ""),
                                        detail = toolDetail(part.optString("name"), state.optJSONObject("input"))
                                    )
                                )
                            }
                        }
                    }
                }

                "idle" -> {
                    flush()
                    if (m.optString("outcome") == "failed") {
                        val err = m.optJSONObject("error")?.optString("message").orEmpty()
                        rows.add(
                            ChatRow.Notice(
                                key = m.optString("id"),
                                text = err.ifBlank { "A futás hibával állt le." },
                                isError = true
                            )
                        )
                    }
                }

                "system" -> {
                    // rendszerüzenetek nem kellenek a telefonra
                }
            }
        }
        flush()
        return rows
    }

    /**
     * A projektek gyökérmappái: azonosító -> útvonal. A gép ezek szerint
     * csoportosítja a beszélgetéseket, ezért a telefon is ezt használja.
     * Ha a válasz hibás vagy üres, üres térkép jön (ilyenkor a mappa
     * útvonala alapján csoportosítunk).
     */
    fun parseProjectRoots(raw: String): Map<String, String> {
        val result = LinkedHashMap<String, String>()
        try {
            val array = JSONArray(raw)
            for (i in 0 until array.length()) {
                val project = array.optJSONObject(i) ?: continue
                val id = project.optString("id").trim()
                val canonical = project.optString("canonical").trim()
                if (id.isNotEmpty() && canonical.isNotEmpty()) result[id] = canonical
            }
        } catch (_: Exception) {
            // marad az üres térkép
        }
        return result
    }

    private fun toolDetail(name: String, input: JSONObject?): String {
        if (input == null) return ""
        val candidates = when (name) {
            "shell", "bash" -> listOf("command", "description")
            "read", "write", "edit" -> listOf("filePath", "path", "file")
            "grep" -> listOf("pattern")
            "glob", "list" -> listOf("pattern", "path")
            "webfetch" -> listOf("url")
            "task" -> listOf("description")
            else -> listOf("filePath", "path", "command", "description", "pattern", "url", "query")
        }
        for (key in candidates) {
            val v = input.optString(key).orEmpty().trim()
            if (v.isNotEmpty()) {
                val singleLine = v.replace("\r", "").replace("\n", " ⏎ ")
                return if (singleLine.length > 90) singleLine.take(90) + "…" else singleLine
            }
        }
        return ""
    }
}
