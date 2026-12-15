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

    fun parseMessagesFromList(items: List<JSONObject>, newestFirst: Boolean = false): List<ChatRow> =
        parseMessagesFromList(items, newestFirst, null)

    /**
     * A szolgáltatás üzenetlistáját emberi olvasásra szánt sorokká alakítja.
     * [newestFirst] esetén a lista legújabb elöl van, ezért fordítva dolgozzuk fel.
     *
     * [liveTexts]: az éppen érkező válasz szövege üzenetazonosítónként és
     * blokkonként. Ha egy üzenethez van élő szöveg, az szerepel a szerveren
     * már elmentett (esetleg régebbi) szöveg helyett – így a válasz azonnal,
     * tokenenként jelenik meg, és frissítéskor sem ugrik vissza.
     */
    fun parseMessagesFromList(
        items: List<JSONObject>,
        newestFirst: Boolean = false,
        liveTexts: Map<String, Map<Int, String>>? = null
    ): List<ChatRow> {
        val rows = ArrayList<ChatRow>()
        var current: ChatRow.Assistant? = null
        val seenLive = HashSet<String>()

        fun flush() {
            current?.let { if (!it.isEmpty) rows.add(it) }
            current = null
        }

        val count = items.size
        val indices = if (newestFirst) (count - 1 downTo 0) else (0 until count)
        for (i in indices) {
            val m = items[i]
            when (m.optString("type")) {
                "user" -> {
                    flush()
                    val text = m.optString("text")
                    if (text.isNotBlank()) {
                        rows.add(ChatRow.User(m.optString("id"), text))
                    }
                }

                "assistant" -> {
                    val id = m.optString("id")
                    val entry = current ?: ChatRow.Assistant(id).also { current = it }
                    val live = liveTexts?.get(id)
                    if (live != null) seenLive.add(id)
                    val content = m.optJSONArray("content") ?: JSONArray()
                    for (c in 0 until content.length()) {
                        val part = content.optJSONObject(c) ?: continue
                        when (part.optString("type")) {
                            "text" -> {
                                // Élő szöveg esetén a szerver régi szövege nem kell.
                                if (live == null) {
                                    val t = part.optString("text").trim()
                                    if (t.isNotEmpty()) entry.texts.add(t)
                                }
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
                    if (live != null) {
                        for ((_, block) in live.toSortedMap()) {
                            val t = block.trim()
                            if (t.isNotEmpty()) entry.texts.add(t)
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
        // Olyan élő válasz, amely még nem szerepel a szerver üzenetlistájában:
        // külön buborékként a lista végére kerül, hogy azonnal látszódjon.
        if (!liveTexts.isNullOrEmpty()) {
            for ((id, blocks) in liveTexts) {
                if (id in seenLive) continue
                val texts = blocks.toSortedMap().values
                    .map { it.trim() }
                    .filter { it.isNotEmpty() }
                if (texts.isEmpty()) continue
                flush()
                rows.add(ChatRow.Assistant(id).apply { this.texts.addAll(texts) })
            }
        }
        flush()
        return rows
    }

    /**
     * A szolgáltatás üzenetlistáját emberi olvasásra szánt sorokká alakítja.
     * [newestFirst] esetén a lista legújabb elöl van, ezért fordítva dolgozzuk fel.
     */
    fun parseMessages(json: JSONObject, newestFirst: Boolean = false): List<ChatRow> {
        val data = json.optJSONArray("data") ?: JSONArray()
        val items = ArrayList<JSONObject>(data.length())
        for (i in 0 until data.length()) {
            data.optJSONObject(i)?.let { items.add(it) }
        }
        return parseMessagesFromList(items, newestFirst)
    }

    /**
     * Az élő szöveget ráilleszti a nyers üzenetlistára (pl. gyorsítótárba
     * mentéskor): a már meglévő üzenet szövegrészeit lecseréli, a még nem
     * ismert üzenethez újat készít. A bemeneti listát nem módosítja.
     */
    fun applyLive(
        messages: List<JSONObject>,
        live: Map<String, Map<Int, String>>?
    ): List<JSONObject> {
        if (live.isNullOrEmpty()) return messages
        val result = ArrayList<JSONObject>(messages.size + live.size)
        val seen = HashSet<String>()
        for (msg in messages) {
            val id = msg.optString("id")
            val blocks = live[id]
            if (blocks == null || msg.optString("type") != "assistant") {
                result.add(msg)
                continue
            }
            seen.add(id)
            val content = JSONArray()
            val texts = blocks.entries.sortedBy { it.key }
                .map { it.value.trim() }.filter { it.isNotEmpty() }
            for (t in texts) content.put(JSONObject().put("type", "text").put("text", t))
            val oldContent = msg.optJSONArray("content")
            if (oldContent != null) {
                for (i in 0 until oldContent.length()) {
                    val part = oldContent.optJSONObject(i) ?: continue
                    if (part.optString("type") == "text") continue
                    content.put(part)
                }
            }
            val copy = JSONObject(msg.toString())
            copy.put("content", content)
            result.add(copy)
        }
        for ((id, blocks) in live) {
            if (id in seen) continue
            val texts = blocks.entries.sortedBy { it.key }
                .map { it.value.trim() }.filter { it.isNotEmpty() }
            if (texts.isEmpty()) continue
            val content = JSONArray()
            for (t in texts) content.put(JSONObject().put("type", "text").put("text", t))
            val msg = JSONObject()
                .put("id", id)
                .put("type", "assistant")
                .put("time", JSONObject().put("created", System.currentTimeMillis()))
                .put("content", content)
            result.add(msg)
        }
        return result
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
