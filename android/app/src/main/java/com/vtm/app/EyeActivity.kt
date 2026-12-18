package com.vtm.app

import android.app.Activity
import android.os.Bundle

/**
 * Invisible trampoline for the widget's eye button. It flips the show/hide state and redraws the widget,
 * then closes at once. An activity is used because HyperOS/MIUI drops broadcasts to apps that are not running.
 */
class EyeActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val on = !Store.revealed(this)
        Store.setRevealed(this, on, VtmWidget.AUTO_HIDE_MS)
        if (on) VtmWidget.scheduleHide(this)
        VtmWidget.refreshAll(this)
        finish()
        @Suppress("DEPRECATION") overridePendingTransition(0, 0)
    }
}
