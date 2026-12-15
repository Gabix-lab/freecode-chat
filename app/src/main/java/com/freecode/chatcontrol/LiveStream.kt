package com.freecode.chatcontrol

import java.util.TreeMap

/**
 * Az éppen érkező válasz szövegének gyűjtése tokenenkénti (delta) eseményekből.
 *
 * A szerver az élő szöveget kis darabokban (delta) küldi, blokkonként és
 * sorszámonként. Itt áll össze a teljes szöveg, majd a megjelenítés ezt
 * illeszti a már ismert üzenetekhez. Tiszta logika, eszköz nélkül tesztelhető.
 */
class LiveStream {

    /** üzenetazonosító -> (szövegblokk sorszáma -> szöveg). */
    private val blocks = LinkedHashMap<String, TreeMap<Int, StringBuilder>>()

    /** Új szövegrészlet hozzáfűzése. */
    fun delta(messageId: String, ordinal: Int, delta: String) {
        if (messageId.isBlank() || delta.isEmpty()) return
        val map = blocks.getOrPut(messageId) { TreeMap() }
        map.getOrPut(ordinal) { StringBuilder() }.append(delta)
    }

    /** A lezárt szövegblokk végleges szövege (a delták helyébe). */
    fun setText(messageId: String, ordinal: Int, text: String) {
        if (messageId.isBlank()) return
        if (text.isEmpty()) {
            val map = blocks[messageId] ?: return
            map.remove(ordinal)
            if (map.isEmpty()) blocks.remove(messageId)
            return
        }
        blocks.getOrPut(messageId) { TreeMap() }[ordinal] = StringBuilder(text)
    }

    /** Egy üzenet élő szövegének eldobása (amikor a szerver már eltárolta). */
    fun remove(messageId: String) {
        blocks.remove(messageId)
    }

    fun has(messageId: String): Boolean = blocks.containsKey(messageId)

    fun ids(): Set<String> = blocks.keys

    fun isEmpty(): Boolean = blocks.isEmpty()

    fun clear() = blocks.clear()

    /** Pillanatkép a megjelenítéshez; null, ha épp nincs élő szöveg. */
    fun snapshot(): Map<String, Map<Int, String>>? {
        if (blocks.isEmpty()) return null
        val copy = LinkedHashMap<String, Map<Int, String>>(blocks.size)
        for ((id, map) in blocks) {
            val out = LinkedHashMap<Int, String>(map.size)
            for ((ordinal, sb) in map) out[ordinal] = sb.toString()
            copy[id] = out
        }
        return copy
    }
}
