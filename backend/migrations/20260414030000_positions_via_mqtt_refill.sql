-- The previous backfill JOINed positions and raw_packets on exact
-- server_time equality, but the two inserts in pipeline.rs used separate
-- Utc::now() calls that drift by ~10ms. Nothing matched. Redo it with a
-- fuzzy join: same node, same POSITION packet, within 2 seconds. julianday
-- diff of 0.00002 ≈ 1.73 s — plenty for request-processing jitter, tight
-- enough that we don't cross-match a later retransmit from the same node.
UPDATE positions AS p
SET via_mqtt = 1
WHERE via_mqtt = 0
  AND EXISTS (
    SELECT 1 FROM raw_packets rp
    WHERE rp.from_node = p.node_num
      AND rp.via_mqtt = 1
      AND rp.portnum = 3  -- POSITION_APP
      AND ABS(julianday(rp.server_time) - julianday(p.server_time)) < 0.00002
  );
