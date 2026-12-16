package com.freecode.chatcontrol

import org.json.JSONArray
import org.json.JSONObject

/**
 * A letöltött nyers üzenetekből megjeleníthető sorok építése.
 *
 * A JSON feldolgozása csak akkor fut, amikor a szerverről új üzenet érkezik
 * ([setMessages]). A tokenenként érkező élő szöveg illesztésekor ([rows])
 * csak az érintett (általában az utolsó) buborékot építjük újra, a többi
 * sort változatlanul újrahasználjuk. Így válasz közben nem kell minden
 * frissítésnél az egész beszélgetést újraértelmezni.
 */
class ChatRowBuilder {

    private sealed class Segment {
        class Simple(val row: ChatRow) : Segment()
        class Assistant(val parts: MutableList<Part>) : Segment()
    }

    /** Egy szerverüzenet már feldolgozott tartalma. */
    private class Part(
        val id: String,
        val texts: List<String>,
        val tools: List<ToolRow>
    )

    private var segments: List<Segment> = emptyList()

    /** A [segments] elemeihez tartozó kész sorok (üres válasz esetén null). */
    private var baseRows: List<ChatRow?> = emptyList()

    /**
     * A nyers üzenetlista feldolgozása. [newestFirst] esetén legújabb elöl.
     */
    fun setMessages(items: List<JSONObject>, newestFirst: Boolean = false) {
        val out = ArrayList<Segment>()
        var current: Segment.Assistant? = null

        fun flush() {
            current?.let { group ->
                if (group.parts.any { it.texts.isNotEmpty() || it.tools.isNotEmpty() }) {
                    out.add(group)
                }
            }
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
                        out.add(Segment.Simple(ChatRow.User(m.optString("id"), text)))
                    }
                }

                "assistant" -> {
                    val id = m.optString("id")
                    val group = current ?: Segment.Assistant(ArrayList()).also { current = it }
                    val texts = ArrayList<String>()
                    val tools = ArrayList<ToolRow>()
                    val content = m.optJSONArray("content") ?: JSONArray()
                    for (c in 0 until content.length()) {
                        val part = content.optJSONObject(c) ?: continue
                        when (part.optString("type")) {
                            "text" -> {
                                val t = part.optString("text").trim()
                                if (t.isNotEmpty()) texts.add(t)
                            }

                            "tool" -> {
                                val state = part.optJSONObject("state") ?: JSONObject()
                                tools.add(
                                    ToolRow(
                                        name = part.optString("name", "tool"),
                                        status = state.optString("status", ""),
                                        detail = toolDetail(part.optString("name"), state.optJSONObject("input"))
                                    )
                                )
                            }
                        }
                    }
                    group.parts.add(Part(id, texts, tools))
                }

                "idle" -> {
                    flush()
                    if (m.optString("outcome") == "failed") {
                        val err = m.optJSONObject("error")?.optString("message").orEmpty()
                        out.add(
                            Segment.Simple(
                                ChatRow.Notice(
                                    key = m.optString("id"),
                                    text = err.ifBlank { "A futás hibával állt le." },
                                    isError = true
                                )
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

        segments = out
        baseRows = out.map { segment ->
            when (segment) {
                is Segment.Simple -> segment.row
                is Segment.Assistant -> buildAssistant(segment, null)
            }
        }
    }

    /**
     * A megjelenítendő sorok. Ha van élő (tokenenként érkező) szöveg,
     * az érintett buborék a szerveren már elmentett régi szövege helyett
     * az élőt kapja; a még nem mentett válasz a lista végére kerül.
     */
    fun rows(liveTexts: Map<String, Map<Int, String>>? = null): List<ChatRow> {
        if (liveTexts.isNullOrEmpty()) return baseRows.filterNotNull()
        val out = ArrayList<ChatRow>(baseRows.size + liveTexts.size)
        val seen = HashSet<String>()
        for (i in segments.indices) {
            val segment = segments[i]
            if (segment is Segment.Assistant) {
                var affected = false
                for (part in segment.parts) {
                    if (liveTexts.containsKey(part.id)) {
                        affected = true
                        seen.add(part.id)
                    }
                }
                if (affected) {
                    buildAssistant(segment, liveTexts)?.let { out.add(it) }
                } else {
                    baseRows[i]?.let { out.add(it) }
                }
            } else {
                baseRows[i]?.let { out.add(it) }
            }
        }
        // Olyan élő válasz, amely még nem szerepel a szerver üzenetlistájában:
        // külön buborékként a lista végére kerül, hogy azonnal látszódjon.
        for ((id, blocks) in liveTexts) {
            if (id in seen) continue
            val texts = liveTextsOf(blocks)
            if (texts.isEmpty()) continue
            out.add(ChatRow.Assistant(id, texts.toMutableList()))
        }
        return out
    }

    private fun buildAssistant(
        group: Segment.Assistant,
        liveTexts: Map<String, Map<Int, String>>?
    ): ChatRow.Assistant? {
        val texts = ArrayList<String>()
        val tools = ArrayList<ToolRow>()
        for (part in group.parts) {
            val live = liveTexts?.get(part.id)
            if (live != null) {
                texts.addAll(liveTextsOf(live))
            } else {
                texts.addAll(part.texts)
            }
            tools.addAll(part.tools)
        }
        if (texts.isEmpty() && tools.isEmpty()) return null
        return ChatRow.Assistant(
            key = group.parts.firstOrNull()?.id.orEmpty(),
            texts = texts,
            tools = tools
        )
    }

    private fun liveTextsOf(blocks: Map<Int, String>): List<String> =
        blocks.toSortedMap().values
            .map { it.trim() }
            .filter { it.isNotEmpty() }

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
