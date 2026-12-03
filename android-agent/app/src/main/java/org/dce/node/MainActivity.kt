package org.dce.node

import android.app.Activity
import android.content.Intent
import android.os.Bundle
import android.widget.Button
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.TextView

class MainActivity : Activity() {
    private lateinit var status: TextView
    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        status = TextView(this).apply { text = "DCE Node Agent\n\n${CapabilityProbe.collect(this@MainActivity).wire().replace("|", "\n")}" }
        val token = EditText(this).apply { hint = "Pairing token (16+ characters)" }
        val password = EditText(this).apply { hint = "PKCS#12 password" }
        val start = Button(this).apply {
            text = "Start TLS node"
            setOnClickListener {
                val intent = Intent(this@MainActivity, NodeService::class.java)
                    .putExtra(NodeService.EXTRA_TOKEN, token.text.toString())
                    .putExtra(NodeService.EXTRA_PASSWORD, password.text.toString())
                startForegroundService(intent)
                status.append("\n\nStart requested. Certificate: files/node.p12; port: 4711")
            }
        }
        val certificate = Button(this).apply { text = "Select node.p12 certificate"; setOnClickListener {
            startActivityForResult(Intent(Intent.ACTION_OPEN_DOCUMENT).apply { type = "application/x-pkcs12"; addCategory(Intent.CATEGORY_OPENABLE) }, 7)
        }}
        setContentView(LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL; setPadding(32, 32, 32, 32)
            addView(status); addView(token); addView(password); addView(certificate); addView(start)
        })
    }
    @Deprecated("Activity result API retained for API 26 compatibility")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        if (requestCode == 7 && resultCode == RESULT_OK && data?.data != null) {
            contentResolver.openInputStream(data.data!!)?.use { input -> openFileOutput("node.p12", MODE_PRIVATE).use { input.copyTo(it) } }
            status.append("\n\nCertificate imported into protected app storage.")
        }
    }
}
