use anyhow::Result;
use std::path::Path;

#[cfg(target_os = "macos")]
pub fn primary_screen_size() -> Option<(u32, u32)> {
    use objc2_app_kit::NSScreen;

    let mtm = objc2::MainThreadMarker::new()?;
    let screen = NSScreen::mainScreen(mtm).or_else(|| NSScreen::screens(mtm).firstObject())?;
    let frame = screen.frame();
    let scale = screen.backingScaleFactor().max(1.0);
    let w = (frame.size.width * scale).round().max(1.0) as u32;
    let h = (frame.size.height * scale).round().max(1.0) as u32;
    Some((w, h))
}

#[cfg(target_os = "windows")]
pub fn primary_screen_size() -> Option<(u32, u32)> {
    const ENUM_CURRENT_SETTINGS: u32 = 0xFFFF_FFFF;
    const DM_SIZE: usize = 68;
    const DM_PELS_WIDTH: usize = 172;
    const DM_PELS_HEIGHT: usize = 176;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn EnumDisplaySettingsW(device_name: *const u16, mode_num: u32, dev_mode: *mut u8) -> i32;
    }

    // Verified x86_64 DEVMODEW layout: size=220, dmSize=68, dmPelsWidth=172, dmPelsHeight=176.
    let mut dev_mode = [0u8; 220];
    dev_mode[DM_SIZE..DM_SIZE + 2].copy_from_slice(&220u16.to_ne_bytes());
    let ok = unsafe { EnumDisplaySettingsW(std::ptr::null(), ENUM_CURRENT_SETTINGS, dev_mode.as_mut_ptr()) };
    if ok == 0 {
        return None;
    }
    let w = u32::from_ne_bytes(dev_mode[DM_PELS_WIDTH..DM_PELS_WIDTH + 4].try_into().ok()?);
    let h = u32::from_ne_bytes(dev_mode[DM_PELS_HEIGHT..DM_PELS_HEIGHT + 4].try_into().ok()?);
    if w > 0 && h > 0 { Some((w, h)) } else { None }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub fn primary_screen_size() -> Option<(u32, u32)> {
    None
}

#[cfg(target_os = "macos")]
pub struct DesktopLayer {
    windows: Vec<ScreenWindow>,
}

#[cfg(target_os = "macos")]
struct ScreenWindow {
    key: (i32, i32, u32, u32),
    window: objc2::rc::Retained<objc2_app_kit::NSWindow>,
    image_view: objc2::rc::Retained<objc2_app_kit::NSImageView>,
}

#[cfg(target_os = "macos")]
impl DesktopLayer {
    pub fn new() -> Self {
        Self { windows: Vec::new() }
    }

    pub fn close_all(&mut self) {
        for sw in self.windows.drain(..) {
            sw.window.close();
        }
    }

