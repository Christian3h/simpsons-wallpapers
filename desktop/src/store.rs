use anyhow::{Context, Result};
use rand::Rng;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone)]
pub struct Wallpaper {
    pub id: String,
    pub rel_file: String,
    pub category: String,
    pub enh_w: i64,
    pub enh_h: i64,
    pub score: Option<i64>,
    pub banned: bool,
    pub shown_count: i64,
}

#[derive(Debug, Clone)]
pub struct Stats {
    pub total: i64,
    pub rated: i64,
    pub unrated: i64,
    pub banned: i64,
    pub avg_score: Option<f64>,
}

#[derive(Deserialize)]
struct Manifest {
    items: Vec<ManifestItem>,
}

#[derive(Deserialize)]
struct ManifestItem {
    id: String,
    enhanced_file: Option<String>,
    category: String,
    orig_w: i64,
    orig_h: i64,
    enh_w: i64,
    enh_h: i64,
    aspect: f64,
}

pub struct Store {
    conn: Connection,
}

fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

fn weight_for(score: Option<i64>) -> u32 {
    match score {
        Some(1) => 1,
        Some(2) => 2,
        None => 3,
        Some(3) => 4,
        Some(4) => 6,
        Some(5) => 10,
        _ => 3,
    }
}

impl Store {
    pub fn open(db_path: &Path) -> Result<Self> {
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(db_path)
            .with_context(|| format!("failed to open sqlite db {}", db_path.display()))?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS wallpapers (
                id TEXT PRIMARY KEY,
                rel_file TEXT NOT NULL,
                category TEXT NOT NULL,
                orig_w INTEGER NOT NULL,
                orig_h INTEGER NOT NULL,
                enh_w INTEGER NOT NULL,
                enh_h INTEGER NOT NULL,
                aspect REAL NOT NULL,
                score INTEGER,
                banned INTEGER NOT NULL DEFAULT 0,
                last_shown_at INTEGER,
                shown_count INTEGER NOT NULL DEFAULT 0,
                updated_at INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE IF NOT EXISTS meta (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );",
        )?;
        Ok(Self { conn })
    }

    pub fn seed_from_manifest(&mut self, manifest_path: &Path) -> Result<usize> {
        let raw = std::fs::read_to_string(manifest_path)
            .with_context(|| format!("failed to read {}", manifest_path.display()))?;
        let manifest: Manifest = serde_json::from_str(&raw)?;
        let tx = self.conn.transaction()?;
        let mut inserted = 0usize;
        for item in manifest.items {
            if item.category == "vertical_excluded" {
                continue;
            }
            let Some(rel) = item.enhanced_file else {
                continue;
            };
            let changed = tx.execute(
                "INSERT OR IGNORE INTO wallpapers
                 (id, rel_file, category, orig_w, orig_h, enh_w, enh_h, aspect)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![item.id, rel, item.category, item.orig_w, item.orig_h, item.enh_w, item.enh_h, item.aspect],
            )?;
            inserted += changed;
        }
        tx.commit()?;
        Ok(inserted)
    }

    pub fn pick_next(&self, exclude_recent: usize, category: Option<&str>) -> Result<Wallpaper> {
        let recent_ids: HashSet<String> = {
            let mut stmt = match category {
                Some(cat) => {
                    let mut s = self.conn.prepare(
                        "SELECT id FROM wallpapers WHERE banned = 0 AND last_shown_at IS NOT NULL AND category = ?1 ORDER BY last_shown_at DESC LIMIT ?2",
                    )?;
                    let rows = s.query_map(params![cat, exclude_recent as i64], |r| r.get::<_, String>(0))?;
                    let set: HashSet<String> = rows.filter_map(Result::ok).collect();
                    return self.pick_weighted_from(Some(cat), &set);
                }
                None => self.conn.prepare(
                    "SELECT id FROM wallpapers WHERE banned = 0 AND last_shown_at IS NOT NULL ORDER BY last_shown_at DESC LIMIT ?1",
                )?,
            };
            let rows = stmt.query_map(params![exclude_recent as i64], |r| r.get::<_, String>(0))?;
            rows.filter_map(Result::ok).collect()
        };
        self.pick_weighted_from(None, &recent_ids)
    }

    fn pick_weighted_from(&self, category: Option<&str>, recent: &HashSet<String>) -> Result<Wallpaper> {
        let mut all = Vec::new();
        let sql = if category.is_some() {
            "SELECT id, rel_file, category, enh_w, enh_h, score, banned, shown_count FROM wallpapers WHERE banned = 0 AND category = ?1"
        } else {
            "SELECT id, rel_file, category, enh_w, enh_h, score, banned, shown_count FROM wallpapers WHERE banned = 0"
        };
        let mut stmt = self.conn.prepare(sql)?;
        let mapper = |r: &rusqlite::Row<'_>| {
            Ok(Wallpaper {
                id: r.get(0)?,
                rel_file: r.get(1)?,
                category: r.get(2)?,
                enh_w: r.get(3)?,
                enh_h: r.get(4)?,
                score: r.get(5)?,
                banned: r.get::<_, i64>(6)? == 1,
                shown_count: r.get(7)?,
            })
        };
        let rows = if let Some(cat) = category {
            stmt.query_map(params![cat], mapper)?
        } else {
            stmt.query_map([], mapper)?
        };
        for r in rows {
            all.push(r?);
        }
        anyhow::ensure!(!all.is_empty(), "No eligible wallpapers found (all banned or DB empty)");

