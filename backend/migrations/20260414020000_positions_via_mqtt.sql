-- Tag each position with the packet's transport so the map can filter
-- MQTT-only vs RF-reached nodes.
ALTER TABLE positions ADD COLUMN via_mqtt INTEGER NOT NULL DEFAULT 0;

-- Backfill from raw_packets: a position is MQTT-sourced if the raw packet
-- recorded at the same node+server_time was marked via_mqtt.
UPDATE positions AS p
SET via_mqtt = 1
WHERE EXISTS (
    SELECT 1 FROM raw_packets rp
    WHERE rp.from_node = p.node_num
      AND rp.server_time = p.server_time
      AND rp.via_mqtt = 1
);
