CREATE TABLE IF NOT EXISTS users (
  id TEXT PRIMARY KEY,
  display_name TEXT NOT NULL,
  created_at INTEGER NOT NULL DEFAULT (unixepoch())
);

CREATE TABLE IF NOT EXISTS user_wallpapers (
  user_id TEXT NOT NULL,
  wallpaper_id TEXT NOT NULL,
  score INTEGER CHECK (score IS NULL OR (score >= 1 AND score <= 5)),
  banned INTEGER NOT NULL DEFAULT 0 CHECK (banned IN (0, 1)),
  last_shown_at INTEGER,
  shown_count INTEGER NOT NULL DEFAULT 0,
  updated_at INTEGER NOT NULL DEFAULT (unixepoch()),
  PRIMARY KEY (user_id, wallpaper_id),
  FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE,
  FOREIGN KEY (wallpaper_id) REFERENCES wallpapers(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_uw_user_banned_score ON user_wallpapers (user_id, banned, score);
CREATE INDEX IF NOT EXISTS idx_uw_user_last_shown ON user_wallpapers (user_id, banned, last_shown_at);
CREATE INDEX IF NOT EXISTS idx_uw_wallpaper ON user_wallpapers (wallpaper_id);
