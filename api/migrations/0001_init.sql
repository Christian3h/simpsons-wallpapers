CREATE TABLE IF NOT EXISTS wallpapers (
  id TEXT PRIMARY KEY,
  r2_key TEXT NOT NULL,
  category TEXT NOT NULL CHECK (category IN ('landscape', 'square')),
  orig_w INTEGER NOT NULL,
  orig_h INTEGER NOT NULL,
  enh_w INTEGER NOT NULL,
  enh_h INTEGER NOT NULL,
  aspect REAL NOT NULL,
  score INTEGER CHECK (score IS NULL OR (score >= 1 AND score <= 5)),
  banned INTEGER NOT NULL DEFAULT 0 CHECK (banned IN (0, 1)),
  frame_mode TEXT NOT NULL DEFAULT 'auto',
  last_shown_at INTEGER,
  shown_count INTEGER NOT NULL DEFAULT 0,
  updated_at INTEGER NOT NULL DEFAULT (unixepoch())
);

CREATE INDEX IF NOT EXISTS idx_wallpapers_banned_score ON wallpapers (banned, score);
CREATE INDEX IF NOT EXISTS idx_wallpapers_last_shown ON wallpapers (banned, last_shown_at);
CREATE INDEX IF NOT EXISTS idx_wallpapers_category ON wallpapers (category, banned);
