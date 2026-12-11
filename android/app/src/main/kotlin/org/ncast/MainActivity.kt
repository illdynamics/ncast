package org.ncast

import android.app.Activity
import android.os.Bundle
import android.view.Gravity
import android.widget.Button
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import android.widget.Toast

class MainActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(48, 48, 48, 48)
        }
        val scroll = ScrollView(this).apply { addView(root) }
        setContentView(scroll)

        val title = TextView(this).apply {
            text = "Ncast"
            textSize = 26f
            gravity = Gravity.CENTER_HORIZONTAL
        }
        root.addView(title)

        val subtitle = TextView(this).apply {
            text = "Independent casting. Any network. Any supported device."
            textSize = 14f
            gravity = Gravity.CENTER_HORIZONTAL
            setPadding(0, 8, 0, 24)
        }
        root.addView(subtitle)

        val fingerprintLabel = TextView(this).apply {
            text = "Device identity fingerprint:"
            textSize = 14f
        }
        root.addView(fingerprintLabel)

        val fingerprint = TextView(this).apply {
            text = safe { Native.deviceFingerprint(filesDir.absolutePath) }
            textSize = 12f
            setTextIsSelectable(true)
            setPadding(0, 4, 0, 16)
        }
        root.addView(fingerprint)

        val hostLabel = TextView(this).apply { text = "Pairing host:" }
        root.addView(hostLabel)
        val hostInput = EditText(this).apply {
            hint = "192.168.1.20"
            setText("127.0.0.1")
        }
        root.addView(hostInput)

        val portInput = EditText(this).apply {
            hint = "47878"
            setText("47878")
            inputType = android.text.InputType.TYPE_CLASS_NUMBER
        }
        root.addView(portInput)

        val token = TextView(this).apply {
            text = ""
            textSize = 11f
            setTextIsSelectable(true)
            setPadding(0, 8, 0, 8)
        }
        root.addView(token)

        val generate = Button(this).apply {
            text = "Preview pairing token (offline)"
            setOnClickListener {
                val host = hostInput.text.toString().ifBlank { "127.0.0.1" }
                val port = portInput.text.toString().toIntOrNull() ?: 47878
                token.text = safe { Native.generatePairingToken(filesDir.absolutePath, host, port) }
            }
        }
        root.addView(generate)

        val manualLabel = TextView(this).apply {
            text = "Validate a receiver token format (ncast://pair?...):"
            setPadding(0, 24, 0, 0)
        }
        root.addView(manualLabel)
        val manualInput = EditText(this).apply { hint = "ncast://pair?..."; textSize = 11f }
        root.addView(manualInput)

        val pair = Button(this).apply {
            text = "Parse pairing token"
            setOnClickListener {
                val parsed = safe { Native.parsePairingToken(manualInput.text.toString()) }
                Toast.makeText(this@MainActivity, parsed, Toast.LENGTH_LONG).show()
            }
        }
        root.addView(pair)

        val note = TextView(this).apply {
            text = "Pairing is a local preview only. No listener or authentication is active. Screen capture and MediaProjection are not yet wired."
            textSize = 12f
            setPadding(0, 24, 0, 0)
        }
        root.addView(note)
    }

    private fun safe(block: () -> String): String =
        try {
            block()
        } catch (t: Throwable) {
            "unavailable: ${t.message}"
        }
}