        let eligible: Vec<&Wallpaper> = all.iter().filter(|w| !recent.contains(&w.id)).collect();
        let pool: Vec<&Wallpaper> = if eligible.is_empty() { all.iter().collect() } else { eligible };

        let total_weight: u64 = pool.iter().map(|w| weight_for(w.score) as u64).sum();
        let mut target = rand::rng().random_range(0..total_weight);
        for w in &pool {
            let ww = weight_for(w.score) as u64;
            if target < ww {
                return Ok((*w).clone());
            }
            target -= ww;
        }
        Ok(pool[pool.len() - 1].clone())
    }

    pub fn get(&self, id: &str) -> Result<Option<Wallpaper>> {
        self.conn
            .query_row(
                "SELECT id, rel_file, category, enh_w, enh_h, score, banned, shown_count FROM wallpapers WHERE id = ?1",
                params![id],
                |r| {
                    Ok(Wallpaper {
                        id: r.get(0)?,
                        rel_file: r.get(1)?,
                        category: r.get(2)?,
                        enh_w: r.get(3)?,
                        enh_h: r.get(4)?,
                        score: r.get(5)?,
                        banned: r.get::<_, i64>(6)? == 1,
                        shown_count: r.get(7)?,
                    })
                },
            )
            .optional()
            .map_err(Into::into)
    }

    pub fn mark_shown(&self, id: &str) -> Result<()> {
        let now = now_unix();
        self.conn.execute(
            "UPDATE wallpapers SET last_shown_at = ?1, shown_count = shown_count + 1, updated_at = ?1 WHERE id = ?2",
            params![now, id],
        )?;
        self.conn.execute(
            "INSERT OR REPLACE INTO meta (key, value) VALUES ('current_id', ?1)",
            params![id],
        )?;
        Ok(())
    }

    pub fn current_id(&self) -> Result<Option<String>> {
        self.get_meta("current_id")
    }

    pub fn get_meta(&self, key: &str) -> Result<Option<String>> {
        self.conn
            .query_row("SELECT value FROM meta WHERE key = ?1", params![key], |r| r.get(0))
            .optional()
            .map_err(Into::into)
    }

    pub fn set_meta(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO meta (key, value) VALUES (?1, ?2)",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn set_score(&self, id: &str, score: Option<i64>) -> Result<()> {
        if let Some(s) = score {
            anyhow::ensure!((1..=5).contains(&s), "score must be between 1 and 5");
        }
        let changed = self.conn.execute(
            "UPDATE wallpapers SET score = ?1, updated_at = ?2 WHERE id = ?3",
            params![score, now_unix(), id],
        )?;
        anyhow::ensure!(changed > 0, "wallpaper id '{id}' not found");
        Ok(())
    }

    pub fn set_banned(&self, id: &str, banned: bool) -> Result<()> {
        let changed = self.conn.execute(
            "UPDATE wallpapers SET banned = ?1, updated_at = ?2 WHERE id = ?3",
            params![if banned { 1 } else { 0 }, now_unix(), id],
        )?;
        anyhow::ensure!(changed > 0, "wallpaper id '{id}' not found");
        Ok(())
    }

    pub fn stats(&self) -> Result<Stats> {
        self.conn
            .query_row(
                "SELECT
                    COUNT(*),
                    COALESCE(SUM(CASE WHEN banned = 0 AND score IS NOT NULL THEN 1 ELSE 0 END), 0),
                    COALESCE(SUM(CASE WHEN banned = 0 AND score IS NULL THEN 1 ELSE 0 END), 0),
                    COALESCE(SUM(CASE WHEN banned = 1 THEN 1 ELSE 0 END), 0),
                    AVG(CASE WHEN banned = 0 AND score IS NOT NULL THEN score END)
                 FROM wallpapers",
                [],
                |r| {
                    Ok(Stats {
                        total: r.get(0)?,
                        rated: r.get(1)?,
                        unrated: r.get(2)?,
                        banned: r.get(3)?,
                        avg_score: r.get(4)?,
                    })
                },
            )
            .map_err(Into::into)
    }
}

pub fn default_library_dir() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Downloads/scenic_simpsons_library")
}

pub fn default_db_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("simpsons-wall/state.sqlite3")
}

pub fn default_output_path() -> PathBuf {
    dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join("simpsons-wall/current.png")
}
