package net.prigma.simpsonswall

import android.graphics.*
import kotlin.math.*

/**
 * Renders the true-scale Simpsons living-room frame directly on Android Canvas.
 * Ratios measured from reference: couch_w = 2.36 * frame_w, tuft_span = 1.35 * frame_w.
 */
object FrameRenderer {
    private val WALL_PINK = Color.parseColor("#F9C4CA")
    private val WALL_TOP_SHADOW = Color.parseColor("#EBB3BA")
    private val FRAME_SHADOW = Color.parseColor("#D9A4AB")
    private val FRAME_TOP = Color.parseColor("#D89A25")
    private val FRAME_LEFT = Color.parseColor("#C5871A")
    private val FRAME_RIGHT = Color.parseColor("#AC7212")
    private val FRAME_BOTTOM = Color.parseColor("#96610D")
    private val INK = Color.parseColor("#191418")
    private val COUCH = Color.parseColor("#DB6D1E")
    private val COUCH_HI = Color.parseColor("#E6802C")
    private val COUCH_DARK = Color.parseColor("#B85312")

    fun draw(canvas: Canvas, art: Bitmap, style: String, tiltDeg: Float = -1.1f) {
        val w = canvas.width.toFloat()
        val h = canvas.height.toFloat()
        val paint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)

        if (style == "none") {
            canvas.drawColor(Color.parseColor("#0E1015"))
            val s = min(w / art.width, h / art.height)
            val dw = art.width * s
            val dh = art.height * s
            val dst = RectF((w - dw) / 2f, (h - dh) / 2f, (w + dw) / 2f, (h + dh) / 2f)
            canvas.drawBitmap(art, null, dst, paint)
            return
        }

        val isDark = style == "dark"
        val isClassic = style == "classic"

        if (isDark) {
            paint.shader = RadialGradient(
                w * 0.5f, h * 0.45f, w * 0.72f,
                Color.parseColor("#232630"), Color.parseColor("#111319"),
                Shader.TileMode.CLAMP
            )
            canvas.drawRect(0f, 0f, w, h, paint)
            paint.shader = null
        } else {
            canvas.drawColor(WALL_PINK)
            val my1 = h * 0.045f
            val my2 = h * 0.068f
            val my3 = h * 0.082f
            paint.style = Paint.Style.FILL
            paint.color = WALL_TOP_SHADOW
            canvas.drawRect(0f, 0f, w, my2, paint)

            paint.style = Paint.Style.STROKE
            paint.color = INK
            paint.strokeWidth = max(2f, h * 0.0022f)
            canvas.drawLine(0f, my1, w, my1, paint)
            canvas.drawLine(0f, my2, w, my2, paint)
            canvas.drawLine(0f, my3, w, my3, paint)
            paint.style = Paint.Style.FILL
        }

        val imgAspect = art.width.toFloat() / max(1, art.height).toFloat()
        val availBottom = if (isClassic) h * 0.835f else h * 0.955f
        val availTop = if (isDark) h * 0.06f else h * 0.115f
        val availH = availBottom - availTop
        val availW = w * 0.88f

        val thickness = max(18f, h * 0.034f)
        var artH = availH * 0.86f - thickness * 2f
        var artW = artH * imgAspect
        if (artW + thickness * 2f > availW) {
            artW = availW - thickness * 2f
            artH = artW / imgAspect
        }
        val outerW = artW + thickness * 2f
        val outerH = artH + thickness * 2f
        val cx = w * 0.5f
        val cy = availTop + availH * (if (isClassic) 0.475f else 0.5f)
        val inkW = max(3f, h * 0.0032f)

        // Nail & hanging string
        if (!isDark) {
            val nailX = cx
            val nailY = cy - outerH / 2f - h * 0.042f
            val rad = Math.toRadians(tiltDeg.toDouble())
            val cosR = cos(rad).toFloat()
            val sinR = sin(rad).toFloat()
            val axL = -outerW * 0.14f
            val axR = outerW * 0.14f
            val ay = -outerH / 2f + thickness * 0.3f
            paint.style = Paint.Style.STROKE
            paint.strokeWidth = max(2.5f, h * 0.0024f)
            paint.color = INK
            canvas.drawLine(cx + axL * cosR - ay * sinR, cy + axL * sinR + ay * cosR, nailX, nailY, paint)
            canvas.drawLine(cx + axR * cosR - ay * sinR, cy + axR * sinR + ay * cosR, nailX, nailY, paint)

            paint.style = Paint.Style.FILL
            paint.color = Color.parseColor("#5C5760")
            canvas.drawCircle(nailX, nailY, max(5f, h * 0.007f), paint)
            paint.style = Paint.Style.STROKE
            paint.color = INK
            canvas.drawCircle(nailX, nailY, max(5f, h * 0.007f), paint)
            paint.style = Paint.Style.FILL
        }

        // Rotated frame + mitered wood + artwork
        canvas.save()
        canvas.translate(cx, cy)
        canvas.rotate(tiltDeg)
        val ox = outerW / 2f
        val oy = outerH / 2f
        val ix = artW / 2f
        val iy = artH / 2f

        paint.color = if (isDark) Color.argb(122, 0, 0, 0) else FRAME_SHADOW
        canvas.drawRect(-ox + h * 0.011f, -oy + h * 0.013f, ox + h * 0.011f, oy + h * 0.013f, paint)

