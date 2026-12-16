package com.freecode.chatcontrol

import android.content.Intent
import android.os.Bundle
import android.widget.EditText
import android.widget.ImageButton
import android.widget.TextView
import androidx.appcompat.app.AppCompatActivity
import androidx.lifecycle.lifecycleScope
import androidx.recyclerview.widget.LinearLayoutManager
import androidx.recyclerview.widget.RecyclerView
import com.google.android.material.floatingactionbutton.FloatingActionButton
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

class ChatActivity : AppCompatActivity() {

    private lateinit var list: RecyclerView
    private lateinit var input: EditText
    private lateinit var sendButton: FloatingActionButton
    private lateinit var runningBar: android.view.View
    private lateinit var emptyState: android.view.View
    private lateinit var scrollDownButton: android.view.View
    private lateinit var connectionDot: android.view.View
    private lateinit var composerBar: android.view.View
    private lateinit var adapter: MessageAdapter
    private lateinit var choicePanel: ChoicePanelController

    private lateinit var sessionId: String
    private var title: String = ""
    private var directory: String = ""

    private var rows: List<ChatRow> = emptyList()

    /**
     * A letöltött üzenetekből épített sorok. Csak akkor épül újra, amikor a
     * szerverről új üzenet érkezik; a tokenenkénti élő szöveg csak az érintett
     * buborékot frissíti, nem értelmezi újra az egész beszélgetést.
     */
    private val rowBuilder = ChatRowBuilder()
    private var rowsDirty = true

    private var running = false
    private var refreshJob: Job? = null
    private var eventsJob: Job? = null
    private var pollJob: Job? = null
    private var liveRenderJob: Job? = null

    /** Az éppen érkező válasz szövege (tokenenkénti deltákból). */
    private val live = LiveStream()
    private var activeAssistantId: String = ""
    private var pendingLoading = false
    private var panelWasWaiting = false
    private val suppressedChoices = mutableSetOf<String>()

    /** Igaz, amíg a saját kérdésünkre nem érkezett válasz. */
    private var awaitingReply = false
    private var awaitingSince = 0L
    private var knownAssistantKeys: Set<String> = emptySet()

    /**
     * A letöltött üzenetek nyers JSON-ja idősorrendben. Csak a legutóbbi
     * néhányat töltjük le, így a chat megnyitása és frissítése töredék
     * forgalmat jelent a korábbi „minden üzenet” megoldáshoz képest.
     */
    private val rawMessages = ArrayList<JSONObject>()
    private var olderCursor: String? = null
    private lateinit var olderButton: TextView
    private var loadingOlder = false
    private var loadingMessages = false

    /** A lemezes gyorsítótár betöltése folyamatban van (háttérszálon). */
    private var loadingCache = false

    /** Az első onResume még nem kérheti újra a frissen megnyitott chatet. */
    private var firstResume = true

    private var eventsAlive = false
    private var lastRefreshAt = 0L
    private var refreshAgain = false
    private var refreshQueued = false

    /** A nyitott beszélgetést a gépen törölték; többé nem frissítünk rá. */
    private var sessionGone = false

