# meshboard backend

Rust + Axum server. Single binary serves the REST/WebSocket API and (with the `frontend` feature) the embedded SvelteKit UI.

See the top-level [`README.md`](../README.md) for development workflow and release builds, and [`docs/`](../docs/) for operator documentation:

- [`docs/running.md`](../docs/running.md) — ports, env vars, systemd, reverse proxy
- [`docs/linux-setup.md`](../docs/linux-setup.md) — BlueZ / Bluetooth prerequisites
- [`docs/troubleshooting.md`](../docs/troubleshooting.md) — BLE pairing, stale bonds, Pi quirks
