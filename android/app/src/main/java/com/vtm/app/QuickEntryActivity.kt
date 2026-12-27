package com.vtm.app

import android.app.Activity
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.os.Bundle
import android.text.InputType
import android.view.Gravity
import android.view.View
import android.view.WindowManager
import android.widget.*
import java.time.LocalDate

/** Small brutalist dialog opened from the home-screen widget: add income/expense without opening the app. */
class QuickEntryActivity : Activity() {

    private var income = true
    private var accountId = -1
    private lateinit var amount: EditText
    private lateinit var date: EditText
    private lateinit var note: EditText

    private fun dp(v: Int) = (v * resources.displayMetrics.density).toInt()

    private fun box(fill: Int): GradientDrawable = GradientDrawable().apply {
        setColor(fill); cornerRadius = dp(18).toFloat()
    }

    private var accent = 0xFFD9F75B.toInt()
    private var onAccent = Color.BLACK

    private fun chip(text: String, fill: Int = 0xFFF1F1F4.toInt(), txt: Int = Color.BLACK, onClick: (TextView) -> Unit): TextView = TextView(this).apply {
        this.text = text; setTextColor(txt); setTypeface(null, Typeface.BOLD); textSize = 14f
        setPadding(dp(14), dp(10), dp(14), dp(10)); background = box(fill)
        layoutParams = LinearLayout.LayoutParams(-2, -2).apply { setMargins(0, 0, dp(8), dp(4)) }
        setOnClickListener { onClick(this) }
    }

    private fun label(t: String) = TextView(this).apply {
        text = t; setTextColor(Color.BLACK); setTypeface(null, Typeface.BOLD); textSize = 11f
        setPadding(0, dp(10), 0, dp(4))
    }

    private fun input(hint: String, type: Int) = EditText(this).apply {
        this.hint = hint; inputType = type; setTextColor(Color.BLACK); setHintTextColor(0x66000000)
        setTypeface(null, Typeface.BOLD); background = box(0xFFF1F1F4.toInt()); setPadding(dp(14), dp(10), dp(12), dp(10))
        setSingleLine()
    }

