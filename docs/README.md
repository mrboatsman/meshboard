# meshboard documentation

Operator guide for running a released `meshboard` binary. For development setup (running from source), see the top-level [`README.md`](../README.md).

## Contents

- [**features.md**](features.md) — overview of major features: transports, IRC gateway, TCP proxy, dashboard, map, chat, API auth.
- [**running.md**](running.md) — launch the binary, ports, environment variables, persistent settings, reverse proxy notes.
- [**linux-setup.md**](linux-setup.md) — Debian/Raspberry Pi prerequisites: BlueZ, D-Bus, bluetooth group, Pi-specific firmware.
- [**troubleshooting.md**](troubleshooting.md) — BLE pairing, stale GATT cache, BlueZ experimental mode, Pi Zero UART quirks.

## Release archive

These docs are compiled into a single self-contained `meshboard-docs.html` and bundled into `dist/meshboard-<version>.zip` alongside the per-target binaries. Operators get one HTML file (with TOC, embedded CSS, no external assets) plus the binaries.
