# Linux setup (BlueZ / Bluetooth)

BLE transport on Linux requires BlueZ and a user account with access to the `bluetooth` D-Bus group.

## Debian / Ubuntu / Raspberry Pi OS (Trixie)

```sh
sudo apt update
sudo apt install bluez libdbus-1-3 libsystemd0
sudo systemctl enable --now bluetooth
```

- **bluez** — provides `bluetoothd` and the `bluetooth.service` unit.
- **libdbus-1-3** — D-Bus client runtime (usually already present).
- **libsystemd0** — also part of the base on systemd systems.

Grant the service account access to BlueZ without root:

```sh
sudo usermod -aG bluetooth $USER
```

Log out and back in (or `newgrp bluetooth`) for the group to take effect.

Verify:

```sh
bluetoothctl show          # adapter should be listed
systemctl status bluetooth # active (running)
```

## Raspberry Pi (onboard Bluetooth)

Pi Zero W / 3 / 4 need the BCM firmware and the UART HCI service:

```sh
sudo apt install pi-bluetooth firmware-brcm80211
sudo systemctl enable --now hciuart
sudo systemctl restart bluetooth
```

The Pi Zero W UART HCI shares pins with GPIO and is marginal under load — see [troubleshooting.md](troubleshooting.md#pi-zero-w-uart-hci) if you hit hangs or `hci0` resets.

## Pairing a Meshtastic device

Meshtastic BLE requires pairing with a PIN shown on the device screen. Until paired and trusted, subscribing to the `FromNum` characteristic will time out because it requires an encrypted link.

```sh
bluetoothctl
> scan on
> pair <MAC>       # enter PIN from device screen
> trust <MAC>
> scan off
> exit
```

After pairing, `meshboard` can connect via the UI.
