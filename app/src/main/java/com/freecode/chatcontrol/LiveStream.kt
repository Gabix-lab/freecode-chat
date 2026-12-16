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

    /**
     * Az utolsó pillanatkép. A kirajzolás 40 ms-onként kéri, de a szöveg csak
     * deltánként változik: változatlan esetben nem másoljuk újra az egész
     * (egyre hosszabb) választ.
     */
    private var cachedSnapshot: Map<String, Map<Int, String>>? = null
    private var snapshotValid = false

    private fun changed() {
        snapshotValid = false
    }

    /** Új szövegrészlet hozzáfűzése. */
    fun delta(messageId: String, ordinal: Int, delta: String) {
        if (messageId.isBlank() || delta.isEmpty()) return
        val map = blocks.getOrPut(messageId) { TreeMap() }
        map.getOrPut(ordinal) { StringBuilder() }.append(delta)
        changed()
    }

    /** A lezárt szövegblokk végleges szövege (a delták helyébe). */
    fun setText(messageId: String, ordinal: Int, text: String) {
        if (messageId.isBlank()) return
        if (text.isEmpty()) {
            val map = blocks[messageId] ?: return
            map.remove(ordinal)
            if (map.isEmpty()) blocks.remove(messageId)
            changed()
            return
        }
        blocks.getOrPut(messageId) { TreeMap() }[ordinal] = StringBuilder(text)
        changed()
    }

    /** Egy üzenet élő szövegének eldobása (amikor a szerver már eltárolta). */
    fun remove(messageId: String) {
        if (blocks.remove(messageId) != null) changed()
    }

    fun has(messageId: String): Boolean = blocks.containsKey(messageId)

    fun ids(): Set<String> = blocks.keys

    fun isEmpty(): Boolean = blocks.isEmpty()

    fun clear() {
        if (blocks.isNotEmpty()) changed()
        blocks.clear()
    }

    /**
     * Pillanatkép a megjelenítéshez; null, ha épp nincs élő szöveg.
     * A visszaadott térkép csak olvasásra való, és a következő változásig
     * ugyanaz a példány.
     */
    fun snapshot(): Map<String, Map<Int, String>>? {
        if (blocks.isEmpty()) return null
        if (snapshotValid) return cachedSnapshot
        val copy = LinkedHashMap<String, Map<Int, String>>(blocks.size)
        for ((id, map) in blocks) {
            val out = LinkedHashMap<Int, String>(map.size)
            for ((ordinal, sb) in map) out[ordinal] = sb.toString()
            copy[id] = out
        }
        cachedSnapshot = copy
        snapshotValid = true
        return copy
    }
}
