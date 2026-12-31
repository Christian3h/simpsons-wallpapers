package net.prigma.simpsonswall

import android.app.Activity
import android.app.AlertDialog
import android.app.WallpaperManager
import android.content.ComponentName
import android.content.Intent
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.os.Bundle
import android.text.InputType
import android.util.TypedValue
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.*
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import java.util.concurrent.Executors

class MainActivity : Activity() {
    private val io = Executors.newSingleThreadExecutor()
    private lateinit var statsView: TextView

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(20), dp(24), dp(20), dp(28))
            setBackgroundColor(Color.parseColor("#0C0E12"))
        }

        // Hero header with launcher icon + title + version badge
        val header = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(0, 0, 0, dp(14))
        }
        val logo = ImageView(this).apply {
            setImageResource(R.mipmap.ic_launcher_round)
            layoutParams = LinearLayout.LayoutParams(dp(54), dp(54)).apply {
                marginEnd = dp(14)
            }
        }
        val titleCol = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
        }
        titleCol.addView(TextView(this).apply {
            text = "Simpsons Wallpapers"
            textSize = 21f
            typeface = Typeface.DEFAULT_BOLD
            setTextColor(Color.parseColor("#EEF1F6"))
        })
        titleCol.addView(TextView(this).apply {
            text = "Marco paramétrico · v0.3.0"
            textSize = 12.5f
            setTextColor(Color.parseColor("#FACC15"))
        })
        header.addView(logo)
        header.addView(titleCol)
        root.addView(header)

        // Live stats pill
        statsView = TextView(this).apply {
            text = "Configurá tu servidor Cloudflare para empezar"
            textSize = 12.5f
            setTextColor(Color.parseColor("#9AA4B8"))
            background = roundBox("#141820", "#262D3D", 999f)
            setPadding(dp(14), dp(9), dp(14), dp(9))
            gravity = Gravity.CENTER
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT
            ).apply { bottomMargin = dp(16) }
        }
        root.addView(statsView)

        // Card 1: Configuration (Worker URL, interval, frame style — generous spacing, zero overlap!)
        val configCard = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            background = roundBox("#141820", "#262D3D", 16f)
            setPadding(dp(16), dp(16), dp(16), dp(18))
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT
            ).apply { bottomMargin = dp(16) }
        }

        configCard.addView(sectionTitle("Ajustes"))

        configCard.addView(fieldLabel("Tu nombre (votos y vetos separados por persona)"))
        val userInput = EditText(this).apply {
            hint = "Ej: Christian"
            setText(Prefs.userName(this@MainActivity))
            setTextColor(Color.parseColor("#EEF1F6"))
            setHintTextColor(Color.parseColor("#647087"))
            textSize = 14f
            isSingleLine = true
            background = roundBox("#1B202B", "#2E374B", 12f)
            setPadding(dp(14), dp(12), dp(14), dp(12))
            layoutParams = matchWrap(bottom = 14)
        }
        configCard.addView(userInput)

        configCard.addView(fieldLabel("URL del Worker de Cloudflare"))
        val apiInput = EditText(this).apply {
            hint = "https://tu-worker.workers.dev"
            setText(Prefs.apiUrl(this@MainActivity))
            setTextColor(Color.parseColor("#EEF1F6"))
            setHintTextColor(Color.parseColor("#647087"))
            textSize = 14f
            isSingleLine = true
            background = roundBox("#1B202B", "#2E374B", 12f)
            setPadding(dp(14), dp(12), dp(14), dp(12))
            layoutParams = matchWrap(bottom = 14)
        }
        configCard.addView(apiInput)

        configCard.addView(fieldLabel("Intervalo en segundos (mín. 5, o 0 = manual)"))
        val ivInput = EditText(this).apply {
            inputType = InputType.TYPE_CLASS_NUMBER
            setText(Prefs.intervalSecs(this@MainActivity).toString())
            setTextColor(Color.parseColor("#EEF1F6"))
            textSize = 14f
            isSingleLine = true
            background = roundBox("#1B202B", "#2E374B", 12f)
            setPadding(dp(14), dp(12), dp(14), dp(12))
            layoutParams = matchWrap(bottom = 14)
        }
        configCard.addView(ivInput)

        configCard.addView(fieldLabel("Estilo de marco"))
        val styles = arrayOf("classic", "minimal", "dark", "none")
        val styleLabels = arrayOf("Sala clásica (con sofá)", "Solo pared rosa", "Galería oscura", "Sin marco")
        val adapter = ArrayAdapter(this, R.layout.spinner_item, styleLabels).apply {
            setDropDownViewResource(R.layout.spinner_dropdown_item)
        }
        val spinner = Spinner(this, Spinner.MODE_DROPDOWN).apply {
            this.adapter = adapter
            setSelection(styles.indexOf(Prefs.frameStyle(this@MainActivity)).coerceAtLeast(0))
            setBackgroundResource(R.drawable.spinner_bg)
            setPopupBackgroundDrawable(roundBox("#1B202B", "#2E374B", 12f))
            minimumHeight = dp(48)
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                dp(48)
            ).apply { bottomMargin = dp(4) }
        }
        configCard.addView(spinner)
        root.addView(configCard)

        // Card 2: Actions (stacked cleanly with consistent gaps)
        val actionsCard = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            background = roundBox("#141820", "#262D3D", 16f)
            setPadding(dp(16), dp(16), dp(16), dp(16))
            layoutParams = matchWrap(bottom = 16)
        }
        actionsCard.addView(sectionTitle("Acciones"))

        actionsCard.addView(actionButton(
            text = "Guardar y aplicar",
            bgHex = "#FACC15",
            fgHex = "#111318",
            bottomMarginDp = 10
        ) {
            val url = apiInput.text.toString().trim().trimEnd('/')
            val name = userInput.text.toString().trim()
            val raw = ivInput.text.toString().toIntOrNull() ?: 1800
            val clamped = if (raw == 0) 0 else raw.coerceAtLeast(5)
            val style = styles[spinner.selectedItemPosition]
            val saveAction = {
                Prefs.setApiUrl(this@MainActivity, url)
                Prefs.setUserName(this@MainActivity, name)
                Prefs.setIntervalSecs(this@MainActivity, clamped)
                Prefs.setFrameStyle(this@MainActivity, style)
                sendBroadcast(Intent(SimpsonsWallpaperService.ACTION_REDRAW).setPackage(packageName))
                ControlWidgetProvider.refreshAll(this@MainActivity)
                Toast.makeText(this@MainActivity, "Ajustes guardados", Toast.LENGTH_SHORT).show()
                refreshStats()
            }
            if (clamped in 1..29) {
                AlertDialog.Builder(this@MainActivity)
                    .setTitle("Consumo de batería")
                    .setMessage("Cambiar de fondo cada $clamped seg consume más CPU y batería mientras la pantalla está encendida. Para un consumo imperceptible se recomienda 60 seg o más. ¿Usar igual?")
                    .setNegativeButton("Cancelar", null)
                    .setPositiveButton("Usar igual") { _, _ -> saveAction() }
                    .show()
            } else {
                saveAction()
            }
        })

        actionsCard.addView(actionButton(
            text = "Explorar y calificar (modo Tinder)",
            bgHex = "#DB6D1E",
            fgHex = "#FFFFFF",
            bottomMarginDp = 10
        ) {
            val url = apiInput.text.toString().trim().trimEnd('/')
            val name = userInput.text.toString().trim()
            if (url.isNotEmpty()) Prefs.setApiUrl(this@MainActivity, url)
            Prefs.setUserName(this@MainActivity, name)
            startActivity(Intent(this@MainActivity, SwipeActivity::class.java))
        })

        actionsCard.addView(actionButton(
            text = "Activar Live Wallpaper 'Simpsons Sala'",
            bgHex = "#38BDF8",
            fgHex = "#06131D",
            bottomMarginDp = 0
        ) {
            val url = apiInput.text.toString().trim().trimEnd('/')
            val name = userInput.text.toString().trim()
            if (url.isNotEmpty()) Prefs.setApiUrl(this@MainActivity, url)
            Prefs.setUserName(this@MainActivity, name)
            val intent = Intent(WallpaperManager.ACTION_CHANGE_LIVE_WALLPAPER).apply {
                putExtra(
                    WallpaperManager.EXTRA_LIVE_WALLPAPER_COMPONENT,
                    ComponentName(this@MainActivity, SimpsonsWallpaperService::class.java)
                )
            }
            startActivity(intent)
        })
        root.addView(actionsCard)

        // Subtle helper footer
        root.addView(TextView(this).apply {
            text = "Tip: agregá el widget 'Simpsons Wallpapers' en el inicio para calificar con 1 toque, o el botón 'Siguiente fondo' en el panel rápido de notificaciones."
            textSize = 12f
            setTextColor(Color.parseColor("#7D889E"))
            gravity = Gravity.CENTER
            setPadding(dp(8), dp(2), dp(8), dp(8))
        })

        val scroll = ScrollView(this).apply {
            setBackgroundColor(Color.parseColor("#0C0E12"))
            clipToPadding = false
            addView(root)
        }
        val baseL = dp(20); val baseT = dp(18); val baseR = dp(20); val baseB = dp(28)
        ViewCompat.setOnApplyWindowInsetsListener(scroll) { _, insets ->
            val bars = insets.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout())
            root.setPadding(baseL + bars.left, baseT + bars.top, baseR + bars.right, baseB + bars.bottom)
            insets
        }
        setContentView(scroll)
        ViewCompat.requestApplyInsets(scroll)
    }

    override fun onResume() {
        super.onResume()
        refreshStats()
    }

    override fun onDestroy() {
        io.shutdownNow()
        super.onDestroy()
    }

    private fun refreshStats() {
        val base = Prefs.apiUrl(this)
        val user = Prefs.userName(this)
        if (base.isBlank()) {
            statsView.text = "Configurá la URL del Worker para sincronizar con D1"
            return
        }
        statsView.text = "Conectando con Cloudflare..."
        io.execute {
            val s = ApiClient.fetchStats(base, user)
            runOnUiThread {
                statsView.text = if (s != null) {
                    "${s.displayName} · ${s.total} fondos · ${s.rated} votados · ${s.banned} vetados"
                } else {
                    "Sin conexión con el servidor (revisá la URL)"
                }
            }
        }
    }

    private fun sectionTitle(txt: String) = TextView(this).apply {
        text = txt.uppercase()
        textSize = 11f
        typeface = Typeface.DEFAULT_BOLD
        letterSpacing = 0.08f
        setTextColor(Color.parseColor("#9AA4B8"))
        layoutParams = matchWrap(bottom = 12)
    }

    private fun fieldLabel(txt: String) = TextView(this).apply {
        text = txt
        textSize = 12.5f
        setTextColor(Color.parseColor("#CBD5E1"))
        layoutParams = matchWrap(bottom = 6)
    }

    private fun actionButton(
        text: String,
        bgHex: String,
        fgHex: String,
        bottomMarginDp: Int,
        onClick: () -> Unit
    ) = Button(this).apply {
        this.text = text
        isAllCaps = false
        textSize = 14.5f
        typeface = Typeface.DEFAULT_BOLD
        setTextColor(Color.parseColor(fgHex))
        background = roundBox(bgHex, bgHex, 12f)
        stateListAnimator = null
        layoutParams = LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT,
            dp(50)
        ).apply { bottomMargin = dp(bottomMarginDp) }
        setOnClickListener { onClick() }
    }

    private fun roundBox(fillHex: String, strokeHex: String, radiusDp: Float) =
        GradientDrawable().apply {
            shape = GradientDrawable.RECTANGLE
            setColor(Color.parseColor(fillHex))
            setStroke(dp(1), Color.parseColor(strokeHex))
            cornerRadius = dp(radiusDp).toFloat()
        }

    private fun matchWrap(bottom: Int = 0) = LinearLayout.LayoutParams(
        ViewGroup.LayoutParams.MATCH_PARENT,
        ViewGroup.LayoutParams.WRAP_CONTENT
    ).apply { bottomMargin = dp(bottom) }

    private fun dp(value: Int): Int =
        TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_DIP, value.toFloat(), resources.displayMetrics).toInt()

    private fun dp(value: Float): Int =
        TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_DIP, value, resources.displayMetrics).toInt()
}
