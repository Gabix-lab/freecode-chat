package com.freecode.chatcontrol

import android.content.ClipboardManager
import android.content.Context
import android.os.Bundle
import android.view.View
import android.view.inputmethod.InputMethodManager
import android.widget.TextView
import android.widget.Toast
import androidx.appcompat.app.AppCompatActivity
import androidx.lifecycle.lifecycleScope
import com.google.android.material.button.MaterialButton
import com.google.android.material.materialswitch.MaterialSwitch
import com.google.android.material.textfield.TextInputEditText
import com.google.android.material.textfield.TextInputLayout
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/**
 * Kapcsolódás a számítógépen futó Freecode-hoz.
 *
 * Első indításkor három lépésen vezeti végig a felhasználót:
 *   1. mit kell a gépen megtenni,
 *   2. a cím és a kód beírása,
 *   3. visszajelzés arról, hogy sikerült.
 *
 * Ha már be van állítva, egyenesen az űrlapot nyitja meg szerkesztésre.
 */
class PairingActivity : AppCompatActivity() {

    private lateinit var welcomeBlock: View
    private lateinit var formBlock: View
    private lateinit var successBlock: View
    private lateinit var backButton: MaterialButton
    private lateinit var forwardButton: MaterialButton

    private lateinit var hostInput: TextInputEditText
    private lateinit var codeInput: TextInputEditText
    private lateinit var hostLayout: TextInputLayout
    private lateinit var codeLayout: TextInputLayout
    private lateinit var connectButton: MaterialButton
    private lateinit var disconnectButton: MaterialButton
    private lateinit var progressRow: View
    private lateinit var errorText: TextView
    private lateinit var autoRunSwitch: MaterialSwitch
    private lateinit var helpToggle: MaterialButton
    private lateinit var helpBox: View

    private var finished = false

