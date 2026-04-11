-- Add portnum column to raw_packets for packet type analysis
ALTER TABLE raw_packets ADD COLUMN portnum INTEGER;

-- Index for time-bucketed portnum queries
CREATE INDEX IF NOT EXISTS idx_raw_packets_portnum_time ON raw_packets(portnum, server_time);
