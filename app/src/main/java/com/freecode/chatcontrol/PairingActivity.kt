package com.freecode.chatcontrol

import android.os.Bundle
import android.view.View
import android.widget.Toast
import androidx.appcompat.app.AppCompatActivity
import androidx.lifecycle.lifecycleScope
import com.google.android.material.button.MaterialButton
import com.google.android.material.textfield.TextInputEditText
import com.google.android.material.textfield.TextInputLayout
import kotlinx.coroutines.launch

class PairingActivity : AppCompatActivity() {

    private lateinit var hostInput: TextInputEditText
    private lateinit var codeInput: TextInputEditText
    private lateinit var hostLayout: TextInputLayout
    private lateinit var codeLayout: TextInputLayout
    private lateinit var connectButton: MaterialButton
    private lateinit var disconnectButton: MaterialButton
    private lateinit var progress: View
    private lateinit var errorText: android.widget.TextView
    private lateinit var autoRunSwitch: com.google.android.material.materialswitch.MaterialSwitch

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_pairing)

        hostInput = findViewById(R.id.hostInput)
        codeInput = findViewById(R.id.codeInput)
        hostLayout = findViewById(R.id.hostLayout)
        codeLayout = findViewById(R.id.codeLayout)
        connectButton = findViewById(R.id.connectButton)
        disconnectButton = findViewById(R.id.disconnectButton)
        progress = findViewById(R.id.progress)
        errorText = findViewById(R.id.errorText)

        if (Prefs.host(this).isNotBlank()) {
            hostInput.setText(Prefs.host(this))
        }
        disconnectButton.visibility = if (Prefs.isPaired(this)) View.VISIBLE else View.GONE

        autoRunSwitch = findViewById(R.id.autoRunSwitch)
        autoRunSwitch.isChecked = Prefs.autoRunCommands(this)
        autoRunSwitch.setOnCheckedChangeListener { _, checked ->
            // A beszélgetés a megnyitásakor veszi át a beállítást.
            Prefs.setAutoRunCommands(this, checked)
        }

        connectButton.setOnClickListener { connect() }

        disconnectButton.setOnClickListener {
            Prefs.clear(this)
            hostInput.text?.clear()
            codeInput.text?.clear()
            disconnectButton.visibility = View.GONE
            Toast.makeText(this, getString(R.string.disconnect), Toast.LENGTH_SHORT).show()
            finish()
        }
    }

    private fun connect() {
        val host = hostInput.text?.toString()?.trim().orEmpty()
        val code = codeInput.text?.toString()?.trim().orEmpty()

        hostLayout.error = null
        codeLayout.error = null
        errorText.visibility = View.GONE

        if (host.isBlank()) {
            hostLayout.error = getString(R.string.field_host)
            return
        }
        if (code.isBlank() && !Prefs.isPaired(this)) {
            codeLayout.error = getString(R.string.field_code)
            return
        }

        val normalized = FreecodeApi.normalizeHost(host)
        setBusy(true)

        // Már párosított eszköz: elég a címet átírni, a token marad.
        if (code.isBlank()) {
            lifecycleScope.launch {
                try {
                    val base = FreecodeApi.resolveBase(normalized, Prefs.token(this@PairingActivity))
                    Prefs.save(this@PairingActivity, base, Prefs.token(this@PairingActivity))
                    setResult(RESULT_OK)
                    finish()
                } catch (e: ApiException) {
                    showError(e.message ?: getString(R.string.conn_error))
                } catch (e: Exception) {
                    showError(getString(R.string.conn_error))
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
                setResult(RESULT_OK)
                finish()
            } catch (e: ApiException) {
                showError(e.message ?: getString(R.string.conn_error))
            } catch (e: Exception) {
                showError(getString(R.string.conn_error))
            } finally {
                setBusy(false)
            }
        }
    }

    private fun setBusy(busy: Boolean) {
        progress.visibility = if (busy) View.VISIBLE else View.GONE
        connectButton.isEnabled = !busy
        connectButton.text =
            if (busy) getString(R.string.connect) + "…" else getString(R.string.connect)
    }

    private fun showError(message: String) {
        errorText.text = message
        errorText.visibility = View.VISIBLE
    }
}
