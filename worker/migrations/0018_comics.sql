-- 0018: Comics section (çizgi roman). Shared catalog (comics), per-user reading data (user_comics),
-- and library issues (comic_issue). Mirrors 0006_manga / 0007_manga_chapters / 0009_books without
-- AniList/MAL/MangaDex coupling. Issue files (CBR, CBZ, CB7, CBT, PDF, etc.) stay in the user's own
-- library (local folder, HTTP/Caddy, or WebDAV); only metadata and file_path are stored here.

CREATE TABLE IF NOT EXISTS comics (
  id           INTEGER PRIMARY KEY AUTOINCREMENT,
  name         TEXT NOT NULL,
  publisher    TEXT NOT NULL DEFAULT '',
  writer       TEXT NOT NULL DEFAULT '',
  artist       TEXT NOT NULL DEFAULT '',
  year         INTEGER NOT NULL DEFAULT 0,
  status       TEXT NOT NULL DEFAULT '',     -- RELEASING, FINISHED, HIATUS, CANCELLED
  format       TEXT NOT NULL DEFAULT '',     -- SERIES, GRAPHIC_NOVEL, ONE_SHOT, MINI_SERIES, ANTHOLOGY
  total_issues INTEGER NOT NULL DEFAULT 0,
  genres       TEXT NOT NULL DEFAULT '',     -- ", " separated
  description  TEXT NOT NULL DEFAULT '',
  cover        TEXT,
  series_name  TEXT NOT NULL DEFAULT '',
  created_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
CREATE INDEX IF NOT EXISTS idx_comics_name ON comics (name COLLATE NOCASE);

CREATE TABLE IF NOT EXISTS user_comics (
  user_id      INTEGER NOT NULL REFERENCES users (id) ON DELETE CASCADE,
  comic_id     INTEGER NOT NULL REFERENCES comics (id) ON DELETE CASCADE,
  score        REAL,
  read_status  TEXT NOT NULL DEFAULT '',     -- READING, COMPLETED, PAUSED, DROPPED, PLANNING or ''
  issues_read  INTEGER NOT NULL DEFAULT 0,
  plan_to_read INTEGER NOT NULL DEFAULT 0,
  notes        TEXT,
  started_at   TEXT,
  finished_at  TEXT,
  created_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  updated_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  PRIMARY KEY (user_id, comic_id)
);
CREATE INDEX IF NOT EXISTS idx_user_comics_comic ON user_comics (comic_id);

CREATE TABLE IF NOT EXISTS comic_issue (
  id           INTEGER PRIMARY KEY AUTOINCREMENT,
  comic_id     INTEGER NOT NULL REFERENCES comics (id) ON DELETE CASCADE,
  number       REAL NOT NULL DEFAULT 0,
  volume       TEXT,
  title        TEXT NOT NULL DEFAULT '',
  source       TEXT NOT NULL DEFAULT 'library' CHECK (source <> '' AND source NOT GLOB '*[^a-z0-9-]*'),
  page_count   INTEGER NOT NULL DEFAULT 0,
  file_path    TEXT NOT NULL,
  lang         TEXT NOT NULL DEFAULT '',
  uploaded_by  INTEGER REFERENCES users (id) ON DELETE SET NULL,
  published_at TEXT,
  created_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
CREATE INDEX IF NOT EXISTS idx_comic_issue_comic ON comic_issue (comic_id, number);

-- Auto-fill started_at / finished_at when empty
CREATE TRIGGER trg_comic_dates_insert AFTER INSERT ON user_comics
WHEN (NEW.issues_read > 0 OR NEW.read_status = 'COMPLETED') AND (NEW.started_at IS NULL OR NEW.finished_at IS NULL)
BEGIN
  UPDATE user_comics SET
    started_at = COALESCE(started_at, date('now')),
    finished_at = COALESCE(finished_at, CASE
      WHEN NEW.read_status = 'COMPLETED'
        OR (NEW.issues_read >= (SELECT total_issues FROM comics WHERE id = NEW.comic_id)
            AND (SELECT total_issues FROM comics WHERE id = NEW.comic_id) > 0) THEN date('now') END)
  WHERE user_id = NEW.user_id AND comic_id = NEW.comic_id;
END;

CREATE TRIGGER trg_comic_dates_progress AFTER UPDATE OF issues_read, read_status ON user_comics
WHEN (NEW.issues_read > OLD.issues_read OR (NEW.read_status = 'COMPLETED' AND OLD.read_status <> 'COMPLETED'))
  AND (NEW.started_at IS NULL OR NEW.finished_at IS NULL)
BEGIN
  UPDATE user_comics SET
    started_at = COALESCE(started_at, date('now')),
    finished_at = COALESCE(finished_at, CASE
      WHEN NEW.read_status = 'COMPLETED'
        OR (NEW.issues_read >= (SELECT total_issues FROM comics WHERE id = NEW.comic_id)
            AND (SELECT total_issues FROM comics WHERE id = NEW.comic_id) > 0) THEN date('now') END)
  WHERE user_id = NEW.user_id AND comic_id = NEW.comic_id;
END;
