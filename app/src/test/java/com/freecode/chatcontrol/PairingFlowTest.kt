package com.freecode.chatcontrol

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.view.View
import com.google.android.material.textfield.TextInputEditText
import com.google.android.material.textfield.TextInputLayout
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/**
 * Az első használat folyamatát ellenőrzi eszköz nélkül:
 * üdvözlő lépések -> űrlap -> hibaüzenetek -> beillesztés.
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [30])
class PairingFlowTest {

    @Test
    fun `elso inditaskor a bevezeto lathato, tovabb utan az urlap`() {
        val activity = Robolectric.buildActivity(PairingActivity::class.java).setup().get()

        assertEquals(View.VISIBLE, activity.findViewById<View>(R.id.welcomeBlock).visibility)
        assertEquals(View.GONE, activity.findViewById<View>(R.id.formBlock).visibility)

        activity.findViewById<View>(R.id.forwardButton).performClick()

        assertEquals(View.GONE, activity.findViewById<View>(R.id.welcomeBlock).visibility)
        assertEquals(View.VISIBLE, activity.findViewById<View>(R.id.formBlock).visibility)
        assertEquals(View.VISIBLE, activity.findViewById<View>(R.id.backButton).visibility)

        activity.findViewById<View>(R.id.backButton).performClick()
        assertEquals(View.VISIBLE, activity.findViewById<View>(R.id.welcomeBlock).visibility)
    }

    @Test
    fun `ures urlapon a ket mezo jelzi, mi hianyzik`() {
        val activity = Robolectric.buildActivity(PairingActivity::class.java).setup().get()
        activity.findViewById<View>(R.id.forwardButton).performClick()

        activity.findViewById<View>(R.id.connectButton).performClick()

        assertNotNull(
            "A cim mezoben meg kell jelennie a hibanak",
            activity.findViewById<TextInputLayout>(R.id.hostLayout).error
        )
        assertNull(activity.findViewById<TextInputLayout>(R.id.codeLayout).error)
    }

    @Test
    fun `beillesztes kiemeli a cimet es a kodot a vagszovegbol`() {
        val activity = Robolectric.buildActivity(PairingActivity::class.java).setup().get()
        activity.findViewById<View>(R.id.forwardButton).performClick()

        val clipboard = activity.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
        clipboard.setPrimaryClip(
            ClipData.newPlainText(
                "Freecode",
                "Cim: https://pelda.example.dev\nParosito kod: mG3wX2KucgvqdWArLXE-Ig"
            )
        )

        activity.findViewById<View>(R.id.pasteHostButton).performClick()

        val host = activity.findViewById<TextInputEditText>(R.id.hostInput).text.toString()
        val code = activity.findViewById<TextInputEditText>(R.id.codeInput).text.toString()
        assertEquals("https://pelda.example.dev", host)
        assertEquals("mG3wX2KucgvqdWArLXE-Ig", code)
    }

    @Test
    fun `tailscale cim is kiemelheto a gep szovegebol`() {
        val activity = Robolectric.buildActivity(PairingActivity::class.java).setup().get()
        activity.findViewById<View>(R.id.forwardButton).performClick()

        val clipboard = activity.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
        clipboard.setPrimaryClip(
            ClipData.newPlainText(
                "Freecode",
                "Szerver címe:  100.65.212.101:4096\nPárosító kód:  mG3wX2KucgvqdWArLXE-Ig"
            )
        )

        activity.findViewById<View>(R.id.pasteHostButton).performClick()

        val host = activity.findViewById<TextInputEditText>(R.id.hostInput).text.toString()
        val code = activity.findViewById<TextInputEditText>(R.id.codeInput).text.toString()
        assertEquals("100.65.212.101:4096", host)
        assertEquals("mG3wX2KucgvqdWArLXE-Ig", code)
    }

    @Test
    fun `magaban allo kod is beillesztheto`() {
        val activity = Robolectric.buildActivity(PairingActivity::class.java).setup().get()
        activity.findViewById<View>(R.id.forwardButton).performClick()

        val clipboard = activity.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
        clipboard.setPrimaryClip(ClipData.newPlainText("Freecode", "mG3wX2KucgvqdWArLXE-Ig"))

        activity.findViewById<View>(R.id.pasteCodeButton).performClick()

        assertEquals(
            "mG3wX2KucgvqdWArLXE-Ig",
            activity.findViewById<TextInputEditText>(R.id.codeInput).text.toString()
        )
    }
}
