<div align="center">

# Simpsons Wallpapers

**A lightweight, cross-platform framed wallpaper manager for macOS, Windows, and Android — synced with Cloudflare Workers, D1, and R2.**

<img src="docs/frame-preview.svg" alt="Parametric living-room frame preview" width="760" />

![Rust](https://img.shields.io/badge/Desktop-Rust%20%2B%20tiny--skia-orange)
![Android](https://img.shields.io/badge/Android-Kotlin%20Live%20Wallpaper-3DDC84)
![Cloudflare](https://img.shields.io/badge/Backend-Workers%20%2B%20D1%20%2B%20R2-F38020)
![License](https://img.shields.io/badge/License-MIT-blue)

</div>

---

## Why This Exists

Classic hand-painted 4:3 backgrounds look amazing as wallpapers, but they rarely match modern `16:10` / `16:9` monitors or phone screens. Instead of cropping or distorting them, **Simpsons Wallpapers** dynamically composes each image inside a **parametric, true-scale vector wooden wall frame** (complete with crown molding, hanging nail & wire, subtle drop shadow, and an arched sofa backrest peeking along the bottom edge).

You can rate wallpapers `1–5★`, permanently hide ones you dislike (`banned = 1`), and rotate favorites more often across every device — all inside Cloudflare's free tier.

---

## Architecture

```mermaid
flowchart LR
    subgraph Cloud["Cloudflare (Free Tier)"]
        W["Worker API + Static Curator UI"]
        D1[("D1 SQL\nscores, bans, history")]
        R2[("R2 Storage\nWebP assets")]
        W --> D1
        W --> R2
    end

    MAC["macOS Menu Bar App\n(Rust + tiny-skia)"] -->|POST /api/rate, /api/ban| W
    WIN["Windows System Tray App\n(Rust + tiny-skia)"] -->|POST /api/rate, /api/ban| W
    AND["Android Live Wallpaper\n+ Widget + QS Tile"] <-->|GET /api/next, /api/img/:id| W
    WEB["Tablet / Web Browser"] <-->|Curator UI| W
```

---

## Features

- **Desktop App (`desktop/`, Rust)**
  - Native **macOS menu bar** and **Windows system tray** app (no Dock icon / no bloated 3D shaders).
  - Pure-vector **`tiny-skia`** renderer supporting **4 styles**: `classic` (sofa backrest at exact `2.36×` frame width / `1.35×` tuft span), `minimal` (pink wall only), `dark` (charcoal gallery), and `none`.
  - **Custom rotation interval** down to **5 seconds** (`0` to pause), persisted in local SQLite alongside your chosen frame style.
  - **Weighted random selection** (`1★=1`, `2★=2`, `unrated=3`, `3★=4`, `4★=6`, `5★=10`) with anti-repeat window.
  - Offline-first local SQLite state (`~/.config/simpsons-wall/state.sqlite3`) + optional sync to your Cloudflare Worker (`--api-url`).

- **Android App (`android/`, Kotlin)**
  - Custom **adaptive launcher icon** (pink living-room wall + tilted golden Simpson picture frame + sailboat).
  - Polished dark UI with live Cloudflare D1 stats and **resource warning dialog** for intervals `< 30s`.
  - **Tinder-style Swipe Mode (`SwipeActivity`)**: prefetched card deck with drag-and-rotate gestures (`right = 5★`, `left = ban`, `up = 3★`), undo stack, `Frame ON/OFF` preview toggle, and 1-tap *Set as Wallpaper*.
  - Native **`WallpaperService` (Live Wallpaper)** that draws the exact parametric frame on GPU/Canvas without rewriting large PNG files (measured `0.0%` idle CPU overnight!).
  - **Home Screen Widget** with 1-tap `1★`, `3★`, `5★`, `Vetar`, and `Sig. →`.
  - **Quick Settings Tile** for skipping wallpapers from inside any app.

- **Cloudflare Backend (`api/`, TypeScript)**
  - **D1 SQL database** for metadata, scores, bans, and play counts.
  - **R2 bucket** for lightweight WebP storage with immutable edge caching.
  - **Workers Static Assets** serving a responsive web curator UI (`public/index.html`) for phones and tablets.
  - Optional Bearer token auth via `API_TOKEN` Wrangler secret (constant-time comparison).

---

## Quick Start

### 1. Deploy your own Cloudflare Backend

> **Important:** No copyrighted images are included in this repository. Bring your own legally obtained image folder and generate `manifest.json` before seeding.

```bash
cd api
npm install
npx wrangler d1 create simpsons-wallpapers-db
npx wrangler r2 bucket create simpsons-wallpapers-images
```

Update `database_id` in `api/wrangler.jsonc` (or copy to a local `wrangler.local.jsonc`), then run:

```bash
# Optional: protect write/query endpoints with a secret token
npx wrangler secret put API_TOKEN

# Migrate schema, seed from your manifest.json, upload WebPs, and deploy
python3 scripts/generate_seed.py
npx wrangler d1 migrations apply simpsons-wallpapers-db --remote
npx wrangler d1 execute simpsons-wallpapers-db --remote --file=./seed.sql
python3 scripts/upload_r2.py
npx wrangler deploy
```

### 2. Run the Desktop App (macOS & Windows)

```bash
cd desktop
cargo build --release

# Launch the menu bar / system tray app (default interval: 30 min)
./target/release/simpsons-wall --api-url "https://YOUR-WORKER.workers.dev" tray --seconds 30

# Or use CLI commands directly
./target/release/simpsons-wall next
./target/release/simpsons-wall rate 5
./target/release/simpsons-wall ban
./target/release/simpsons-wall status
```

### 3. Build the Android APK

Requires **JDK 17** and **Android SDK 35** (`local.properties` pointing to your SDK directory):

```bash
cd android
gradle assembleDebug
# Output: app/build/outputs/apk/debug/app-debug.apk
```

After installing on your Android phone or tablet, open **Simpsons Wallpapers**, paste your Worker URL, set your preferred rotation interval (minimum 5s), and activate the **Simpsons Sala** Live Wallpaper.

---

## Prebuilt Releases

GitHub Actions automatically builds artifacts for **macOS (`arm64`)**, **Windows (`x86_64 .exe`)**, and **Android (`.apk`)** on tagged releases (`v*`). Check the **Releases** tab to download them.

---

## Disclaimer

This is an independent open-source software tool. It does **not** include, distribute, or host any copyrighted images or trademarks. All referenced cartoon imagery belongs to its respective copyright holders.

## License

[MIT](LICENSE)
