-- Migration 0001: initial schema for omi-cloud-api
-- Apply with: wrangler d1 execute omi-cloud-api --file=src/db/migrations/0001_init.sql

-- Users: created on first authenticated request.
CREATE TABLE IF NOT EXISTS users (
  uid          TEXT PRIMARY KEY,
  email        TEXT,
  display_name TEXT,
  created_at   INTEGER NOT NULL,
  updated_at   INTEGER NOT NULL
);

-- Knowledge graph nodes (per-user).
CREATE TABLE IF NOT EXISTS kg_nodes (
  uid        TEXT    NOT NULL,
  id         TEXT    NOT NULL,
  label      TEXT    NOT NULL,
  node_type  TEXT    NOT NULL DEFAULT 'concept',
  aliases    TEXT    NOT NULL DEFAULT '[]',
  memory_ids TEXT    NOT NULL DEFAULT '[]',
  created_at INTEGER NOT NULL,
  PRIMARY KEY (uid, id)
);
CREATE INDEX IF NOT EXISTS idx_kg_nodes_uid ON kg_nodes(uid);

-- Knowledge graph edges (per-user).
CREATE TABLE IF NOT EXISTS kg_edges (
  uid        TEXT    NOT NULL,
  id         TEXT    NOT NULL,
  source_id  TEXT    NOT NULL,
  target_id  TEXT    NOT NULL,
  label      TEXT    NOT NULL,
  memory_ids TEXT    NOT NULL DEFAULT '[]',
  created_at INTEGER NOT NULL,
  PRIMARY KEY (uid, id)
);
CREATE INDEX IF NOT EXISTS idx_kg_edges_uid ON kg_edges(uid);
CREATE INDEX IF NOT EXISTS idx_kg_edges_source ON kg_edges(uid, source_id);
CREATE INDEX IF NOT EXISTS idx_kg_edges_target ON kg_edges(uid, target_id);

-- FTS5 virtual table for full-text search over kg_nodes label + node_type.
CREATE VIRTUAL TABLE IF NOT EXISTS kg_nodes_fts USING fts5(
  uid UNINDEXED,
  id UNINDEXED,
  label,
  node_type,
  content='kg_nodes',
  content_rowid='rowid'
);

-- Triggers to keep the FTS table in sync with kg_nodes.
CREATE TRIGGER IF NOT EXISTS kg_nodes_ai AFTER INSERT ON kg_nodes BEGIN
  INSERT INTO kg_nodes_fts(rowid, uid, id, label, node_type)
  VALUES (new.rowid, new.uid, new.id, new.label, new.node_type);
END;
CREATE TRIGGER IF NOT EXISTS kg_nodes_ad AFTER DELETE ON kg_nodes BEGIN
  INSERT INTO kg_nodes_fts(kg_nodes_fts, rowid, uid, id, label, node_type)
  VALUES ('delete', old.rowid, old.uid, old.id, old.label, old.node_type);
END;
CREATE TRIGGER IF NOT EXISTS kg_nodes_au AFTER UPDATE ON kg_nodes BEGIN
  INSERT INTO kg_nodes_fts(kg_nodes_fts, rowid, uid, id, label, node_type)
  VALUES ('delete', old.rowid, old.uid, old.id, old.label, old.node_type);
  INSERT INTO kg_nodes_fts(rowid, uid, id, label, node_type)
  VALUES (new.rowid, new.uid, new.id, new.label, new.node_type);
END;

-- User subscriptions.
CREATE TABLE IF NOT EXISTS user_subscriptions (
  uid            TEXT PRIMARY KEY,
  plan           TEXT NOT NULL DEFAULT 'free',
  status         TEXT NOT NULL DEFAULT 'active',
  trial_end_date INTEGER,
  renews_at      INTEGER,
  canceled_at    INTEGER,
  created_at     INTEGER NOT NULL,
  updated_at     INTEGER NOT NULL
);

-- User trials.
CREATE TABLE IF NOT EXISTS user_trials (
  uid        TEXT PRIMARY KEY,
  started_at INTEGER NOT NULL,
  end_at     INTEGER NOT NULL,
  created_at INTEGER NOT NULL
);

