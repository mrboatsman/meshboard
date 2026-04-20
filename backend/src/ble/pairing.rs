//! BLE pairing via BlueZ D-Bus agent.
//!
//! btleplug does not expose pairing. On Linux we use `bluer` to register a
//! short-lived D-Bus agent that supplies the user-provided PIN, then call
//! `Device::pair()`. btleplug continues to handle GATT once the bond exists.
//!
//! On non-Linux platforms this is a no-op — macOS/iOS handle pairing via the
//! OS keychain prompt automatically when a characteristic requires encryption.

use crate::error::AppError;

/// Ensure the device at `mac` is paired and trusted in BlueZ.
///
/// - `device_id` is btleplug's peripheral id (e.g. `hci0/dev_FD_EB_3D_46_8A_4A`).
/// - `pin` is the 6-digit code shown on the Meshtastic device screen, if one is
///   required. Firmware without a configured PIN pairs with "just works", so the
///   agent only returns the PIN if we were given one.
///
/// Idempotent: if the device is already paired+trusted, returns quickly.
#[cfg(target_os = "linux")]
pub async fn ensure_paired(device_id: &str, pin: Option<String>) -> Result<(), AppError> {
    use bluer::agent::{Agent, ReqError, RequestPasskey, RequestPinCode};
    use std::sync::Arc;

    let mac = parse_mac(device_id)
        .ok_or_else(|| AppError::Ble(format!("can't parse MAC from device id: {device_id}")))?;

    let session = bluer::Session::new()
        .await
        .map_err(|e| AppError::Ble(format!("bluer session: {e}")))?;

    let adapter = session
        .default_adapter()
        .await
        .map_err(|e| AppError::Ble(format!("bluer adapter: {e}")))?;

    let addr: bluer::Address = mac
        .parse()
        .map_err(|e| AppError::Ble(format!("parse MAC {mac}: {e}")))?;

    let device = adapter
        .device(addr)
        .map_err(|e| AppError::Ble(format!("bluer device lookup: {e}")))?;

    // Fast path: already paired. Still ensure trust so BlueZ auto-accepts
    // reconnects without prompting.
    let already_paired = device.is_paired().await.unwrap_or(false);
    if already_paired {
        let _ = device.set_trusted(true).await;
        return Ok(());
    }

    // Register a one-shot agent supplying the PIN / passkey. Both handlers
    // return the same value — BlueZ will call whichever matches the peer's
    // IO capability.
    let pin_shared = Arc::new(pin);
    let pin_for_pincode = pin_shared.clone();
    let pin_for_passkey = pin_shared.clone();

    let agent = Agent {
        request_default: true,
        request_pin_code: Some(Box::new(move |_req: RequestPinCode| {
            let pin = pin_for_pincode.clone();
            Box::pin(async move { pin.as_ref().clone().ok_or(ReqError::Rejected) })
        })),
        request_passkey: Some(Box::new(move |_req: RequestPasskey| {
            let pin = pin_for_passkey.clone();
            Box::pin(async move {
                pin.as_ref()
                    .as_deref()
                    .and_then(|s| s.parse::<u32>().ok())
                    .ok_or(ReqError::Rejected)
            })
        })),
        ..Default::default()
    };

    let _agent_handle = session
        .register_agent(agent)
        .await
        .map_err(|e| AppError::Ble(format!("register agent: {e}")))?;

    // Trigger pairing. Dropping `_agent_handle` at end of scope unregisters the
    // agent so we don't leave a stale default agent around.
    device
        .pair()
        .await
        .map_err(|e| AppError::Ble(format!("pair: {e}")))?;

    device
        .set_trusted(true)
        .await
        .map_err(|e| AppError::Ble(format!("set_trusted: {e}")))?;

    tracing::info!("Paired and trusted {mac}");
    Ok(())
}

#[cfg(not(target_os = "linux"))]
pub async fn ensure_paired(_device_id: &str, _pin: Option<String>) -> Result<(), AppError> {
    // Pairing is handled by the OS on macOS/iOS.
    Ok(())
}

/// Remove the BlueZ bond for `device_id` so the next connect triggers a fresh
/// pairing. Needed after a Meshtastic factory reset: the node wipes its bond
/// but BlueZ still holds stale keys, causing service discovery to hang.
#[cfg(target_os = "linux")]
pub async fn forget_bond(device_id: &str) -> Result<(), AppError> {
    let mac = parse_mac(device_id)
        .ok_or_else(|| AppError::Ble(format!("can't parse MAC from device id: {device_id}")))?;

    let session = bluer::Session::new()
        .await
        .map_err(|e| AppError::Ble(format!("bluer session: {e}")))?;

    let adapter = session
        .default_adapter()
        .await
        .map_err(|e| AppError::Ble(format!("bluer adapter: {e}")))?;

    let addr: bluer::Address = mac
        .parse()
        .map_err(|e| AppError::Ble(format!("parse MAC {mac}: {e}")))?;

    // remove_device tears down the bond and drops the cached GATT DB. If the
    // device was never known to BlueZ the call still succeeds.
    adapter
        .remove_device(addr)
        .await
        .map_err(|e| AppError::Ble(format!("remove_device: {e}")))?;

    tracing::info!("Removed BlueZ bond for {mac}");
    Ok(())
}

#[cfg(not(target_os = "linux"))]
pub async fn forget_bond(_device_id: &str) -> Result<(), AppError> {
    Err(AppError::Ble(
        "forget_bond is only supported on Linux (BlueZ). On macOS, use System Settings → Bluetooth → Forget This Device.".into(),
    ))
}

/// Extract a colon-delimited MAC from btleplug's Linux peripheral id format,
/// `hci0/dev_FD_EB_3D_46_8A_4A` → `FD:EB:3D:46:8A:4A`.
#[cfg(target_os = "linux")]
fn parse_mac(device_id: &str) -> Option<String> {
    let tail = device_id.rsplit_once("/dev_").map(|(_, t)| t).unwrap_or(device_id);
    let parts: Vec<&str> = tail.split('_').collect();
    if parts.len() == 6 && parts.iter().all(|p| p.len() == 2) {
        Some(parts.join(":"))
    } else {
        None
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::parse_mac;

    #[test]
    fn parses_btleplug_id() {
        assert_eq!(
            parse_mac("hci0/dev_FD_EB_3D_46_8A_4A").as_deref(),
            Some("FD:EB:3D:46:8A:4A")
        );
    }

    #[test]
    fn rejects_junk() {
        assert!(parse_mac("not-a-device").is_none());
    }
}
