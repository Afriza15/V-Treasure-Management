package com.vtm.app

import android.content.Context
import java.util.TimeZone

/**
 * Everything the Rust side calls. Rust only holds the Application context (not the Activity),
 * so these are static functions that take a Context where one is needed.
 */
object Bridge {
    @Volatile var activity: MainActivity? = null

    // Registered from Rust at start-up (RegisterNatives), so no symbol lookup is involved.
    @JvmStatic external fun nativeOnFile(kind: Int, bytes: ByteArray)
    @JvmStatic external fun nativeResume()
    @JvmStatic external fun nativeBack()

    @JvmStatic fun resume() { try { nativeResume() } catch (e: UnsatisfiedLinkError) { } }
    /** Hardware/gesture Back: Rust decides (close sheet, previous page...). If it can't, leave the app. */
    @JvmStatic fun back() {
        try { nativeBack() } catch (e: UnsatisfiedLinkError) { exitApp() }
    }

    /** Opens a plain http/https link in the browser (needs no internet permission of our own). */
    @JvmStatic fun openUrl(url: String): Boolean {
        val a = activity ?: return false
        val low = url.lowercase()
        if (!(low.startsWith("https://") || low.startsWith("http://")) || url.length > 600) return false
        return try {
            a.runOnUiThread {
                try {
                    a.startActivity(android.content.Intent(android.content.Intent.ACTION_VIEW, android.net.Uri.parse(url)).addCategory(android.content.Intent.CATEGORY_BROWSABLE))
                } catch (e: Exception) { }
            }
            true
        } catch (e: Exception) { false }
    }

    @JvmStatic fun exitApp() {
        val a = activity ?: return
        a.runOnUiThread { a.finish() }
    }

    @JvmStatic fun deliver(kind: Int, bytes: ByteArray) { try { nativeOnFile(kind, bytes) } catch (e: UnsatisfiedLinkError) { } }

    @JvmStatic fun utcOffsetSeconds(): Int = TimeZone.getDefault().getOffset(System.currentTimeMillis()) / 1000

    @JvmStatic fun deviceKey(ctx: Context): ByteArray =
        try { Store.deviceKey(ctx) } catch (t: Throwable) { Store.lastError = "deviceKey: $t"; ByteArray(0) }

    @JvmStatic fun lastError(): String = Store.lastError

    @JvmStatic fun widgetUpdate(ctx: Context, json: String) {
        Store.setSnapshot(ctx, json)
        VtmWidget.refreshAll(ctx)
    }

    @JvmStatic fun widgetTakePending(ctx: Context): String = Store.takePending(ctx)

    /** kind: 0 logo, 1 background (images), 2 backup file (any type). */
    @JvmStatic fun pickFile(kind: Int): Boolean {
        val a = activity ?: return false
        a.runOnUiThread { a.pickFile(kind) }
        return true
    }

    @JvmStatic fun saveFile(name: String, bytes: ByteArray): Boolean {
        val a = activity ?: return false
        a.runOnUiThread { a.saveBytes(name, bytes) }
        return true
    }
}
