# Troubleshooting

## BLE: subscribe hangs or connect times out

### Stale GATT cache or prior connection still held

```sh
bluetoothctl disconnect <MAC>
bluetoothctl remove <MAC>
sudo systemctl restart bluetooth
```

Then re-pair (see [linux-setup.md](linux-setup.md#pairing-a-meshtastic-device)).

If BlueZ still holds a stale bond that blocks re-pairing, meshboard exposes `POST /api/ble/forget-bond` to clear it via D-Bus without shelling out.

### Only one BLE central at a time

A Meshtastic device will only accept one BLE central. If the Meshtastic phone app is connected, the host's subscribe will hang. Disconnect the phone first.

### BlueZ experimental features

Recent BlueZ builds sometimes need experimental mode for reliable GATT notifications under `btleplug`. Edit the service unit:

```
/lib/systemd/system/bluetooth.service
```

Change:

```
ExecStart=/usr/libexec/bluetooth/bluetoothd -E
```

Then:

```sh
sudo systemctl daemon-reload
sudo systemctl restart bluetooth
```

### Pi Zero W UART HCI

Onboard BT on the Pi Zero W shares UART with GPIO and is notoriously flaky under load. Check `dmesg` for `hci0` resets during the connect attempt. A USB BT 4.0+ dongle is the reliable fix.

### Pairing required

Meshtastic BLE usually requires pairing with a PIN shown on the device screen. Unpaired subscribes to `FromNum` time out because the characteristic requires an encrypted link. Pair first — see [linux-setup.md](linux-setup.md#pairing-a-meshtastic-device).

## Service won't start

- Check the `bluetooth` group membership: `id $USER | grep bluetooth`.
- Verify the port isn't in use: `ss -tlnp | grep -E '3000|6667|4403'`.
- Check the binary matches the host arch: `file meshboard-*`.

## Map tiles don't load

The binary looks for `tiles/basemap.pmtiles` relative to its working directory by default. Either place the file there or set `MESHBOARD_PMTILES_PATH` to an absolute path.
