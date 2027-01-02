use crate::frame::{render_framed_with_overlay, FrameOptions, FrameStyle, OverlayOptions};
use crate::store::Store;
use crate::wallpaper;
use anyhow::Result;
use serde_json::json;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tao::event::StartCause;
use tao::event_loop::{ControlFlow, EventLoop};
use tiny_skia::{Color, FillRule, LineJoin, Paint, PathBuilder, Pixmap, Rect, Stroke, Transform};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{Icon, TrayIconBuilder};

#[cfg(target_os = "macos")]
use tao::platform::macos::{ActivationPolicy, EventLoopExtMacOS};

fn make_frame_icon() -> Result<Icon> {
    let size = 32u32;
    let mut pm = Pixmap::new(size, size).expect("pixmap");
    let paint = |c: Color| {
        let mut p = Paint::default();
        p.set_color(c);
        p.anti_alias = true;
        p
    };

    // Tiny golden Simpson picture frame icon
    let outer = Rect::from_xywh(3.0, 6.0, 26.0, 20.0).unwrap();
    pm.fill_path(&PathBuilder::from_rect(outer), &paint(Color::from_rgba8(216, 154, 37, 255)), FillRule::Winding, Transform::identity(), None);
    let inner = Rect::from_xywh(7.0, 10.0, 18.0, 12.0).unwrap();
    pm.fill_path(&PathBuilder::from_rect(inner), &paint(Color::from_rgba8(249, 196, 202, 255)), FillRule::Winding, Transform::identity(), None);
    // Tiny blue hill/sea hint inside
    let sea = Rect::from_xywh(7.0, 17.0, 18.0, 5.0).unwrap();
    pm.fill_path(&PathBuilder::from_rect(sea), &paint(Color::from_rgba8(32, 138, 199, 255)), FillRule::Winding, Transform::identity(), None);
    // Crisp cartoon ink outline
    let st = Stroke { width: 2.0, line_join: LineJoin::Round, ..Stroke::default() };
    pm.stroke_path(&PathBuilder::from_rect(outer), &paint(Color::from_rgba8(25, 20, 24, 255)), &st, Transform::identity(), None);
    let inner_st = Stroke { width: 1.5, line_join: LineJoin::Round, ..Stroke::default() };
    pm.stroke_path(&PathBuilder::from_rect(inner), &paint(Color::from_rgba8(25, 20, 24, 255)), &inner_st, Transform::identity(), None);

    // Un-premultiply RGBA for Icon::from_rgba
    let mut rgba = pm.data().to_vec();
    for px in rgba.chunks_exact_mut(4) {
        let a = px[3];
        if a > 0 && a < 255 {
            px[0] = ((px[0] as u16 * 255) / a as u16).min(255) as u8;
            px[1] = ((px[1] as u16 * 255) / a as u16).min(255) as u8;
            px[2] = ((px[2] as u16 * 255) / a as u16).min(255) as u8;
        }
    }
    Ok(Icon::from_rgba(rgba, size, size)?)
}

fn sync_post(api_url: Option<&str>, path: &str, body: serde_json::Value) {
    let Some(base) = api_url else { return };
    let url = format!("{}{}", base.trim_end_matches('/'), path);
    if let Err(e) = ureq::post(&url).send_json(body) {
        eprintln!("[sync warning] failed POST {url}: {e}");
    }
}

fn cache_url_file(url: &str, filename: &str) -> Option<PathBuf> {
    let cache_dir = crate::store::default_output_path().parent()?.to_path_buf();
    let _ = std::fs::create_dir_all(&cache_dir);
    let path = cache_dir.join(filename);
    if path.exists() {
        return Some(path);
    }
    let resp = ureq::get(url).call().ok()?;
    let mut reader = resp.into_body().into_reader();
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(&mut reader, &mut bytes).ok()?;
    std::fs::write(&path, bytes).ok()?;
    Some(path)
}

