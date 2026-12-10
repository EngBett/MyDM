CREATE TABLE IF NOT EXISTS downloads (
    id            TEXT PRIMARY KEY,
    url           TEXT NOT NULL,
    final_url     TEXT,
    file_name     TEXT NOT NULL,
    save_dir      TEXT NOT NULL,
    size          INTEGER,
    bytes_done    INTEGER NOT NULL DEFAULT 0,
    status        TEXT NOT NULL,
    category      TEXT NOT NULL,
    kind          TEXT NOT NULL DEFAULT 'file',
    resumable     INTEGER NOT NULL DEFAULT 0,
    etag          TEXT,
    last_modified TEXT,
    mime          TEXT,
    connections   INTEGER NOT NULL DEFAULT 8,
    queue_id      TEXT,
    speed_limit   INTEGER,
    error         TEXT,
    page_url      TEXT,
    format_id     TEXT,
    sha256        TEXT,
    retries       INTEGER NOT NULL DEFAULT 0,
    had_headers   INTEGER NOT NULL DEFAULT 0,
    created_at    INTEGER NOT NULL,
    completed_at  INTEGER
);
CREATE INDEX IF NOT EXISTS downloads_status ON downloads(status);

CREATE TABLE IF NOT EXISTS segments (
    download_id TEXT NOT NULL REFERENCES downloads(id) ON DELETE CASCADE,
    idx         INTEGER NOT NULL,
    start       INTEGER NOT NULL,
    end_incl    INTEGER NOT NULL,
    done        INTEGER NOT NULL,
    PRIMARY KEY (download_id, idx)
);

CREATE TABLE IF NOT EXISTS queues (
    id             TEXT PRIMARY KEY,
    name           TEXT NOT NULL,
    max_concurrent INTEGER NOT NULL DEFAULT 3,
    schedule       TEXT NOT NULL DEFAULT '{}',
    running        INTEGER NOT NULL DEFAULT 0,
    position       INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS queue_items (
    queue_id    TEXT NOT NULL REFERENCES queues(id) ON DELETE CASCADE,
    download_id TEXT NOT NULL REFERENCES downloads(id) ON DELETE CASCADE,
    position    INTEGER NOT NULL,
    PRIMARY KEY (queue_id, download_id)
);

CREATE TABLE IF NOT EXISTS settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS history (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    download_id TEXT,
    event       TEXT NOT NULL,
    detail      TEXT,
    at          INTEGER NOT NULL
);

INSERT OR IGNORE INTO queues (id, name, max_concurrent, schedule, running, position)
VALUES ('main', 'Main queue', 3, '{}', 0, 0);
