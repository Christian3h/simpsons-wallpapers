package net.prigma.simpsonswall

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.widget.RemoteViews
import java.util.concurrent.Executors

class ControlWidgetProvider : AppWidgetProvider() {
    companion object {
        const val ACTION_NEXT = "net.prigma.simpsonswall.ACTION_NEXT"
        const val ACTION_BAN = "net.prigma.simpsonswall.ACTION_BAN"
        const val ACTION_RATE = "net.prigma.simpsonswall.ACTION_RATE"
        const val EXTRA_SCORE = "score"

        fun refreshAll(ctx: Context) {
            val mgr = AppWidgetManager.getInstance(ctx)
            val ids = mgr.getAppWidgetIds(ComponentName(ctx, ControlWidgetProvider::class.java))
            if (ids.isEmpty()) return
            val score = Prefs.currentScore(ctx)
            val scoreLabel = if (score > 0) "${score}★" else "Sin votar"
            val iv = Prefs.intervalSecs(ctx)
            val ivTxt = if (iv == 0) "Manual" else "${iv}s"
            for (id in ids) {
                val rv = RemoteViews(ctx.packageName, R.layout.widget_control)
                rv.setTextViewText(R.id.widget_status, "Actual: $scoreLabel · $ivTxt")
                rv.setOnClickPendingIntent(R.id.btn_next, pi(ctx, ACTION_NEXT, 1))
                rv.setOnClickPendingIntent(R.id.btn_ban, pi(ctx, ACTION_BAN, 2))
                rv.setOnClickPendingIntent(R.id.btn_rate_1, pi(ctx, ACTION_RATE, 11, 1))
                rv.setOnClickPendingIntent(R.id.btn_rate_3, pi(ctx, ACTION_RATE, 13, 3))
                rv.setOnClickPendingIntent(R.id.btn_rate_5, pi(ctx, ACTION_RATE, 15, 5))
                mgr.updateAppWidget(id, rv)
            }
        }

        private fun pi(ctx: Context, action: String, req: Int, score: Int? = null): PendingIntent {
            val intent = Intent(ctx, ControlWidgetProvider::class.java).apply {
                this.action = action
                if (score != null) putExtra(EXTRA_SCORE, score)
            }
            return PendingIntent.getBroadcast(ctx, req, intent, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
        }
    }

    override fun onUpdate(context: Context, appWidgetManager: AppWidgetManager, appWidgetIds: IntArray) {
        refreshAll(context)
    }

    override fun onReceive(context: Context, intent: Intent) {
        super.onReceive(context, intent)
        val exec = Executors.newSingleThreadExecutor()
        val base = Prefs.apiUrl(context)
        val user = Prefs.userName(context)
        val curId = Prefs.currentId(context)
        when (intent.action) {
            ACTION_NEXT -> {
                context.sendBroadcast(Intent(SimpsonsWallpaperService.ACTION_FORCE_NEXT).setPackage(context.packageName))
            }
            ACTION_RATE -> {
                val score = intent.getIntExtra(EXTRA_SCORE, 5)
                if (curId != null) {
                    Prefs.setCurrent(context, curId, score)
                    refreshAll(context)
                    exec.execute { ApiClient.rate(base, curId, score, user) }
                }
            }
            ACTION_BAN -> {
                if (curId != null) {
                    exec.execute { ApiClient.ban(base, curId, true, user) }
                    context.sendBroadcast(Intent(SimpsonsWallpaperService.ACTION_FORCE_NEXT).setPackage(context.packageName))
                }
            }
        }
    }
}
