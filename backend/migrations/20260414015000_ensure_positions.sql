-- Ensures the `positions` table exists BEFORE the 20260414020000 migration
-- tries to add the `via_mqtt` column. On the original production DB this is
-- a no-op (the later 20260414120000 migration had already created the table
-- out-of-order by filename collation). On fresh dev DBs, this creates the
-- table so the subsequent ALTER succeeds.

CREATE TABLE IF NOT EXISTS positions (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    node_num      INTEGER NOT NULL,
    timestamp     TEXT NOT NULL,
    server_time   TEXT NOT NULL,
    latitude      REAL NOT NULL,
    longitude     REAL NOT NULL,
    altitude      REAL,
    ground_speed  REAL,
    ground_track  REAL,
    precision_bits INTEGER
);

CREATE INDEX IF NOT EXISTS idx_positions_node_time
    ON positions(node_num, server_time DESC);
CREATE INDEX IF NOT EXISTS idx_positions_server_time
    ON positions(server_time);
