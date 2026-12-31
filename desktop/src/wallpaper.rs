use anyhow::Result;
use std::path::Path;

#[cfg(target_os = "macos")]
pub fn set_wallpaper(path: &Path) -> Result<()> {
    use objc2_app_kit::{NSScreen, NSWorkspace};
    use objc2_foundation::{NSDictionary, NSString, NSURL};

    let abs = std::fs::canonicalize(path)?;
    let path_str = NSString::from_str(&abs.to_string_lossy());
    let url = NSURL::fileURLWithPath(&path_str);
    let ws = NSWorkspace::sharedWorkspace();
    let options = NSDictionary::new();

    // Native Cocoa call on every connected screen (avoids spawning osascript / System Events)
    let mtm = objc2::MainThreadMarker::new();
    if let Some(mtm) = mtm {
        let screens = NSScreen::screens(mtm);
        for screen in screens.iter() {
            // SAFETY: url, screen, and options are valid Objective-C objects on the main thread.
            unsafe {
                ws.setDesktopImageURL_forScreen_options_error(&url, &screen, &options)
            }
            .map_err(|e| anyhow::anyhow!("NSWorkspace failed to set wallpaper: {e:?}"))?;
        }
        return Ok(());
    }

    // Fallback when invoked off the main thread (CLI paths)
    let script = format!(
        "tell application \"System Events\" to set picture of every desktop to POSIX file \"{}\"",
        abs.to_string_lossy().replace('\\', "\\\\").replace('"', "\\\"")
    );
    let status = std::process::Command::new("osascript")
        .arg("-e")
        .arg(script)
        .status()?;
    anyhow::ensure!(status.success(), "osascript failed to set macOS wallpaper");
    Ok(())
}

#[cfg(target_os = "windows")]
pub fn set_wallpaper(path: &Path) -> Result<()> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn SystemParametersInfoW(ui_action: u32, ui_param: u32, pv_param: *const u16, f_win_ini: u32) -> i32;
    }
    const SPI_SETDESKWALLPAPER: u32 = 0x0014;
    const SPIF_UPDATEINIFILE: u32 = 0x01;
    const SPIF_SENDCHANGE: u32 = 0x02;
    let abs = std::fs::canonicalize(path)?;
    let wide: Vec<u16> = abs.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let ok = unsafe { SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, wide.as_ptr(), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE) };
    anyhow::ensure!(ok != 0, "SystemParametersInfoW failed to set Windows wallpaper");
    Ok(())
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub fn set_wallpaper(path: &Path) -> Result<()> {
    anyhow::bail!("Automatic wallpaper setting is only implemented for macOS and Windows (rendered at {})", path.display())
}