    /** Első beállítás: még nincs mentett kapcsolat. */
    private val firstRun: Boolean by lazy { !Prefs.isPaired(this) }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_pairing)

        welcomeBlock = findViewById(R.id.welcomeBlock)
        formBlock = findViewById(R.id.formBlock)
        successBlock = findViewById(R.id.successBlock)
        backButton = findViewById(R.id.backButton)
        forwardButton = findViewById(R.id.forwardButton)

        hostInput = findViewById(R.id.hostInput)
        codeInput = findViewById(R.id.codeInput)
        hostLayout = findViewById(R.id.hostLayout)
        codeLayout = findViewById(R.id.codeLayout)
        connectButton = findViewById(R.id.connectButton)
        disconnectButton = findViewById(R.id.disconnectButton)
        progressRow = findViewById(R.id.progressRow)
        errorText = findViewById(R.id.errorText)
        autoRunSwitch = findViewById(R.id.autoRunSwitch)
        helpToggle = findViewById(R.id.helpToggle)
        helpBox = findViewById(R.id.helpBox)

        // A korábban beírt cím megmarad, hogy ne kelljen újra gépelni.
        val savedHost = Prefs.lastHost(this).ifBlank { Prefs.host(this) }
        if (savedHost.isNotBlank()) hostInput.setText(savedHost)
        disconnectButton.visibility = if (Prefs.isPaired(this)) View.VISIBLE else View.GONE

        autoRunSwitch.isChecked = Prefs.autoRunCommands(this)
        autoRunSwitch.setOnCheckedChangeListener { _, checked ->
            // A beszélgetés a megnyitásakor veszi át a beállítást.
            Prefs.setAutoRunCommands(this, checked)
        }

        forwardButton.setOnClickListener { showForm(fromWelcome = true) }
        backButton.setOnClickListener { showWelcome() }
        connectButton.setOnClickListener { connect() }
        findViewById<MaterialButton>(R.id.pasteHostButton).setOnClickListener {
            pasteInto(hostInput, hostLayout, onlyHost = true)
        }
        findViewById<MaterialButton>(R.id.pasteCodeButton).setOnClickListener {
            pasteInto(codeInput, codeLayout, onlyHost = false)
        }
        helpToggle.setOnClickListener { toggleHelp() }

        disconnectButton.setOnClickListener {
            Prefs.clear(this)
            MessageCache.clear(this)
            hostInput.text?.clear()
            codeInput.text?.clear()
            Toast.makeText(this, getString(R.string.disconnect), Toast.LENGTH_SHORT).show()
            finish()
        }

        if (firstRun) showWelcome() else showForm(fromWelcome = false)
    }

    // ---------------------------------------------------------------- lépések

    private fun showWelcome() {
        welcomeBlock.visibility = View.VISIBLE
        formBlock.visibility = View.GONE
        successBlock.visibility = View.GONE
    }

    private fun showForm(fromWelcome: Boolean) {
        welcomeBlock.visibility = View.GONE
        formBlock.visibility = View.VISIBLE
        successBlock.visibility = View.GONE
        backButton.visibility = if (fromWelcome) View.VISIBLE else View.GONE
    }

    private fun showSuccess() {
        hideKeyboard()
        welcomeBlock.visibility = View.GONE
        formBlock.visibility = View.GONE
        successBlock.visibility = View.VISIBLE
        setResult(RESULT_OK)

        findViewById<MaterialButton>(R.id.doneButton).setOnClickListener { finishOnce() }
        // Egy pillanatig látszik, hogy sikerült, aztán magától továbblép.
        lifecycleScope.launch {
            delay(1400)
            finishOnce()
        }
    }

    private fun finishOnce() {
        if (finished) return
        finished = true
        finish()
    }

    private fun toggleHelp() {
        val open = helpBox.visibility != View.VISIBLE
        helpBox.visibility = if (open) View.VISIBLE else View.GONE
        helpToggle.setText(if (open) R.string.help_hide else R.string.help_show)
    }

    // ------------------------------------------------------------- kapcsolódás

    private fun connect() {
        val host = hostInput.text?.toString()?.trim().orEmpty()
        val code = codeInput.text?.toString()?.trim().orEmpty()

        hostLayout.error = null
        codeLayout.error = null
        errorText.visibility = View.GONE

        if (host.isBlank()) {
            hostLayout.error = getString(R.string.err_host_missing)
            return
        }
        if (code.isBlank() && !Prefs.isPaired(this)) {
            codeLayout.error = getString(R.string.err_code_missing)
            return
        }

        val normalized = FreecodeApi.normalizeHost(host)
        Prefs.setLastHost(this, normalized)
        hideKeyboard()
        setBusy(true)

        // Már beállított eszköz: elég a címet átírni, a token megmarad.
        if (code.isBlank()) {
            lifecycleScope.launch {
                try {
                    val base = FreecodeApi.resolveBase(normalized, Prefs.token(this@PairingActivity))
                    Prefs.save(this@PairingActivity, base, Prefs.token(this@PairingActivity))
                    showSuccess()
                } catch (e: Exception) {
                    showError(messageFor(e))
                } finally {
                    setBusy(false)
                }
            }
            return
        }

        lifecycleScope.launch {
            try {
                val token = FreecodeApi.pair(normalized, code)
                val base = FreecodeApi.resolveBase(normalized, token)
                Prefs.save(this@PairingActivity, base, token)
                showSuccess()
            } catch (e: Exception) {
                showError(messageFor(e))
            } finally {
                setBusy(false)
            }
        }
    }

    /** A hibaüzenet mindig mondja meg, mit lehet tenni. */
    private fun messageFor(e: Throwable): String = when {
        e is ApiException && (e.status == 400 || e.status == 401 || e.status == 404) ->
            getString(R.string.err_bad_code)
        e is ApiException && e.status == 0 ->
            getString(R.string.err_unreachable)
        else -> getString(R.string.conn_error)
    }

    private fun setBusy(busy: Boolean) {
        progressRow.visibility = if (busy) View.VISIBLE else View.GONE
        connectButton.isEnabled = !busy
        connectButton.text =
            if (busy) getString(R.string.connect) + "…" else getString(R.string.connect)
        hostInput.isEnabled = !busy
        codeInput.isEnabled = !busy
    }

    private fun showError(message: String) {
        errorText.text = message
        errorText.visibility = View.VISIBLE
    }

    // ----------------------------------------------------------------- vágólap

    /**
     * Beillesztés a vágólapról. Ha a gépen kimásolt szövegben ott van a cím
     * vagy a kód, kiemeli belőle – így elég a teljes szöveget kimásolni.
     */
    private fun pasteInto(target: TextInputEditText, layout: TextInputLayout, onlyHost: Boolean) {
        val text = readClipboard()
        layout.error = null
        if (text.isBlank()) {
            Toast.makeText(this, getString(R.string.paste_empty), Toast.LENGTH_SHORT).show()
            return
        }
        if (onlyHost) {
            val host = extractHost(text)
            if (host.isBlank()) {
                Toast.makeText(this, getString(R.string.paste_no_host), Toast.LENGTH_SHORT).show()
                return
            }
            target.setText(host)
            // Ha a kimásolt szövegben a kód is ott van, azt is kitöltjük.
            val code = extractCode(text)
            if (code.isNotBlank()) codeInput.setText(code)
        } else {
            val code = extractCode(text)
            if (code.isBlank()) {
                Toast.makeText(this, getString(R.string.paste_no_code), Toast.LENGTH_SHORT).show()
                return
            }
            target.setText(code)
            // Cím is jöhet ugyanabból a szövegből.
            val host = extractHost(text)
            if (host.isNotBlank() && hostInput.text.isNullOrBlank()) hostInput.setText(host)
        }
        target.setSelection(target.text?.length ?: 0)
    }

    private fun readClipboard(): String {
        val manager = getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager ?: return ""
        val clip = manager.primaryClip ?: return ""
        if (clip.itemCount == 0) return ""
        return clip.getItemAt(0).coerceToText(this)?.toString().orEmpty().trim()
    }

    /** A szövegben lévő webcím, IP-cím, vagy egy magában álló gépnév. */
    private fun extractHost(text: String): String {
        Regex("""https?://[^\s"'<>]+""").find(text)?.let { match ->
            return match.value.trimEnd('/', '.', ',', ')', ']')
        }
        // Tailscale/IP-s cím: 100.65.212.101:4096 vagy ugyanez port nélkül.
        Regex("""(?<!\d)(\d{1,3}(?:\.\d{1,3}){3})(?::\d{1,5})?(?!\d)""").find(text)?.let { match ->
            return match.value
        }
        // „Szerver címe: valami:4096” alakú sor a gépről kimásolt szövegben.
        Regex("""(?i)c[ií]me?\s*[:=]\s*([\w.-]+(?::\d{1,5})?)""").find(text)?.let { match ->
            return match.groupValues[1]
        }
        val single = text.trim()
        if (!single.contains(' ') && Regex("""^[\w.-]+(:\d{1,5})?$""").matches(single)) {
            return single
        }
        return ""
    }

    /** Párosító kód: a „kód:” felirat után, vagy magában álló hosszú sor. */
    private fun extractCode(text: String): String {
        Regex("""(?i)k[óo]d\s*[:=]\s*(\S+)""").find(text)?.let { match ->
            return match.groupValues[1].trim().trimEnd('.', ',')
        }
        val single = text.trim()
        if (!single.contains(' ') && Regex("""^[A-Za-z0-9_-]{8,}$""").matches(single)) {
            return single
        }
        // A gépen kiírt sorok közül az utolsó hosszú, szóköz nélküli darab.
        return text.split('\n')
            .map { it.trim() }
            .lastOrNull { Regex("""^[A-Za-z0-9_-]{16,}$""").matches(it) }
            .orEmpty()
    }

    private fun hideKeyboard() {
        val imm = getSystemService(Context.INPUT_METHOD_SERVICE) as? InputMethodManager
        imm?.hideSoftInputFromWindow(currentFocus?.windowToken, 0)
        currentFocus?.clearFocus()
    }
}
