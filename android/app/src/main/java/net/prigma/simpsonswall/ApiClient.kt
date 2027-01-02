package net.prigma.simpsonswall

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import org.json.JSONObject
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

data class WallpaperRating(
    val userId: String,
    val displayName: String,
    val score: Int?,
    val banned: Boolean
)

data class WallpaperOverride(
    val text: String?,
    val overlayUrl: String?,
    val position: String,
    val size: String
)

data class WallpaperItem(
    val id: String,
    val imageUrl: String,
    val score: Int?,
    val width: Int,
    val height: Int,
    val ratings: List<WallpaperRating> = emptyList(),
    val override: WallpaperOverride? = null
)

data class ApiStats(
    val total: Int,
    val rated: Int,
    val banned: Int,
    val displayName: String
)

object ApiClient {
    private fun userQuery(user: String): String {
        val clean = user.trim()
        return if (clean.isEmpty()) "" else "?user=${URLEncoder.encode(clean, "UTF-8")}"
    }

    fun fetchNext(baseUrl: String, user: String): WallpaperItem? {
        if (baseUrl.isBlank()) return null
        val conn = (URL("$baseUrl/api/next${userQuery(user)}").openConnection() as HttpURLConnection).apply {
            connectTimeout = 8000
            readTimeout = 8000
        }
        return conn.use {
            if (it.responseCode != 200) return@use null
            val json = JSONObject(it.inputStream.bufferedReader().readText())
            val ratings = mutableListOf<WallpaperRating>()
            val arr = json.optJSONArray("ratings")
            if (arr != null) {
                for (i in 0 until arr.length()) {
                    val r = arr.getJSONObject(i)
                    ratings.add(
                        WallpaperRating(
                            userId = r.optString("user_id", ""),
                            displayName = r.optString("display_name", ""),
                            score = if (r.isNull("score")) null else r.optInt("score"),
                            banned = r.optBoolean("banned", false)
                        )
                    )
                }
            }
            val ovObj = json.optJSONObject("override")
            val ov = if (ovObj != null) {
                WallpaperOverride(
                    text = if (ovObj.isNull("text")) null else ovObj.optString("text", "").ifBlank { null },
                    overlayUrl = if (ovObj.isNull("overlay_url")) null else baseUrl + ovObj.optString("overlay_url"),
                    position = ovObj.optString("position", "bottom-right"),
                    size = ovObj.optString("size", "medium")
                )
            } else null
            WallpaperItem(
                id = json.getString("id"),
                imageUrl = baseUrl + json.getString("image_url"),
                score = if (json.isNull("score")) null else json.getInt("score"),
                width = json.optInt("enh_w", 0),
                height = json.optInt("enh_h", 0),
                ratings = ratings,
                override = ov
            )
        }
    }

    fun downloadCached(ctx: Context, item: WallpaperItem): Bitmap? {
        val key = item.imageUrl.hashCode().toUInt().toString(16)
        return downloadUrlCached(ctx, item.imageUrl, "${item.id}_$key.webp")
    }

    fun downloadUrlCached(ctx: Context, fullUrl: String, filename: String): Bitmap? {
        val dir = File(ctx.cacheDir, "wallpapers").apply { mkdirs() }
        val file = File(dir, filename)
        if (!file.exists()) {
            val conn = (URL(fullUrl).openConnection() as HttpURLConnection).apply {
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

    fun fetchStats(baseUrl: String, user: String): ApiStats? {
        if (baseUrl.isBlank()) return null
        return try {
            val conn = (URL("$baseUrl/api/stats${userQuery(user)}").openConnection() as HttpURLConnection).apply {
                connectTimeout = 6000
                readTimeout = 6000
            }
            conn.use {
                if (it.responseCode != 200) return@use null
                val json = JSONObject(it.inputStream.bufferedReader().readText())
                ApiStats(
                    total = json.optInt("total", 0),
                    rated = json.optInt("rated", 0),
                    banned = json.optInt("banned", 0),
                    displayName = json.optString("display_name", "General")
                )
            }
        } catch (_: Exception) {
            null
        }
    }

    fun rate(baseUrl: String, id: String, score: Int?, user: String): Boolean {
        val body = JSONObject().put("id", id)
        if (score == null) body.put("score", JSONObject.NULL) else body.put("score", score)
        if (user.isNotBlank()) body.put("user", user.trim())
        return postJson(baseUrl, "/api/rate", body)
    }

    fun ban(baseUrl: String, id: String, banned: Boolean, user: String): Boolean {
        val body = JSONObject().put("id", id).put("banned", banned)
        if (user.isNotBlank()) body.put("user", user.trim())
        return postJson(baseUrl, "/api/ban", body)
    }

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