    /** Beszélgetésenként, hogy az app mit állított be az engedélyekre. */
    private val commandsPolicy = HashMap<String, Boolean>()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_chat)

        sessionId = intent.getStringExtra(EXTRA_SESSION_ID).orEmpty()
        title = intent.getStringExtra(EXTRA_TITLE).orEmpty()
        directory = intent.getStringExtra(EXTRA_DIRECTORY).orEmpty()

        if (sessionId.isBlank()) {
            finish()
            return
        }

        list = findViewById(R.id.messageList)
        input = findViewById(R.id.input)
        sendButton = findViewById(R.id.sendButton)
        runningBar = findViewById(R.id.runningBar)
        emptyState = findViewById(R.id.emptyState)
        scrollDownButton = findViewById(R.id.scrollDownButton)
        connectionDot = findViewById(R.id.connectionDot)
        composerBar = findViewById(R.id.composerBar)

        findViewById<TextView>(R.id.chatTitle).text =
            title.ifBlank { getString(R.string.freecode) }
        findViewById<TextView>(R.id.chatSubtitle).text = directory

        adapter = MessageAdapter()
        val layoutManager = LinearLayoutManager(this).apply { stackFromEnd = true }
        list.layoutManager = layoutManager
        list.adapter = adapter

        choicePanel = ChoicePanelController(
            this,
            findViewById(R.id.choicePanel),
            findViewById(R.id.choiceScroll),
            findViewById(R.id.choiceFields),
            findViewById(R.id.choiceBadge),
            findViewById(R.id.choiceTitle),
            findViewById(R.id.choiceSubtitle),
            findViewById(R.id.choiceNote),
            findViewById(R.id.choiceReject),
            findViewById(R.id.choiceAlways),
            findViewById(R.id.choiceSubmit),
            findViewById(R.id.choiceMore),
            onFormReply = { form, answer -> replyToForm(form, answer) },
            onFormCancel = { form -> cancelForm(form) },
            onPermissionReply = { request, decision -> replyToPermission(request, decision) }
        )

        list.addOnScrollListener(object : RecyclerView.OnScrollListener() {
            override fun onScrolled(rv: RecyclerView, dx: Int, dy: Int) {
                scrollDownButton.visibility =
                    if (isNearBottom()) android.view.View.GONE else android.view.View.VISIBLE
            }
        })

        findViewById<ImageButton>(R.id.backButton).setOnClickListener { finish() }
        sendButton.setOnClickListener { send() }
        findViewById<TextView>(R.id.stopButton).setOnClickListener { stopRun() }
        findViewById<ImageButton>(R.id.renameButton).setOnClickListener { showRenameChat() }
        findViewById<ImageButton>(R.id.deleteButton).setOnClickListener { confirmDeleteChat() }
        scrollDownButton.setOnClickListener { scrollToBottom() }

        input.addTextChangedListener(object : android.text.TextWatcher {
            override fun beforeTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) = Unit
            override fun onTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) = Unit
            override fun afterTextChanged(s: android.text.Editable?) {
                val hasText = !s.isNullOrBlank()
                sendButton.alpha = if (hasText) 1f else 0.45f
            }
        })
        sendButton.alpha = 0.45f

        olderButton = findViewById(R.id.olderButton)
        olderButton.setOnClickListener { loadOlder() }

        openChat()
    }

    override fun onStart() {
        super.onStart()
        // Az élő kapcsolat csak akkor fut, amíg a képernyőn vagyunk:
        // háttérben ne fogyjon a mobiladat.
        startLive()
        applyCommandsPolicy()
    }

    override fun onStop() {
        super.onStop()
        eventsJob?.cancel()
        pollJob?.cancel()
        refreshJob?.cancel()
        liveRenderJob?.cancel()
        eventsAlive = false
        // A betöltött beszélgetés megmarad, hogy visszatérve ne töltsük újra.
        saveCache()
    }

    override fun onResume() {
        super.onResume()
        if (sessionId.isBlank()) return
        refreshPending()
        if (firstResume) {
            // Az onCreate/openChat már elindította a betöltést; itt nem
            // kérünk rá még egy kört ugyanazokra az adatokra.
            firstResume = false
        } else {
            scheduleRefresh(0)
        }
    }

    override fun onDestroy() {
        super.onDestroy()
        eventsJob?.cancel()
        pollJob?.cancel()
        refreshJob?.cancel()
        liveRenderJob?.cancel()
    }

    /** Az élő kapcsolat indítása: eseménysáv + biztonsági lekérdezés. */
    private fun startLive() {
        eventsJob?.cancel()
        pollJob?.cancel()
        listenToEvents()
        startPolling()
    }

    /**
     * Eseménysáv. A válasz szövegét tokenenkénti (delta) eseményekből
     * építjük fel, így az első szavak azonnal megjelennek; a teljes
     * üzenetlistát csak a futás határain (eszközhívások, befejezés)
     * kérdezzük le újra.
     */
    private fun listenToEvents() {
        eventsJob = lifecycleScope.launch {
            while (isActive) {
                try {
                    Conn.api(this@ChatActivity).events(EVENT_TYPES).collect { event ->
                        // Bármilyen esemény azt jelenti, hogy él a kapcsolat.
                        eventsAlive = true
                        if (event.sessionId != sessionId) return@collect
                        val data = event.data
                        when (event.type) {
                            "session.text.delta" -> {
                                val id = data?.optString("assistantMessageID").orEmpty()
                                val ordinal = data?.optInt("ordinal", 0) ?: 0
                                val delta = data?.optString("delta").orEmpty()
                                if (id.isNotBlank() && delta.isNotEmpty()) {
                                    live.delta(id, ordinal, delta)
                                    if (activeAssistantId.isBlank()) activeAssistantId = id
                                    running = true
                                    if (awaitingReply) awaitingReply = false
                                    scheduleLiveRender()
                                }
                            }

                            "session.text.started" -> {
                                val id = data?.optString("assistantMessageID").orEmpty()
                                if (id.isNotBlank()) activeAssistantId = id
                                running = true
                            }

                            "session.text.ended" -> {
                                val id = data?.optString("assistantMessageID").orEmpty()
                                val ordinal = data?.optInt("ordinal", 0) ?: 0
                                val text = data?.optString("text").orEmpty()
                                if (id.isNotBlank() && text.isNotEmpty()) {
                                    live.setText(id, ordinal, text)
                                    scheduleLiveRender()
                                }
                                scheduleRefresh(200)
                            }

                            "session.step.started",
                            "session.step.first-token" -> {
                                val id = data?.optString("assistantMessageID").orEmpty()
                                if (id.isNotBlank()) activeAssistantId = id
                                markRunning()
                                scheduleRefresh(150)
                            }

                            "session.execution.started",
                            "session.inbox.enqueued",
                            "session.inbox.delivered" -> {
                                markRunning()
                                scheduleRefresh(150)
                            }

                            "session.step.streamed",
                            "session.step.ended",
                            "session.tool.called",
                            "session.tool.success",
                            "session.tool.failed",
                            "session.tool.progress" -> {
                                running = true
                                scheduleRefresh(200)
                            }

                            "session.execution.succeeded",
                            "session.execution.failed",
                            "session.execution.interrupted",
                            "session.idle" -> {
                                running = false
                                awaitingReply = false
                                activeAssistantId = ""
                                updateBusyUi()
                                scheduleRefresh(0)
                            }

                            "session.renamed" -> {
                                val newTitle = data?.optString("title").orEmpty()
                                if (newTitle.isNotBlank() && newTitle != title) {
                                    title = newTitle
                                    findViewById<TextView>(R.id.chatTitle).text = newTitle
                                }
                            }

                            "session.moved" -> {
                                val dir = data?.optJSONObject("location")
                                    ?.optString("directory").orEmpty()
                                if (dir.isNotBlank() && dir != directory) {
                                    directory = dir
                                    findViewById<TextView>(R.id.chatSubtitle).text = dir
                                }
                                scheduleRefresh(100)
                            }

                            "session.deleted" -> {
                                if (!isFinishing && !isDestroyed) handleSessionDeleted()
                            }

                            "session.status" -> {
                                when (data?.optJSONObject("status")?.optString("type").orEmpty()) {
                                    "idle" -> {
                                        running = false
                                        awaitingReply = false
                                        activeAssistantId = ""
                                        updateBusyUi()
                                        scheduleRefresh(0)
                                    }
                                    "busy", "retry" -> {
                                        markRunning()
                                        scheduleRefresh(0)
                                    }
                                }
                            }

                            "session.retry.scheduled",
                            "session.step.failed" -> {
                                markRunning()
                                scheduleRefresh(150)
                            }

                            "session.inbox.cancelled",
                            "session.inbox.delivery.changed",
                            "session.metadata.updated",
                            "session.permissions" -> {
                                scheduleRefresh(100)
                            }

                            "form.created",
                            "form.replied",
                            "form.cancelled",
                            "permission.asked",
                            "permission.replied" -> {
                                refreshPending()
                            }
                        }
                    }
                } catch (e: CancellationException) {
                    throw e
                } catch (e: Exception) {
                    // a kapcsolat megszakadt; lentebb újrapróbáljuk
                    android.util.Log.d("FreecodeChat", "SSE vege: ${e.javaClass.simpleName}: ${e.message}")
                }
                eventsAlive = false
                delay(RECONNECT_MS)
                scheduleRefresh(0)
            }
        }
    }

    /**
     * A nyitott beszélgetést a gépen (vagy a listáról) törölték. A képernyőn
     * maradunk, de jelzést mutatunk, és a gyorsítótárat is töröljük.
     */
    private fun handleSessionDeleted() {
        sessionGone = true
        live.clear()
        running = false
        awaitingReply = false
        activeAssistantId = ""
        olderCursor = null
        MessageCache.remove(this, sessionId)
        rows = listOf(
            ChatRow.Notice("deleted", "Ezt a beszélgetést a gépen törölték.", true)
        )
        updateOlderButton()
        updateBusyUi()
    }

    /** Futásjelzés bekapcsolása eseményre (a „gondolkodik” buborék is). */
    private fun markRunning() {
        val wasRunning = running
        running = true
        if (!awaitingReply) {
            awaitingSince = System.currentTimeMillis()
            knownAssistantKeys = assistantKeys(rows)
            awaitingReply = true
        }
        if (!wasRunning) updateBusyUi()
    }

    /**
     * A tokenenként érkező deltákat rövid időnként (kb. 40 ms) összevonva
     * rajzoljuk ki, hogy ne induljon újrarajzolás minden egyes karakterért.
     */
    private fun scheduleLiveRender() {
        if (liveRenderJob?.isActive == true) return
        liveRenderJob = lifecycleScope.launch {
            delay(LIVE_RENDER_MS)
            render()
        }
    }

    /**
     * Biztonsági háló. Ha él az eseménysáv, csak válasz közben kérdezünk rá
     * (ritkán), egyébként semmit – így állva nem fogy a mobiladat.
     */
    private fun startPolling() {
        pollJob = lifecycleScope.launch {
            while (isActive) {
                val busy = running || awaitingReply
                if (eventsAlive && !busy) {
                    delay(IDLE_MS)
                    continue
                }
                delay(if (busy) POLL_BUSY_MS else POLL_RETRY_MS)
                if (!eventsAlive) {
                    refreshTail(POLL_TAIL_LIMIT)
                    refreshRunState()
                    // Ha nincs eseménysáv, kérdésekre is magunktól figyelünk.
                    refreshPending()
                } else if (busy) {
                    refreshTail(POLL_TAIL_LIMIT)
                }
            }
        }
    }

    /** Legfeljebb ennyi időnként frissítünk a szerverről, eseményre is. */
    private fun scheduleRefresh(minGapMs: Long) {
        if (sessionGone) return
        if (refreshJob?.isActive == true) {
            refreshAgain = true
            return
        }
        val wait = (minGapMs - (System.currentTimeMillis() - lastRefreshAt)).coerceAtLeast(0)
        refreshJob = lifecycleScope.launch {
            if (wait > 0) delay(wait)
            if (rawMessages.isEmpty()) loadInitial() else refreshTail(TAIL_LIMIT)
            lastRefreshAt = System.currentTimeMillis()
            if (refreshAgain) {
                refreshAgain = false
                scheduleRefresh(0)
            }
        }
    }

    /** Ha egy kérés közben újabb változás jött, a végén rögtön pótoljuk. */
    private fun flushQueuedRefresh() {
        if (!refreshQueued) return
        refreshQueued = false
        scheduleRefresh(0)
    }

    /** A lista aljára fűzött, animált „gondolkodik” sor, amíg válaszra várunk. */
    private fun displayRows(): List<ChatRow> =
        if (awaitingReply) rows + ChatRow.Typing() else rows

    /** A lista újrarajzolása az állapotsorral együtt. */
    private fun applyRows() {
        adapter.update(displayRows())
        updateEmptyState()
    }

    private fun assistantKeys(source: List<ChatRow>): Set<String> =
        source.filterIsInstance<ChatRow.Assistant>().map { it.key }.toSet()

    private fun startWaiting() {
        awaitingReply = true
        awaitingSince = System.currentTimeMillis()
        knownAssistantKeys = assistantKeys(rows)
        updateBusyUi()
    }

    private fun endWaiting() {
        awaitingReply = false
        updateBusyUi()
    }

    private fun updateBusyUi() {
        // A sáv a futó válaszhoz tartozik (Leállítás gombbal); a buborék a várakozáshoz.
        runningBar.visibility = if (running) android.view.View.VISIBLE else android.view.View.GONE
        val stick = isNearBottom()
        applyRows()
        if (stick) scrollToBottom()
    }

    /** Az üres állapot csak akkor látszik, ha még nincs üzenet és nincs válaszra váró kérés. */
    private fun updateEmptyState() {
        val waiting = ::choicePanel.isInitialized && !choicePanel.isEmpty
        val empty = adapter.itemCount == 0 && !waiting
        emptyState.visibility = if (empty) android.view.View.VISIBLE else android.view.View.GONE
        list.visibility = if (empty) android.view.View.INVISIBLE else android.view.View.VISIBLE

        // Kérdés közben a választópanel kapja a helyet; a beviteli sáv csak zavarna.
        composerBar.visibility = if (waiting) android.view.View.GONE else android.view.View.VISIBLE
        if (waiting && !panelWasWaiting && input.hasFocus()) {
            input.clearFocus()
            getSystemService(android.view.inputmethod.InputMethodManager::class.java)
                ?.hideSoftInputFromWindow(input.windowToken, 0)
        }
        panelWasWaiting = waiting
    }

    private fun setConnected(ok: Boolean) {
        connectionDot.setBackgroundResource(
            if (ok) R.drawable.dot_online else R.drawable.dot_busy
        )
    }

    /**
     * A beszélgetés megnyitása. Ha már jártunk itt (van gyorsítótár),
     * azonnal a korábban betöltött üzenetek jelennek meg, és csak a
     * legutóbbi üzeneteket kérjük le a háttérben – így nem törlődik ki
     * és nem töltődik le újra az egész beszélgetés.
     */
    private fun openChat() {
        // A memóriabeli gyorsítótár azonnal elérhető (főszálon, fájl nélkül).
        val inMemory = MessageCache.loadMemory(sessionId)
        if (inMemory != null && inMemory.messages.isNotEmpty()) {
            applyCachedChat(inMemory)
            return
        }
        // Lemezről háttérszálon olvassuk, hogy a megnyitás ne akadjon meg.
        loadingCache = true
        lifecycleScope.launch {
            val cached = withContext(Dispatchers.IO) {
                runCatching { MessageCache.load(this@ChatActivity, sessionId) }.getOrNull()
            }
            loadingCache = false
            if (cached != null && cached.messages.isNotEmpty() && rawMessages.isEmpty()) {
                applyCachedChat(cached)
            } else if (rawMessages.isEmpty() && !loadingMessages) {
                // A közben beérkezett frissítéskérést ez az első betöltés pótolja.
                refreshQueued = false
                // Ha közben elhagytuk a képernyőt, a visszatéréskor töltünk.
                if (!isFinishing && !isDestroyed && eventsJob?.isActive == true) loadInitial()
            } else {
                flushQueuedRefresh()
            }
        }
    }

    /** A gyorsítótárból megjelenített chat, utána csendes frissítés a szerverről. */
    private fun applyCachedChat(cached: CachedChat) {
        rawMessages.clear()
        rawMessages.addAll(cached.messages)
        olderCursor = cached.olderCursor
        rowsDirty = true
        render()
        scrollToBottom()
        // Ha régen jártunk itt, több üzenetet kérünk le, hogy ne maradjon
        // ki a közben érkezett beszélgetés; friss gyorsítótárnál elég a pár.
        val stale = System.currentTimeMillis() - cached.savedAt > CACHE_FRESH_MS
        // Ez a lekérés a betöltés közben sorba állt frissítést is teljesíti.
        refreshQueued = false
        if (eventsJob?.isActive == true) {
            refreshTail(if (stale) INITIAL_LIMIT else TAIL_LIMIT)
        } else {
            // A képernyő elhagyása után ne induljon kérés; visszatéréskor jön.
            refreshQueued = true
        }
    }

    /** A betöltött üzenetek elmentése a gyorsítótárba (az élő szöveggel együtt). */
    private fun saveCache() {
        if (sessionId.isBlank() || rawMessages.isEmpty()) return
        val snapshot = SessionParser.applyLive(rawMessages, live.snapshot())
        runCatching { MessageCache.save(this, sessionId, snapshot, olderCursor, background = true) }
    }

    /** Az első betöltés: csak a legutóbbi üzenetek, a régiek kurzora mellett. */
    private fun loadInitial() {
        if (sessionGone) return
        if (loadingCache) {
            refreshQueued = true
            return
        }
        if (loadingMessages) {
            refreshQueued = true
            return
        }
        loadingMessages = true
        lifecycleScope.launch {
            try {
                val api = Conn.api(this@ChatActivity)
                val page = api.messagePage(sessionId, INITIAL_LIMIT, order = "desc")
                rawMessages.clear()
                rawMessages.addAll(page.messages)
                rowsDirty = true
                olderCursor = page.olderCursor
                loadingMessages = false
                setConnected(true)
                reconcileLive()
                render()
                scrollToBottom()
                saveCache()
                // Egy hosszú válasz sok üzenetből áll, de kevés buborékot ad.
                // Ha kevés a látható sor, húzunk még egy adagot - de csak párszor.
                fillScreen()
                flushQueuedRefresh()
            } catch (e: CancellationException) {
                loadingMessages = false
                throw e
            } catch (e: ApiException) {
                loadingMessages = false
                setConnected(false)
                if (e.status == 404) {
                    sessionGone = true
                    MessageCache.remove(this@ChatActivity, sessionId)
                }
                val message = if (e.status == 404) {
                    "Ez a beszélgetés már nem létezik a gépen."
                } else {
                    e.message ?: getString(R.string.conn_error)
                }
                rows = listOf(ChatRow.Notice("err", message, true))
                applyRows()
                if (e.status == 401) {
                    openPairing()
                }
                flushQueuedRefresh()
            } catch (e: CancellationException) {
                loadingMessages = false
                throw e
            } catch (e: Exception) {
                loadingMessages = false
                setConnected(false)
                rows = listOf(ChatRow.Notice("err", getString(R.string.conn_error), true))
                applyRows()
                flushQueuedRefresh()
            }
        }
    }

    /**
     * Csak a legutóbbi néhány üzenetet kéri le, és a meglévőkhöz fésüli.
     * Az azonosítójuk alapján cseréljük (a folyamatban lévő válasz ugyanaz
     * az üzenet, csak bővül), az újakat pedig a lista végére tesszük.
     */
    private fun refreshTail(limit: Int = TAIL_LIMIT) {
        if (sessionGone) return
        if (loadingMessages) {
            refreshQueued = true
            return
        }
        loadingMessages = true
        lifecycleScope.launch {
            try {
                val page = Conn.api(this@ChatActivity)
                    .messagePage(sessionId, limit, order = "desc")
                mergeNewest(page.messages)
                loadingMessages = false
                setConnected(true)
                reconcileLive()
                render()
                flushQueuedRefresh()
            } catch (e: CancellationException) {
                loadingMessages = false
                throw e
            } catch (e: ApiException) {
                loadingMessages = false
                setConnected(false)
                if (e.status == 404) {
                    // A beszélgetést a gépen törölték: a gyorsítótár is mehet.
                    sessionGone = true
                    MessageCache.remove(this@ChatActivity, sessionId)
                    rows = listOf(ChatRow.Notice(
                        "err",
                        "Ez a beszélgetés már nem létezik a gépen.",
                        true
                    ))
                    applyRows()
                }
                if (e.status == 401) openPairing()
                flushQueuedRefresh()
            } catch (e: Exception) {
                loadingMessages = false
                setConnected(false)
                flushQueuedRefresh()
            }
        }
    }

    private fun mergeNewest(items: List<JSONObject>) {
        if (items.isEmpty()) return
        val byId = HashMap<String, Int>(rawMessages.size * 2)
        rawMessages.forEachIndexed { index, msg -> byId[msg.optString("id")] = index }
        for (msg in items) {
            val index = byId[msg.optString("id")]
            if (index != null) {
                rawMessages[index] = msg
            } else {
                byId[msg.optString("id")] = rawMessages.size
                rawMessages.add(msg)
            }
        }
        rowsDirty = true
        // Nagyon hosszú beszélgetésnél se nőjön korlátlanul a memória.
        // A kurzort megtartjuk, hogy a régebbi üzenetek továbbra is elérhetők
        // legyenek (a gyorsítótár miatt nem tűnnek el a már betöltöttek).
        while (rawMessages.size > MAX_KEPT) {
            rawMessages.removeAt(0)
        }
    }

    /**
     * Az élő (még nem eltárolt) szöveget összeveti a szerverről frissített
     * üzenetekkel: ha a szerver már ugyanazt a szöveget tartalmazza, az élő
     * másolat felesleges; ha a szerver előrébb jár (pl. kimaradt delták a
     * kapcsolat szünetében), átvesszük a hosszabb szöveget.
     */
    private fun reconcileLive() {
        if (live.isEmpty()) return
        val snapshot = live.snapshot() ?: return
        for ((id, blocks) in snapshot) {
            val msg = rawMessages.firstOrNull { it.optString("id") == id } ?: continue
            if (msg.optString("type") != "assistant") continue
            val content = msg.optJSONArray("content") ?: continue
            val stored = ArrayList<String>()
            for (i in 0 until content.length()) {
                val part = content.optJSONObject(i) ?: continue
                if (part.optString("type") == "text") {
                    val t = part.optString("text").trim()
                    if (t.isNotEmpty()) stored.add(t)
                }
            }
            if (stored.isEmpty()) continue
            val liveBlocks = blocks.toSortedMap().entries
                .map { it.key to it.value.trim() }
                .filter { it.second.isNotEmpty() }
            if (liveBlocks.isEmpty()) continue
            if (stored.size == liveBlocks.size) {
                if (stored == liveBlocks.map { it.second }) {
                    live.remove(id)
                    continue
                }
                liveBlocks.forEachIndexed { index, (ordinal, liveText) ->
                    val serverText = stored[index]
                    if (serverText.length > liveText.length && serverText.startsWith(liveText)) {
                        live.setText(id, ordinal, serverText)
                    }
                }
            }
        }
    }

    /** A lista újrarajzolása a letöltött üzenetekből és az élő szövegből. */
    private fun render() {
        if (sessionGone) return
        // A nyers JSON feldolgozása csak akkor fut, ha az üzenetlista változott.
        if (rowsDirty) {
            rowBuilder.setMessages(rawMessages)
            rowsDirty = false
        }
        rows = mergeOptimistic(rowBuilder.rows(live.snapshot()))
        // Ha már megjelent az új válasz, nincs miért „gondolkodik” buborék.
        if (awaitingReply && assistantKeys(rows) != knownAssistantKeys) {
            awaitingReply = false
        }
        // Ha a gép nem is kezdte el, ne ragadjon örökre ott a jelzés.
        if (awaitingReply && !running &&
            System.currentTimeMillis() - awaitingSince > WAIT_FALLBACK_MS
        ) {
            awaitingReply = false
        }
        updateOlderButton()
        updateBusyUi()
    }

    private fun updateOlderButton() {
        if (!::olderButton.isInitialized) return
        val show = loadingOlder || (olderCursor != null && rawMessages.isNotEmpty())
        olderButton.visibility = if (show) android.view.View.VISIBLE else android.view.View.GONE
        olderButton.text =
            if (loadingOlder) getString(R.string.older_loading) else getString(R.string.older_messages)
    }

    /** Korábbi üzenetek betöltése a kurzorral, a lista elejére. */
    private fun loadOlder() {
        if (sessionGone) return
        val cursor = olderCursor ?: return
        if (loadingOlder || loadingMessages) return
        loadingOlder = true
        updateOlderButton()
        lifecycleScope.launch {
            try {
                val page = Conn.api(this@ChatActivity)
                    .messagePage(sessionId, OLDER_LIMIT, cursor = cursor)
                prependOlder(page, keepPosition = true)
            } catch (e: ApiException) {
                if (e.status == 401) openPairing()
            } catch (_: Exception) {
                // marad a gomb, újra lehet próbálni
            } finally {
                loadingOlder = false
                updateOlderButton()
            }
        }
    }

    /** A lista elejére teszi a kapott régebbi üzeneteket, a nézet helyben marad. */
    private suspend fun prependOlder(page: MessagesPage, keepPosition: Boolean) {
        val known = rawMessages.mapTo(HashSet()) { it.optString("id") }
        val fresh = page.messages.filter { it.optString("id") !in known }
        if (fresh.isEmpty()) {
            olderCursor = page.olderCursor
            return
        }
        val before = adapter.itemCount
        rawMessages.addAll(0, fresh)
        rowsDirty = true
        olderCursor = page.olderCursor
        render()
        if (keepPosition) {
            val added = adapter.itemCount - before
            if (added > 0) {
                (list.layoutManager as? LinearLayoutManager)?.scrollToPositionWithOffset(added, 0)
            }
        }
    }

    /**
     * Ha a chat megnyitásakor kevés sor látszik (mert a legutóbbi üzenetek
     * egyetlen válaszból jönnek), még egy-két adagot betöltünk. Legfeljebb
     * [FILL_PAGES] kört, hogy az adatforgalom kiszámítható maradjon.
     */
    private fun fillScreen(tries: Int = 0) {
        if (sessionGone) return
        if (tries >= FILL_PAGES) return
        if (olderCursor == null) return
        if (adapter.itemCount >= MIN_ROWS_FOR_SCREEN) return
        if (loadingOlder || loadingMessages) return
        loadingOlder = true
        lifecycleScope.launch {
            try {
                val page = Conn.api(this@ChatActivity)
                    .messagePage(sessionId, OLDER_LIMIT, cursor = olderCursor)
                prependOlder(page, keepPosition = false)
            } catch (_: Exception) {
                // marad a „Korábbi üzenetek” gomb
            } finally {
                loadingOlder = false
                updateOlderButton()
                fillScreen(tries + 1)
            }
        }
    }

    /**
     * A parancsok automatikus futtatásának beállítása a beszélgetésre.
     *
     * Bekapcsolva „mindent enged” szabályt állít be, ha még nincs ilyen.
     * Kikapcsolva pedig visszaállítja a kérdezést, ha éppen ilyen szabály
     * van érvényben – így a kapcsoló mindkét irányban érvényesül.
     */
    private fun applyCommandsPolicy() {
        if (sessionId.isBlank()) return
        val allow = Prefs.autoRunCommands(this)
        if (commandsPolicy[sessionId] == allow) return
        commandsPolicy[sessionId] = allow
        lifecycleScope.launch {
            try {
                val api = Conn.api(this@ChatActivity)
                val info = api.sessionInfo(sessionId) ?: return@launch
                if (info.allowAll == allow) return@launch
                api.setAutoRun(sessionId, allow)
            } catch (e: CancellationException) {
                throw e
            } catch (_: ApiException) {
                // nem baj, a következő megnyitáskor újra próbáljuk
            } catch (_: Exception) {
            }
        }
    }

    /** Csak a futás állapotát kérdezi le, ha az eseménysáv nem él. */
    private fun refreshRunState() {
        if (sessionGone) return
        lifecycleScope.launch {
            try {
                val info = Conn.api(this@ChatActivity).sessionInfo(sessionId) ?: return@launch
                if (info.running != running) {
                    running = info.running
                    updateBusyUi()
                }
            } catch (e: CancellationException) {
                throw e
            } catch (_: Exception) {
            }
        }
    }

    /** A szerver válasza késhet; a most elküldött szöveget addig is mutatjuk. */
    private var pendingText: String? = null

    private fun mergeOptimistic(fetched: List<ChatRow>): List<ChatRow> {
        val pending = pendingText ?: return fetched
        val alreadyThere = fetched.lastOrNull { it is ChatRow.User }?.let {
            (it as ChatRow.User).text.trim() == pending.trim()
        } ?: false
        if (alreadyThere) {
            pendingText = null
            return fetched
        }
        // Ha már megjelent az új válasz élő szövege, a saját kérdésünk elé kerül.
        val liveIds = live.ids()
        var insertAt = fetched.size
        while (insertAt > 0) {
            val row = fetched[insertAt - 1]
            if (row is ChatRow.Assistant && row.key in liveIds) insertAt-- else break
        }
        val result = ArrayList<ChatRow>(fetched.size + 1)
        result.addAll(fetched.subList(0, insertAt))
        result.add(ChatRow.User("pending", pending))
        result.addAll(fetched.subList(insertAt, fetched.size))
        return result
    }

    private fun send() {
        val text = input.text.toString().trim()
        if (text.isEmpty()) return
        input.setText("")
        pendingText = text
        rows = rows + ChatRow.User("pending", text)
        scrollToBottom()
        startWaiting()

        lifecycleScope.launch {
            try {
                Conn.api(this@ChatActivity).sendPrompt(sessionId, text)
                scheduleRefresh(250)
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                endWaiting()
                pendingText = null
                rows = rows + ChatRow.Notice(
                    "err${System.currentTimeMillis()}",
                    e.message ?: getString(R.string.sending_failed),
                    true
                )
                applyRows()
                scrollToBottom()
            }
        }
    }

    private fun stopRun() {
        lifecycleScope.launch {
            try {
                Conn.api(this@ChatActivity).interrupt(sessionId)
            } catch (e: CancellationException) {
                throw e
            } catch (_: Exception) {
            }
            endWaiting()
            scheduleRefresh(200)
        }
    }

    /** Kérdések és engedélykérések lekérése; a panel csak változáskor épül újra. */
    private fun refreshPending() {
        if (pendingLoading || !::choicePanel.isInitialized) return
        pendingLoading = true
        lifecycleScope.launch {
            try {
                val api = Conn.api(this@ChatActivity)
                // A két kérést párhuzamosan küldjük: egy várakozás, feleannyi idő.
                val (allPermissions, allForms) = coroutineScope {
                    val permissionsJob = async { api.pendingPermissions(sessionId) }
                    val formsJob = async { api.pendingForms(sessionId) }
                    permissionsJob.await() to formsJob.await()
                }
                val permissions = allPermissions
                    .filterNot { suppressedChoices.contains(it.id) }

                // Ha a parancsok automatikus futtatása be van kapcsolva, a
                // kéréseket magunk válaszoljuk meg „mindig” döntéssel, hogy
                // semmi ne álljon meg a telefonon.
                if (permissions.isNotEmpty() && Prefs.autoRunCommands(this@ChatActivity)) {
                    for (request in permissions) {
                        suppressedChoices.add(request.id)
                        runCatching { api.replyPermission(sessionId, request.id, "always") }
                    }
                    pendingLoading = false
                    delay(500)
                    refreshPending()
                    scheduleRefresh(250)
                    return@launch
                }

                if (permissions.isNotEmpty()) {
                    val request = permissions.first()
                    if (choicePanel.permissionId != request.id) {
                        choicePanel.showPermission(request)
                        updateEmptyState()
                    }
                    return@launch
                }

                val forms = allForms
                    .filterNot { suppressedChoices.contains(it.id) }
                if (forms.isNotEmpty()) {
                    val form = forms.first()
                    if (choicePanel.formId != form.id) {
                        choicePanel.showForm(form)
                        updateEmptyState()
                    }
                } else if (!choicePanel.isEmpty) {
                    choicePanel.hide()
                    updateEmptyState()
                }
            } catch (e: CancellationException) {
                throw e
            } catch (e: ApiException) {
                if (e.status == 401) openPairing()
            } catch (_: Exception) {
                // A következő körben újrapróbáljuk.
            } finally {
                pendingLoading = false
            }
        }
    }

    private fun replyToForm(form: ChoiceForm, answer: JSONObject) {
        choicePanel.beginBusy()
        lifecycleScope.launch {
            try {
                Conn.api(this@ChatActivity).replyForm(sessionId, form.id, answer)
                suppressedChoices.add(form.id)
                choicePanel.hide()
                updateEmptyState()
                startWaiting()
                scheduleRefresh(400)
                delay(700)
                refreshPending()
            } catch (e: ApiException) {
                if (e.status == 401) {
                    openPairing()
                } else if (e.status == 404 || e.status == 409) {
                    suppressedChoices.add(form.id)
                    choicePanel.hide()
                    updateEmptyState()
                    scheduleRefresh(300)
                } else {
                    choicePanel.showError(e.message ?: "A válasz küldése nem sikerült.")
                }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                choicePanel.showError(e.message ?: "A válasz küldése nem sikerült.")
            }
        }
    }

    private fun cancelForm(form: ChoiceForm) {
        choicePanel.beginCancelBusy()
        lifecycleScope.launch {
            try {
                Conn.api(this@ChatActivity).cancelForm(sessionId, form.id)
                suppressedChoices.add(form.id)
                choicePanel.hide()
                updateEmptyState()
                scheduleRefresh(400)
                delay(700)
                refreshPending()
            } catch (e: ApiException) {
                if (e.status == 401) {
                    openPairing()
                } else if (e.status == 404 || e.status == 409) {
                    suppressedChoices.add(form.id)
                    choicePanel.hide()
                    updateEmptyState()
                    scheduleRefresh(300)
                } else {
                    choicePanel.showError(e.message ?: "A kérdés törlése nem sikerült.")
                }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                choicePanel.showError(e.message ?: "A kérdés törlése nem sikerült.")
            }
        }
    }

    private fun replyToPermission(request: PendingPermission, decision: String) {
        if (decision == "reject") choicePanel.beginRejectBusy() else choicePanel.beginBusy()
        lifecycleScope.launch {
            try {
                Conn.api(this@ChatActivity).replyPermission(sessionId, request.id, decision)
                suppressedChoices.add(request.id)
                choicePanel.hide()
                updateEmptyState()
                scheduleRefresh(400)
                delay(700)
                refreshPending()
            } catch (e: ApiException) {
                if (e.status == 401) {
                    openPairing()
                } else if (e.status == 404 || e.status == 409) {
                    suppressedChoices.add(request.id)
                    choicePanel.hide()
                    updateEmptyState()
                    scheduleRefresh(300)
                } else {
                    choicePanel.showError(e.message ?: "A válasz küldése nem sikerült.")
                }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                choicePanel.showError(e.message ?: "A válasz küldése nem sikerült.")
            }
        }
    }

    /** Átnevezés: a cím a gépen is megváltozik, mert ugyanaz a beszélgetés. */
    private fun showRenameChat() {
        val view = layoutInflater.inflate(R.layout.dialog_rename, null)
        val layout = view.findViewById<com.google.android.material.textfield.TextInputLayout>(R.id.titleLayout)
        val input = view.findViewById<com.google.android.material.textfield.TextInputEditText>(R.id.titleInput)
        input.setText(title)
        input.setSelection(input.text?.length ?: 0)

        val dialog = androidx.appcompat.app.AlertDialog.Builder(this)
            .setTitle(R.string.rename_chat)
            .setView(view)
            .setNegativeButton(R.string.cancel, null)
            .setPositiveButton(R.string.save, null)
            .create()

        dialog.setOnShowListener {
            // Saját kezelés, hogy hibánál ne záruljon be az ablak.
            dialog.getButton(androidx.appcompat.app.AlertDialog.BUTTON_POSITIVE)
                .setOnClickListener {
                    val newTitle = input.text?.toString()?.trim().orEmpty()
                    if (newTitle.isBlank()) {
                        layout.error = getString(R.string.err_title_missing)
                        return@setOnClickListener
                    }
                    if (newTitle == title) {
                        dialog.dismiss()
                        return@setOnClickListener
                    }
                    dialog.dismiss()
                    renameChat(newTitle)
                }
        }
        dialog.show()
    }

    private fun renameChat(newTitle: String) {
        lifecycleScope.launch {
            try {
                Conn.api(this@ChatActivity).renameSession(sessionId, newTitle)
                title = newTitle
                findViewById<TextView>(R.id.chatTitle).text = newTitle
                android.widget.Toast.makeText(
                    this@ChatActivity,
                    getString(R.string.chat_renamed),
                    android.widget.Toast.LENGTH_SHORT
                ).show()
            } catch (e: ApiException) {
                android.widget.Toast.makeText(
                    this@ChatActivity,
                    e.message ?: getString(R.string.rename_failed),
                    android.widget.Toast.LENGTH_LONG
                ).show()
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                android.widget.Toast.makeText(
                    this@ChatActivity,
                    getString(R.string.rename_failed),
                    android.widget.Toast.LENGTH_LONG
                ).show()
            }
        }
    }

    /** Törlés megerősítéssel – a beszélgetés a gépről is eltűnik. */
    private fun confirmDeleteChat() {
        androidx.appcompat.app.AlertDialog.Builder(this)
            .setTitle(R.string.delete_chat)
            .setMessage(getString(R.string.delete_chat_confirm, title.ifBlank { getString(R.string.freecode) }))
            .setNegativeButton(R.string.cancel, null)
            .setPositiveButton(R.string.delete) { _, _ -> deleteChat() }
            .show()
    }

    private fun deleteChat() {
        lifecycleScope.launch {
            try {
                Conn.api(this@ChatActivity).deleteSession(sessionId)
                MessageCache.remove(this@ChatActivity, sessionId)
                android.widget.Toast.makeText(
                    this@ChatActivity,
                    getString(R.string.chat_deleted),
                    android.widget.Toast.LENGTH_SHORT
                ).show()
                finish()
            } catch (e: ApiException) {
                if (e.status == 404) {
                    finish()
                    return@launch
                }
                android.widget.Toast.makeText(
                    this@ChatActivity,
                    e.message ?: getString(R.string.delete_failed),
                    android.widget.Toast.LENGTH_LONG
                ).show()
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                android.widget.Toast.makeText(
                    this@ChatActivity,
                    getString(R.string.delete_failed),
                    android.widget.Toast.LENGTH_LONG
                ).show()
            }
        }
    }

    private fun openPairing() {
        Prefs.clear(this)
        MessageCache.clear(this)
        startActivity(Intent(this, PairingActivity::class.java))
        finish()
    }

    private fun isNearBottom(): Boolean {
        val lm = list.layoutManager as? LinearLayoutManager ?: return true
        if (lm.findLastVisibleItemPosition() < 0) return true
        return lm.findLastVisibleItemPosition() >= adapter.itemCount - 3
    }

    private fun scrollToBottom() {
        if (adapter.itemCount == 0) return
        list.post { list.scrollToPosition(adapter.itemCount - 1) }
    }

    companion object {
        /** Ennyi üzenetet töltünk le a chat megnyitásakor. */
        private const val INITIAL_LIMIT = 16

        /** Frissítéskor csak a legutóbbi pár üzenetet kérjük le. */
        private const val TAIL_LIMIT = 2
        private const val POLL_TAIL_LIMIT = 2

        /** Egy „korábbi üzenetek” kattintás ennyit tölt be. */
        private const val OLDER_LIMIT = 20

        /** Ennél régebbi gyorsítótárnál több üzenetet kérünk le nyitáskor. */
        private const val CACHE_FRESH_MS = 10 * 60 * 1000L

        /** Ennél többet nem tartunk a memóriában (gyakorlatilag sosem érhető el). */
        private const val MAX_KEPT = 3000

        /** Ha kevés sor látszik, ennyi extra adagot töltünk be induláskor. */
        private const val FILL_PAGES = 1
        private const val MIN_ROWS_FOR_SCREEN = 5

        /** Az élő delták kirajzolásának összevonási ideje. */
        private const val LIVE_RENDER_MS = 40L

        /** Válasz közben a biztonsági lekérdezés ritmusa. */
        private const val POLL_BUSY_MS = 6000L

        /** Ha az eseménysáv áll, ennyit várunk két próba között. */
        private const val POLL_RETRY_MS = 30_000L

        private const val IDLE_MS = 60_000L
        private const val RECONNECT_MS = 10_000L

        private const val WAIT_FALLBACK_MS = 60_000L

        /**
         * Csak ezekre az eseményekre iratkozunk fel. A gondolatfolyam
         * (reasoning.delta) nélkül kevesebb adat jön, a válasz szövegét
         * viszont tokenenként (delta) kapjuk.
         */
        private val EVENT_TYPES = listOf(
            "session.execution.started",
            "session.execution.succeeded",
            "session.execution.failed",
            "session.execution.interrupted",
            "session.inbox.enqueued",
            "session.inbox.delivered",
            "session.inbox.cancelled",
            "session.inbox.delivery.changed",
            "session.step.started",
            "session.step.first-token",
            "session.step.streamed",
            "session.step.ended",
            "session.step.failed",
            "session.text.started",
            "session.text.delta",
            "session.text.ended",
            "session.tool.called",
            "session.tool.progress",
            "session.tool.success",
            "session.tool.failed",
            "session.status",
            "session.retry.scheduled",
            "session.metadata.updated",
            "session.permissions",
            "session.renamed",
            "session.moved",
            "session.deleted",
            "session.idle",
            "form.created",
            "form.replied",
            "form.cancelled",
            "permission.asked",
            "permission.replied"
        )

        const val EXTRA_SESSION_ID = "session_id"
        const val EXTRA_TITLE = "session_title"
        const val EXTRA_DIRECTORY = "session_directory"
    }
}
