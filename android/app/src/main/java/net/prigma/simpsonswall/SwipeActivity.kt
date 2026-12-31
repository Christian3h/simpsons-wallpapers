package net.prigma.simpsonswall

import android.annotation.SuppressLint
import android.app.Activity
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.os.Bundle
import android.util.TypedValue
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.widget.*
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import java.util.concurrent.Executors
import kotlin.math.abs

class SwipeActivity : Activity() {
    private data class DeckCard(val item: WallpaperItem, val rawBitmap: Bitmap)
    private data class HistoryEntry(val card: DeckCard, val action: String, val prevScore: Int?)

    private val io = Executors.newSingleThreadExecutor()
    private val queue = ArrayDeque<DeckCard>()
    private val history = ArrayDeque<HistoryEntry>()
    private var current: DeckCard? = null
    private var showFrame = true
    private var loading = false

    private lateinit var deckContainer: FrameLayout
    private lateinit var frontCard: FrameLayout
    private lateinit var backCard: FrameLayout
    private lateinit var frontImg: ImageView
    private lateinit var backImg: ImageView
    private lateinit var frontMeta: TextView
    private lateinit var stampLike: TextView
    private lateinit var stampBan: TextView
    private lateinit var stampMid: TextView
    private lateinit var queueBadge: TextView
    private lateinit var emptyView: TextView
    private lateinit var frameToggle: TextView

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(Color.parseColor("#0C0E12"))
            setPadding(dp(16), dp(16), dp(16), dp(20))
        }

        // Top bar
        val topBar = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(0, 0, 0, dp(12))
        }
        topBar.addView(TextView(this).apply {
            text = "← Volver"
            textSize = 14f
            typeface = Typeface.DEFAULT_BOLD
            setTextColor(Color.parseColor("#CBD5E1"))
            background = roundBox("#1B202B", "#2E374B", 999f)
            setPadding(dp(14), dp(8), dp(14), dp(8))
            setOnClickListener { finish() }
        })
        topBar.addView(TextView(this).apply {
            text = "Modo Tinder"
            textSize = 16f
            typeface = Typeface.DEFAULT_BOLD
            setTextColor(Color.parseColor("#EEF1F6"))
            gravity = Gravity.CENTER
            layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
        })
        frameToggle = TextView(this).apply {
            text = "Marco: ON"
            textSize = 12f
            typeface = Typeface.DEFAULT_BOLD
            setTextColor(Color.parseColor("#111318"))
            background = roundBox("#FACC15", "#FACC15", 999f)
            setPadding(dp(12), dp(8), dp(12), dp(8))
            setOnClickListener {
                showFrame = !showFrame
                text = if (showFrame) "Marco: ON" else "Marco: OFF"
                background = if (showFrame) roundBox("#FACC15", "#FACC15", 999f) else roundBox("#1B202B", "#2E374B", 999f)
                setTextColor(Color.parseColor(if (showFrame) "#111318" else "#CBD5E1"))
                renderDeck()
            }
        }
        topBar.addView(frameToggle)
        root.addView(topBar)

        queueBadge = TextView(this).apply {
            text = "Deslizá derecha = 5★ · izquierda = vetar · arriba = 3★"
            textSize = 11.5f
            setTextColor(Color.parseColor("#9AA4B8"))
            gravity = Gravity.CENTER
            setPadding(0, 0, 0, dp(10))
        }
        root.addView(queueBadge)

        // Card Stack
        deckContainer = FrameLayout(this).apply {
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f
            )
            clipChildren = false
            clipToPadding = false
        }

        emptyView = TextView(this).apply {
            text = "Cargando fondos..."
            textSize = 15f
            setTextColor(Color.parseColor("#9AA4B8"))
            gravity = Gravity.CENTER
            layoutParams = FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT
            )
        }
        deckContainer.addView(emptyView)

        backImg = ImageView(this).apply {
            scaleType = ImageView.ScaleType.FIT_CENTER
            layoutParams = FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT
            )
        }
        backCard = FrameLayout(this).apply {
            background = roundBox("#141820", "#262D3D", 20f)
            clipToOutline = true
            scaleX = 0.94f
            scaleY = 0.94f
            alpha = 0.65f
            visibility = View.INVISIBLE
            layoutParams = FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT
            )
            addView(backImg)
        }
        deckContainer.addView(backCard)

        frontImg = ImageView(this).apply {
            scaleType = ImageView.ScaleType.FIT_CENTER
            layoutParams = FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT
            )
        }
        frontMeta = TextView(this).apply {
            textSize = 12f
            setTextColor(Color.parseColor("#EEF1F6"))
            background = roundBox("#CC0C0E12", "#33FFFFFF", 999f)
            setPadding(dp(12), dp(6), dp(12), dp(6))
            layoutParams = FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT,
                ViewGroup.LayoutParams.WRAP_CONTENT,
                Gravity.BOTTOM or Gravity.CENTER_HORIZONTAL
            ).apply { bottomMargin = dp(14) }
        }
        stampLike = makeStamp("5★ ME GUSTA", "#22C55E", Gravity.TOP or Gravity.START, -12f)
        stampBan = makeStamp("✕ VETAR", "#EF4444", Gravity.TOP or Gravity.END, 12f)
        stampMid = makeStamp("3★ NORMAL", "#FACC15", Gravity.BOTTOM or Gravity.CENTER_HORIZONTAL, 0f).apply {
            (layoutParams as FrameLayout.LayoutParams).bottomMargin = dp(64)
        }

        frontCard = FrameLayout(this).apply {
            background = roundBox("#141820", "#2B3448", 20f)
            clipToOutline = true
            visibility = View.INVISIBLE
            layoutParams = FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT
            )
            addView(frontImg)
            addView(frontMeta)
            addView(stampLike)
            addView(stampBan)
            addView(stampMid)
        }
        attachDragPhysics(frontCard)
        deckContainer.addView(frontCard)
        root.addView(deckContainer)

        // Bottom tactile action buttons
        val actions = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER
            setPadding(0, dp(16), 0, 0)
        }
        actions.addView(roundAction("↩", "#262D3D", "#CBD5E1", 50) { undoLast() })
        actions.addView(roundAction("✕", "#3A1D22", "#F87171", 62) { flingOut("ban") })
        actions.addView(roundAction("3★", "#2F2A14", "#FACC15", 54) { flingOut("mid") })
        actions.addView(roundAction("♥", "#163525", "#34D399", 62) { flingOut("like") })
        actions.addView(roundAction("⤢", "#122B3B", "#38BDF8", 50) { setAsWallpaper() })
        root.addView(actions)

        val baseL = dp(16); val baseT = dp(14); val baseR = dp(16); val baseB = dp(20)
        ViewCompat.setOnApplyWindowInsetsListener(root) { v, insets ->
            val bars = insets.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout())
            v.setPadding(baseL + bars.left, baseT + bars.top, baseR + bars.right, baseB + bars.bottom)
            insets
        }
        setContentView(root)
        ViewCompat.requestApplyInsets(root)

        if (Prefs.apiUrl(this).isBlank()) {
            emptyView.text = "Configurá primero la URL del Worker en la pantalla anterior."
        } else {
            ensureQueue()
        }
    }

    private fun makeStamp(label: String, hex: String, grav: Int, rot: Float) = TextView(this).apply {
        text = label
        textSize = 20f
        typeface = Typeface.DEFAULT_BOLD
        setTextColor(Color.parseColor(hex))
        background = GradientDrawable().apply {
            setColor(Color.parseColor("#880C0E12"))
            setStroke(dp(3), Color.parseColor(hex))
            cornerRadius = dp(10).toFloat()
        }
        setPadding(dp(12), dp(6), dp(12), dp(6))
        rotation = rot
        alpha = 0f
        layoutParams = FrameLayout.LayoutParams(
            ViewGroup.LayoutParams.WRAP_CONTENT,
            ViewGroup.LayoutParams.WRAP_CONTENT,
            grav
        ).apply { setMargins(dp(18), dp(22), dp(18), dp(22)) }
    }

    private fun roundAction(label: String, bgHex: String, fgHex: String, sizeDp: Int, onClick: () -> Unit) =
        Button(this).apply {
            text = label
            textSize = if (sizeDp >= 60) 21f else 17f
            typeface = Typeface.DEFAULT_BOLD
            isAllCaps = false
            setTextColor(Color.parseColor(fgHex))
            background = GradientDrawable().apply {
                shape = GradientDrawable.OVAL
                setColor(Color.parseColor(bgHex))
                setStroke(dp(1.5f), Color.parseColor(fgHex))
            }
            stateListAnimator = null
            layoutParams = LinearLayout.LayoutParams(dp(sizeDp), dp(sizeDp)).apply {
                marginStart = dp(6)
                marginEnd = dp(6)
            }
            setOnClickListener { onClick() }
        }

    @SuppressLint("ClickableViewAccessibility")
    private fun attachDragPhysics(card: View) {
        var downX = 0f
        var downY = 0f
        card.setOnTouchListener { v, ev ->
            if (current == null) return@setOnTouchListener false
            when (ev.actionMasked) {
                MotionEvent.ACTION_DOWN -> {
                    downX = ev.rawX
                    downY = ev.rawY
                    true
                }
                MotionEvent.ACTION_MOVE -> {
                    val dx = ev.rawX - downX
                    val dy = ev.rawY - downY
                    v.translationX = dx
                    v.translationY = dy
                    v.rotation = dx / 26f
                    val thresh = maxOf(1f, v.width * 0.28f)
                    stampLike.alpha = (dx / thresh).coerceIn(0f, 1f)
                    stampBan.alpha = (-dx / thresh).coerceIn(0f, 1f)
                    stampMid.alpha = if (dy < -abs(dx) * 0.6f) (-dy / thresh).coerceIn(0f, 1f) else 0f
                    true
                }
                MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                    val dx = v.translationX
                    val dy = v.translationY
                    val thresh = v.width * 0.28f
                    when {
                        dx > thresh -> flingOut("like")
                        dx < -thresh -> flingOut("ban")
                        dy < -thresh * 0.85f -> flingOut("mid")
                        else -> {
                            v.animate().translationX(0f).translationY(0f).rotation(0f).setDuration(180).start()
                            stampLike.animate().alpha(0f).setDuration(120).start()
                            stampBan.animate().alpha(0f).setDuration(120).start()
                            stampMid.animate().alpha(0f).setDuration(120).start()
                        }
                    }
                    true
                }
                else -> false
            }
        }
    }

    private fun flingOut(action: String) {
        val card = current ?: return
        val w = deckContainer.width.toFloat().coerceAtLeast(800f)
        val (tx, ty, rot) = when (action) {
            "like" -> { stampLike.alpha = 1f; Triple(w * 1.3f, 80f, 20f) }
            "ban" -> { stampBan.alpha = 1f; Triple(-w * 1.3f, 80f, -20f) }
            else -> { stampMid.alpha = 1f; Triple(0f, -w * 1.4f, 0f) }
        }
        frontCard.animate()
            .translationX(tx)
            .translationY(ty)
            .rotation(rot)
            .setDuration(220)
            .withEndAction {
                history.addLast(HistoryEntry(card, action, card.item.score))
                if (history.size > 20) history.removeFirst()

                val base = Prefs.apiUrl(this)
                val user = Prefs.userName(this)
                io.execute {
                    when (action) {
                        "like" -> ApiClient.rate(base, card.item.id, 5, user)
                        "mid" -> ApiClient.rate(base, card.item.id, 3, user)
                        "ban" -> ApiClient.ban(base, card.item.id, true, user)
                    }
                }

                frontCard.translationX = 0f
                frontCard.translationY = 0f
                frontCard.rotation = 0f
                stampLike.alpha = 0f
                stampBan.alpha = 0f
                stampMid.alpha = 0f

                current = queue.removeFirstOrNull()
                renderDeck()
                ensureQueue()
            }
            .start()
    }

    private fun undoLast() {
        val prev = history.removeLastOrNull() ?: run {
            Toast.makeText(this, "No hay nada para deshacer", Toast.LENGTH_SHORT).show()
            return
        }
        val base = Prefs.apiUrl(this)
        val user = Prefs.userName(this)
        io.execute {
            if (prev.action == "ban") {
                ApiClient.ban(base, prev.card.item.id, false, user)
            } else {
                ApiClient.rate(base, prev.card.item.id, prev.prevScore, user)
            }
        }
        current?.let { queue.addFirst(it) }
        current = prev.card
        renderDeck()
        Toast.makeText(this, "Tarjeta restaurada", Toast.LENGTH_SHORT).show()
    }

    private fun setAsWallpaper() {
        val card = current ?: return
        Prefs.setCurrent(this, card.item.id, card.item.score)
        sendBroadcast(
            Intent(SimpsonsWallpaperService.ACTION_SET_ID)
                .setPackage(packageName)
                .putExtra(SimpsonsWallpaperService.EXTRA_ID, card.item.id)
        )
        ControlWidgetProvider.refreshAll(this)
        Toast.makeText(this, "Enviado como fondo actual", Toast.LENGTH_SHORT).show()
    }

    private fun ensureQueue() {
        if (loading || queue.size >= 4) return
        val base = Prefs.apiUrl(this)
        val user = Prefs.userName(this)
        if (base.isBlank()) return
        loading = true
        io.execute {
            try {
                while (queue.size < 5 && !isFinishing) {
                    val item = ApiClient.fetchNext(base, user) ?: break
                    val bmp = ApiClient.downloadCached(this, item) ?: continue
                    val deckCard = DeckCard(item, bmp)
                    runOnUiThread {
                        if (current == null) current = deckCard else queue.addLast(deckCard)
                        renderDeck()
                    }
                }
            } finally {
                loading = false
            }
        }
    }

    private fun renderDeck() {
        val cur = current
        if (cur == null) {
            frontCard.visibility = View.INVISIBLE
            backCard.visibility = View.INVISIBLE
            emptyView.visibility = View.VISIBLE
            emptyView.text = if (Prefs.apiUrl(this).isBlank()) {
                "Configurá la URL del Worker primero."
            } else {
                "Cargando fondos..."
            }
            return
        }
        emptyView.visibility = View.GONE
        frontCard.visibility = View.VISIBLE
        frontImg.setImageBitmap(previewBitmap(cur.rawBitmap))
        val sc = cur.item.score?.let { "${it}★" } ?: "Sin votar"
        val others = cur.item.ratings.joinToString(" · ") { r ->
            val v = buildList {
                if (r.score != null) add("${r.score}★")
                if (r.banned) add("Vetada")
            }.joinToString("/")
            "${r.displayName}: $v"
        }
        frontMeta.text = if (others.isNotEmpty()) {
            "${cur.item.width}×${cur.item.height} · $sc · $others"
        } else {
            "${cur.item.width}×${cur.item.height} · $sc"
        }

        val next = queue.firstOrNull()
        if (next != null) {
            backCard.visibility = View.VISIBLE
            backImg.setImageBitmap(previewBitmap(next.rawBitmap))
        } else {
            backCard.visibility = View.INVISIBLE
        }
        queueBadge.text = "Cola lista: ${queue.size} · derecha 5★ · izquierda vetar · arriba 3★"
    }

    private fun previewBitmap(src: Bitmap): Bitmap {
        if (!showFrame) return src
        val out = Bitmap.createBitmap(720, 1120, Bitmap.Config.ARGB_8888)
        val c = Canvas(out)
        FrameRenderer.draw(c, src, Prefs.frameStyle(this).let { if (it == "none") "classic" else it })
        return out
    }

    override fun onDestroy() {
        io.shutdownNow()
        super.onDestroy()
    }

    private fun roundBox(fillHex: String, strokeHex: String, radiusDp: Float) =
        GradientDrawable().apply {
            shape = GradientDrawable.RECTANGLE
            setColor(Color.parseColor(fillHex))
            setStroke(dp(1f), Color.parseColor(strokeHex))
            cornerRadius = dp(radiusDp).toFloat()
        }

    private fun dp(value: Int): Int =
        TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_DIP, value.toFloat(), resources.displayMetrics).toInt()

    private fun dp(value: Float): Int =
        TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_DIP, value, resources.displayMetrics).toInt()
}
