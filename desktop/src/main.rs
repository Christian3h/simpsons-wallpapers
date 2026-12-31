mod frame;
mod store;
mod tray;
mod wallpaper;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use frame::{render_framed, FrameOptions, FrameStyle};
use serde_json::json;
use std::path::PathBuf;
use std::time::Duration;
use store::{default_db_path, default_library_dir, default_output_path, Store};

#[derive(Parser)]
#[command(name = "simpsons-wall", about = "Framed @scenic_simpsons wallpaper manager (local + Cloudflare D1/R2)")]
struct Cli {
    #[arg(long, default_value_os_t = default_library_dir())]
    library: PathBuf,
    #[arg(long, default_value_os_t = default_db_path())]
    db: PathBuf,
    #[arg(long, default_value = "classic", help = "classic | minimal | dark | none")]
    style: String,
    #[arg(long, help = "Target screen resolution WxH (auto-detected if omitted)")]
    size: Option<String>,
    #[arg(long, default_value_t = 73.0, help = "Frame zoom percentage (45..90)")]
    scale: f32,
    #[arg(long, default_value_t = -1.1, help = "Frame tilt in degrees (e.g. 0, -1.1, 1.5)")]
    tilt: f32,
    #[arg(long, help = "Optional Cloudflare Worker API URL for syncing ratings/bans")]
    api_url: Option<String>,
    #[arg(long, help = "Optional profile name for per-user ratings/bans (e.g. Christian)")]
    user: Option<String>,
    #[command(subcommand)]
    cmd: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Launch native menu bar / system tray app (default)
    Tray {
        /// Rotation interval in seconds (min 5, or 0 for manual)
        #[arg(long)]
        seconds: Option<u64>,
        /// Rotation interval in minutes (ignored if --seconds is set)
        #[arg(long, default_value_t = 30)]
        minutes: u64,
    },
    /// Pick next weighted non-banned wallpaper, render the frame, and set desktop background
    Next {
        #[arg(long, default_value_t = 30)]
        exclude_recent: usize,
        #[arg(long)]
        category: Option<String>,
    },
    /// Render & apply a specific wallpaper ID
    Set { id: String },
    /// Render a wallpaper to a PNG file without changing the OS desktop
    Preview {
        id: String,
        #[arg(long)]
        out: PathBuf,
    },
    /// Rate the current wallpaper (1..5 stars)
    Rate { score: i64 },
    /// Ban the current wallpaper so it never appears again, and immediately switch to next
    Ban,
    /// Unban a previously banned wallpaper by ID
    Unban { id: String },
    /// Show stats and currently active wallpaper
    Status,
    /// Run background rotation loop
    Run {
        /// Rotation interval in seconds (min 5)
        #[arg(long)]
        seconds: Option<u64>,
        #[arg(long, default_value_t = 30)]
        minutes: u64,
    },
}

fn parse_size(s: &str) -> Result<(u32, u32)> {
    let (w, h) = s
        .split_once('x')
        .or_else(|| s.split_once('X'))
        .context("size must be WxH (e.g. 2560x1664)")?;
    Ok((w.trim().parse()?, h.trim().parse()?))
}

fn sync_post(api_url: Option<&str>, path: &str, body: serde_json::Value) {
    let Some(base) = api_url else { return };
    let url = format!("{}{}", base.trim_end_matches('/'), path);
    if let Err(e) = ureq::post(&url).send_json(body) {
        eprintln!("[sync warning] failed POST {url}: {e}");
    }
}

