-- Extend link_quality with hop count and observation source so we can distinguish
-- NeighborInfo broadcasts (authoritative, hop 0) from packets our own device heard
-- (free but only covers the column for our node) from traceroute-derived SNR.
ALTER TABLE link_quality ADD COLUMN hop_count INTEGER;
ALTER TABLE link_quality ADD COLUMN source TEXT;

CREATE INDEX IF NOT EXISTS idx_link_quality_source ON link_quality(source, server_time);
