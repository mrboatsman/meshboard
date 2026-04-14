On Debian Trixie, install:

  sudo apt update
  sudo apt install bluez libdbus-1-3 libsystemd0
  sudo systemctl enable --now bluetooth

  - bluez — provides bluetoothd and the bluetooth.service unit
  - libdbus-1-3 — D-Bus client runtime (already pulled in by base system, but explicit)
  - libsystemd0 — also part of base on systemd systems

  Add your user to the bluetooth group so the backend can talk to BlueZ without root:

  sudo usermod -aG bluetooth $USER

  Verify with bluetoothctl show (adapter present) and systemctl status bluetooth.

  - bluez — provides bluetoothd and the bluetooth.service unit
  - libdbus-1-3 — D-Bus client runtime (already pulled in by base system, but explicit)
  - libsystemd0 — also part of base on systemd systems


  sudo apt install pi-bluetooth firmware-brcm80211
  sudo systemctl enable --now hciuart
  sudo systemctl restart bluetooth

    1. Stale GATT cache / prior connection still held — kill and reconnect:
  bluetoothctl disconnect <MAC>
  bluetoothctl remove <MAC>
  sudo systemctl restart bluetooth
  1. Remember: only one BLE central can hold the Meshtastic device. If your phone's Meshtastic app is connected, the Pi's subscribe will hang.
  2. BlueZ "experimental" features — btleplug on recent BlueZ sometimes needs experimental mode for reliable GATT. Edit /lib/systemd/system/bluetooth.service:
  ExecStart=/usr/libexec/bluetooth/bluetoothd -E
  2. Then sudo systemctl daemon-reload && sudo systemctl restart bluetooth.
  3. Pi Zero W UART HCI is slow/flaky under load — the onboard BT shares UART with GPIO and is notoriously marginal. Check dmesg for hci0 resets during the connect attempt. A USB BT 4.0+ dongle is the
  reliable fix.
  4. Pairing — Meshtastic BLE usually requires pairing with a PIN (shown on device screen). If unpaired, the subscribe to FromNum often times out because the characteristic requires an encrypted link. Pair
  first:
  bluetoothctl
  > scan on
  > pair <MAC>       # enter PIN from device
  > trust <MAC>
  > scan off
  4. Then retry from meshboard.
