-- Dedicated positions table. Previously lat/lon/alt/speed/heading were stored
-- as separate rows in the telemetry table, which made "node position at time T"
-- queries awkward. This table keeps lat+lon co-located per fix.
CREATE TABLE IF NOT EXISTS positions (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    node_num      INTEGER NOT NULL,
    timestamp     TEXT NOT NULL,   -- device-reported (or rx_time fallback)
    server_time   TEXT NOT NULL,   -- when we received it
    latitude      REAL NOT NULL,
    longitude     REAL NOT NULL,
    altitude      REAL,            -- meters
    ground_speed  REAL,            -- m/s
    ground_track  REAL,            -- degrees
    precision_bits INTEGER
);

CREATE INDEX IF NOT EXISTS idx_positions_node_time
    ON positions(node_num, server_time DESC);
CREATE INDEX IF NOT EXISTS idx_positions_server_time
    ON positions(server_time);

-- Backfill from existing telemetry rows. Pair lat+lon by (node_num, server_time);
-- altitude/speed/heading are best-effort joined on the same server_time.
INSERT INTO positions (node_num, timestamp, server_time, latitude, longitude, altitude, ground_speed, ground_track)
SELECT
    lat.node_num,
    lat.timestamp,
    lat.server_time,
    lat.value AS latitude,
    lon.value AS longitude,
    alt.value AS altitude,
    spd.value AS ground_speed,
    hdg.value AS ground_track
FROM telemetry lat
JOIN telemetry lon
    ON lon.node_num = lat.node_num
   AND lon.server_time = lat.server_time
   AND lon.kind = 'longitude'
LEFT JOIN telemetry alt
    ON alt.node_num = lat.node_num
   AND alt.server_time = lat.server_time
   AND alt.kind = 'altitude'
LEFT JOIN telemetry spd
    ON spd.node_num = lat.node_num
   AND spd.server_time = lat.server_time
   AND spd.kind = 'speed'
LEFT JOIN telemetry hdg
    ON hdg.node_num = lat.node_num
   AND hdg.server_time = lat.server_time
   AND hdg.kind = 'heading'
WHERE lat.kind = 'latitude';
