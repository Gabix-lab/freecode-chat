package com.freecode.chatcontrol

import android.app.Activity
import android.graphics.Bitmap
import android.graphics.Canvas
import android.view.View
import com.google.android.material.button.MaterialButton
import com.google.android.material.textfield.TextInputEditText
import org.junit.Assume.assumeTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File
import java.io.FileOutputStream

/**
 * Fejlesztői segédlet: a kapcsolódás képernyőit rajzolja ki PNG-be.
 * Normál teszteknél kimarad; futtatás:
 *
 *   FREECODE_SHOTS=1 gradlew testDebugUnitTest --tests "*ScreenshotTest"
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [30], qualifiers = "w360dp-h640dp-xhdpi")
class ScreenshotTest {

    @Test
    fun welcomeEsUrlap() {
        assumeTrue(System.getenv("FREECODE_SHOTS") == "1")

        val activity = Robolectric.buildActivity(PairingActivity::class.java).setup().get()
        save(activity, "onboarding-1")

        activity.findViewById<MaterialButton>(R.id.forwardButton).performClick()
        save(activity, "onboarding-2")

        activity.findViewById<TextInputEditText>(R.id.hostInput)
            .setText("https://sajat-nev.ngrok-free.dev")
        activity.findViewById<TextInputEditText>(R.id.codeInput)
            .setText("mG3wX2KucgvqdWArLXE-Ig")
        save(activity, "onboarding-3")
    }

    private fun save(activity: Activity, name: String) {
        val width = 720
        val height = 1520
        val root = activity.window.decorView
        root.measure(
            View.MeasureSpec.makeMeasureSpec(width, View.MeasureSpec.EXACTLY),
            View.MeasureSpec.makeMeasureSpec(height, View.MeasureSpec.EXACTLY)
        )
        root.layout(0, 0, width, height)

        val bitmap = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
        root.draw(Canvas(bitmap))

        val dir = File("../artifacts").also { it.mkdirs() }
        FileOutputStream(File(dir, "$name.png")).use {
            bitmap.compress(Bitmap.CompressFormat.PNG, 100, it)
        }
    }
}
