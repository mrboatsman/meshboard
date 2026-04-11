//! BLE device scanner for discovering Meshtastic peripherals.

use std::time::Duration;

use btleplug::api::{Central, Manager as _, Peripheral as _, ScanFilter};
use btleplug::platform::{Adapter, Manager, Peripheral};
use uuid::Uuid;

use crate::error::AppError;

/// Meshtastic BLE service UUID.
pub const MESHTASTIC_SERVICE_UUID: Uuid =
    Uuid::from_u128(0x6ba1b218_15a8_461f_9fa8_5dcae273eafd);

/// A BLE device discovered during scanning.
#[derive(Debug, Clone)]
pub struct DiscoveredDevice {
    pub id: String,
    pub name: Option<String>,
    pub rssi: Option<i16>,
    /// The btleplug peripheral handle, kept so we can connect to it later.
    pub peripheral: Peripheral,
}

/// Get the first available BLE adapter.
pub async fn get_adapter() -> Result<Adapter, AppError> {
    let manager =
        Manager::new().await.map_err(|e| AppError::Ble(format!("BLE manager init: {e}")))?;
    let adapters = manager
        .adapters()
        .await
        .map_err(|e| AppError::Ble(format!("listing adapters: {e}")))?;
    adapters
        .into_iter()
        .next()
        .ok_or_else(|| AppError::Ble("no BLE adapters found".into()))
}

/// Scan for Meshtastic BLE peripherals.
///
/// Scans for `duration` and returns all peripherals advertising the Meshtastic service UUID.
pub async fn scan_for_devices(
    adapter: &Adapter,
    duration: Duration,
) -> Result<Vec<DiscoveredDevice>, AppError> {
    adapter
        .start_scan(ScanFilter {
            services: vec![MESHTASTIC_SERVICE_UUID],
        })
        .await
        .map_err(|e| AppError::Ble(format!("start scan: {e}")))?;

    tokio::time::sleep(duration).await;

    adapter
        .stop_scan()
        .await
        .map_err(|e| AppError::Ble(format!("stop scan: {e}")))?;

    let peripherals = adapter
        .peripherals()
        .await
        .map_err(|e| AppError::Ble(format!("listing peripherals: {e}")))?;

    let mut devices = Vec::new();
    for p in peripherals {
        let props = p
            .properties()
            .await
            .map_err(|e| AppError::Ble(format!("peripheral properties: {e}")))?;

        if let Some(props) = props {
            // Only include devices advertising the Meshtastic service.
            if props.services.contains(&MESHTASTIC_SERVICE_UUID) {
                devices.push(DiscoveredDevice {
                    id: p.id().to_string(),
                    name: props.local_name,
                    rssi: props.rssi,
                    peripheral: p,
                });
            }
        }
    }

    Ok(devices)
}

/// Find a specific peripheral by its ID string on the given adapter.
pub async fn find_peripheral_by_id(
    adapter: &Adapter,
    device_id: &str,
) -> Result<Option<Peripheral>, AppError> {
    let peripherals = adapter
        .peripherals()
        .await
        .map_err(|e| AppError::Ble(format!("listing peripherals: {e}")))?;

    for p in peripherals {
        if p.id().to_string() == device_id {
            return Ok(Some(p));
        }
    }
    Ok(None)
}
