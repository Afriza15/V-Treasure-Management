package com.vtm.app

import android.app.AlarmManager
import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.graphics.Color
import android.os.SystemClock
import android.view.View
import android.widget.RemoteViews

class VtmWidget : AppWidgetProvider() {

    override fun onUpdate(ctx: Context, mgr: AppWidgetManager, ids: IntArray) {
        for (id in ids) mgr.updateAppWidget(id, build(ctx))
    }

    override fun onReceive(ctx: Context, intent: Intent) {
        // Only the auto-hide alarm is understood here; everything else goes to the default handler.
        if (intent.action == ACTION_HIDE) {
            Store.setRevealed(ctx, false, 0)
            refreshAll(ctx)
        } else super.onReceive(ctx, intent)
    }

    companion object {
        const val ACTION_HIDE = "com.vtm.app.HIDE"
        const val AUTO_HIDE_MS = 30_000L

        fun refreshAll(ctx: Context) {
            val mgr = AppWidgetManager.getInstance(ctx)
            val ids = mgr.getAppWidgetIds(ComponentName(ctx, VtmWidget::class.java))
            for (id in ids) mgr.updateAppWidget(id, build(ctx))
        }

        private fun hideIntent(ctx: Context) = PendingIntent.getBroadcast(
            ctx, 2, Intent(ctx, VtmWidget::class.java).setAction(ACTION_HIDE),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )

        /** Numbers hide themselves again 30 seconds after the eye was tapped. */
        fun scheduleHide(ctx: Context) {
            val am = ctx.getSystemService(Context.ALARM_SERVICE) as AlarmManager
            am.set(AlarmManager.ELAPSED_REALTIME, SystemClock.elapsedRealtime() + AUTO_HIDE_MS, hideIntent(ctx))
        }

        private fun eye(ctx: Context) = PendingIntent.getActivity(
            ctx, 1, Intent(ctx, EyeActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_NO_ANIMATION),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )

        private fun entry(ctx: Context, income: Boolean) = PendingIntent.getActivity(
            ctx, if (income) 10 else 11,
            Intent(ctx, QuickEntryActivity::class.java).putExtra("income", income).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )

        /** Black on light accents, white on dark ones. */
        fun onColor(rgb: Int): Int {
            val lum = (0.299 * Color.red(rgb) + 0.587 * Color.green(rgb) + 0.114 * Color.blue(rgb)) / 255.0
            return if (lum > 0.6) Color.BLACK else Color.WHITE
        }

        private fun build(ctx: Context): RemoteViews {
            val snap = Store.snapshot(ctx)
            val id = snap?.optString("lang") == "id"
            val rv = RemoteViews(ctx.packageName, R.layout.widget)
            val show = Store.revealed(ctx)

            // colours follow the accent chosen in Settings > Personalize
            val accent = 0xFF000000.toInt() or Store.accent(ctx)
            val on = onColor(accent)
            rv.setInt(R.id.bg, "setColorFilter", accent)
            for (b in intArrayOf(R.id.tile1_bg, R.id.tile2_bg, R.id.tile3_bg, R.id.tile4_bg)) {
                rv.setInt(b, "setColorFilter", on); rv.setInt(b, "setImageAlpha", 0x26)
            }
            rv.setInt(R.id.eye_bg, "setColorFilter", on); rv.setInt(R.id.eye_bg, "setImageAlpha", 0x33)
            rv.setInt(R.id.eye_icon, "setColorFilter", on)
            rv.setInt(R.id.btn_in_bg, "setColorFilter", on)
            rv.setTextColor(R.id.btn_in_t, accent)
            rv.setInt(R.id.btn_out_bg, "setColorFilter", on)
            rv.setTextColor(R.id.btn_out_t, on)
            for (t in intArrayOf(R.id.title, R.id.total, R.id.name1, R.id.name2, R.id.name3, R.id.name4, R.id.amt1, R.id.amt2, R.id.amt3, R.id.amt4)) rv.setTextColor(t, on)

            rv.setTextViewText(R.id.title, if (id) "TOTAL SALDO" else "TOTAL BALANCE")
            rv.setTextViewText(R.id.btn_in_t, if (id) "+ MASUK" else "+ INCOME")
            rv.setTextViewText(R.id.btn_out_t, if (id) "- KELUAR" else "- EXPENSE")
            rv.setTextViewText(R.id.total, if (show && snap != null) formatRp(snap.optLong("total")) else "Rp ......")
            rv.setImageViewResource(R.id.eye_icon, if (show) R.drawable.ic_eye else R.drawable.ic_eye_off)
            rv.setOnClickPendingIntent(R.id.btn_eye, eye(ctx))
            rv.setOnClickPendingIntent(R.id.btn_in, entry(ctx, true))
            rv.setOnClickPendingIntent(R.id.btn_out, entry(ctx, false))
            val launch = ctx.packageManager.getLaunchIntentForPackage(ctx.packageName)
            if (launch != null) {
                rv.setOnClickPendingIntent(
                    R.id.open_app,
                    PendingIntent.getActivity(ctx, 3, launch, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
                )
            }
            val nameIds = intArrayOf(R.id.name1, R.id.name2, R.id.name3, R.id.name4)
            val amtIds = intArrayOf(R.id.amt1, R.id.amt2, R.id.amt3, R.id.amt4)
            val tileIds = intArrayOf(R.id.tile1, R.id.tile2, R.id.tile3, R.id.tile4)
            val accs = snap?.optJSONArray("accounts")
            for (i in 0 until 4) {
                if (accs != null && i < accs.length()) {
                    val a = accs.getJSONObject(i)
                    rv.setViewVisibility(tileIds[i], View.VISIBLE)
                    rv.setTextViewText(nameIds[i], a.optString("name"))
                    rv.setTextViewText(amtIds[i], if (show) formatPlain(a.optLong("balance")) else "......")
                } else rv.setViewVisibility(tileIds[i], View.GONE)
            }
            return rv
        }
    }
}
