package net.prigma.simpsonswall

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.graphics.Bitmap
import android.os.Handler
import android.os.Looper
import android.service.wallpaper.WallpaperService
import android.view.SurfaceHolder
import androidx.core.content.ContextCompat
import java.util.concurrent.Executors

class SimpsonsWallpaperService : WallpaperService() {
    companion object {
        const val ACTION_FORCE_NEXT = "net.prigma.simpsonswall.FORCE_NEXT"
        const val ACTION_REDRAW = "net.prigma.simpsonswall.REDRAW"
        const val ACTION_SET_ID = "net.prigma.simpsonswall.SET_ID"
        const val EXTRA_ID = "wallpaper_id"
    }

    override fun onCreateEngine(): Engine = SimpsonsEngine()

    inner class SimpsonsEngine : Engine() {
        private val handler = Handler(Looper.getMainLooper())
        private val io = Executors.newSingleThreadExecutor()
        private var currentArt: Bitmap? = null
        private var currentOverlay: Bitmap? = null
        private var currentOverride: WallpaperOverride? = null
        private var visible = false

        private val tick = object : Runnable {
            override fun run() {
                if (!visible) return
                loadNextAndDraw()
                val secs = Prefs.intervalSecs(this@SimpsonsWallpaperService)
                if (secs > 0) handler.postDelayed(this, secs * 1000L)
            }
        }

        private val receiver = object : BroadcastReceiver() {
            override fun onReceive(context: Context?, intent: Intent?) {
                when (intent?.action) {
                    ACTION_FORCE_NEXT -> {
                        handler.removeCallbacks(tick)
                        loadNextAndDraw()
                        val secs = Prefs.intervalSecs(this@SimpsonsWallpaperService)
                        if (visible && secs > 0) handler.postDelayed(tick, secs * 1000L)
                    }
                    ACTION_REDRAW -> drawFrame()
                    ACTION_SET_ID -> {
                        val targetId = intent.getStringExtra(EXTRA_ID) ?: return
                        io.execute {
                            val file = java.io.File(cacheDir, "wallpapers/$targetId.webp")
                            val bmp = if (file.exists()) android.graphics.BitmapFactory.decodeFile(file.absolutePath) else null
                            if (bmp != null) {
                                currentArt = bmp
                                handler.post {
                                    drawFrame()
                                    ControlWidgetProvider.refreshAll(this@SimpsonsWallpaperService)
                                }
                            }
                        }
                    }
                }
            }
        }

        override fun onCreate(surfaceHolder: SurfaceHolder?) {
            super.onCreate(surfaceHolder)
            val filter = IntentFilter().apply {
                addAction(ACTION_FORCE_NEXT)
                addAction(ACTION_REDRAW)
                addAction(ACTION_SET_ID)
            }
            ContextCompat.registerReceiver(
                this@SimpsonsWallpaperService,
                receiver,
                filter,
                ContextCompat.RECEIVER_NOT_EXPORTED
            )
        }

        override fun onVisibilityChanged(visible: Boolean) {
            this.visible = visible
            handler.removeCallbacks(tick)
            if (visible) {
                if (currentArt == null) loadNextAndDraw() else drawFrame()
                val secs = Prefs.intervalSecs(this@SimpsonsWallpaperService)
                if (secs > 0) handler.postDelayed(tick, secs * 1000L)
            }
        }

        override fun onSurfaceChanged(holder: SurfaceHolder?, format: Int, width: Int, height: Int) {
            super.onSurfaceChanged(holder, format, width, height)
            drawFrame()
        }

        private fun loadNextAndDraw() {
            val ctx = this@SimpsonsWallpaperService
            val base = Prefs.apiUrl(ctx)
            val user = Prefs.userName(ctx)
            if (base.isBlank()) return
            io.execute {
                val item = ApiClient.fetchNext(base, user) ?: return@execute
                val bmp = ApiClient.downloadCached(ctx, item) ?: return@execute
                val ov = item.override
                val ovBmp = ov?.overlayUrl?.let { url ->
                    val key = url.hashCode().toUInt().toString(16)
                    ApiClient.downloadUrlCached(ctx, url, "ov_$key.png")
                }
                Prefs.setCurrent(ctx, item.id, item.score)
                currentArt = bmp
                currentOverride = ov
                currentOverlay = ovBmp
                handler.post {
                    drawFrame()
                    ControlWidgetProvider.refreshAll(ctx)
                }
            }
        }

        private fun drawFrame() {
            val bmp = currentArt ?: return
            val holder = surfaceHolder
            var canvas = try { holder.lockCanvas() } catch (_: Exception) { null }
            if (canvas != null) {
                try {
                    FrameRenderer.draw(canvas, bmp, Prefs.frameStyle(this@SimpsonsWallpaperService))
                    val ov = currentOverride
                    if (ov != null || currentOverlay != null) {
                        FrameRenderer.drawOverlay(
                            canvas,
                            currentOverlay,
                            ov?.text,
                            ov?.position ?: "bottom-right",
                            ov?.size ?: "medium"
                        )
                    }
                } finally {
                    holder.unlockCanvasAndPost(canvas)
                }
            }
        }

        override fun onDestroy() {
            handler.removeCallbacks(tick)
            io.shutdownNow()
            try { unregisterReceiver(receiver) } catch (_: Exception) {}
            super.onDestroy()
        }
    }
}
