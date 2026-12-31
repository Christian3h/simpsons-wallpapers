package net.prigma.simpsonswall

import android.app.Activity
import android.app.WallpaperManager
import android.content.ComponentName
import android.content.Intent
import android.graphics.Color
import android.os.Bundle
import android.text.InputType
import android.view.Gravity
import android.widget.*

class MainActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(48, 64, 48, 48)
            setBackgroundColor(Color.parseColor("#0C0E12"))
        }

        root.addView(TextView(this).apply {
            text = "Simpsons Wallpapers"
            textSize = 24f
            setTextColor(Color.parseColor("#FACC15"))
        })
        root.addView(TextView(this).apply {
            text = "Agregá el widget 'Simpsons Wallpapers' en la pantalla de inicio o el botón rápido 'Siguiente fondo' en la barra de notificaciones."
            textSize = 13f
            setTextColor(Color.parseColor("#9AA4B8"))
            setPadding(0, 12, 0, 28)
        })

        val apiInput = EditText(this).apply {
            hint = "https://tu-worker.workers.dev"
            setText(Prefs.apiUrl(this@MainActivity))
            setTextColor(Color.WHITE)
            setHintTextColor(Color.GRAY)
        }
        root.addView(label("URL del Worker de Cloudflare:"))
        root.addView(apiInput)

        val ivInput = EditText(this).apply {
            inputType = InputType.TYPE_CLASS_NUMBER
            setText(Prefs.intervalSecs(this@MainActivity).toString())
            setTextColor(Color.WHITE)
        }
        root.addView(label("Intervalo en segundos (mín. 5, o 0 = manual):"))
        root.addView(ivInput)

        val styles = arrayOf("classic", "minimal", "dark", "none")
        val styleLabels = arrayOf("Sala clásica (con sofá)", "Solo pared rosa", "Galería oscura", "Sin marco")
        val spinner = Spinner(this).apply {
            adapter = ArrayAdapter(this@MainActivity, android.R.layout.simple_spinner_dropdown_item, styleLabels)
            setSelection(styles.indexOf(Prefs.frameStyle(this@MainActivity)).coerceAtLeast(0))
        }
        root.addView(label("Estilo de marco:"))
        root.addView(spinner)

        root.addView(Button(this).apply {
            text = "Guardar y aplicar"
            setBackgroundColor(Color.parseColor("#FACC15"))
            setTextColor(Color.parseColor("#111318"))
            setOnClickListener {
                val url = apiInput.text.toString()
                val raw = ivInput.text.toString().toIntOrNull() ?: 1800
                val clamped = if (raw == 0) 0 else raw.coerceAtLeast(5)
                val style = styles[spinner.selectedItemPosition]
                val saveAction = {
                    Prefs.setApiUrl(this@MainActivity, url)
                    Prefs.setIntervalSecs(this@MainActivity, clamped)
                    Prefs.setFrameStyle(this@MainActivity, style)
                    sendBroadcast(Intent(SimpsonsWallpaperService.ACTION_REDRAW).setPackage(packageName))
                    ControlWidgetProvider.refreshAll(this@MainActivity)
                    Toast.makeText(this@MainActivity, "Guardado", Toast.LENGTH_SHORT).show()
                }
                if (clamped in 1..29) {
                    android.app.AlertDialog.Builder(this@MainActivity)
                        .setTitle("Consumo de batería")
                        .setMessage("Cambiar de fondo cada $clamped seg consume más CPU y batería mientras la pantalla está encendida. Para un consumo imperceptible se recomienda 60 seg o más. ¿Usar igual?")
                        .setNegativeButton("Cancelar", null)
                        .setPositiveButton("Usar igual") { _, _ -> saveAction() }
                        .show()
                } else {
                    saveAction()
                }
            }
        })

        root.addView(Button(this).apply {
            text = "Activar Live Wallpaper 'Simpsons Sala'"
            setBackgroundColor(Color.parseColor("#38BDF8"))
            setTextColor(Color.parseColor("#06131D"))
            setOnClickListener {
                val intent = Intent(WallpaperManager.ACTION_CHANGE_LIVE_WALLPAPER).apply {
                    putExtra(
                        WallpaperManager.EXTRA_LIVE_WALLPAPER_COMPONENT,
                        ComponentName(this@MainActivity, SimpsonsWallpaperService::class.java)
                    )
                }
                startActivity(intent)
            }
        })

        setContentView(ScrollView(this).apply { addView(root) })
    }

    private fun label(txt: String) = TextView(this).apply {
        text = txt
        textSize = 13f
        setTextColor(Color.parseColor("#CBD5E1"))
        setPadding(0, 24, 0, 6)
        gravity = Gravity.START
    }
}
