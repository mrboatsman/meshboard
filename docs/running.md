# Running meshboard

The release zip contains one binary per target triple:

- `meshboard-armhf` — Raspberry Pi Zero/1/2 (ARMv6 hard-float)
- `meshboard-x86_64` — 64-bit Linux
- `meshboard-i686` — legacy 32-bit x86 Linux

Each binary is fully self-contained: the SvelteKit frontend is embedded, so a single process serves both the API and the UI.

## Quick start

```sh
chmod +x meshboard-x86_64
./meshboard-x86_64
```

Then open `http://<host>:3000` in a browser.

## Ports

| Port | Service | Override env var |
|------|---------|------------------|
| `3000` | HTTP API + embedded UI + WebSocket (`/api/ws`) | `MESHBOARD_PORT` |
| `6667` | Built-in IRC bridge | `MESHBOARD_IRC_PORT` |
| `4403` | Meshtastic TCP proxy | `MESHBOARD_TCP_PROXY_PORT` |

IRC port and TCP proxy port can also be overridden at runtime through the settings UI — those values persist in the SQLite DB and take precedence over the env vars on subsequent boots.

## Environment variables

| Variable | Default | Purpose |
|----------|---------|---------|
| `MESHBOARD_PORT` | `3000` | HTTP listen port |
| `MESHBOARD_IRC_PORT` | `6667` | IRC listen port |
| `MESHBOARD_TCP_PROXY_PORT` | `4403` | Meshtastic TCP proxy port |
| `MESHBOARD_DB_PATH` | `meshboard.db` | SQLite database file |
| `MESHBOARD_PMTILES_PATH` | `tiles/basemap.pmtiles` | Offline basemap served at `/api/tiles/basemap.pmtiles` |

Paths are resolved relative to the working directory the binary was launched from.

## Transport selection

`transport_mode` setting (persisted in DB) selects `ble` (default) or `tcp`. Only one transport is active at a time. Change it from the settings UI — no restart required.

For BLE on Linux, see [linux-setup.md](linux-setup.md).

## Running as a service

Example `systemd` unit (`/etc/systemd/system/meshboard.service`):

```ini
[Unit]
Description=meshboard
After=network.target bluetooth.service
Wants=bluetooth.service

[Service]
Type=simple
User=meshboard
WorkingDirectory=/opt/meshboard
ExecStart=/opt/meshboard/meshboard-x86_64
Restart=on-failure
SupplementaryGroups=bluetooth

[Install]
WantedBy=multi-user.target
```

Enable:

```sh
sudo systemctl daemon-reload
sudo systemctl enable --now meshboard
```

## Reverse proxy

If fronting with nginx/Caddy, proxy both `/` and `/api` (including WebSocket upgrades on `/api/ws`) to `http://127.0.0.1:3000`. No path rewriting required — the backend serves the UI from the root.
