package com.vtm.app

import android.app.NativeActivity
import android.content.Intent
import android.os.Bundle
import android.view.WindowManager
import android.widget.Toast
import java.io.ByteArrayOutputStream
import java.util.TimeZone

/** Hosts the Rust (Slint) UI. The methods below are called from Rust through JNI. */
class MainActivity : NativeActivity() {

    private var pendingSave: ByteArray? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        // Block screenshots, screen recording and the recents-screen thumbnail.
        window.setFlags(WindowManager.LayoutParams.FLAG_SECURE, WindowManager.LayoutParams.FLAG_SECURE)
        super.onCreate(savedInstanceState)
    }

    override fun onResume() {
        super.onResume()
        // Import anything that was typed into the home-screen widget while the app was away.
        try { nativeResume() } catch (e: UnsatisfiedLinkError) { }
    }

    // ---- called from Rust
    @Suppress("unused") fun utcOffsetSeconds(): Int = TimeZone.getDefault().getOffset(System.currentTimeMillis()) / 1000

    @Suppress("unused") fun deviceKey(): ByteArray =
        try { Store.deviceKey(this) } catch (t: Throwable) { Store.lastError = "deviceKey: $t"; ByteArray(0) }

    @Suppress("unused") fun lastError(): String = Store.lastError

    @Suppress("unused") fun widgetUpdate(json: String) {
        Store.setSnapshot(this, json)
        VtmWidget.refreshAll(this)
    }

    @Suppress("unused") fun widgetTakePending(): String = Store.takePending(this)

    /** kind: 0 logo, 1 background (images), 2 backup file (any type). */
    @Suppress("unused") fun pickImage(kind: Int) {
        runOnUiThread {
            val i = Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
                .setType(if (kind == 2) "*/*" else "image/*")
            @Suppress("DEPRECATION") startActivityForResult(i, kind)
        }
    }

    @Suppress("unused") fun saveFile(name: String, bytes: ByteArray) {
        runOnUiThread {
            pendingSave = bytes
            val i = Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
                .setType("application/octet-stream").putExtra(Intent.EXTRA_TITLE, name)
            @Suppress("DEPRECATION") startActivityForResult(i, REQ_SAVE)
        }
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
        if (uri == null || resultCode != RESULT_OK || requestCode !in 0..2) return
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
                nativeOnImage(requestCode, out.toByteArray())
            }
        } catch (e: Exception) { /* unreadable file: ignore */ }
    }

    private external fun nativeOnImage(kind: Int, bytes: ByteArray)
    private external fun nativeResume()

    companion object {
        private const val MAX_FILE_BYTES = 12 * 1024 * 1024
        private const val REQ_SAVE = 100
    }
}