-- App marketplace catalog.
CREATE TABLE IF NOT EXISTS apps (
  id              TEXT PRIMARY KEY,
  name            TEXT    NOT NULL,
  description     TEXT    NOT NULL DEFAULT '',
  image_url       TEXT    NOT NULL DEFAULT '',
  category        TEXT    NOT NULL DEFAULT 'Apps',
  author          TEXT    NOT NULL DEFAULT '',
  rating          REAL    NOT NULL DEFAULT 0,
  reviews_count   INTEGER NOT NULL DEFAULT 0,
  is_paid         INTEGER NOT NULL DEFAULT 0,
  price           REAL    NOT NULL DEFAULT 0,
  installed_count INTEGER NOT NULL DEFAULT 0,
  capabilities    TEXT    NOT NULL DEFAULT '[]',
  approval_status TEXT    NOT NULL DEFAULT 'approved',
  created_at      INTEGER NOT NULL,
  updated_at      INTEGER NOT NULL
);

-- User-app enable/disable state.
CREATE TABLE IF NOT EXISTS user_apps (
  uid        TEXT    NOT NULL,
  app_id     TEXT    NOT NULL,
  enabled    INTEGER NOT NULL DEFAULT 1,
  created_at INTEGER NOT NULL,
  PRIMARY KEY (uid, app_id)
);

-- User payment (Stripe customer) records.
CREATE TABLE IF NOT EXISTS user_payments (
  uid         TEXT PRIMARY KEY,
  customer_id TEXT NOT NULL,
  created_at  INTEGER NOT NULL
);

-- Cloud sync jobs (transcript sync — no audio stored).
CREATE TABLE IF NOT EXISTS sync_jobs (
  id              TEXT PRIMARY KEY,
  uid             TEXT    NOT NULL,
  conversation_id TEXT,
  title           TEXT    NOT NULL DEFAULT '',
  status          TEXT    NOT NULL DEFAULT 'completed',
  transcript      TEXT    NOT NULL DEFAULT '',
  segments        TEXT    NOT NULL DEFAULT '[]',
  segment_count   INTEGER NOT NULL DEFAULT 0,
  source          TEXT    NOT NULL DEFAULT 'local',
  error           TEXT,
  created_at      INTEGER NOT NULL,
  updated_at      INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_sync_jobs_uid ON sync_jobs(uid);

-- Desktop release metadata.
CREATE TABLE IF NOT EXISTS desktop_releases (
  id            TEXT PRIMARY KEY,
  version       TEXT    NOT NULL,
  channel       TEXT    NOT NULL DEFAULT 'stable',
  download_url  TEXT    NOT NULL,
  release_notes TEXT    NOT NULL DEFAULT '',
  created_at    INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_desktop_releases_channel ON desktop_releases(channel, created_at DESC);

-- Speech profile upload records.
CREATE TABLE IF NOT EXISTS speech_profiles (
  uid        TEXT PRIMARY KEY,
  file_key   TEXT NOT NULL,
  created_at INTEGER NOT NULL
);

-- Location-aware memories (per-user).
CREATE TABLE IF NOT EXISTS location_memories (
  id             TEXT PRIMARY KEY,
  uid            TEXT    NOT NULL,
  memory_id      TEXT,
  lat            REAL    NOT NULL,
  lng            REAL    NOT NULL,
  accuracy       REAL,
  place_label    TEXT,
  place_category TEXT,
  timestamp      INTEGER NOT NULL,
  created_at     INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_location_memories_uid_ts ON location_memories(uid, timestamp DESC);

-- Shared reverse-geocode cache (no uid — global).
CREATE TABLE IF NOT EXISTS geocode_cache (
  geohash        TEXT PRIMARY KEY,
  place_label    TEXT    NOT NULL,
  place_category TEXT,
  lat            REAL    NOT NULL,
  lng            REAL    NOT NULL,
  cached_at      INTEGER NOT NULL
);

-- Seed default apps.
INSERT OR IGNORE INTO apps (id, name, description, image_url, category, author, rating, reviews_count, is_paid, price, installed_count, capabilities, approval_status, created_at, updated_at)
VALUES
  ('omni', 'Omni', 'Core memory and knowledge graph capabilities.', '', 'Memory', 'Omi', 5.0, 0, 0, 0, 0, '["memory","chat"]', 'approved', 0, 0),
  ('transcript', 'Transcript', 'Real-time conversation transcription.', '', 'Transcription', 'Omi', 4.8, 12, 0, 0, 0, '["transcription"]', 'approved', 0, 0),
  ('notes', 'Notes', 'Capture and organize notes from conversations.', '', 'Productivity', 'Omi', 4.6, 8, 0, 0, 0, '["notes"]', 'approved', 0, 0);

-- Seed a placeholder desktop release.
INSERT OR IGNORE INTO desktop_releases (id, version, channel, download_url, release_notes, created_at)
VALUES ('stable-latest', '0.0.0', 'stable', 'https://github.com/BasedHardware/omi/releases/latest', 'Latest stable release.', 0);
