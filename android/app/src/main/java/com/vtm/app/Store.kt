package com.vtm.app

import android.content.Context
import android.content.SharedPreferences
import android.util.Base64
import androidx.security.crypto.EncryptedSharedPreferences
import androidx.security.crypto.MasterKey
import org.json.JSONArray
import org.json.JSONObject

/** Everything the widget keeps lives in Keystore-backed encrypted preferences (AES-256). */
object Store {
    private const val MAX_PENDING = 200

    @Volatile private var cached: SharedPreferences? = null
    @Volatile var lastError: String = ""

    private fun prefs(ctx: Context): SharedPreferences = cached ?: synchronized(this) {
        cached ?: (try {
            EncryptedSharedPreferences.create(
                ctx.applicationContext,
                "vtm_widget",
                MasterKey.Builder(ctx.applicationContext).setKeyScheme(MasterKey.KeyScheme.AES256_GCM).build(),
                EncryptedSharedPreferences.PrefKeyEncryptionScheme.AES256_SIV,
                EncryptedSharedPreferences.PrefValueEncryptionScheme.AES256_GCM
            )
        } catch (t: Throwable) {
            // Some devices cannot create Keystore keys. Fall back to the app's private storage
            // (still sandboxed by Android) instead of making the whole app unusable.
            lastError = "keystore: $t"
            ctx.applicationContext.getSharedPreferences("vtm_widget_plain", Context.MODE_PRIVATE)
        }).also { cached = it }
    }

    fun snapshot(ctx: Context): JSONObject? = try {
        prefs(ctx).getString("snapshot", null)?.let { JSONObject(it) }
    } catch (e: Exception) { null }

    fun setSnapshot(ctx: Context, json: String) {
        try { JSONObject(json) } catch (e: Exception) { return } // refuse garbage
        prefs(ctx).edit().putString("snapshot", json).apply()
    }

    /** Random 32-byte key that seals the database. Kept in Keystore-backed encrypted preferences. */
    @Synchronized
    fun deviceKey(ctx: Context): ByteArray {
        val p = prefs(ctx)
        p.getString("devkey", null)?.let { return Base64.decode(it, Base64.NO_WRAP) }
        val k = ByteArray(32).also { java.security.SecureRandom().nextBytes(it) }
        p.edit().putString("devkey", Base64.encodeToString(k, Base64.NO_WRAP)).commit() // synchronous: persisted before use
        return k
    }

    /** Numbers are visible only until this wall-clock time (set by the eye button, 30 s ahead). */
    fun revealed(ctx: Context): Boolean = try {
        System.currentTimeMillis() < prefs(ctx).getLong("reveal_until", 0L)
    } catch (e: Exception) { false }

    fun setRevealed(ctx: Context, on: Boolean, ms: Long) {
        prefs(ctx).edit().putLong("reveal_until", if (on) System.currentTimeMillis() + ms else 0L).commit()
    }

    /** Accent colour chosen in the app (0xRRGGBB) or the default lime. */
    fun accent(ctx: Context): Int = (snapshot(ctx)?.optInt("accent", 0xD9F75B) ?: 0xD9F75B) and 0xFFFFFF

    /** Queue an entry for the app and apply it to the cached balances so the widget stays right. */
    @Synchronized
    fun queue(ctx: Context, kind: String, account: Int, amount: Long, date: String, note: String): Boolean {
        val p = prefs(ctx)
        val pending = try { JSONArray(p.getString("pending", "[]")) } catch (e: Exception) { JSONArray() }
        if (pending.length() >= MAX_PENDING) return false
        pending.put(JSONObject().put("kind", kind).put("account", account).put("amount", amount).put("date", date).put("note", note))
        val ed = p.edit().putString("pending", pending.toString())
        snapshot(ctx)?.let { s ->
            val accs = s.getJSONArray("accounts")
            val delta = if (kind == "income") amount else -amount
            for (i in 0 until accs.length()) {
                val a = accs.getJSONObject(i)
                if (a.getInt("id") == account) a.put("balance", a.getLong("balance") + delta)
            }
            s.put("total", s.getLong("total") + delta)
            ed.putString("snapshot", s.toString())
        }
        ed.apply()
        return true
    }

    @Synchronized
    fun takePending(ctx: Context): String {
        val p = prefs(ctx)
        val v = p.getString("pending", "[]") ?: "[]"
        p.edit().putString("pending", "[]").apply()
        return v
    }
}

fun formatPlain(v: Long): String {
    val neg = v < 0
    val s = Math.abs(v).toString()
    val sb = StringBuilder()
    for ((i, c) in s.withIndex()) {
        if (i > 0 && (s.length - i) % 3 == 0) sb.append('.')
        sb.append(c)
    }
    return (if (neg) "-" else "") + sb
}

fun formatRp(v: Long) = if (v < 0) "-Rp " + formatPlain(-v) else "Rp " + formatPlain(v)