fn fetch_active_override(api_url: Option<&str>, user: &str) -> (Option<PathBuf>, Option<OverlayOptions>) {
    let Some(base) = api_url else { return (None, None) };
    let base = base.trim_end_matches('/');
    let url = if user.is_empty() {
        format!("{base}/api/override")
    } else {
        format!("{base}/api/override?user={user}")
    };
    let Ok(resp) = ureq::get(&url).call() else { return (None, None) };
    let Ok(v) = resp.into_body().read_json::<serde_json::Value>() else { return (None, None) };
    let Some(ov) = v.get("override").filter(|x| !x.is_null()) else { return (None, None) };
    if !ov.get("active").and_then(|x| x.as_bool()).unwrap_or(false) {
        return (None, None);
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    if let Some(s) = ov.get("starts_at").and_then(|x| x.as_i64()) {
        if now < s { return (None, None); }
    }
    if let Some(e) = ov.get("ends_at").and_then(|x| x.as_i64()) {
        if now > e { return (None, None); }
    }

    let custom_photo = ov
        .get("custom_url")
        .and_then(|x| x.as_str())
        .and_then(|u| {
            let key = ov.get("custom_r2_key").and_then(|k| k.as_str()).unwrap_or("photo");
            let safe = key.replace('/', "_");
            cache_url_file(&format!("{base}{u}"), &format!("ov_{safe}"))
        });

    let png_path = ov
        .get("overlay_url")
        .and_then(|x| x.as_str())
        .and_then(|u| {
            let key = ov.get("overlay_r2_key").and_then(|k| k.as_str()).unwrap_or("png");
            let safe = key.replace('/', "_");
            cache_url_file(&format!("{base}{u}"), &format!("ov_{safe}"))
        });

    let text = ov.get("text").and_then(|x| x.as_str()).map(|s| s.to_string());
    let position = ov.get("position").and_then(|x| x.as_str()).unwrap_or("bottom-right").to_string();
    let size = ov.get("size").and_then(|x| x.as_str()).unwrap_or("medium").to_string();

    (custom_photo, Some(OverlayOptions { png_path, text, position, size }))
}

fn apply_id_disk(
    store: &Store,
    library: &PathBuf,
    id: &str,
    opts: FrameOptions,
    api_url: Option<&str>,
    user: &str,
) -> Result<()> {
    let w = match store.get(id)? {
        Some(w) => w,
        None => return Ok(()),
    };
    let (custom_photo, ov) = fetch_active_override(api_url, user);
    let src = custom_photo.unwrap_or_else(|| library.join(&w.rel_file));
    let cache_dir = crate::store::default_output_path().parent().unwrap().to_path_buf();
    std::fs::create_dir_all(&cache_dir)?;

    let seq = store
        .get_meta("render_seq")?
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0)
        + 1;
    let out = cache_dir.join(format!("wall_{seq}_{}.jpg", w.id));

    render_framed_with_overlay(&src, &out, opts, ov.as_ref())?;
    wallpaper::set_wallpaper(&out)?;
    store.mark_shown(&w.id)?;
    store.set_meta("render_seq", &seq.to_string())?;

    if let Ok(rd) = std::fs::read_dir(&cache_dir) {
        let prev_name = format!("wall_{}_", seq.saturating_sub(1));
        for e in rd.filter_map(Result::ok) {
            let name = e.file_name().to_string_lossy().into_owned();
            if (name.starts_with("wall_") || name.starts_with("slot_"))
                && e.path() != out
                && !name.starts_with(&prev_name)
            {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn apply_id(
    store: &Store,
    library: &PathBuf,
    id: &str,
    opts: FrameOptions,
    layer: &mut wallpaper::DesktopLayer,
    api_url: Option<&str>,
    user: &str,
) -> Result<()> {
    let w = match store.get(id)? {
        Some(w) => w,
        None => return Ok(()),
    };
    let (custom_photo, ov) = fetch_active_override(api_url, user);
    let src = custom_photo.unwrap_or_else(|| library.join(&w.rel_file));
    layer.apply_artwork(&src, opts, ov.as_ref())?;
    store.mark_shown(&w.id)?;
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn apply_id(
    store: &Store,
    library: &PathBuf,
    id: &str,
    opts: FrameOptions,
    _layer: &mut (),
    api_url: Option<&str>,
    user: &str,
) -> Result<()> {
    apply_id_disk(store, library, id, opts, api_url, user)
}

fn confirm_fast_interval(secs: u64) -> bool {
    if secs == 0 || secs >= 30 {
        return true;
    }
    #[cfg(target_os = "macos")]
    {
        let script = format!(
            "button returned of (display dialog \"Cambiar de fondo cada {secs} segundos consume más CPU y batería en macOS.\\n\\nPara un consumo imperceptible se recomienda 60 segundos o más. ¿Querés usarlo igual?\" buttons {{\"Cancelar\", \"Usar igual\"}} default button \"Cancelar\" with icon caution with title \"Simpsons Wallpapers\")"
        );
        let out = std::process::Command::new("osascript").arg("-e").arg(script).output();
        return out
            .map(|o| o.status.success() && String::from_utf8_lossy(&o.stdout).trim() == "Usar igual")
            .unwrap_or(false);
    }
    #[cfg(target_os = "windows")]
    {
        let ps = format!(
            "Add-Type -AssemblyName System.Windows.Forms; $r = [System.Windows.Forms.MessageBox]::Show('Cambiar cada {secs}s consume mas CPU/bateria. Para consumo imperceptible se recomienda >= 60s. Usar igual?','Simpsons Wallpapers','YesNo','Warning'); if ($r -eq 'Yes') {{ 'YES' }}"
        );
        let out = std::process::Command::new("powershell").args(["-NoProfile", "-Command", &ps]).output();
        return out
            .map(|o| o.status.success() && String::from_utf8_lossy(&o.stdout).trim() == "YES")
            .unwrap_or(false);
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        true
    }
}

fn fmt_interval(secs: u64) -> String {
    if secs == 0 {
        "Manual".into()
    } else if secs < 60 {
        format!("{secs}s")
    } else if secs % 3600 == 0 {
        format!("{}h", secs / 3600)
    } else if secs % 60 == 0 {
        format!("{}m", secs / 60)
    } else {
        format!("{secs}s")
    }
}

fn prompt_custom_seconds(current: u64) -> Option<u64> {
    let default = current.max(5);
    #[cfg(target_os = "macos")]
    {
        let script = format!(
            "text returned of (display dialog \"Intervalo en segundos (mínimo 5, o 0 para pausar):\" default answer \"{default}\" with title \"Simpsons Wallpapers\")"
        );
        let out = std::process::Command::new("osascript")
            .arg("-e")
            .arg(script)
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let val = s.parse::<u64>().ok()?;
        return Some(if val == 0 { 0 } else { val.max(5) });
    }
    #[cfg(target_os = "windows")]
    {
        let ps = format!(
            "Add-Type -AssemblyName Microsoft.VisualBasic; [Microsoft.VisualBasic.Interaction]::InputBox('Intervalo en segundos (minimo 5, 0 para pausar):','Simpsons Wallpapers','{default}')"
        );
        let out = std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", &ps])
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let val = s.parse::<u64>().ok()?;
        return Some(if val == 0 { 0 } else { val.max(5) });
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = default;
        None
    }
}

fn prompt_user_name(current: &str) -> Option<String> {
    let escaped = current.replace('"', "").replace('\'', "");
    #[cfg(target_os = "macos")]
    {
        let script = format!(
            "text returned of (display dialog \"Tu nombre (separa tus votos y vetos en la nube):\" default answer \"{escaped}\" with title \"Simpsons Wallpapers\")"
        );
        let out = std::process::Command::new("osascript")
            .arg("-e")
            .arg(script)
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let s = String::from_utf8_lossy(&out.stdout).trim().chars().take(40).collect::<String>();
        return Some(s);
    }
    #[cfg(target_os = "windows")]
    {
        let ps = format!(
            "Add-Type -AssemblyName Microsoft.VisualBasic; [Microsoft.VisualBasic.Interaction]::InputBox('Tu nombre (separa tus votos y vetos en la nube):','Simpsons Wallpapers','{escaped}')"
        );
        let out = std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", &ps])
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let s = String::from_utf8_lossy(&out.stdout).trim().chars().take(40).collect::<String>();
        return Some(s);
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = escaped;
        None
    }
}

fn user_menu_label(user: &str) -> String {
    if user.is_empty() {
        "Perfil: Sin nombre (definir)...".into()
    } else {
        format!("Perfil: {user} (cambiar)...")
    }
}

fn status_text(store: &Store, interval_secs: u64, user: &str) -> String {
    let stats = store.stats().ok();
    let cur = store.current_id().ok().flatten().and_then(|id| store.get(&id).ok().flatten());
    let iv = fmt_interval(interval_secs);
    let prefix = if user.is_empty() { String::new() } else { format!("{user} · ") };
    match (cur, stats) {
        (Some(w), Some(s)) => {
            let sc = w.score.map(|x| format!("{x}★")).unwrap_or_else(|| "Sin votar".into());
            format!("{prefix}{} · {} · {}/{} ({} vet.)", sc, iv, s.rated, s.total, s.banned)
        }
        (_, Some(s)) => format!("{prefix}{} · {} fondos · {} vet.", iv, s.total, s.banned),
        _ => format!("{prefix}Simpsons Wallpapers ({iv})"),
    }
}

pub fn run_tray(
    store: Store,
    library: PathBuf,
    mut opts: FrameOptions,
    api_url: Option<String>,
    initial_secs: u64,
) -> Result<()> {
    #[allow(unused_mut)]
    let mut event_loop = EventLoop::new();
    #[cfg(target_os = "macos")]
    event_loop.set_activation_policy(ActivationPolicy::Accessory);

    let saved_secs = store
        .get_meta("interval_secs")
        .ok()
        .flatten()
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(initial_secs);
    let mut interval_secs = if saved_secs == 0 { 0 } else { saved_secs.max(5) };

    if let Ok(Some(st)) = store.get_meta("frame_style") {
        if let Ok(parsed) = FrameStyle::parse(&st) {
            opts.style = parsed;
        }
    }

    let mut user_name = store
        .get_meta("user_name")
        .ok()
        .flatten()
        .unwrap_or_default();

    let menu = Menu::new();
    let mi_status = MenuItem::with_id("status", status_text(&store, interval_secs, &user_name), false, None);
    let mi_profile = MenuItem::with_id("profile", user_menu_label(&user_name), true, None);
    let mi_next = MenuItem::with_id("next", "Siguiente fondo →", true, None);
    let mi_ban = MenuItem::with_id("ban", "No volver a mostrar (vetar)", true, None);

    let rate_sub = Submenu::new("Calificar actual", true);
    let mi_r: Vec<CheckMenuItem> = (1..=5)
        .map(|n| {
            let stars = "★".repeat(n as usize);
            CheckMenuItem::with_id(format!("rate_{n}"), format!("{n}  {stars}"), true, false, None)
        })
        .collect();
    for item in &mi_r {
        rate_sub.append(item)?;
    }

    let style_sub = Submenu::new("Estilo de marco", true);
    let mi_classic = CheckMenuItem::with_id("style_classic", "Sala clásica (con sofá)", true, opts.style == FrameStyle::Classic, None);
    let mi_minimal = CheckMenuItem::with_id("style_minimal", "Solo pared rosa", true, opts.style == FrameStyle::Minimal, None);
    let mi_dark = CheckMenuItem::with_id("style_dark", "Galería oscura", true, opts.style == FrameStyle::Dark, None);
    let mi_none = CheckMenuItem::with_id("style_none", "Sin marco", true, opts.style == FrameStyle::None, None);
    style_sub.append_items(&[&mi_classic, &mi_minimal, &mi_dark, &mi_none])?;

    let rot_sub = Submenu::new("Rotación automática", true);
    let intervals: &[(u64, &str)] = &[
        (5, "Cada 5 seg"),
        (15, "Cada 15 seg"),
        (30, "Cada 30 seg"),
        (60, "Cada 1 min"),
        (300, "Cada 5 min"),
        (900, "Cada 15 min"),
        (1800, "Cada 30 min"),
        (3600, "Cada 1 hora"),
        (14400, "Cada 4 horas"),
        (0, "Manual (pausada)"),
    ];
    let mi_rot: Vec<CheckMenuItem> = intervals
        .iter()
        .map(|(secs, lbl)| CheckMenuItem::with_id(format!("rot_{secs}"), *lbl, true, *secs == interval_secs, None))
        .collect();
    for item in &mi_rot {
        rot_sub.append(item)?;
    }
    rot_sub.append(&PredefinedMenuItem::separator())?;
    let mi_rot_custom = MenuItem::with_id("rot_custom", "Personalizado (mín. 5 seg)...", true, None);
    rot_sub.append(&mi_rot_custom)?;

    let mi_open_lib = MenuItem::with_id("open_lib", "Abrir carpeta de fondos", true, None);
    #[cfg(target_os = "macos")]
    let mi_lockscreen = MenuItem::with_id("lockscreen", "Fijar actual en pantalla de bloqueo", true, None);
    let mi_quit = MenuItem::with_id("quit", "Salir", true, None);

    menu.append(&mi_status)?;
    menu.append(&mi_profile)?;
    menu.append(&PredefinedMenuItem::separator())?;
    menu.append(&mi_next)?;
    menu.append(&rate_sub)?;
    menu.append(&mi_ban)?;
    menu.append(&PredefinedMenuItem::separator())?;
    menu.append(&style_sub)?;
    menu.append(&rot_sub)?;
    menu.append(&mi_open_lib)?;
    #[cfg(target_os = "macos")]
    menu.append(&mi_lockscreen)?;
    menu.append(&PredefinedMenuItem::separator())?;
    menu.append(&mi_quit)?;

    let icon = make_frame_icon()?;
    let tray = TrayIconBuilder::new()
        .with_tooltip("Simpsons Wallpapers")
        .with_menu(Box::new(menu))
        .with_icon(icon)
        .build()?;

    let refresh_checks = move |store: &Store, opts: &FrameOptions, iv_secs: u64, user: &str| {
        mi_status.set_text(status_text(store, iv_secs, user));
        mi_profile.set_text(user_menu_label(user));
        let cur_score = store
            .current_id()
            .ok()
            .flatten()
            .and_then(|id| store.get(&id).ok().flatten())
            .and_then(|w| w.score);
        for (idx, item) in mi_r.iter().enumerate() {
            item.set_checked(cur_score == Some((idx + 1) as i64));
        }
        mi_classic.set_checked(opts.style == FrameStyle::Classic);
        mi_minimal.set_checked(opts.style == FrameStyle::Minimal);
        mi_dark.set_checked(opts.style == FrameStyle::Dark);
        mi_none.set_checked(opts.style == FrameStyle::None);
        for ((secs, _), item) in intervals.iter().zip(mi_rot.iter()) {
            item.set_checked(*secs == iv_secs);
        }
    };

    #[cfg(target_os = "macos")]
    let mut desktop_layer = wallpaper::DesktopLayer::new();
    #[cfg(not(target_os = "macos"))]
    let mut desktop_layer = ();

    let initial_id = store
        .current_id()
        .ok()
        .flatten()
        .or_else(|| store.pick_next(30, None).ok().map(|w| w.id));
    if let Some(id) = initial_id {
        if let Err(e) = apply_id(&store, &library, &id, opts, &mut desktop_layer, api_url.as_deref(), &user_name) {
            eprintln!("[error] failed to apply initial wallpaper {id}: {e}");
        }
    }

    let mut next_tick = if interval_secs > 0 {
        Some(Instant::now() + Duration::from_secs(interval_secs))
    } else {
        None
    };

    refresh_checks(&store, &opts, interval_secs, &user_name);
    let menu_rx = MenuEvent::receiver();

    event_loop.run(move |event, _, control_flow| {
        let _keep_tray = &tray;
        let now = Instant::now();

        if let Some(target) = next_tick {
            if now >= target {
                match store.pick_next(30, None) {
                    Ok(next) => {
                        if let Err(e) = apply_id(&store, &library, &next.id, opts, &mut desktop_layer, api_url.as_deref(), &user_name) {
                            eprintln!("[error] failed to apply {}: {e}", next.id);
                        }
                    }
                    Err(e) => eprintln!("[error] failed to pick next wallpaper: {e}"),
                }
                next_tick = Some(Instant::now() + Duration::from_secs(interval_secs));
                refresh_checks(&store, &opts, interval_secs, &user_name);
            }
        }

        while let Ok(ev) = menu_rx.try_recv() {
            let id = ev.id.0.as_str();
            match id {
                "profile" => {
                    if let Some(name) = prompt_user_name(&user_name) {
                        user_name = name.trim().to_string();
                        let _ = store.set_meta("user_name", &user_name);
                        refresh_checks(&store, &opts, interval_secs, &user_name);
                    }
                }
                "next" => {
                    match store.pick_next(30, None) {
                        Ok(next) => {
                            if let Err(e) = apply_id(&store, &library, &next.id, opts, &mut desktop_layer, api_url.as_deref(), &user_name) {
                                eprintln!("[error] failed to apply {}: {e}", next.id);
                            }
                        }
                        Err(e) => eprintln!("[error] failed to pick next wallpaper: {e}"),
                    }
                    if interval_secs > 0 {
                        next_tick = Some(Instant::now() + Duration::from_secs(interval_secs));
                    }
                    refresh_checks(&store, &opts, interval_secs, &user_name);
                }
                "ban" => {
                    if let Ok(Some(cur)) = store.current_id() {
                        if let Err(e) = store.set_banned(&cur, true) {
                            eprintln!("[error] failed to ban {cur}: {e}");
                        }
                        let mut body = json!({ "id": cur, "banned": true });
                        if !user_name.is_empty() {
                            body["user"] = json!(user_name);
                        }
                        sync_post(api_url.as_deref(), "/api/ban", body);
                        match store.pick_next(30, None) {
                            Ok(next) => {
                                if let Err(e) = apply_id(&store, &library, &next.id, opts, &mut desktop_layer, api_url.as_deref(), &user_name) {
                                    eprintln!("[error] failed to apply {}: {e}", next.id);
                                }
                            }
                            Err(e) => eprintln!("[error] failed to pick next wallpaper: {e}"),
                        }
                        if interval_secs > 0 {
                            next_tick = Some(Instant::now() + Duration::from_secs(interval_secs));
                        }
                        refresh_checks(&store, &opts, interval_secs, &user_name);
                    }
                }
                "lockscreen" => {
                    if let Ok(Some(cur)) = store.current_id() {
                        if let Err(e) = apply_id_disk(&store, &library, &cur, opts, api_url.as_deref(), &user_name) {
                            eprintln!("[error] failed to set lock screen wallpaper {cur}: {e}");
                        }
                    }
                }
                "open_lib" => {
                    #[cfg(target_os = "macos")]
                    let _ = std::process::Command::new("open").arg(&library).spawn();
                    #[cfg(target_os = "windows")]
                    let _ = std::process::Command::new("explorer").arg(&library).spawn();
                }
                "quit" => {
                    #[cfg(target_os = "macos")]
                    desktop_layer.close_all();
                    *control_flow = ControlFlow::Exit;
                    return;
                }
                "rot_custom" => {
                    if let Some(secs) = prompt_custom_seconds(interval_secs) {
                        if confirm_fast_interval(secs) {
                            interval_secs = secs;
                            let _ = store.set_meta("interval_secs", &secs.to_string());
                            next_tick = if secs > 0 {
                                Some(Instant::now() + Duration::from_secs(secs))
                            } else {
                                None
                            };
                            refresh_checks(&store, &opts, interval_secs, &user_name);
                        }
                    }
                }
                s if s.starts_with("rate_") => {
                    if let Ok(score) = s[5..].parse::<i64>() {
                        if let Ok(Some(cur)) = store.current_id() {
                            let _ = store.set_score(&cur, Some(score));
                            let mut body = json!({ "id": cur, "score": score });
                            if !user_name.is_empty() {
                                body["user"] = json!(user_name);
                            }
                            sync_post(api_url.as_deref(), "/api/rate", body);
                            refresh_checks(&store, &opts, interval_secs, &user_name);
                        }
                    }
                }
                s if s.starts_with("style_") => {
                    let st_name = &s[6..];
                    if let Ok(st) = FrameStyle::parse(st_name) {
                        opts.style = st;
                        let _ = store.set_meta("frame_style", st_name);
                        if let Ok(Some(cur)) = store.current_id() {
                            if let Err(e) = apply_id(&store, &library, &cur, opts, &mut desktop_layer, api_url.as_deref(), &user_name) {
                                eprintln!("[error] failed to restyle {cur}: {e}");
                            }
                        }
                        refresh_checks(&store, &opts, interval_secs, &user_name);
                    }
                }
                s if s.starts_with("rot_") => {
                    if let Ok(raw) = s[4..].parse::<u64>() {
                        let secs = if raw == 0 { 0 } else { raw.max(5) };
                        if confirm_fast_interval(secs) {
                            interval_secs = secs;
                            let _ = store.set_meta("interval_secs", &secs.to_string());
                            next_tick = if secs > 0 {
                                Some(Instant::now() + Duration::from_secs(secs))
                            } else {
                                None
                            };
                            refresh_checks(&store, &opts, interval_secs, &user_name);
                        }
                    }
                }
                _ => {}
            }
        }

        let wake = match next_tick {
            Some(t) => t.min(Instant::now() + Duration::from_millis(250)),
            None => Instant::now() + Duration::from_millis(250),
        };
        if matches!(event, tao::event::Event::NewEvents(StartCause::Init)) {
            *control_flow = ControlFlow::WaitUntil(wake);
        } else {
            *control_flow = ControlFlow::WaitUntil(wake);
        }
    });
}