        fun quad(pts: FloatArray, col: Int) {
            val p = Path()
            p.moveTo(pts[0], pts[1]); p.lineTo(pts[2], pts[3]); p.lineTo(pts[4], pts[5]); p.lineTo(pts[6], pts[7]); p.close()
            paint.style = Paint.Style.FILL
            paint.color = col
            canvas.drawPath(p, paint)
        }
        quad(floatArrayOf(-ox, -oy, ox, -oy, ix, -iy, -ix, -iy), if (isDark) Color.parseColor("#C99733") else FRAME_TOP)
        quad(floatArrayOf(-ox, -oy, -ix, -iy, -ix, iy, -ox, oy), if (isDark) Color.parseColor("#B38326") else FRAME_LEFT)
        quad(floatArrayOf(ox, -oy, ox, oy, ix, iy, ix, -iy), if (isDark) Color.parseColor("#916719") else FRAME_RIGHT)
        quad(floatArrayOf(-ix, iy, ix, iy, ox, oy, -ox, oy), if (isDark) Color.parseColor("#765111") else FRAME_BOTTOM)

        canvas.drawBitmap(art, null, RectF(-ix, -iy, ix, iy), paint)

        paint.style = Paint.Style.STROKE
        paint.color = INK
        paint.strokeWidth = inkW
        paint.strokeJoin = Paint.Join.ROUND
        canvas.drawRect(-ox, -oy, ox, oy, paint)
        canvas.drawRect(-ix, -iy, ix, iy, paint)
        paint.strokeWidth = max(2f, inkW * 0.72f)
        canvas.drawLine(-ox, -oy, -ix, -iy, paint)
        canvas.drawLine(ox, -oy, ix, -iy, paint)
        canvas.drawLine(ox, oy, ix, iy, paint)
        canvas.drawLine(-ox, oy, -ix, iy, paint)
        canvas.restore()

        // True-scale Simpson sofa backrest (2.36x width, 1.35x tuft span)
        if (isClassic) {
            val realHalf = (outerW * 2.36f) / 2f
            val topY = min(h * 0.855f, cy + outerH / 2f + outerH * 0.09f)
            val archLift = h * 0.022f
            val leftX = cx - realHalf
            val rightX = cx + realHalf
            val couchPath = Path().apply {
                moveTo(leftX, h + 20f)
                lineTo(leftX, topY + h * 0.16f)
                quadTo(leftX, topY + h * 0.02f, leftX + realHalf * 0.24f, topY)
                quadTo(cx, topY - archLift, rightX - realHalf * 0.24f, topY)
                quadTo(rightX, topY + h * 0.02f, rightX, topY + h * 0.16f)
                lineTo(rightX, h + 20f)
                close()
            }
            paint.style = Paint.Style.FILL
            paint.color = COUCH
            canvas.drawPath(couchPath, paint)
            paint.style = Paint.Style.STROKE
            paint.color = INK
            paint.strokeWidth = max(3f, inkW * 1.15f)
            canvas.drawPath(couchPath, paint)

            val tuftHalf = (outerW * 1.35f) / 2f
            val by = topY + h * 0.072f
            if (by < h - h * 0.015f) {
                val r = h * 0.009f
                val arm = h * 0.019f
                paint.strokeWidth = max(2f, inkW * 0.75f)
                for (dx in floatArrayOf(-tuftHalf, 0f, tuftHalf)) {
                    val bx = cx + dx
                    if (bx > -20f && bx < w + 20f) {
                        paint.style = Paint.Style.STROKE
                        paint.color = INK
                        canvas.drawLine(bx - arm, by, bx + arm, by, paint)
                        canvas.drawLine(bx, by - arm, bx, by + arm, paint)
                        paint.style = Paint.Style.FILL
                        paint.color = COUCH_DARK
                        canvas.drawCircle(bx, by, r, paint)
                        paint.style = Paint.Style.STROKE
                        paint.color = INK
                        canvas.drawCircle(bx, by, r, paint)
                    }
                }
            }
        }
    }

    fun drawOverlay(
        canvas: Canvas,
        overlayBmp: Bitmap?,
        text: String?,
        position: String,
        size: String
    ) {
        if (overlayBmp == null && text.isNullOrBlank()) return
        val w = canvas.width.toFloat()
        val h = canvas.height.toFloat()
        val padX = w * 0.05f
        val padTop = h * 0.08f
        val padBot = h * 0.10f

        val frac = when (size) {
            "small" -> 0.14f
            "large" -> 0.28f
            else -> 0.20f
        }
        val isRight = position.endsWith("right")
        val isBottom = position.startsWith("bottom")

        var pngW = 0f
        var pngH = 0f
        if (overlayBmp != null && overlayBmp.width > 0) {
            pngW = w * frac
            pngH = pngW * (overlayBmp.height.toFloat() / overlayBmp.width.toFloat())
        }

        val textSizePx = max(28f, w * 0.048f)
        val textH = if (!text.isNullOrBlank()) textSizePx * 1.25f else 0f
        val gap = if (pngH > 0f && textH > 0f) h * 0.008f else 0f
        val totalH = pngH + gap + textH

        var y = if (isBottom) h - padBot - totalH else padTop

        if (overlayBmp != null && pngW > 0f) {
            val x = if (isRight) w - padX - pngW else padX
            val bmpPaint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)
            canvas.drawBitmap(overlayBmp, null, RectF(x, y, x + pngW, y + pngH), bmpPaint)
            y += pngH + gap
        }

        if (!text.isNullOrBlank()) {
            val tp = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                textSize = textSizePx
                typeface = Typeface.DEFAULT_BOLD
                textAlign = if (isRight) Paint.Align.RIGHT else Paint.Align.LEFT
            }
            val tx = if (isRight) w - padX else padX
            val baseline = y + textSizePx
            tp.style = Paint.Style.STROKE
            tp.strokeWidth = max(4f, textSizePx * 0.18f)
            tp.color = INK
            canvas.drawText(text, tx, baseline, tp)
            tp.style = Paint.Style.FILL
            tp.color = Color.WHITE
            canvas.drawText(text, tx, baseline, tp)
        }
    }
}
