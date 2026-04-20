# meshboard

Rust backend + SvelteKit frontend for a Meshtastic dashboard. One binary serves the API and the embedded UI in release builds; in development the two run side-by-side.

| Dashboard | Map |
|-----------|-----|
| ![dashboard](docs/dsh.jpg) | ![map](docs/map.jpg) |

## Features

- **BLE transport** — connects to a Meshtastic node over Bluetooth Low Energy via BlueZ (Linux). Pairing handled in-app through a BlueZ agent, with a bond-removal UI for post-reset recovery.
- **TCP transport** — alternative connection path for nodes exposing the Meshtastic TCP stream directly (e.g. ESP32 nodes with WiFi). Transport is selectable at runtime.
- **Meshtastic TCP proxy** — re-exports the BLE stream on a TCP port so the official Meshtastic apps or other clients can connect to the same node while the backend keeps ingesting.
- **IRC gateway (bouncer style)** — a built-in IRC server bridges mesh channels and DMs to IRC clients (irssi, weechat, HexChat, etc.). Includes nicklist cleanup with TTL, active-writers-only mode, and manual `/clean`. Cross-client messages round-trip between the web chat and IRC.
- **Dashboard (DSH)** — live RX signal history (SNR / RSSI), ops metrics (battery, channel utilization, air TX, packet rate), online nodes, hop averages, mesh/MQTT filter.
- **Network (NET)** — link matrix, topology graph (full traceroute paths), per-node event log with packet detail modal.
- **Map (MAP)** — offline PMTiles basemap with bbox extraction. Node positions, clustering, traceroute overlays, and extrapolation of leading/trailing unknown positions.
- **Telemetry (TEL)** — time-series per kind, per node (battery, voltage, channel util, environment sensors, etc.).
- **Chat (MSG)** — device-configured channels in sidebar, cross-client forwarding, full message history persisted in SQLite.
- **Node detail / drawer** — persistent drawer that follows you across HUD screens. Short names, hop counts, VIA MESH/MQTT badges, traceroute hop-SNR breakdown.
- **Auto-traceroute scheduler** — periodically probes known nodes to build topology and link quality, backs off under high channel utilization, caps per-cycle load.
- **Unified node event API** — `GET /api/nodes/{node_num}/events` streams the full raw packet history for a node from the `raw_packets` table.
- **API token auth** — `read` / `send` / `admin` scoped tokens managed from the settings UI; dashboard itself is unauth (protect the port at the network layer).
- **Single-binary release** — cross-compiled for armhf (Pi Zero/1/2), x86_64, and i686 Linux. Frontend embedded at build time; one process serves `/api` and the UI.
- **Offline-ready** — SQLite storage, offline map tiles, no external services required at runtime.

See [`docs/`](docs/) for operator documentation.

## Getting started

### Prerequisites

- [Rust](https://rustup.rs/) (stable toolchain)
- [Node.js](https://nodejs.org/) 20+ and `npm`
- [just](https://github.com/casey/just) — task runner
- [tmux](https://github.com/tmux/tmux) — used by `just dev` to run both processes
- [pandoc](https://pandoc.org/) — used by `just docs-html` / `just release` to build the bundled HTML docs (`brew install pandoc`)
- Linux only (for BLE): `bluez`, `libdbus-1-3`, `libsystemd0`. See [`docs/linux-setup.md`](docs/linux-setup.md) for BlueZ setup.

### Run the dev stack

```sh
just dev
```

Spins up a tmux session `meshboard-dev` with two stacked panes:

- **top** — backend: `cargo run` in `backend/`
- **bottom** — frontend: `npm run dev` in `frontend/`

When already inside tmux, the current window is split instead of creating a new session. Re-running `just dev` re-attaches to an existing session.

Kill the session with:

```sh
just dev-kill
```

### Ports

| Port | Service | Override env var |
|------|---------|------------------|
| `5173` | Vite dev server (frontend UI — open this in the browser) | — |
| `3000` | Backend HTTP API + WebSocket (`/api`, `/api/ws`) | `MESHBOARD_PORT` |
| `6667` | Built-in IRC bridge | `MESHBOARD_IRC_PORT` |
| `4403` | Meshtastic TCP proxy | `MESHBOARD_TCP_PROXY_PORT` |

Vite proxies `/api` (including the WebSocket) to `http://localhost:3000`, so the frontend always uses relative URLs.

## Building a release

Release builds cross-compile the backend with the frontend embedded, producing a single static binary that serves both the API and the UI from one port.

### Prerequisites (once)

```sh
just install-cross   # installs `cross` via cargo
just add-targets     # adds armhf / x86_64 / i686 rustup targets
```

Requires Docker running (on Apple Silicon, `cross` images are pulled as `linux/amd64` and run under emulation).

### Build a single target

```sh
just bundle-armhf    # Raspberry Pi Zero/1/2 (ARMv6 hard-float)
just bundle-x86_64   # 64-bit Linux desktop/server
just bundle-i686     # legacy 32-bit x86 Linux
```

Output: `backend/target/<triple>/release/meshboard`.

### Build and package all targets

```sh
just release
```

Builds all three targets and zips them into `dist/meshboard-<version>.zip` (version read from `backend/Cargo.toml`).

The zip also bundles operator documentation as a single file: `meshboard-docs.html` — self-contained, embedded CSS + TOC, opens in any browser with no external assets. Built from `docs/*.md` via [pandoc](https://pandoc.org/) (`brew install pandoc`). Build standalone with `just docs-html`.

See `just --list` for the full recipe list.

## Operator docs

For running a released build, see [`docs/`](docs/):

- [`docs/running.md`](docs/running.md) — launch, ports, env vars, systemd
- [`docs/linux-setup.md`](docs/linux-setup.md) — BlueZ / Bluetooth prerequisites
- [`docs/troubleshooting.md`](docs/troubleshooting.md) — BLE and service issues
