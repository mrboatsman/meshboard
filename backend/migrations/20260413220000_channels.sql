CREATE TABLE IF NOT EXISTS channels (
    idx INTEGER PRIMARY KEY,
    name TEXT,
    role TEXT NOT NULL,
    psk_set INTEGER NOT NULL DEFAULT 0,
    uplink_enabled INTEGER NOT NULL DEFAULT 0,
    downlink_enabled INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT NOT NULL
);
