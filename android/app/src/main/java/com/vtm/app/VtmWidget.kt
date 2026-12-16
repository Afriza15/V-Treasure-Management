package com.vtm.app

import android.app.AlarmManager
import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.os.SystemClock
import android.widget.RemoteViews

class VtmWidget : AppWidgetProvider() {

    override fun onUpdate(ctx: Context, mgr: AppWidgetManager, ids: IntArray) {
        for (id in ids) mgr.updateAppWidget(id, build(ctx))
    }

    override fun onReceive(ctx: Context, intent: Intent) {
        // Only two internal actions are understood; anything else goes to the default handler.
        when (intent.action) {
            ACTION_TOGGLE -> { Store.revealed = !Store.revealed; if (Store.revealed) scheduleHide(ctx); refreshAll(ctx) }
            ACTION_HIDE -> { Store.revealed = false; refreshAll(ctx) }
            else -> super.onReceive(ctx, intent)
        }
    }

    companion object {
        const val ACTION_TOGGLE = "com.vtm.app.TOGGLE_EYE"
        const val ACTION_HIDE = "com.vtm.app.HIDE"
        private const val AUTO_HIDE_MS = 30_000L

        fun refreshAll(ctx: Context) {
            val mgr = AppWidgetManager.getInstance(ctx)
            val ids = mgr.getAppWidgetIds(ComponentName(ctx, VtmWidget::class.java))
            for (id in ids) mgr.updateAppWidget(id, build(ctx))
        }

        private fun self(ctx: Context, action: String, code: Int) = PendingIntent.getBroadcast(
            ctx, code, Intent(ctx, VtmWidget::class.java).setAction(action),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )

        /** Numbers hide themselves again 30 seconds after the eye was tapped. */
        private fun scheduleHide(ctx: Context) {
            val am = ctx.getSystemService(Context.ALARM_SERVICE) as AlarmManager
            am.set(AlarmManager.ELAPSED_REALTIME, SystemClock.elapsedRealtime() + AUTO_HIDE_MS, self(ctx, ACTION_HIDE, 2))
        }

        private fun entry(ctx: Context, income: Boolean) = PendingIntent.getActivity(
            ctx, if (income) 10 else 11,
            Intent(ctx, QuickEntryActivity::class.java).putExtra("income", income).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )

        private fun build(ctx: Context): RemoteViews {
            val snap = Store.snapshot(ctx)
            val id = snap?.optString("lang") == "id"
            val rv = RemoteViews(ctx.packageName, R.layout.widget)
            val show = Store.revealed
            rv.setTextViewText(R.id.title, if (id) "TOTAL SALDO" else "TOTAL BALANCE")
            rv.setTextViewText(R.id.btn_in, if (id) "+ MASUK" else "+ INCOME")
            rv.setTextViewText(R.id.btn_out, if (id) "- KELUAR" else "- EXPENSE")
            rv.setTextViewText(R.id.total, if (show && snap != null) formatRp(snap.optLong("total")) else "Rp ......")
            rv.setImageViewResource(R.id.btn_eye, if (show) R.drawable.ic_eye else R.drawable.ic_eye_off)
            rv.setOnClickPendingIntent(R.id.btn_eye, self(ctx, ACTION_TOGGLE, 1))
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
                    rv.setViewVisibility(tileIds[i], android.view.View.VISIBLE)
                    rv.setTextViewText(nameIds[i], a.optString("name"))
                    rv.setTextViewText(amtIds[i], if (show) formatPlain(a.optLong("balance")) else "......")
                } else rv.setViewVisibility(tileIds[i], android.view.View.GONE)
            }
            return rv
        }
    }
}