    /// Renders `art_path` in memory and swaps it directly onto GPU-backed borderless
    /// desktop-level windows behind Finder icons across all connected screens and Spaces.
    /// Bypasses WallpaperAgent / WallpaperImageExtension / filecoordinationd entirely.
    pub fn apply_artwork(
        &mut self,
        art_path: &Path,
        opts: crate::frame::FrameOptions,
        overlay: Option<&crate::frame::OverlayOptions>,
    ) -> Result<()> {
        use anyhow::Context;
        use objc2::rc::autoreleasepool;
        use objc2::AnyThread;
        use objc2_app_kit::{
            NSBackingStoreType, NSBitmapImageRep, NSDeviceRGBColorSpace, NSImage,
            NSImageScaling, NSImageView, NSScreen, NSWindow, NSWindowCollectionBehavior,
            NSWindowStyleMask,
        };
        use objc2_foundation::{NSPoint, NSRect, NSSize};
        use std::collections::HashMap;

        #[link(name = "CoreGraphics", kind = "framework")]
        unsafe extern "C" {
            fn CGWindowLevelForKey(key: i32) -> i32;
        }
        const K_CG_DESKTOP_WINDOW_LEVEL_KEY: i32 = 2;

        let mtm = objc2::MainThreadMarker::new()
            .context("DesktopLayer::apply_artwork must run on the main thread")?;

        let src = image::open(art_path)
            .with_context(|| format!("failed to open artwork {}", art_path.display()))?;

        // One level above WallpaperAgent (-2147483623), strictly below desktop icons (-2147483603).
        let desktop_level = unsafe { CGWindowLevelForKey(K_CG_DESKTOP_WINDOW_LEVEL_KEY) } as isize + 1;
        let screens = NSScreen::screens(mtm);

        let mut active_keys = Vec::with_capacity(screens.len());
        let mut rendered: HashMap<(u32, u32), tiny_skia::Pixmap> = HashMap::new();

        for screen in screens.iter() {
            let frame = screen.frame();
            let scale = screen.backingScaleFactor().max(1.0);
            let px_w = (frame.size.width * scale).round().max(1.0) as u32;
            let px_h = (frame.size.height * scale).round().max(1.0) as u32;
            let key = (
                frame.origin.x.round() as i32,
                frame.origin.y.round() as i32,
                px_w,
                px_h,
            );
            active_keys.push(key);

            let idx = if let Some(pos) = self.windows.iter().position(|w| w.key == key) {
                pos
            } else {
                let window = unsafe {
                    NSWindow::initWithContentRect_styleMask_backing_defer(
                        mtm.alloc::<NSWindow>(),
                        frame,
                        NSWindowStyleMask::Borderless,
                        NSBackingStoreType::Buffered,
                        false,
                    )
                };
                window.setFrame_display(frame, false);
                window.setLevel(desktop_level);
                window.setIgnoresMouseEvents(true);
                window.setHasShadow(false);
                window.setOpaque(true);
                window.setCanHide(false);
                unsafe { window.setReleasedWhenClosed(false) };
                window.setCollectionBehavior(
                    NSWindowCollectionBehavior::CanJoinAllSpaces
                        | NSWindowCollectionBehavior::Stationary
                        | NSWindowCollectionBehavior::IgnoresCycle
                        | NSWindowCollectionBehavior::FullScreenAuxiliary,
                );

                let view_rect = NSRect::new(NSPoint::new(0.0, 0.0), frame.size);
                let image_view = NSImageView::initWithFrame(mtm.alloc::<NSImageView>(), view_rect);
                image_view.setWantsLayer(true);
                image_view.setImageScaling(NSImageScaling::ScaleAxesIndependently);
                window.setContentView(Some(&image_view));
                window.orderFrontRegardless();

                self.windows.push(ScreenWindow {
                    key,
                    window,
                    image_view,
                });
                self.windows.len() - 1
            };

            let pixmap = if let Some(pm) = rendered.get(&(px_w, px_h)) {
                pm
            } else {
                let mut screen_opts = opts;
                screen_opts.width = px_w;
                screen_opts.height = px_h;
                let mut pm = crate::frame::render_framed_pixmap(&src, screen_opts)?;
                if let Some(ov) = overlay {
                    crate::frame::draw_overlay(&mut pm, ov);
                }
                rendered.entry((px_w, px_h)).or_insert(pm)
            };

            let sw = &self.windows[idx];
            let logical_size = NSSize::new(frame.size.width, frame.size.height);
            autoreleasepool(|_| -> Result<()> {
                let rep = unsafe {
                    NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
                        NSBitmapImageRep::alloc(),
                        std::ptr::null_mut(),
                        px_w as isize,
                        px_h as isize,
                        8,
                        4,
                        true,
                        false,
                        NSDeviceRGBColorSpace,
                        (px_w * 4) as isize,
                        32,
                    )
                }
                .context("failed to allocate NSBitmapImageRep")?;

                let dst = rep.bitmapData();
                let bytes = pixmap.data();
                anyhow::ensure!(!dst.is_null(), "NSBitmapImageRep returned null bitmap buffer");
                unsafe {
                    std::ptr::copy_nonoverlapping(bytes.as_ptr(), dst, bytes.len());
                }

                let image = NSImage::initWithSize(NSImage::alloc(), logical_size);
                image.addRepresentation(&rep);
                sw.image_view.setImage(Some(&image));
                Ok(())
            })?;
        }

        // Remove windows for disconnected or resized displays.
        let mut i = 0;
        while i < self.windows.len() {
            if !active_keys.contains(&self.windows[i].key) {
                let stale = self.windows.remove(i);
                stale.window.close();
            } else {
                i += 1;
            }
        }
        Ok(())
    }
}

#[cfg(target_os = "macos")]
impl Drop for DesktopLayer {
    fn drop(&mut self) {
        self.close_all();
    }
}

#[cfg(target_os = "macos")]
pub fn set_wallpaper(path: &Path) -> Result<()> {
    use objc2_app_kit::{NSScreen, NSWorkspace};
    use objc2_foundation::{NSDictionary, NSString, NSURL};

    let abs = std::fs::canonicalize(path)?;
    let path_str = NSString::from_str(&abs.to_string_lossy());
    let url = NSURL::fileURLWithPath(&path_str);
    let ws = NSWorkspace::sharedWorkspace();
    let options = NSDictionary::new();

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
