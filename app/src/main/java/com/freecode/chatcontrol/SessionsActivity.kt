package com.freecode.chatcontrol

import android.content.Intent
import android.os.Bundle
import android.text.Editable
import android.text.TextWatcher
import android.view.View
import android.widget.EditText
import android.widget.ImageButton
import android.widget.TextView
import android.widget.Toast
import androidx.activity.result.contract.ActivityResultContracts
import androidx.appcompat.app.AppCompatActivity
import androidx.lifecycle.lifecycleScope
import androidx.recyclerview.widget.LinearLayoutManager
import androidx.recyclerview.widget.RecyclerView
import androidx.swiperefreshlayout.widget.SwipeRefreshLayout
import com.google.android.material.floatingactionbutton.ExtendedFloatingActionButton
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject

class SessionsActivity : AppCompatActivity() {

    private lateinit var list: RecyclerView
    private lateinit var swipe: SwipeRefreshLayout
    private lateinit var emptyState: View
    private lateinit var emptyText: TextView
    private lateinit var statusText: TextView
    private lateinit var statusDot: View
    private lateinit var searchInput: EditText
    private lateinit var clearSearch: View
    private lateinit var adapter: SessionsAdapter

    private var allSessions: List<SessionSummary> = emptyList()
    private var query: String = ""

    /** projektazonosító -> gyökérmappa; a gép csoportosítása szerint. */
    private var projectRoots: Map<String, String> = emptyMap()

    /** A felhasználó által összecsukott mappacsoportok. */
    private val collapsedGroups = mutableSetOf<String>()

    /** Az utolsó betöltés nem sikerült (pl. nem fut a gép). */
    private var loadFailed = false

    /** Élő szinkron: a szerver eseményeire azonnal frissül a lista. */
    private var eventsJob: Job? = null
    private var syncJob: Job? = null
    private var loadJob: Job? = null
    private var reloadQueued = false
    private var eventsSeen = false
    private var lastSyncAt = 0L
    private var syncQueued = false

    /** A képernyő látható-e (csak ilyenkor fogyaszthat adatot a lista). */
    private var screenActive = false

    /** Az első onResume még ne kérjen rá a frissen betöltött listára. */
    private var firstResume = true

