package net.prigma.simpsonswall

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import org.json.JSONObject
import java.io.File
import java.net.HttpURLConnection
import java.net.URL

data class WallpaperItem(
    val id: String,
    val imageUrl: String,
    val score: Int?,
    val width: Int,
    val height: Int
)

data class ApiStats(
    val total: Int,
    val rated: Int,
    val banned: Int
)

object ApiClient {
    fun fetchNext(baseUrl: String): WallpaperItem? {
        if (baseUrl.isBlank()) return null
        val conn = (URL("$baseUrl/api/next").openConnection() as HttpURLConnection).apply {
            connectTimeout = 8000
            readTimeout = 8000
        }
        return conn.use {
            if (it.responseCode != 200) return@use null
            val json = JSONObject(it.inputStream.bufferedReader().readText())
            WallpaperItem(
                id = json.getString("id"),
                imageUrl = baseUrl + json.getString("image_url"),
                score = if (json.isNull("score")) null else json.getInt("score"),
                width = json.optInt("enh_w", 0),
                height = json.optInt("enh_h", 0)
            )
        }
    }

    fun downloadCached(ctx: Context, item: WallpaperItem): Bitmap? {
        val dir = File(ctx.cacheDir, "wallpapers").apply { mkdirs() }
        val file = File(dir, "${item.id}.webp")
        if (!file.exists()) {
            val conn = (URL(item.imageUrl).openConnection() as HttpURLConnection).apply {
                connectTimeout = 10000
                readTimeout = 15000
            }
            conn.use {
                if (it.responseCode != 200) return@use
                file.outputStream().use { out -> it.inputStream.copyTo(out) }
            }
        }
        return if (file.exists()) BitmapFactory.decodeFile(file.absolutePath) else null
    }

    fun fetchStats(baseUrl: String): ApiStats? {
        if (baseUrl.isBlank()) return null
        return try {
            val conn = (URL("$baseUrl/api/stats").openConnection() as HttpURLConnection).apply {
                connectTimeout = 6000
                readTimeout = 6000
            }
            conn.use {
                if (it.responseCode != 200) return@use null
                val json = JSONObject(it.inputStream.bufferedReader().readText())
                ApiStats(
                    total = json.optInt("total", 0),
                    rated = json.optInt("rated", 0),
                    banned = json.optInt("banned", 0)
                )
            }
        } catch (_: Exception) {
            null
        }
    }

    fun rate(baseUrl: String, id: String, score: Int?): Boolean {
        val body = JSONObject().put("id", id)
        if (score == null) body.put("score", JSONObject.NULL) else body.put("score", score)
        return postJson(baseUrl, "/api/rate", body)
    }

    fun ban(baseUrl: String, id: String, banned: Boolean): Boolean =
        postJson(baseUrl, "/api/ban", JSONObject().put("id", id).put("banned", banned))

    private fun postJson(baseUrl: String, path: String, body: JSONObject): Boolean {
        if (baseUrl.isBlank()) return false
        val conn = (URL("$baseUrl$path").openConnection() as HttpURLConnection).apply {
            requestMethod = "POST"
            doOutput = true
            connectTimeout = 8000
            readTimeout = 8000
            setRequestProperty("Content-Type", "application/json")
        }
        return try {
            conn.outputStream.use { it.write(body.toString().toByteArray()) }
            conn.responseCode in 200..299
        } catch (_: Exception) {
            false
        } finally {
            conn.disconnect()
        }
    }

    private inline fun <T> HttpURLConnection.use(block: (HttpURLConnection) -> T): T =
        try { block(this) } finally { disconnect() }
}
