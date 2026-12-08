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
import kotlinx.coroutines.launch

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
    private var loadedOnce = false

    /** Az utolsó betöltés nem sikerült (pl. nem fut a gép). */
    private var loadFailed = false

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

        adapter = SessionsAdapter(
            onClick = { session -> openChat(session) },
            onLongClick = { session -> confirmDelete(session) }
        )
        list.layoutManager = LinearLayoutManager(this)
        list.adapter = adapter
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
            loadSessions(true)
        }
        // Az onCreate már betöltött; a közvetlen utána következő onResume
        // ne indítson második, felesleges kérést.
        loadedOnce = true
    }

    override fun onResume() {
        super.onResume()
        if (!Prefs.isPaired(this)) return
        statusText.text = Conn.label(this)
        if (loadedOnce) {
            loadedOnce = false
            return
        }
        loadSessions(true)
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
        adapter.update(filtered)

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

    private fun loadSessions(showSpinner: Boolean) {
        if (!Prefs.isPaired(this)) return
        if (showSpinner && !swipe.isRefreshing) swipe.isRefreshing = true
        lifecycleScope.launch {
            try {
                val sessions = Conn.api(this@SessionsActivity).listSessions()
                allSessions = sessions
                loadFailed = false
                applyFilter()
                statusDot.setBackgroundResource(R.drawable.dot_online)
                statusText.text = getString(R.string.connected_to, Conn.label(this@SessionsActivity))
            } catch (e: ApiException) {
                loadFailed = true
                applyFilter()
                statusDot.setBackgroundResource(R.drawable.dot_busy)
                statusText.text = e.message ?: getString(R.string.conn_error)
                if (e.status == 401) {
                    Prefs.clear(this@SessionsActivity)
                    openPairing()
                }
            } catch (e: Exception) {
                loadFailed = true
                applyFilter()
                statusDot.setBackgroundResource(R.drawable.dot_busy)
                statusText.text = getString(R.string.conn_error)
            } finally {
                swipe.isRefreshing = false
            }
        }
    }

    private fun createSession() {
        if (!Prefs.isPaired(this)) {
            openPairing()
            return
        }
        val directory = chosenDirectory()
        lifecycleScope.launch {
            try {
                val session = Conn.api(this@SessionsActivity)
                    .createSession(getString(R.string.new_chat), directory)
                if (directory.isNotBlank()) Prefs.setNewChatDirectory(this@SessionsActivity, directory)
                openChat(session)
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

    /** Mappaválasztó a legutóbbi beszélgetések mappáiból. */
    private fun chooseDirectory() {
        if (!Prefs.isPaired(this)) {
            openPairing()
            return
        }
        val dirs = allSessions.map { it.directory }
            .filter { it.isNotBlank() }
            .distinct()
            .take(8)
        if (dirs.isEmpty()) {
            createSession()
            return
        }
        val current = Prefs.newChatDirectory(this)
        val labels = dirs.map { it.replace('\\', '/') }.toTypedArray()
        val checked = dirs.indexOf(current).coerceAtLeast(0)
        androidx.appcompat.app.AlertDialog.Builder(this)
            .setTitle(R.string.choose_folder)
            .setSingleChoiceItems(labels, checked) { dialog, which ->
                Prefs.setNewChatDirectory(this, dirs[which])
                dialog.dismiss()
                createSession()
            }
            .setNegativeButton(R.string.cancel, null)
            .show()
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
                allSessions = allSessions.filterNot { it.id == session.id }
                applyFilter()
                Toast.makeText(
                    this@SessionsActivity,
                    getString(R.string.chat_deleted),
                    Toast.LENGTH_SHORT
                ).show()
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
}