    private val pairingLauncher =
        registerForActivityResult(ActivityResultContracts.StartActivityForResult()) { result ->
            if (Prefs.isPaired(this)) {
                statusText.text = Conn.label(this)
                loadSessions(true)
            } else if (result.resultCode != RESULT_OK && !Prefs.isPaired(this)) {
                finish()
            }
        }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_sessions)

        list = findViewById(R.id.sessionList)
        swipe = findViewById(R.id.swipe)
        emptyState = findViewById(R.id.emptyState)
        emptyText = findViewById(R.id.emptyText)
        statusText = findViewById(R.id.statusText)
        statusDot = findViewById(R.id.statusDot)
        searchInput = findViewById(R.id.searchInput)
        clearSearch = findViewById(R.id.clearSearch)

        collapsedGroups.addAll(Prefs.collapsedGroups(this))

        adapter = SessionsAdapter(
            onChatClick = { session -> openChat(session) },
            onChatLongClick = { session -> showSessionMenu(session) },
            onHeaderClick = { group -> toggleGroup(group) }
        )
        list.layoutManager = LinearLayoutManager(this)
        list.adapter = adapter
        list.addItemDecoration(StickyGroupHeaderDecoration(adapter))
        list.setHasFixedSize(false)

        swipe.setColorSchemeColors(getColor(R.color.accent))
        swipe.setProgressBackgroundColorSchemeColor(getColor(R.color.surface_high))
        swipe.setOnRefreshListener { loadSessions(false) }

        findViewById<View>(R.id.settingsButton).setOnClickListener { openPairing() }
        findViewById<View>(R.id.statusPill).setOnClickListener { openPairing() }

        findViewById<ExtendedFloatingActionButton>(R.id.newChatFab).setOnClickListener {
            startNewChat()
        }
        findViewById<ExtendedFloatingActionButton>(R.id.newChatFab).setOnLongClickListener {
            chooseDirectory()
            true
        }

        clearSearch.setOnClickListener {
            searchInput.setText("")
        }

        searchInput.addTextChangedListener(object : TextWatcher {
            override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) = Unit
            override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) = Unit
            override fun afterTextChanged(s: Editable?) {
                query = s?.toString().orEmpty().trim()
                clearSearch.visibility = if (query.isEmpty()) View.GONE else View.VISIBLE
                applyFilter()
            }
        })

        if (!Prefs.isPaired(this)) {
            openPairing()
        } else {
            statusText.text = Conn.label(this)
            // A mentett lista a háttérszálon olvasódik be, hogy a megnyitás
            // azonnal megjelenjen; utána jön a frissítés.
            loadCachedListAsync {
                loadSessions(false)
            }
        }
    }

    override fun onResume() {
        super.onResume()
        if (!Prefs.isPaired(this)) return
        statusText.text = Conn.label(this)
        if (firstResume) {
            // Az onCreate már elindította a betöltést; ne kérjünk rá még egyszer.
            firstResume = false
            return
        }
        loadSessions(true)
    }

    /**
     * Az élő szinkron csak a látható képernyőn fut: háttérben ne fogyjon a
     * mobiladat. A képernyő elhagyásakor (pl. belépés egy chatbe) leáll.
     */
    override fun onStart() {
        super.onStart()
        screenActive = true
        if (Prefs.isPaired(this)) listenToEvents()
    }

    override fun onStop() {
        super.onStop()
        screenActive = false
        eventsJob?.cancel()
        syncJob?.cancel()
        loadJob?.cancel()
        eventsJob = null
        syncJob = null
        loadJob = null
        eventsSeen = false
        syncQueued = false
        reloadQueued = false
        swipe.isRefreshing = false
    }

    private fun openPairing() {
        pairingLauncher.launch(Intent(this, PairingActivity::class.java))
    }

    private fun openChat(session: SessionSummary) {
        startActivity(
            Intent(this, ChatActivity::class.java)
                .putExtra(ChatActivity.EXTRA_SESSION_ID, session.id)
                .putExtra(ChatActivity.EXTRA_TITLE, session.title)
                .putExtra(ChatActivity.EXTRA_DIRECTORY, session.directory)
        )
    }

    /** A keresőmező szerint szűri a listát, és kezeli az üres állapotot. */
    private fun applyFilter() {
        val filtered = if (query.isEmpty()) {
            allSessions
        } else {
            val q = query.lowercase()
            allSessions.filter {
                it.title.lowercase().contains(q) || it.directory.lowercase().contains(q)
            }
        }
        adapter.update(buildRows(filtered))

        val showEmpty = filtered.isEmpty()
        emptyState.visibility = if (showEmpty) View.VISIBLE else View.GONE
        list.visibility = if (showEmpty) View.GONE else View.VISIBLE
        if (showEmpty && query.isNotEmpty()) {
            emptyText.text = getString(R.string.empty_search, query)
        } else if (showEmpty && loadFailed) {
            emptyText.text = getString(R.string.empty_offline)
        } else {
            emptyText.setText(R.string.empty_sessions)
        }
    }

    /**
     * Mappánkénti sorok. A csoportok a legfrissebb beszélgetés szerint
     * követik egymást, mint a gépen. Keresésnél minden találat látszik
     * (a csukott csoportok is kinyílnak), hogy semmi ne tűnjön el.
     */
    private fun buildRows(sessions: List<SessionSummary>): List<SessionRow> {
        val rows = mutableListOf<SessionRow>()
        val groups = SessionGroups.from(sessions, projectRoots, getString(R.string.group_unfiled))
        for (group in groups) {
            val collapsed = query.isEmpty() && collapsedGroups.contains(group.key)
            rows.add(SessionRow.Header(group, collapsed))
            if (!collapsed) group.sessions.forEach { rows.add(SessionRow.Chat(it)) }
        }
        return rows
    }

    /** Mappacsoport összecsukása vagy kibontása; az állapot megjegyződik. */
    private fun toggleGroup(group: SessionGroup) {
        if (query.isNotEmpty()) return
        setGroupCollapsed(group.key, !collapsedGroups.contains(group.key))
    }

    private fun setGroupCollapsed(key: String, collapsed: Boolean) {
        if (collapsed) collapsedGroups.add(key) else collapsedGroups.remove(key)
        Prefs.setGroupCollapsed(this, key, collapsed)
        applyFilter()
    }

    /**
     * A legutóbb lementett lista azonnali megjelenítése. A fájl olvasása és
     * feldolgozása háttérszálon történik, így a lista megnyitása nem akad meg.
     * Ha volt mit mutatni, a frissítés csendben, pörgő nélkül fut.
     */
    private fun loadCachedListAsync(onDone: (hadCache: Boolean) -> Unit) {
        lifecycleScope.launch {
            val parsed = withContext(Dispatchers.IO) {
                runCatching {
                    val snapshot = SessionListCache.load(this@SessionsActivity) ?: return@runCatching null
                    val sessions = SessionParser.parseSessions(JSONObject(snapshot.sessionsRaw))
                    if (sessions.isEmpty()) return@runCatching null
                    val roots = SessionParser.parseProjectRoots(snapshot.rootsRaw)
                    Pair(sessions, roots)
                }.getOrNull()
            }
            if (!screenActive) {
                // Ha közben elhagytuk a képernyőt, a visszatéréskor töltünk.
                return@launch
            }
            if (parsed != null) {
                val (sessions, roots) = parsed
                if (roots.isNotEmpty()) projectRoots = roots
                allSessions = sessions
                applyFilter()
            }
            onDone(parsed != null)
        }
    }

    private fun loadSessions(showSpinner: Boolean) {
        if (!Prefs.isPaired(this)) return
        if (!screenActive) return
        if (loadJob?.isActive == true) {
            // Egy már futó kérés végén úgyis behozzuk a legfrissebb állapotot.
            reloadQueued = true
            return
        }
        if (showSpinner && !swipe.isRefreshing) swipe.isRefreshing = true
        loadJob = lifecycleScope.launch {
            try {
                val api = Conn.api(this@SessionsActivity)
                // A listát és a projektgyökereket egyszerre kérjük le:
                // egy kézfogás, feleannyi várakozás. A feldolgozás is
                // háttérszálon fut, hogy a lista ne akadjon meg.
                val result = withContext(Dispatchers.IO) {
                    coroutineScope {
                        val sessionsJob = async { api.listSessionsRaw() }
                        val rootsJob = async { runCatching { api.listProjectRootsRaw() }.getOrDefault("") }
                        val sRaw = sessionsJob.await()
                        val rRaw = rootsJob.await()
                        val s = SessionParser.parseSessions(JSONObject(sRaw))
                        val r = SessionParser.parseProjectRoots(rRaw)
                        ListResult(sRaw, rRaw, s, r)
                    }
                }
                val (sessionsRaw, rootsRaw, sessions, roots) = result
                if (roots.isNotEmpty()) projectRoots = roots
                allSessions = sessions
                loadFailed = false
                applyFilter()
                statusDot.setBackgroundResource(R.drawable.dot_online)
                statusText.text = getString(R.string.connected_to, Conn.label(this@SessionsActivity))
                withContext(Dispatchers.IO) {
                    SessionListCache.save(this@SessionsActivity, sessionsRaw, rootsRaw)
                }
            } catch (e: CancellationException) {
                throw e
            } catch (e: ApiException) {
                loadFailed = true
                applyFilter()
                statusDot.setBackgroundResource(R.drawable.dot_busy)
                statusText.text = e.message ?: getString(R.string.conn_error)
                if (e.status == 401) {
                    Prefs.clear(this@SessionsActivity)
                    MessageCache.clear(this@SessionsActivity)
                    SessionListCache.clear(this@SessionsActivity)
                    openPairing()
                }
            } catch (e: Exception) {
                loadFailed = true
                applyFilter()
                statusDot.setBackgroundResource(R.drawable.dot_busy)
                statusText.text = getString(R.string.conn_error)
            } finally {
                swipe.isRefreshing = false
                loadJob = null
                if (reloadQueued) {
                    reloadQueued = false
                    if (screenActive) loadSessions(false)
                }
            }
        }
    }

    /**
     * Élő szinkron a szerver eseményeire: ha bármi változik (új, átnevezett
     * vagy törölt beszélgetés, futás állapota, projekt), a lista azonnal
     * követi. A kapcsolat megszakadásakor újrapróbálunk, és közben is
     * frissítünk, hogy semmi ne maradjon ki.
     */
    private fun listenToEvents() {
        eventsJob?.cancel()
        eventsJob = lifecycleScope.launch {
            while (isActive) {
                try {
                    Conn.api(this@SessionsActivity).events(SyncEvents.LIST_TYPES).collect { event ->
                        if (event.type == "server.connected") {
                            // Az első csatlakozáskor az onCreate már betöltött;
                            // csak megszakítás utáni újracsatlakozáskor pótolunk.
                            if (eventsSeen) scheduleSync()
                            eventsSeen = true
                            return@collect
                        }
                        eventsSeen = true
                        handleListEvent(event)
                    }
                } catch (e: CancellationException) {
                    throw e
                } catch (e: Exception) {
                    android.util.Log.d(
                        "FreecodeChat",
                        "lista SSE vege: ${e.javaClass.simpleName}: ${e.message}"
                    )
                }
                eventsSeen = false
                if (isActive && Prefs.isPaired(this@SessionsActivity)) scheduleSync()
                delay(RECONNECT_MS)
            }
        }
    }

    /**
     * A gyakori változásokat helyben azonnal átvezetjük, majd rövid
     * összevonás után a szerverről pontosítunk (sorrend, futásjelzés, cache).
     */
    private fun handleListEvent(event: ServerEvent) {
        val id = event.sessionId
        when (event.type) {
            "session.renamed" -> {
                val newTitle = event.data?.optString("title").orEmpty()
                if (id.isNotBlank() && newTitle.isNotBlank()) {
                    allSessions = allSessions.map {
                        if (it.id == id) it.copy(title = newTitle) else it
                    }
                    applyFilter()
                }
            }
            "session.deleted" -> {
                if (id.isNotBlank()) {
                    allSessions = allSessions.filterNot { it.id == id }
                    applyFilter()
                    MessageCache.remove(this, id)
                }
            }
        }
        scheduleSync()
    }

    /**
     * Azonnali, csendes újratöltés. A gyorsan egymás után érkező események
     * (pl. egy futás eleje) egyetlen kéréssé olvadnak össze.
     */
    private fun scheduleSync() {
        if (!screenActive) {
            syncQueued = true
            return
        }
        if (syncJob?.isActive == true) return
        syncJob = lifecycleScope.launch {
            val wait = (SYNC_GAP_MS - (System.currentTimeMillis() - lastSyncAt)).coerceAtLeast(0)
            if (wait > 0) delay(wait)
            lastSyncAt = System.currentTimeMillis()
            loadSessions(false)
        }
    }

    private data class ListResult(
        val sessionsRaw: String,
        val rootsRaw: String,
        val sessions: List<SessionSummary>,
        val roots: Map<String, String>
    )

    private fun createSession() {
        if (!Prefs.isPaired(this)) {
            openPairing()
            return
        }
        val directory = chosenDirectory()
        // Az ügynököt és a modellt a legutóbbi beszélgetésből vesszük át, így
        // nem kell külön kérés a szerverhez.
        val template = allSessions.maxByOrNull { it.updatedAt }
            ?.takeIf { it.agent.isNotBlank() || it.modelId.isNotBlank() }
        lifecycleScope.launch {
            try {
                val session = Conn.api(this@SessionsActivity)
                    .createSession(getString(R.string.new_chat), directory, template)
                if (directory.isNotBlank()) Prefs.setNewChatDirectory(this@SessionsActivity, directory)
                // Az új beszélgetés mappája legyen nyitva, hogy rögtön látszódjon.
                val key = SessionGroups.keyFor(session.directory, session.projectID)
                if (collapsedGroups.contains(key)) setGroupCollapsed(key, false)
                openChat(session)
            } catch (e: CancellationException) {
                throw e
            } catch (e: ApiException) {
                Toast.makeText(this@SessionsActivity, e.message, Toast.LENGTH_LONG).show()
            } catch (e: Exception) {
                Toast.makeText(this@SessionsActivity, getString(R.string.conn_error), Toast.LENGTH_LONG).show()
            }
        }
    }

    /** A legutóbb használt mappa; ha nincs, a legutóbbi beszélgetésé. */
    private fun chosenDirectory(): String {
        val saved = Prefs.newChatDirectory(this)
        if (saved.isNotBlank()) return saved
        return allSessions.firstOrNull { it.directory.isNotBlank() }?.directory.orEmpty()
    }

    private fun startNewChat() {
        if (!Prefs.isPaired(this)) {
            openPairing()
            return
        }
        // Első alkalommal megkérdezzük, hol dolgozzon, hogy a gép is lássa.
        if (Prefs.newChatDirectory(this).isBlank()) {
            chooseDirectory()
        } else {
            createSession()
        }
    }

    /** Mappaválasztó: legutóbbi mappák vagy kézzel beírt útvonal. */
    private fun chooseDirectory() {
        if (!Prefs.isPaired(this)) {
            openPairing()
            return
        }
        val view = layoutInflater.inflate(R.layout.dialog_new_chat_folder, null)
        val layout = view.findViewById<com.google.android.material.textfield.TextInputLayout>(R.id.folderLayout)
        val input = view.findViewById<com.google.android.material.textfield.TextInputEditText>(R.id.folderInput)
        val recentLabel = view.findViewById<View>(R.id.recentLabel)
        val recentContainer = view.findViewById<android.widget.LinearLayout>(R.id.recentContainer)

        // Ha már van beállított mappa, azt ajánljuk fel szerkesztésre.
        input.setText(chosenDirectory())
        input.setSelection(input.text?.length ?: 0)

        val recent = allSessions.map { it.directory }
            .filter { it.isNotBlank() }
            .distinct()
            .take(5)
        if (recent.isEmpty()) {
            recentLabel.visibility = View.GONE
        } else {
            for (dir in recent) {
                val row = TextView(this).apply {
                    text = dir
                    textSize = 13f
                    setTextColor(getColor(R.color.accent))
                    setPadding(0, dp(10), 0, dp(10))
                    setOnClickListener {
                        input.setText(dir)
                        input.setSelection(dir.length)
                        layout.error = null
                    }
                }
                recentContainer.addView(row)
            }
        }

        val dialog = androidx.appcompat.app.AlertDialog.Builder(this)
            .setTitle(R.string.choose_folder)
            .setView(view)
            .setNegativeButton(R.string.cancel, null)
            .setPositiveButton(R.string.create, null)
            .create()

        dialog.setOnShowListener {
            // Saját kezelés, hogy hibánál ne záruljon be az ablak.
            dialog.getButton(androidx.appcompat.app.AlertDialog.BUTTON_POSITIVE)
                .setOnClickListener {
                    val dir = normalizeDirectory(input.text?.toString().orEmpty())
                    if (dir.isBlank()) {
                        layout.error = getString(R.string.err_folder_missing)
                        return@setOnClickListener
                    }
                    if (!looksLikePath(dir)) {
                        layout.error = getString(R.string.err_folder_invalid)
                        return@setOnClickListener
                    }
                    Prefs.setNewChatDirectory(this, dir)
                    dialog.dismiss()
                    createSession()
                }
        }
        dialog.show()
    }

    /** Egységes formára hozza az útvonalat (a gépen Windows-os). */
    private fun normalizeDirectory(raw: String): String {
        var dir = raw.trim().trim('"').replace('/', '\\')
        // A végén lévő visszaperjel nem kell, kivéve a meghajtó gyökerét.
        while (dir.length > 3 && dir.endsWith("\\")) dir = dir.dropLast(1)
        return dir
    }

    /** Abszolút útvonal-e: C:\valami, \\hálózat\valami vagy /valami. */
    private fun looksLikePath(dir: String): Boolean =
        Regex("""^[A-Za-z]:\\.+""").matches(dir) ||
            Regex("""^\\\\[^\\]+""").matches(dir) ||
            Regex("""^/.+""").matches(dir)

    private fun dp(value: Int): Int =
        (value * resources.displayMetrics.density).toInt()

    /** Hosszú nyomás: átnevezés vagy törlés. */
    private fun showSessionMenu(session: SessionSummary) {
        val options = arrayOf(getString(R.string.rename_chat), getString(R.string.delete_chat))
        androidx.appcompat.app.AlertDialog.Builder(this)
            .setTitle(session.title)
            .setItems(options) { _, which ->
                if (which == 0) showRenameDialog(session) else confirmDelete(session)
            }
            .setNegativeButton(R.string.cancel, null)
            .show()
    }

    /** Átnevezés: a cím a gépen is megváltozik. */
    private fun showRenameDialog(session: SessionSummary) {
        val view = layoutInflater.inflate(R.layout.dialog_rename, null)
        val layout = view.findViewById<com.google.android.material.textfield.TextInputLayout>(R.id.titleLayout)
        val input = view.findViewById<com.google.android.material.textfield.TextInputEditText>(R.id.titleInput)
        input.setText(session.title)
        input.setSelection(input.text?.length ?: 0)

        val dialog = androidx.appcompat.app.AlertDialog.Builder(this)
            .setTitle(R.string.rename_chat)
            .setView(view)
            .setNegativeButton(R.string.cancel, null)
            .setPositiveButton(R.string.save, null)
            .create()

        dialog.setOnShowListener {
            dialog.getButton(androidx.appcompat.app.AlertDialog.BUTTON_POSITIVE)
                .setOnClickListener {
                    val newTitle = input.text?.toString()?.trim().orEmpty()
                    if (newTitle.isBlank()) {
                        layout.error = getString(R.string.err_title_missing)
                        return@setOnClickListener
                    }
                    if (newTitle == session.title) {
                        dialog.dismiss()
                        return@setOnClickListener
                    }
                    dialog.dismiss()
                    renameSession(session, newTitle)
                }
        }
        dialog.show()
    }

    private fun renameSession(session: SessionSummary, newTitle: String) {
        lifecycleScope.launch {
            try {
                Conn.api(this@SessionsActivity).renameSession(session.id, newTitle)
                allSessions = allSessions.map {
                    if (it.id == session.id) it.copy(title = newTitle) else it
                }
                applyFilter()
                Toast.makeText(
                    this@SessionsActivity,
                    getString(R.string.chat_renamed),
                    Toast.LENGTH_SHORT
                ).show()
            } catch (e: CancellationException) {
                throw e
            } catch (e: ApiException) {
                Toast.makeText(this@SessionsActivity, e.message, Toast.LENGTH_LONG).show()
            } catch (e: Exception) {
                Toast.makeText(
                    this@SessionsActivity,
                    getString(R.string.rename_failed),
                    Toast.LENGTH_LONG
                ).show()
            }
        }
    }

    /** Törlés megerősítéssel; a művelet a gépen is töröl. */
    private fun confirmDelete(session: SessionSummary) {
        androidx.appcompat.app.AlertDialog.Builder(this)
            .setTitle(R.string.delete_chat)
            .setMessage(getString(R.string.delete_chat_confirm, session.title))
            .setNegativeButton(R.string.cancel, null)
            .setPositiveButton(R.string.delete) { _, _ -> deleteSession(session) }
            .show()
    }

    private fun deleteSession(session: SessionSummary) {
        lifecycleScope.launch {
            try {
                Conn.api(this@SessionsActivity).deleteSession(session.id)
                MessageCache.remove(this@SessionsActivity, session.id)
                allSessions = allSessions.filterNot { it.id == session.id }
                applyFilter()
                Toast.makeText(
                    this@SessionsActivity,
                    getString(R.string.chat_deleted),
                    Toast.LENGTH_SHORT
                ).show()
            } catch (e: CancellationException) {
                throw e
            } catch (e: ApiException) {
                Toast.makeText(this@SessionsActivity, e.message, Toast.LENGTH_LONG).show()
            } catch (e: Exception) {
                Toast.makeText(
                    this@SessionsActivity,
                    getString(R.string.delete_failed),
                    Toast.LENGTH_LONG
                ).show()
            }
        }
    }

    companion object {
        /** Eseményváltozások összevonása (ms): ennyivel később indul a kérés. */
        private const val SYNC_GAP_MS = 120L

        /** Megszakadt eseménysáv újrapróbálkozásának ideje. */
        private const val RECONNECT_MS = 10_000L
    }
}
