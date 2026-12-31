package net.prigma.simpsonswall

import android.content.Intent
import android.service.quicksettings.TileService

class NextWallpaperTileService : TileService() {
    override fun onClick() {
        super.onClick()
        sendBroadcast(Intent(SimpsonsWallpaperService.ACTION_FORCE_NEXT).setPackage(packageName))
    }
}