fn apply_wallpaper(
    store: &Store,
    library: &PathBuf,
    id: &str,
    opts: FrameOptions,
) -> Result<PathBuf> {
    let w = store
        .get(id)?
        .with_context(|| format!("wallpaper '{id}' not found in DB"))?;
    let src = library.join(&w.rel_file);
    let cache_dir = default_output_path().parent().unwrap().to_path_buf();
    std::fs::create_dir_all(&cache_dir)?;

    // Use a fresh filename per render so macOS never shows a stale cached bitmap, cleaning older files
    let seq = store
        .get_meta("render_seq")?
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0)
        + 1;
    let out = cache_dir.join(format!("wall_{seq}_{}.jpg", w.id));

    render_framed(&src, &out, opts)?;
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

    println!(
        "Applied {} ({}×{}, score: {}, shown: {}x) -> {}",
        w.id,
        w.enh_w,
        w.enh_h,
        w.score.map(|s| format!("{s}★")).unwrap_or_else(|| "unrated".into()),
        w.shown_count + 1,
        out.display()
    );
    Ok(out)
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let (width, height) = match cli.size.as_deref() {
        Some(s) => parse_size(s)?,
        None => wallpaper::primary_screen_size().unwrap_or((2560, 1664)),
    };
    let style = FrameStyle::parse(&cli.style)?;
    let opts = FrameOptions {
        width,
        height,
        style,
        scale_pct: cli.scale,
        tilt_deg: cli.tilt,
    };

    let mut store = Store::open(&cli.db)?;
    let manifest = cli.library.join("manifest.json");
    if manifest.exists() {
        let added = store.seed_from_manifest(&manifest)?;
        if added > 0 {
            println!("Seeded {added} wallpapers from manifest.json");
        }
    }

    if let Some(ref name) = cli.user {
        let cleaned = name.trim();
        if !cleaned.is_empty() {
            let _ = store.set_meta("user_name", cleaned);
        }
    }
    let active_user = cli
        .user
        .clone()
        .or_else(|| store.get_meta("user_name").ok().flatten())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    match cli.cmd.unwrap_or(Command::Tray { seconds: None, minutes: 30 }) {
        Command::Tray { seconds, minutes } => {
            let secs = match seconds {
                Some(0) => 0,
                Some(s) => s.max(5),
                None => (minutes * 60).max(5),
            };
            tray::run_tray(store, cli.library, opts, cli.api_url, secs)?;
        }
        Command::Next { exclude_recent, category } => {
            let next = store.pick_next(exclude_recent, category.as_deref())?;
            apply_wallpaper(&store, &cli.library, &next.id, opts)?;
        }
        Command::Set { id } => {
            apply_wallpaper(&store, &cli.library, &id, opts)?;
        }
        Command::Preview { id, out } => {
            let w = store.get(&id)?.with_context(|| format!("wallpaper '{id}' not found"))?;
            let src = cli.library.join(&w.rel_file);
            render_framed(&src, &out, opts)?;
            println!("Rendered preview {} -> {}", w.id, out.display());
        }
        Command::Rate { score } => {
            let cur = store.current_id()?.context("no current wallpaper set yet")?;
            store.set_score(&cur, Some(score))?;
            let mut body = json!({ "id": cur, "score": score });
            if let Some(ref u) = active_user {
                body["user"] = json!(u);
            }
            sync_post(cli.api_url.as_deref(), "/api/rate", body);
            println!("Rated {cur} -> {score}★");
        }
        Command::Ban => {
            let cur = store.current_id()?.context("no current wallpaper set yet")?;
            store.set_banned(&cur, true)?;
            let mut body = json!({ "id": cur, "banned": true });
            if let Some(ref u) = active_user {
                body["user"] = json!(u);
            }
            sync_post(cli.api_url.as_deref(), "/api/ban", body);
            println!("Banned {cur}. Switching to next...");
            let next = store.pick_next(30, None)?;
            apply_wallpaper(&store, &cli.library, &next.id, opts)?;
        }
        Command::Unban { id } => {
            store.set_banned(&id, false)?;
            let mut body = json!({ "id": id, "banned": false });
            if let Some(ref u) = active_user {
                body["user"] = json!(u);
            }
            sync_post(cli.api_url.as_deref(), "/api/ban", body);
            println!("Unbanned {id}");
        }
        Command::Status => {
            let s = store.stats()?;
            println!("Total: {} | Rated: {} | Unrated: {} | Banned: {} | Avg: {}",
                s.total, s.rated, s.unrated, s.banned,
                s.avg_score.map(|a| format!("{a:.2}★")).unwrap_or_else(|| "—".into())
            );
            if let Some(cur) = store.current_id()? {
                if let Some(w) = store.get(&cur)? {
                    println!("Current: {} ({}×{}, {}, score: {}, banned: {}, shown: {}x)",
                        w.id, w.enh_w, w.enh_h, w.category,
                        w.score.map(|x| format!("{x}★")).unwrap_or_else(|| "unrated".into()),
                        w.banned, w.shown_count
                    );
                }
            }
        }
        Command::Run { seconds, minutes } => {
            let secs = seconds.unwrap_or(minutes * 60).max(5);
            if secs < 30 {
                eprintln!("[warning] Intervalo de {secs}s consume más CPU/batería; para consumo imperceptible se recomienda >= 60s.");
            }
            println!("Starting rotation every {secs}s (Ctrl+C to stop)...");
            loop {
                let next = store.pick_next(30, None)?;
                if let Err(e) = apply_wallpaper(&store, &cli.library, &next.id, opts) {
                    eprintln!("[error] {e}");
                }
                std::thread::sleep(Duration::from_secs(secs));
            }
        }
    }
    Ok(())
}
