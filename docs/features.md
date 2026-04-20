# Features

## Transports

- **BLE** — connects to a Meshtastic node over Bluetooth Low Energy via BlueZ. Pairing handled in-app through a BlueZ agent (PIN prompt), with a bond-removal UI for recovery after a device factory reset. See [linux-setup.md](linux-setup.md) for host prerequisites.
- **TCP** — alternative path for nodes that expose the Meshtastic TCP stream directly (e.g. ESP32 nodes over WiFi).
- Transport is selectable at runtime via the `transport_mode` setting. Only one is active at a time.

## Meshtastic TCP proxy

Re-exports the BLE stream on a TCP port so the official Meshtastic phone apps or other clients can connect to the same node while the backend continues to ingest. Listens on `MESHBOARD_TCP_PROXY_PORT` (default `4403`).

## IRC gateway (bouncer style)

A built-in IRC server bridges mesh channels and DMs to any IRC client (irssi, weechat, HexChat, …). Features:

- Device-configured mesh channels surface as IRC channels.
- Cross-client message round-trip: a message sent from IRC shows up in the web chat and vice versa.
- Nicklist cleanup: active-writers-only mode, TTL-based pruning, manual `/clean` command.
- Connect on `MESHBOARD_IRC_PORT` (default `6667`). Protect at the network layer — treat as trusted LAN.

## Dashboard (DSH)

- Live RX signal history (SNR / RSSI time series).
- Ops metrics: battery, channel utilization, air TX utilization, live packet rate.
- Online node count, hop averages, mesh vs MQTT split, traffic feed.

## Network (NET)

- Link matrix across the mesh.
- Topology graph rendering full traceroute paths.
- Per-node event log with packet detail modal.

## Map (MAP)

- Offline PMTiles basemap served at `/api/tiles/basemap.pmtiles`.
- Bbox-based tile extraction (streams a subset from a remote source archive).
- Node positions with clustering.
- Traceroute overlays and extrapolation of leading/trailing unknown positions.

## Telemetry (TEL)

Time-series per kind, per node: battery level/voltage, channel utilization, air TX, environment sensors (temperature, humidity, pressure, gas resistance), etc.

## Chat (MSG)

- Device-configured channels in the sidebar.
- Full message history persisted in SQLite.
- Cross-client forwarding with IRC.

## Node detail / drawer

- Persistent drawer follows the user across HUD screens.
- Short names, hop counts, VIA MESH / VIA MQTT badges.
- Traceroute hop-SNR breakdown.
- Click any node link anywhere to open the drawer.

## Auto-traceroute scheduler

Periodically probes known nodes to build mesh topology and link quality. Backs off when our own channel utilization is high, caps nodes per cycle, spaces individual requests across a minute+ to stay friendly on 1 kbps LongFast.

## Unified node event API

`GET /api/nodes/{node_num}/events` — streams the full raw packet history for a node from the `raw_packets` table (where the complete MeshPacket protobuf is preserved).

## API token auth

`read` / `send` / `admin` scoped tokens managed from the settings UI. The dashboard itself is unauth — protect the port at the network layer. Plaintext tokens returned **only** in the response to a successful `POST`, never afterward.

## Persistence

SQLite database (default `meshboard.db` in the working directory). Nodes, messages, telemetry, traceroutes, raw packets, configured channels, API tokens, and persistent settings all live here. Override with `MESHBOARD_DB_PATH`.

## Single-binary release

Cross-compiled for armhf (Pi Zero/1/2), x86_64, and i686 Linux. Frontend is embedded at build time via the `frontend` cargo feature, so one process serves `/api` and the UI from the same port. No runtime assets required beyond optional map tiles.
