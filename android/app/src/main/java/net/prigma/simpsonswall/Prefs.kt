package net.prigma.simpsonswall

import android.content.Context

object Prefs {
    private const val NAME = "simpsons_wall_prefs"
    private const val KEY_API_URL = "api_url"
    private const val KEY_USER_NAME = "user_name"
    private const val KEY_INTERVAL = "interval_secs"
    private const val KEY_STYLE = "frame_style"
    private const val KEY_CURRENT_ID = "current_id"
    private const val KEY_CURRENT_SCORE = "current_score"

    fun apiUrl(ctx: Context): String =
        ctx.getSharedPreferences(NAME, Context.MODE_PRIVATE)
            .getString(KEY_API_URL, BuildConfig.DEFAULT_API_URL)
            ?.ifBlank { BuildConfig.DEFAULT_API_URL }
            ?: BuildConfig.DEFAULT_API_URL

    fun setApiUrl(ctx: Context, url: String) {
        ctx.getSharedPreferences(NAME, Context.MODE_PRIVATE).edit()
            .putString(KEY_API_URL, url.trim().trimEnd('/')).apply()
    }

    fun userName(ctx: Context): String =
        ctx.getSharedPreferences(NAME, Context.MODE_PRIVATE)
            .getString(KEY_USER_NAME, "")
            ?.trim()
            ?: ""

    fun setUserName(ctx: Context, name: String) {
        ctx.getSharedPreferences(NAME, Context.MODE_PRIVATE).edit()
            .putString(KEY_USER_NAME, name.trim().replace(Regex("\\s+"), " ").take(40))
            .apply()
    }

    fun intervalSecs(ctx: Context): Int =
        ctx.getSharedPreferences(NAME, Context.MODE_PRIVATE)
            .getInt(KEY_INTERVAL, 1800)
            .let { if (it == 0) 0 else it.coerceAtLeast(5) }

    fun setIntervalSecs(ctx: Context, secs: Int) {
        val clamped = if (secs == 0) 0 else secs.coerceAtLeast(5)
        ctx.getSharedPreferences(NAME, Context.MODE_PRIVATE).edit()
            .putInt(KEY_INTERVAL, clamped).apply()
    }

    fun frameStyle(ctx: Context): String =
        ctx.getSharedPreferences(NAME, Context.MODE_PRIVATE)
            .getString(KEY_STYLE, "classic") ?: "classic"

    fun setFrameStyle(ctx: Context, style: String) {
        ctx.getSharedPreferences(NAME, Context.MODE_PRIVATE).edit()
            .putString(KEY_STYLE, style).apply()
    }

    fun currentId(ctx: Context): String? =
        ctx.getSharedPreferences(NAME, Context.MODE_PRIVATE).getString(KEY_CURRENT_ID, null)

    fun currentScore(ctx: Context): Int =
        ctx.getSharedPreferences(NAME, Context.MODE_PRIVATE).getInt(KEY_CURRENT_SCORE, 0)

    fun setCurrent(ctx: Context, id: String, score: Int?) {
        ctx.getSharedPreferences(NAME, Context.MODE_PRIVATE).edit()
            .putString(KEY_CURRENT_ID, id)
            .putInt(KEY_CURRENT_SCORE, score ?: 0)
            .apply()
    }
}