    private fun row(): LinearLayout = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }

    private fun scroller(inner: LinearLayout) = HorizontalScrollView(this).apply { isHorizontalScrollBarEnabled = false; addView(inner) }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        income = intent.getBooleanExtra("income", true)

        val snap = Store.snapshot(this)
        val accounts = snap?.optJSONArray("accounts")
        if (snap == null || accounts == null || accounts.length() == 0) {
            Toast.makeText(this, "Open VTM and add an account first", Toast.LENGTH_LONG).show()
            finish(); return
        }
        val id = snap.optString("lang") == "id"
        accent = 0xFF000000.toInt() or Store.accent(this)
        onAccent = VtmWidget.onColor(accent)
        accountId = accounts.getJSONObject(0).getInt("id")
        // the account chosen in Settings > Default account (income / expense), if it still exists
        val preferred = snap.optInt(if (income) "default_income" else "default_expense", 0)
        for (i in 0 until accounts.length()) if (accounts.getJSONObject(i).getInt("id") == preferred) accountId = preferred

        val root = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(16), dp(14), dp(16), dp(16)) }
        root.addView(TextView(this).apply {
            text = if (income) (if (id) "Pemasukan" else "Income") else (if (id) "Pengeluaran" else "Expense")
            setTextColor(Color.BLACK); setTypeface(null, Typeface.BOLD); textSize = 20f
            background = box(if (income) 0xFFD6F5DF.toInt() else 0xFFFFDCDC.toInt()); setPadding(dp(14), dp(12), dp(14), dp(12))
        })

        // account chips
        root.addView(label(if (id) "AKUN" else "ACCOUNT"))
        val accRow = row(); val accChips = ArrayList<Pair<Int, TextView>>()
        fun markAccounts() { accChips.forEach { (aid, v) -> val sel = aid == accountId; (v.background as GradientDrawable).setColor(if (sel) accent else 0xFFF1F1F4.toInt()); v.setTextColor(if (sel) onAccent else Color.BLACK) } }
        for (i in 0 until accounts.length()) {
            val a = accounts.getJSONObject(i)
            val aid = a.getInt("id")
            val c = chip(a.optString("name")) { accountId = aid; markAccounts() }
            accChips.add(aid to c); accRow.addView(c)
        }
        markAccounts(); root.addView(scroller(accRow))

        // amount + presets
        root.addView(label(if (id) "NOMINAL" else "AMOUNT"))
        amount = input("0", InputType.TYPE_CLASS_NUMBER); root.addView(amount)
        val presetRow = row(); val presets = snap.optJSONArray("presets")
        if (presets != null) for (i in 0 until presets.length()) {
            val v = presets.optLong(i)
            presetRow.addView(chip(formatPlain(v)) { amount.setText(v.toString()); amount.setSelection(amount.text.length) })
        }
        root.addView(scroller(presetRow).apply { setPadding(0, dp(6), 0, 0) })

        // date, auto-filled with today but editable
        root.addView(label(if (id) "TANGGAL" else "DATE"))
        date = input("YYYY-MM-DD", InputType.TYPE_CLASS_TEXT).apply { setText(LocalDate.now().toString()) }
        root.addView(date)

        // note + category chips
        root.addView(label(if (id) "KETERANGAN" else "NOTE"))
        note = input("...", InputType.TYPE_CLASS_TEXT); root.addView(note)
        // the note choices come from the app (the user can edit them in Settings); older snapshots fall back to the defaults
        val other = if (id) "Lainnya" else "Other"
        val saved = snap.optJSONArray(if (income) "notes_income" else "notes_expense")
        val cats = if (saved != null) (0 until saved.length()).map { saved.optString(it) }.filter { it.isNotBlank() }
            else if (income) listOf(if (id) "Gaji" else "Salary", other)
            else if (id) listOf("Makanan/Minuman", "Main", "Belanja", "TopUp", "Game", other)
            else listOf("Food/Drink", "Play", "Shopping", "TopUp", "Game", other)
        val catRow = row()
        for (c in cats) catRow.addView(chip(c) {
            val cur = note.text.toString()
            note.setText(if (cur.isEmpty()) c else "$cur, $c"); note.setSelection(note.text.length)
        })
        root.addView(scroller(catRow).apply { setPadding(0, dp(6), 0, 0) })

        // actions
        // Save on top, a red Cancel button below it
        val actions = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(0, dp(16), 0, 0) }
        fun wide(c: TextView) = c.apply {
            gravity = android.view.Gravity.CENTER
            layoutParams = LinearLayout.LayoutParams(-1, -2).apply { setMargins(0, 0, 0, dp(8)) }
        }
        actions.addView(wide(chip(if (id) "SIMPAN" else "SAVE", accent, onAccent) { save(snap, id) }))
        actions.addView(wide(chip(if (id) "BATALKAN" else "CANCEL", 0xFFE5322D.toInt(), Color.WHITE) { finish() }))
        root.addView(actions)

        setContentView(ScrollView(this).apply { addView(root) })
    }

    private fun save(snap: org.json.JSONObject, id: Boolean) {
        val amt = amount.text.toString().filter { it.isDigit() }.toLongOrNull()
        if (amt == null || amt <= 0 || amt > 9_999_999_999_999L) { toast(if (id) "Nominal tidak valid" else "Enter a valid amount"); return }
        val d = date.text.toString().trim()
        if (!Regex("""\d{4}-\d{2}-\d{2}""").matches(d) || runCatching { LocalDate.parse(d) }.isFailure) {
            toast(if (id) "Format tanggal YYYY-MM-DD" else "Use date format YYYY-MM-DD"); return
        }
        if (!income) {
            val accs = snap.getJSONArray("accounts")
            for (i in 0 until accs.length()) {
                val a = accs.getJSONObject(i)
                if (a.getInt("id") == accountId && a.getLong("balance") < amt) { toast(if (id) "Saldo tidak cukup" else "Not enough balance"); return }
            }
        }
        val ok = Store.queue(this, if (income) "income" else "expense", accountId, amt, d, note.text.toString().take(120))
        if (!ok) { toast("Queue full - open VTM"); return }
        VtmWidget.refreshAll(this)
        toast(if (id) "Tersimpan" else "Saved")
        finish()
    }

    private fun toast(s: String) = Toast.makeText(this, s, Toast.LENGTH_SHORT).show()
}
