package com.vtm.app

import android.app.NativeActivity
import android.content.Intent
import android.os.Bundle
import android.view.KeyEvent
import android.widget.Toast
import java.io.ByteArrayOutputStream

/** Hosts the Rust (Slint) UI. Rust talks to Kotlin through [Bridge]. */
class MainActivity : NativeActivity() {

    private var pendingSave: ByteArray? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        Bridge.activity = this
        super.onCreate(savedInstanceState)
    }

    override fun onDestroy() {
        if (Bridge.activity === this) Bridge.activity = null
        super.onDestroy()
    }

    // Back goes to the app's own navigation first; only the home page lets the app close.
    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        if (event.keyCode == KeyEvent.KEYCODE_BACK) {
            if (event.action == KeyEvent.ACTION_UP && !event.isCanceled) Bridge.back()
            return true
        }
        return super.dispatchKeyEvent(event)
    }

    @Suppress("DEPRECATION", "OVERRIDE_DEPRECATION")
    override fun onBackPressed() {
        Bridge.back()
    }

    override fun onResume() {
        super.onResume()
        // Import anything that was typed into the home-screen widget while the app was away.
        Bridge.resume()
    }

    /** Runs on the UI thread. kind: 0 logo, 1 background, 3 milestone picture (images), 2 backup file (any type). */
    fun pickFile(kind: Int) {
        val i = Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
            .setType(if (kind == 2) "*/*" else "image/*")
        @Suppress("DEPRECATION") startActivityForResult(i, kind)
    }

    fun saveBytes(name: String, bytes: ByteArray) {
        pendingSave = bytes
        val i = Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
            .setType(
                when {
                    name.endsWith(".pdf", true) -> "application/pdf"
                    name.endsWith(".csv", true) -> "text/csv"
                    else -> "application/octet-stream"
                }
            ).putExtra(Intent.EXTRA_TITLE, name)
        @Suppress("DEPRECATION") startActivityForResult(i, REQ_SAVE)
    }

    @Deprecated("Deprecated in Java")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        @Suppress("DEPRECATION") super.onActivityResult(requestCode, resultCode, data)
        val uri = data?.data
        if (requestCode == REQ_SAVE) {
            val bytes = pendingSave; pendingSave = null
            if (resultCode != RESULT_OK || uri == null || bytes == null) return
            try {
                contentResolver.openOutputStream(uri, "wt")?.use { it.write(bytes) }
                Toast.makeText(this, "OK", Toast.LENGTH_SHORT).show()
            } catch (e: Exception) { Toast.makeText(this, "Error", Toast.LENGTH_LONG).show() }
            return
        }
        if (uri == null || resultCode != RESULT_OK || requestCode !in 0..3) return
        try {
            contentResolver.openInputStream(uri)?.use { input ->
                val out = ByteArrayOutputStream()
                val buf = ByteArray(16 * 1024)
                var total = 0
                while (true) {
                    val n = input.read(buf)
                    if (n < 0) break
                    total += n
                    if (total > MAX_FILE_BYTES) return // refuse oversized files
                    out.write(buf, 0, n)
                }
                Bridge.deliver(requestCode, out.toByteArray())
            }
        } catch (e: Exception) { /* unreadable file: ignore */ }
    }

    companion object {
        private const val MAX_FILE_BYTES = 12 * 1024 * 1024
        private const val REQ_SAVE = 100
    }
}
