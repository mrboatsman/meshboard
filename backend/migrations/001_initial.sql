-- Nodes
CREATE TABLE IF NOT EXISTS nodes (
    node_num    INTEGER PRIMARY KEY,
    long_name   TEXT,
    short_name  TEXT,
    hw_model    TEXT,
    firmware_version TEXT,
    role        TEXT,
    hop_count   INTEGER,
    last_heard  TEXT,
    snr         REAL,
    rssi        INTEGER
);

-- Messages
CREATE TABLE IF NOT EXISTS messages (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    packet_id       INTEGER NOT NULL,
    from_node       INTEGER NOT NULL,
    to_node         INTEGER NOT NULL DEFAULT 4294967295,
    from_long_name  TEXT,
    from_short_name TEXT,
    channel         INTEGER NOT NULL DEFAULT 0,
    text            TEXT NOT NULL,
    rx_time         TEXT NOT NULL,
    server_time     TEXT NOT NULL,
    snr             REAL,
    rssi            INTEGER,
    hop_limit       INTEGER,
    hop_start       INTEGER
);

CREATE INDEX IF NOT EXISTS idx_messages_channel_ts ON messages(channel, rx_time);
CREATE INDEX IF NOT EXISTS idx_messages_from_node ON messages(from_node);
CREATE UNIQUE INDEX IF NOT EXISTS idx_messages_dedup ON messages(packet_id, from_node);

-- FTS5 for message search
CREATE VIRTUAL TABLE IF NOT EXISTS messages_fts USING fts5(
    text,
    from_long_name,
    content=messages,
    content_rowid=id
);

CREATE TRIGGER IF NOT EXISTS messages_ai AFTER INSERT ON messages BEGIN
    INSERT INTO messages_fts(rowid, text, from_long_name)
    VALUES (new.id, new.text, new.from_long_name);
END;

CREATE TRIGGER IF NOT EXISTS messages_ad AFTER DELETE ON messages BEGIN
    INSERT INTO messages_fts(messages_fts, rowid, text, from_long_name)
    VALUES ('delete', old.id, old.text, old.from_long_name);
END;

-- Telemetry
CREATE TABLE IF NOT EXISTS telemetry (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    node_num    INTEGER NOT NULL,
    timestamp   TEXT NOT NULL,
    server_time TEXT NOT NULL,
    kind        TEXT NOT NULL,
    value       REAL NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_telemetry_node_kind_ts ON telemetry(node_num, kind, timestamp);
CREATE INDEX IF NOT EXISTS idx_telemetry_ts ON telemetry(timestamp);

-- Settings (key-value store for persistent configuration)
CREATE TABLE IF NOT EXISTS settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

-- Raw packets for full reconstruction
CREATE TABLE IF NOT EXISTS raw_packets (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    packet_id   INTEGER NOT NULL,
    from_node   INTEGER NOT NULL,
    to_node     INTEGER NOT NULL,
    rx_time     TEXT,
    proto_bytes BLOB NOT NULL,
    server_time TEXT NOT NULL,
    via_mqtt    INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_raw_packets_from_time ON raw_packets(from_node, server_time);
