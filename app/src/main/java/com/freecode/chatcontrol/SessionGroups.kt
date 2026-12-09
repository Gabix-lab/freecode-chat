package com.freecode.chatcontrol

/**
 * Egy mappa (a gép egyik projektje) alá tartozó beszélgetések.
 *
 * A gépen a beszélgetések a projekt gyökérmappája szerint vannak rendezve;
 * a telefonon is így csoportosítunk, hogy a lista ugyanazt mutassa.
 */
data class SessionGroup(
    /** A csoport azonosítója (projekt vagy mappa); ezt jegyzi meg az összecsukás. */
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

    /** A mappa nélküli beszélgetések kulcsa (nem ütközik valódi azonosítóval). */
    const val UNFILED_KEY = "\u0000unfiled"

    const val DEFAULT_UNFILED_NAME = "Mappa nélkül"

    private const val PROJECT_PREFIX = "p:"
    private const val DIRECTORY_PREFIX = "d:"

    /**
     * Csoportokba rendezés. A gép projektjei ([roots]: projektazonosító ->
     * gyökérmappa) szerint csoportosítunk, hogy ugyanazok legyenek a
     * csoportok, mint a gépen. Ha egy beszélgetéshez nincs projekt, a mappája
     * alapján kerül csoportba.
     *
     * A csoportok a legfrissebb beszélgetés szerint csökkenő sorrendben
     * jönnek, a csoportokon belül is a legfrissebb elöl.
     */
    fun from(
        sessions: List<SessionSummary>,
        roots: Map<String, String> = emptyMap(),
        unfiledName: String = DEFAULT_UNFILED_NAME
    ): List<SessionGroup> {
        val buckets = LinkedHashMap<String, Bucket>()
        for (session in sessions) {
            val key = keyFor(session.directory, session.projectID)
            val bucket = buckets.getOrPut(key) { Bucket() }
            bucket.sessions.add(session)
            if (session.directory.isNotBlank()) bucket.paths.add(normalize(session.directory))
        }

        return buckets.map { (key, bucket) ->
            val sorted = bucket.sessions.sortedByDescending { it.updatedAt }
            val projectId = if (key.startsWith(PROJECT_PREFIX)) key.removePrefix(PROJECT_PREFIX) else ""
            val root = roots[projectId]?.takeIf { it.isNotBlank() }?.let { normalize(it) }
            // A gyökér az irányadó; ha nincs, a csoport legrövidebb útvonala.
            val path = root ?: bucket.paths.minByOrNull { it.length }.orEmpty()

            val name: String
            val parent: String
            if (key == UNFILED_KEY || path.isBlank()) {
                name = unfiledName
                parent = ""
            } else {
                name = nameOf(path)
                parent = parentOf(path)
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

    /** A csoport kulcsa: a projekt, ha van; különben a mappa. */
    fun keyFor(directory: String, projectID: String): String {
        val project = projectID.trim()
        if (project.isNotEmpty()) return PROJECT_PREFIX + project
        if (directory.isBlank()) return UNFILED_KEY
        return DIRECTORY_PREFIX + normalize(directory)
    }

    /** Egységes útvonal: perjel egységesítés, felesleges záró elválasztó levágása. */
    fun normalize(directory: String): String {
        var dir = directory.trim().replace('/', '\\')
        while (dir.length > 3 && dir.endsWith("\\")) dir = dir.dropLast(1)
        if (dir == "\\") dir = ""
        return dir
    }

    /** Az útvonal utolsó eleme, pl. C:\Users\A\projekt -> projekt. */
    fun nameOf(path: String): String {
        if (path.isBlank() || path == UNFILED_KEY) return DEFAULT_UNFILED_NAME
        val parts = path.split('\\').filter { it.isNotEmpty() }
        return parts.lastOrNull() ?: path
    }

    /**
     * A szülőmappa, pl. C:\Users\A\projekt -> C:\Users\A.
     * A meghajtó gyökerénél nincs értelmes szülő, ezért üres.
     */
    fun parentOf(path: String): String {
        if (path.isBlank() || path == UNFILED_KEY) return ""
        if (path.length == 3 && path[1] == ':' && path[2] == '\\') return ""
        val index = path.lastIndexOf('\\')
        if (index <= 0) {
            return if (path.length == 2 && path[1] == ':') "$path\\" else ""
        }
        val parent = path.substring(0, index)
        return if (parent.length == 2 && parent[1] == ':') "$parent\\" else parent
    }

    private class Bucket {
        val sessions = mutableListOf<SessionSummary>()
        val paths = mutableSetOf<String>()
    }
}
