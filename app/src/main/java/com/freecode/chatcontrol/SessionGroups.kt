package com.freecode.chatcontrol

/**
 * Egy mappa (a gép egyik projektje) alá tartozó beszélgetések.
 *
 * A gépen a beszélgetések mappánként vannak rendezve; a telefonon is így
 * csoportosítunk, hogy a lista átlátható legyen.
 */
data class SessionGroup(
    /** A mappa egységesített útvonala; a csoport azonosítója. Üres mappánál [SessionGroups.UNFILED_KEY]. */
    val key: String,
    /** A mappa neve (az útvonal utolsó eleme). */
    val name: String,
    /** A szülőmappa útvonala, halvány felirathoz. Üres, ha nincs. */
    val parent: String,
    /** A csoport legfrissebb beszélgetésének ideje. */
    val updatedAt: Long,
    /** A csoport beszélgetései, legfrissebb elöl. */
    val sessions: List<SessionSummary>
)

/**
 * A beszélgetések mappánkénti csoportosítása. Tiszta logika, hogy
 * eszköz nélkül is tesztelhető legyen.
 */
object SessionGroups {

    /** A mappa nélküli beszélgetések kulcsa (nem ütközik valódi útvonallal). */
    const val UNFILED_KEY = "\u0000unfiled"

    const val DEFAULT_UNFILED_NAME = "Mappa nélkül"

    /**
     * Csoportokba rendezés. A csoportok a legfrissebb beszélgetés szerint
     * csökkenő sorrendben jönnek, a csoportokon belül is a legfrissebb elöl.
     */
    fun from(
        sessions: List<SessionSummary>,
        unfiledName: String = DEFAULT_UNFILED_NAME
    ): List<SessionGroup> {
        val byKey = LinkedHashMap<String, MutableList<SessionSummary>>()
        for (session in sessions) {
            val key = keyOf(session.directory)
            byKey.getOrPut(key) { mutableListOf() }.add(session)
        }

        return byKey.map { (key, list) ->
            val sorted = list.sortedByDescending { it.updatedAt }
            val name: String
            val parent: String
            if (key == UNFILED_KEY) {
                name = unfiledName
                parent = ""
            } else {
                name = nameOf(key)
                parent = parentOf(key)
            }
            SessionGroup(
                key = key,
                name = name,
                parent = parent,
                updatedAt = sorted.maxOf { it.updatedAt },
                sessions = sorted
            )
        }.sortedWith(
            compareByDescending<SessionGroup> { it.updatedAt }
                .thenBy { it.name.lowercase() }
        )
    }

    /** Egységes kulcs: perjel egységesítés, felesleges záró elválasztó levágása. */
    fun keyOf(directory: String): String {
        var dir = directory.trim().replace('/', '\\')
        while (dir.length > 3 && dir.endsWith("\\")) dir = dir.dropLast(1)
        if (dir == "\\") dir = ""
        return if (dir.isBlank()) UNFILED_KEY else dir
    }

    /** Az útvonal utolsó eleme, pl. C:\Users\A\projekt -> projekt. */
    fun nameOf(key: String): String {
        if (key == UNFILED_KEY) return DEFAULT_UNFILED_NAME
        val parts = key.split('\\').filter { it.isNotEmpty() }
        return parts.lastOrNull() ?: key
    }

    /**
     * A szülőmappa, pl. C:\Users\A\projekt -> C:\Users\A.
     * A meghajtó gyökerét C:\ alakban adja vissza.
     */
    fun parentOf(key: String): String {
        if (key == UNFILED_KEY) return ""
        // A meghajtó gyökerénél nincs értelmes szülő (a név maga a meghajtó).
        if (key.length == 3 && key[1] == ':' && key[2] == '\\') return ""
        val index = key.lastIndexOf('\\')
        if (index <= 0) {
            return if (key.length == 2 && key[1] == ':') "$key\\" else ""
        }
        val parent = key.substring(0, index)
        return if (parent.length == 2 && parent[1] == ':') "$parent\\" else parent
    }
}
