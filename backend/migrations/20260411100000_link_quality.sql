-- Link quality: records which nodes can hear which, with SNR
-- Built from NEIGHBORINFO_APP packets and from rx_snr/rx_rssi on received packets
CREATE TABLE IF NOT EXISTS link_quality (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    from_node   INTEGER NOT NULL,
    to_node     INTEGER NOT NULL,
    snr         REAL,
    rssi        INTEGER,
    server_time TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_link_quality_nodes ON link_quality(from_node, to_node, server_time);

-- Traceroute data from TRACEROUTE_APP packets
CREATE TABLE IF NOT EXISTS traceroutes (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    from_node   INTEGER NOT NULL,
    to_node     INTEGER NOT NULL,
    route       TEXT NOT NULL,       -- JSON array of node_nums in the forward path
    snr_towards TEXT,                -- JSON array of SNR values (scaled by 4) in forward path
    route_back  TEXT,                -- JSON array of node_nums in the return path
    snr_back    TEXT,                -- JSON array of SNR values in return path
    server_time TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_traceroutes_time ON traceroutes(server_time);
