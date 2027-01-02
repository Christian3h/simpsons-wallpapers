CREATE TABLE IF NOT EXISTS user_overrides (
  user_id TEXT PRIMARY KEY,
  custom_r2_key TEXT,
  wallpaper_id TEXT,
  overlay_r2_key TEXT,
  overlay_text TEXT,
  position TEXT NOT NULL DEFAULT 'bottom-right' CHECK (position IN ('top-left', 'top-right', 'bottom-left', 'bottom-right')),
  size TEXT NOT NULL DEFAULT 'medium' CHECK (size IN ('small', 'medium', 'large')),
  starts_at INTEGER,
  ends_at INTEGER,
  active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
  updated_at INTEGER NOT NULL DEFAULT (unixepoch()),
  FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);
