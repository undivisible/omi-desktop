//! ponytail: BLE device manager via CoreBluetooth (macOS only).
//! Matches native BluetoothManager + DeviceConnection patterns.
//! Provides scan, connect, disconnect, and basic characteristic R/W.
//! OS-gated: macOS uses CoreBluetooth objc2 bindings, non-macos returns stubs.

use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex},
};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DeviceType {
    Omi,
    Friend,
    Frame,
    Bee,
    Fieldy,
    Plaud,
    Limitless,
    OpenGlass,
    Unknown,
}

const OMI_SERVICE: &str = "19b10000-e8f2-537e-4f6c-d104768a1214";
const OMI_IMAGE_DATA_STREAM_CHARACTERISTIC: &str = "19b10005-e8f2-537e-4f6c-d104768a1214";
const STORAGE_SERVICE: &str = "30295780-4301-eabd-2904-2849adfeae43";
const STORAGE_DATA_STREAM_CHARACTERISTIC: &str = "30295781-4301-eabd-2904-2849adfeae43";
const STORAGE_READ_CONTROL_CHARACTERISTIC: &str = "30295782-4301-eabd-2904-2849adfeae43";
const STORAGE_WIFI_CHARACTERISTIC: &str = "30295783-4301-eabd-2904-2849adfeae43";
const FRAME_SERVICE: &str = "7a230001-5475-a6a4-654c-8431f6ad49c4";
const PLAUD_SERVICE: &str = "00001910-0000-1000-8000-00805f9b34fb";
const BEE_SERVICE: &str = "03d5d5c4-a86c-11ee-9d89-8f2089a49e7e";
const FIELDY_SERVICE: &str = "4fafc201-1fb5-459e-8fcc-c5c9c331914b";
const FRIEND_SERVICE: &str = "1a3fd0e7-b1f3-ac9e-2e49-b647b2c4f8da";
const LIMITLESS_SERVICE: &str = "632de001-604c-446b-a80f-7963e950f3fb";
const DEVICE_INFO_SERVICE: &str = "0000180a-0000-1000-8000-00805f9b34fb";
const MODEL_NUMBER_CHARACTERISTIC: &str = "00002a24-0000-1000-8000-00805f9b34fb";
const FIRMWARE_REVISION_CHARACTERISTIC: &str = "00002a26-0000-1000-8000-00805f9b34fb";
const HARDWARE_REVISION_CHARACTERISTIC: &str = "00002a27-0000-1000-8000-00805f9b34fb";
const MANUFACTURER_NAME_CHARACTERISTIC: &str = "00002a29-0000-1000-8000-00805f9b34fb";

fn normalized_uuid(value: &str) -> String {
    let value = value.to_lowercase();
    if value.len() == 4 {
        format!("0000{value}-0000-1000-8000-00805f9b34fb")
    } else {
        value
    }
}

fn device_type(name: &str, services: &[String], has_plaud_manufacturer: bool) -> DeviceType {
    let name = name.to_lowercase();
    let has_service = |service| {
        services
            .iter()
            .any(|candidate| normalized_uuid(candidate) == service)
    };

    if name.contains("bee") || has_service(BEE_SERVICE) {
        DeviceType::Bee
    } else if has_plaud_manufacturer || name.starts_with("plaud") || has_service(PLAUD_SERVICE) {
        DeviceType::Plaud
    } else if matches!(name.as_str(), "compass" | "fieldy") || has_service(FIELDY_SERVICE) {
        DeviceType::Fieldy
    } else if name.starts_with("friend_") || has_service(FRIEND_SERVICE) {
        DeviceType::Friend
    } else if name.contains("limitless")
        || name.contains("pendant")
        || has_service(LIMITLESS_SERVICE)
    {
        DeviceType::Limitless
    } else if has_service(OMI_SERVICE) {
        DeviceType::Omi
    } else if has_service(FRAME_SERVICE) {
        DeviceType::Frame
    } else {
        DeviceType::Unknown
    }
}

fn is_open_glass_characteristic(service_uuid: &str, characteristic_uuid: &str) -> bool {
    normalized_uuid(service_uuid) == OMI_SERVICE
        && normalized_uuid(characteristic_uuid) == OMI_IMAGE_DATA_STREAM_CHARACTERISTIC
}

fn storage_command(file_number: u8, command: u8, offset: u32) -> [u8; 6] {
    let offset = offset.to_be_bytes();
    [
        command,
        file_number,
        offset[0],
        offset[1],
        offset[2],
        offset[3],
    ]
}

fn storage_file_lengths(bytes: &[u8]) -> Vec<i32> {
    bytes
        .chunks_exact(4)
        .map(|bytes| i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
        .collect()
}

fn wifi_setup_command(ssid: &str, password: &str) -> Result<Vec<u8>, String> {
    if ssid.is_empty() {
        return Err("Network name is required".to_string());
    }
    if ssid.chars().count() > 32 {
        return Err("Network name must be at most 32 characters".to_string());
    }
    let ssid = ssid.as_bytes();
    if ssid.len() > 32 {
        return Err("Network name is too long".to_string());
    }
    if password.is_empty() {
        return Err("Password is required".to_string());
    }
    if password.chars().count() < 8 {
        return Err("Password must be at least 8 characters".to_string());
    }
    if password.chars().count() > 63 {
        return Err("Password must be at most 63 characters".to_string());
    }
    let password = password.as_bytes();
    if password.len() > 63 {
        return Err("Password is too long".to_string());
    }

    let mut command = Vec::with_capacity(3 + ssid.len() + password.len());
    command.push(0x01);
    command.push(ssid.len() as u8);
    command.extend_from_slice(ssid);
    command.push(password.len() as u8);
    command.extend_from_slice(password);
    Ok(command)
}

fn wifi_error_message(code: u8) -> &'static str {
    match code {
        0x01 | 0x02 => "Internal error - please try again",
        0x03 => "Network name must be 1-32 characters",
        0x04 => "Password must be 8-63 characters",
        0x05 => "Previous sync session is still running",
        0xfe => "Your device does not support WiFi sync",
        _ => "Please update your device firmware",
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BtDevice {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub device_type: DeviceType,
    pub rssi: i32,
    pub model_number: Option<String>,
    pub firmware_revision: Option<String>,
    pub hardware_revision: Option<String>,
    pub manufacturer_name: Option<String>,
    pub connected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BleScanState {
    pub is_scanning: bool,
    pub devices: Vec<BtDevice>,
    pub bluetooth_state: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharacteristicRead {
    pub service_uuid: String,
    pub characteristic_uuid: String,
    pub data: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StorageTransferChunk {
    pub device_id: String,
    pub data: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WifiSyncSetupResult {
    pub success: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_code: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct WifiSyncStatus {
    pub device_id: String,
    pub status: u8,
}

static SCAN_STATE: Mutex<BleScanState> = Mutex::new(BleScanState {
    is_scanning: false,
    devices: vec![],
    bluetooth_state: String::new(),
});

static STORAGE_STREAM_STOPS: LazyLock<Mutex<HashMap<String, tokio::sync::oneshot::Sender<()>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

static WIFI_STATUS_STREAM_STOPS: LazyLock<
    Mutex<HashMap<String, tokio::sync::oneshot::Sender<()>>>,
> = LazyLock::new(|| Mutex::new(HashMap::new()));

fn mark_scan_stopped() {
    SCAN_STATE
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .is_scanning = false;
}

#[cfg(target_os = "macos")]
mod platform {
    use super::*;
    use btleplug::api::{
        Central, CentralState, Manager as _, Peripheral as _, ScanFilter, WriteType,
    };
    use btleplug::platform::{Adapter, Manager};
    use futures_util::StreamExt;
    use std::time::Duration;
    use tauri::Emitter;
    use tokio::sync::OnceCell;

    static ADAPTER: OnceCell<Adapter> = OnceCell::const_new();

    #[derive(Default)]
    struct DeviceInfo {
        model_number: Option<String>,
        firmware_revision: Option<String>,
        hardware_revision: Option<String>,
        manufacturer_name: Option<String>,
    }

    async fn adapter() -> Result<&'static Adapter, String> {
        ADAPTER
            .get_or_try_init(|| async {
                let manager = Manager::new().await.map_err(|error| error.to_string())?;
                manager
                    .adapters()
                    .await
                    .map_err(|error| error.to_string())?
                    .into_iter()
                    .next()
                    .ok_or_else(|| "No Bluetooth adapter found".to_string())
            })
            .await
    }

    fn bluetooth_state(state: CentralState) -> String {
        match state {
            CentralState::PoweredOn => "poweredOn",
            CentralState::PoweredOff => "poweredOff",
            CentralState::Unknown => "unknown",
        }
        .to_string()
    }

    async fn peripheral(device_id: &str) -> Result<btleplug::platform::Peripheral, String> {
        adapter()
            .await?
            .peripherals()
            .await
            .map_err(|error| error.to_string())?
            .into_iter()
            .find(|peripheral| peripheral.id().to_string() == device_id)
            .ok_or_else(|| format!("Device {device_id} is no longer available"))
    }

    fn update_connection(
        device_id: &str,
        connected: bool,
        device_type: Option<DeviceType>,
        device_info: Option<DeviceInfo>,
    ) -> Result<(), String> {
        let mut state = SCAN_STATE
            .lock()
            .map_err(|_| "Bluetooth state is unavailable".to_string())?;
        let device = state
            .devices
            .iter_mut()
            .find(|device| device.id == device_id)
            .ok_or_else(|| format!("Device {device_id} not found"))?;
        device.connected = connected;
        if let Some(device_type) = device_type {
            device.device_type = device_type;
        }
        if let Some(device_info) = device_info {
            device.model_number = device_info.model_number;
            device.firmware_revision = device_info.firmware_revision;
            device.hardware_revision = device_info.hardware_revision;
            device.manufacturer_name = device_info.manufacturer_name;
        }
        Ok(())
    }

    pub(super) fn decode_device_info(bytes: Vec<u8>) -> Option<String> {
        String::from_utf8(bytes)
            .ok()
            .map(|value| value.trim_matches(char::from(0)).trim().to_string())
            .filter(|value| !value.is_empty())
    }

    async fn read_device_info_value(
        peripheral: &btleplug::platform::Peripheral,
        characteristic_uuid: &str,
    ) -> Option<String> {
        let characteristic = peripheral
            .characteristics()
            .into_iter()
            .find(|characteristic| {
                characteristic.service_uuid.to_string().to_lowercase() == DEVICE_INFO_SERVICE
                    && characteristic.uuid.to_string().to_lowercase() == characteristic_uuid
            })?;
        peripheral
            .read(&characteristic)
            .await
            .ok()
            .and_then(decode_device_info)
    }

    async fn read_device_info(peripheral: &btleplug::platform::Peripheral) -> DeviceInfo {
        DeviceInfo {
            model_number: read_device_info_value(peripheral, MODEL_NUMBER_CHARACTERISTIC).await,
            firmware_revision: read_device_info_value(peripheral, FIRMWARE_REVISION_CHARACTERISTIC)
                .await,
            hardware_revision: read_device_info_value(peripheral, HARDWARE_REVISION_CHARACTERISTIC)
                .await,
            manufacturer_name: read_device_info_value(peripheral, MANUFACTURER_NAME_CHARACTERISTIC)
                .await,
        }
    }

    fn is_open_glass(peripheral: &btleplug::platform::Peripheral) -> bool {
        peripheral.characteristics().iter().any(|characteristic| {
            is_open_glass_characteristic(
                &characteristic.service_uuid.to_string(),
                &characteristic.uuid.to_string(),
            )
        })
    }

    pub(super) fn encode_bytes(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    pub async fn scan(app: tauri::AppHandle) -> Result<(), String> {
        let adapter = adapter().await?;
        let bluetooth_state = adapter
            .adapter_state()
            .await
            .map(bluetooth_state)
            .unwrap_or_else(|_| "unknown".to_string());
        if bluetooth_state != "poweredOn" {
            let mut state = SCAN_STATE.lock().unwrap_or_else(|error| error.into_inner());
            state.is_scanning = false;
            state.bluetooth_state = bluetooth_state.clone();
            return Err(format!("Bluetooth is {bluetooth_state}"));
        }

        {
            let mut state = SCAN_STATE.lock().unwrap_or_else(|error| error.into_inner());
            state.is_scanning = true;
            state.bluetooth_state = bluetooth_state;
            state.devices.clear();
        }
        app.emit("ble-scan-started", ())
            .map_err(|error| error.to_string())?;
        if let Err(error) = adapter.start_scan(ScanFilter::default()).await {
            SCAN_STATE
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .is_scanning = false;
            return Err(error.to_string());
        }
        tokio::time::sleep(Duration::from_secs(4)).await;

        if !SCAN_STATE
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .is_scanning
        {
            return Ok(());
        }

        let peripherals = adapter.peripherals().await;
        let _ = adapter.stop_scan().await;
        if !SCAN_STATE
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .is_scanning
        {
            return Ok(());
        }
        let peripherals = peripherals.map_err(|error| error.to_string())?;
        let mut devices = Vec::new();
        for peripheral in peripherals {
            let Ok(Some(properties)) = peripheral.properties().await else {
                continue;
            };
            let name = properties
                .local_name
                .or(properties.advertisement_name)
                .unwrap_or_default();
            let services = properties
                .services
                .into_iter()
                .map(|service| service.to_string())
                .collect::<Vec<_>>();
            let device_type = device_type(
                &name,
                &services,
                properties
                    .manufacturer_data
                    .get(&93)
                    .is_some_and(|data| !data.is_empty()),
            );
            if device_type == DeviceType::Unknown {
                continue;
            }
            let device = BtDevice {
                id: peripheral.id().to_string(),
                name: if name.is_empty() {
                    format!("{device_type:?}")
                } else {
                    name
                },
                device_type,
                rssi: properties.rssi.map(i32::from).unwrap_or_default(),
                model_number: None,
                firmware_revision: None,
                hardware_revision: None,
                manufacturer_name: None,
                connected: peripheral.is_connected().await.unwrap_or(false),
            };
            app.emit("ble-device-discovered", &device)
                .map_err(|error| error.to_string())?;
            devices.push(device);
        }
        devices.sort_by_key(|device| std::cmp::Reverse(device.rssi));
        let devices = {
            let mut state = SCAN_STATE.lock().unwrap_or_else(|error| error.into_inner());
            state.is_scanning = false;
            state.devices = devices;
            state.devices.clone()
        };
        app.emit("ble-scan-finished", devices)
            .map_err(|error| error.to_string())
    }

    pub async fn stop_scan() -> Result<(), String> {
        adapter()
            .await?
            .stop_scan()
            .await
            .map_err(|error| error.to_string())?;
        mark_scan_stopped();
        Ok(())
    }

    pub async fn connect(device_id: &str) -> Result<(), String> {
        let peripheral = peripheral(device_id).await?;
        if !peripheral
            .is_connected()
            .await
            .map_err(|error| error.to_string())?
        {
            peripheral
                .connect()
                .await
                .map_err(|error| error.to_string())?;
        }
        peripheral
            .discover_services()
            .await
            .map_err(|error| error.to_string())?;
        let device_info = read_device_info(&peripheral).await;
        let device_type = is_open_glass(&peripheral).then_some(DeviceType::OpenGlass);
        update_connection(device_id, true, device_type, Some(device_info))
    }

    pub async fn disconnect(device_id: &str) -> Result<(), String> {
        let peripheral = peripheral(device_id).await?;
        if peripheral
            .is_connected()
            .await
            .map_err(|error| error.to_string())?
        {
            peripheral
                .disconnect()
                .await
                .map_err(|error| error.to_string())?;
        }
        update_connection(device_id, false, None, None)
    }

    pub async fn read_characteristic(
        device_id: &str,
        service_uuid: &str,
        characteristic_uuid: &str,
    ) -> CharacteristicRead {
        let result = async {
            let peripheral = peripheral(device_id).await?;
            if !peripheral
                .is_connected()
                .await
                .map_err(|error| error.to_string())?
            {
                return Err("Device is not connected".to_string());
            }
            peripheral
                .discover_services()
                .await
                .map_err(|error| error.to_string())?;
            let service_uuid = normalized_uuid(service_uuid);
            let characteristic_uuid = normalized_uuid(characteristic_uuid);
            let characteristic = peripheral
                .characteristics()
                .into_iter()
                .find(|characteristic| {
                    characteristic.service_uuid.to_string().to_lowercase() == service_uuid
                        && characteristic.uuid.to_string().to_lowercase() == characteristic_uuid
                })
                .ok_or_else(|| format!("Characteristic {characteristic_uuid} was not found"))?;
            let bytes = peripheral
                .read(&characteristic)
                .await
                .map_err(|error| error.to_string())?;
            Ok::<String, String>(encode_bytes(&bytes))
        }
        .await;
        match result {
            Ok(data) => CharacteristicRead {
                service_uuid: service_uuid.to_string(),
                characteristic_uuid: characteristic_uuid.to_string(),
                data: Some(data),
                error: None,
            },
            Err(error) => CharacteristicRead {
                service_uuid: service_uuid.to_string(),
                characteristic_uuid: characteristic_uuid.to_string(),
                data: None,
                error: Some(error),
            },
        }
    }

    pub async fn write_storage_command(
        device_id: &str,
        file_number: u8,
        command: u8,
        offset: u32,
    ) -> Result<(), String> {
        let peripheral = peripheral(device_id).await?;
        if !peripheral
            .is_connected()
            .await
            .map_err(|error| error.to_string())?
        {
            return Err("Device is not connected".to_string());
        }
        peripheral
            .discover_services()
            .await
            .map_err(|error| error.to_string())?;
        let characteristic = peripheral
            .characteristics()
            .into_iter()
            .find(|characteristic| {
                characteristic.service_uuid.to_string().to_lowercase() == STORAGE_SERVICE
                    && characteristic.uuid.to_string().to_lowercase()
                        == STORAGE_DATA_STREAM_CHARACTERISTIC
            })
            .ok_or_else(|| "Storage data stream is not available on this device".to_string())?;
        peripheral
            .write(
                &characteristic,
                &storage_command(file_number, command, offset),
                WriteType::WithResponse,
            )
            .await
            .map_err(|error| error.to_string())
    }

    pub async fn read_storage_list(device_id: &str) -> Result<Vec<i32>, String> {
        let peripheral = peripheral(device_id).await?;
        if !peripheral
            .is_connected()
            .await
            .map_err(|error| error.to_string())?
        {
            return Err("Device is not connected".to_string());
        }
        peripheral
            .discover_services()
            .await
            .map_err(|error| error.to_string())?;
        let characteristic = peripheral
            .characteristics()
            .into_iter()
            .find(|characteristic| {
                characteristic.service_uuid.to_string().to_lowercase() == STORAGE_SERVICE
                    && characteristic.uuid.to_string().to_lowercase()
                        == STORAGE_READ_CONTROL_CHARACTERISTIC
            })
            .ok_or_else(|| "Storage read control is not available on this device".to_string())?;
        peripheral
            .read(&characteristic)
            .await
            .map(|bytes| storage_file_lengths(&bytes))
            .map_err(|error| error.to_string())
    }

    async fn wifi_characteristic(
        device_id: &str,
    ) -> Result<
        (
            btleplug::platform::Peripheral,
            btleplug::api::Characteristic,
        ),
        String,
    > {
        let peripheral = peripheral(device_id).await?;
        if !peripheral
            .is_connected()
            .await
            .map_err(|error| error.to_string())?
        {
            return Err("Device is not connected".to_string());
        }
        peripheral
            .discover_services()
            .await
            .map_err(|error| error.to_string())?;
        let characteristic = peripheral
            .characteristics()
            .into_iter()
            .find(|characteristic| {
                characteristic.service_uuid.to_string().to_lowercase() == STORAGE_SERVICE
                    && characteristic.uuid.to_string().to_lowercase() == STORAGE_WIFI_CHARACTERISTIC
            })
            .ok_or_else(|| "WiFi sync is not available on this device".to_string())?;
        Ok((peripheral, characteristic))
    }

    pub async fn setup_wifi_sync(
        device_id: &str,
        ssid: &str,
        password: &str,
    ) -> Result<WifiSyncSetupResult, String> {
        let command = match wifi_setup_command(ssid, password) {
            Ok(command) => command,
            Err(error_message) => {
                return Ok(WifiSyncSetupResult {
                    success: false,
                    error_code: None,
                    error_message: Some(error_message),
                });
            }
        };
        let (peripheral, characteristic) = wifi_characteristic(device_id).await?;
        let mut notifications = peripheral
            .notifications()
            .await
            .map_err(|error| error.to_string())?;
        peripheral
            .subscribe(&characteristic)
            .await
            .map_err(|error| error.to_string())?;
        let write_result = peripheral
            .write(&characteristic, &command, WriteType::WithResponse)
            .await
            .map_err(|error| error.to_string());
        if let Err(error) = write_result {
            let _ = peripheral.unsubscribe(&characteristic).await;
            return Err(error);
        }
        let response = tokio::time::timeout(Duration::from_secs(5), async {
            while let Some(notification) = notifications.next().await {
                if notification.uuid == characteristic.uuid {
                    return notification.value.first().copied();
                }
            }
            None
        })
        .await;
        let _ = peripheral.unsubscribe(&characteristic).await;
        Ok(match response {
            Ok(Some(0)) => WifiSyncSetupResult {
                success: true,
                error_code: None,
                error_message: None,
            },
            Ok(Some(code)) => WifiSyncSetupResult {
                success: false,
                error_code: Some(code),
                error_message: Some(wifi_error_message(code).to_string()),
            },
            _ => WifiSyncSetupResult {
                success: false,
                error_code: None,
                error_message: Some("Device did not respond - please try again".to_string()),
            },
        })
    }

    pub async fn write_wifi_command(device_id: &str, command: u8) -> Result<(), String> {
        let (peripheral, characteristic) = wifi_characteristic(device_id).await?;
        peripheral
            .write(&characteristic, &[command], WriteType::WithResponse)
            .await
            .map_err(|error| error.to_string())
    }

    pub async fn start_wifi_status_stream(
        app: tauri::AppHandle,
        device_id: &str,
    ) -> Result<(), String> {
        let (peripheral, characteristic) = wifi_characteristic(device_id).await?;
        let (stop_sender, mut stop_receiver) = tokio::sync::oneshot::channel();
        {
            let mut streams = WIFI_STATUS_STREAM_STOPS
                .lock()
                .map_err(|_| "BLE WiFi status stream state is unavailable".to_string())?;
            if streams.contains_key(device_id) {
                return Err("WiFi status stream is already active for this device".to_string());
            }
            streams.insert(device_id.to_string(), stop_sender);
        }
        let mut notifications = match peripheral.notifications().await {
            Ok(notifications) => notifications,
            Err(error) => {
                WIFI_STATUS_STREAM_STOPS
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .remove(device_id);
                return Err(error.to_string());
            }
        };
        if let Err(error) = peripheral.subscribe(&characteristic).await {
            WIFI_STATUS_STREAM_STOPS
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .remove(device_id);
            return Err(error.to_string());
        }
        let device_id = device_id.to_string();
        let characteristic_uuid = characteristic.uuid;
        tauri::async_runtime::spawn(async move {
            loop {
                tokio::select! {
                    _ = &mut stop_receiver => break,
                    notification = notifications.next() => {
                        let Some(notification) = notification else { break };
                        if notification.uuid == characteristic_uuid {
                            if let Some(status) = notification.value.first() {
                                let _ = app.emit("ble-wifi-status", WifiSyncStatus {
                                    device_id: device_id.clone(),
                                    status: *status,
                                });
                            }
                        }
                    }
                }
            }
            let _ = peripheral.unsubscribe(&characteristic).await;
            WIFI_STATUS_STREAM_STOPS
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .remove(&device_id);
        });
        Ok(())
    }

    pub async fn stop_wifi_status_stream(device_id: &str) -> Result<(), String> {
        WIFI_STATUS_STREAM_STOPS
            .lock()
            .map_err(|_| "BLE WiFi status stream state is unavailable".to_string())?
            .remove(device_id)
            .ok_or_else(|| "WiFi status stream is not active for this device".to_string())?
            .send(())
            .map_err(|_| "WiFi status stream has already stopped".to_string())
    }

    pub async fn start_storage_stream(
        app: tauri::AppHandle,
        device_id: &str,
    ) -> Result<(), String> {
        let peripheral = peripheral(device_id).await?;
        if !peripheral
            .is_connected()
            .await
            .map_err(|error| error.to_string())?
        {
            return Err("Device is not connected".to_string());
        }
        peripheral
            .discover_services()
            .await
            .map_err(|error| error.to_string())?;
        let characteristic = peripheral
            .characteristics()
            .into_iter()
            .find(|characteristic| {
                characteristic.service_uuid.to_string().to_lowercase() == STORAGE_SERVICE
                    && characteristic.uuid.to_string().to_lowercase()
                        == STORAGE_DATA_STREAM_CHARACTERISTIC
            })
            .ok_or_else(|| "Storage data stream is not available on this device".to_string())?;
        let (stop_sender, mut stop_receiver) = tokio::sync::oneshot::channel();
        {
            let mut streams = STORAGE_STREAM_STOPS
                .lock()
                .map_err(|_| "BLE storage stream state is unavailable".to_string())?;
            if streams.contains_key(device_id) {
                return Err("Storage stream is already active for this device".to_string());
            }
            streams.insert(device_id.to_string(), stop_sender);
        }
        let mut notifications = match peripheral.notifications().await {
            Ok(notifications) => notifications,
            Err(error) => {
                STORAGE_STREAM_STOPS
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .remove(device_id);
                return Err(error.to_string());
            }
        };
        if let Err(error) = peripheral.subscribe(&characteristic).await {
            STORAGE_STREAM_STOPS
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .remove(device_id);
            return Err(error.to_string());
        }
        let device_id = device_id.to_string();
        let characteristic_uuid = characteristic.uuid;
        tauri::async_runtime::spawn(async move {
            loop {
                tokio::select! {
                    _ = &mut stop_receiver => break,
                    notification = notifications.next() => {
                        let Some(notification) = notification else { break };
                        if notification.uuid == characteristic_uuid {
                            let _ = app.emit("ble-storage-data", StorageTransferChunk {
                                device_id: device_id.clone(),
                                data: encode_bytes(&notification.value),
                            });
                        }
                    }
                }
            }
            STORAGE_STREAM_STOPS
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .remove(&device_id);
        });
        Ok(())
    }

    pub async fn stop_storage_stream(device_id: &str) -> Result<(), String> {
        let stop_sender = STORAGE_STREAM_STOPS
            .lock()
            .map_err(|_| "BLE storage stream state is unavailable".to_string())?
            .remove(device_id)
            .ok_or_else(|| "Storage stream is not active for this device".to_string())?;
        let _ = stop_sender.send(());
        let peripheral = peripheral(device_id).await?;
        let characteristic = peripheral
            .characteristics()
            .into_iter()
            .find(|characteristic| {
                characteristic.service_uuid.to_string().to_lowercase() == STORAGE_SERVICE
                    && characteristic.uuid.to_string().to_lowercase()
                        == STORAGE_DATA_STREAM_CHARACTERISTIC
            })
            .ok_or_else(|| "Storage data stream is not available on this device".to_string())?;
        peripheral
            .unsubscribe(&characteristic)
            .await
            .map_err(|error| error.to_string())
    }
}

#[tauri::command]
pub fn ble_get_state() -> BleScanState {
    SCAN_STATE.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

#[tauri::command]
#[cfg(target_os = "macos")]
pub async fn ble_start_scan(app: tauri::AppHandle) -> Result<(), String> {
    platform::scan(app).await
}

#[tauri::command]
#[cfg(not(target_os = "macos"))]
pub fn ble_start_scan(_app: tauri::AppHandle) -> Result<(), String> {
    Err("BLE scanning requires macOS (CoreBluetooth)".into())
}

#[tauri::command]
#[cfg(target_os = "macos")]
pub async fn ble_stop_scan() -> Result<(), String> {
    platform::stop_scan().await
}

#[tauri::command]
#[cfg(not(target_os = "macos"))]
pub fn ble_stop_scan() -> Result<(), String> {
    mark_scan_stopped();
    Ok(())
}

#[tauri::command]
#[cfg(target_os = "macos")]
pub async fn ble_connect(device_id: String) -> Result<(), String> {
    platform::connect(&device_id).await
}

#[tauri::command]
#[cfg(not(target_os = "macos"))]
pub fn ble_connect(_device_id: String) -> Result<(), String> {
    Err("BLE connection requires macOS".into())
}

#[tauri::command]
#[cfg(target_os = "macos")]
pub async fn ble_disconnect(device_id: String) -> Result<(), String> {
    platform::disconnect(&device_id).await
}

#[tauri::command]
#[cfg(not(target_os = "macos"))]
pub fn ble_disconnect(_device_id: String) -> Result<(), String> {
    Err("BLE connection requires macOS".into())
}

#[tauri::command]
#[cfg(target_os = "macos")]
pub async fn ble_read_characteristic(
    device_id: String,
    service_uuid: String,
    characteristic_uuid: String,
) -> CharacteristicRead {
    platform::read_characteristic(&device_id, &service_uuid, &characteristic_uuid).await
}

#[tauri::command]
#[cfg(not(target_os = "macos"))]
pub fn ble_read_characteristic(
    _device_id: String,
    service_uuid: String,
    characteristic_uuid: String,
) -> CharacteristicRead {
    CharacteristicRead {
        service_uuid,
        characteristic_uuid,
        data: None,
        error: Some("BLE not available on this platform".into()),
    }
}

#[tauri::command]
#[cfg(target_os = "macos")]
pub async fn ble_write_storage_command(
    device_id: String,
    file_number: u8,
    command: u8,
    offset: u32,
) -> Result<(), String> {
    platform::write_storage_command(&device_id, file_number, command, offset).await
}

#[tauri::command]
#[cfg(target_os = "macos")]
pub async fn ble_setup_wifi_sync(
    device_id: String,
    ssid: String,
    password: String,
) -> Result<WifiSyncSetupResult, String> {
    platform::setup_wifi_sync(&device_id, &ssid, &password).await
}

#[tauri::command]
#[cfg(not(target_os = "macos"))]
pub fn ble_setup_wifi_sync(
    _device_id: String,
    _ssid: String,
    _password: String,
) -> Result<WifiSyncSetupResult, String> {
    Err("BLE WiFi sync requires macOS".into())
}

#[tauri::command]
#[cfg(target_os = "macos")]
pub async fn ble_start_wifi_sync(device_id: String) -> Result<(), String> {
    platform::write_wifi_command(&device_id, 0x02).await
}

#[tauri::command]
#[cfg(not(target_os = "macos"))]
pub fn ble_start_wifi_sync(_device_id: String) -> Result<(), String> {
    Err("BLE WiFi sync requires macOS".into())
}

#[tauri::command]
#[cfg(target_os = "macos")]
pub async fn ble_stop_wifi_sync(device_id: String) -> Result<(), String> {
    platform::write_wifi_command(&device_id, 0x03).await
}

#[tauri::command]
#[cfg(not(target_os = "macos"))]
pub fn ble_stop_wifi_sync(_device_id: String) -> Result<(), String> {
    Err("BLE WiFi sync requires macOS".into())
}

#[tauri::command]
#[cfg(target_os = "macos")]
pub async fn ble_start_wifi_status_stream(
    app: tauri::AppHandle,
    device_id: String,
) -> Result<(), String> {
    platform::start_wifi_status_stream(app, &device_id).await
}

#[tauri::command]
#[cfg(not(target_os = "macos"))]
pub fn ble_start_wifi_status_stream(
    _app: tauri::AppHandle,
    _device_id: String,
) -> Result<(), String> {
    Err("BLE WiFi sync requires macOS".into())
}

#[tauri::command]
#[cfg(target_os = "macos")]
pub async fn ble_stop_wifi_status_stream(device_id: String) -> Result<(), String> {
    platform::stop_wifi_status_stream(&device_id).await
}

#[tauri::command]
#[cfg(not(target_os = "macos"))]
pub fn ble_stop_wifi_status_stream(_device_id: String) -> Result<(), String> {
    Err("BLE WiFi sync requires macOS".into())
}

#[tauri::command]
#[cfg(target_os = "macos")]
pub async fn ble_read_storage_list(device_id: String) -> Result<Vec<i32>, String> {
    platform::read_storage_list(&device_id).await
}

#[tauri::command]
#[cfg(not(target_os = "macos"))]
pub fn ble_read_storage_list(_device_id: String) -> Result<Vec<i32>, String> {
    Err("BLE storage transfer requires macOS".into())
}

#[tauri::command]
#[cfg(target_os = "macos")]
pub async fn ble_start_storage_stream(
    app: tauri::AppHandle,
    device_id: String,
) -> Result<(), String> {
    platform::start_storage_stream(app, &device_id).await
}

#[tauri::command]
#[cfg(not(target_os = "macos"))]
pub fn ble_start_storage_stream(_app: tauri::AppHandle, _device_id: String) -> Result<(), String> {
    Err("BLE storage transfer requires macOS".into())
}

#[tauri::command]
#[cfg(target_os = "macos")]
pub async fn ble_stop_storage_stream(device_id: String) -> Result<(), String> {
    platform::stop_storage_stream(&device_id).await
}

#[tauri::command]
#[cfg(not(target_os = "macos"))]
pub fn ble_stop_storage_stream(_device_id: String) -> Result<(), String> {
    Err("BLE storage transfer requires macOS".into())
}

#[tauri::command]
#[cfg(not(target_os = "macos"))]
pub fn ble_write_storage_command(
    _device_id: String,
    _file_number: u8,
    _command: u8,
    _offset: u32,
) -> Result<(), String> {
    Err("BLE storage transfer requires macOS".into())
}

#[tauri::command]
pub fn ble_list_devices() -> Vec<BtDevice> {
    SCAN_STATE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .devices
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_supported_devices_from_advertisements() {
        assert_eq!(
            device_type("", &[OMI_SERVICE.to_string()], false),
            DeviceType::Omi
        );
        assert_eq!(device_type("Compass", &[], false), DeviceType::Fieldy);
        assert_eq!(device_type("", &[], true), DeviceType::Plaud);
    }

    #[test]
    fn normalizes_short_bluetooth_uuids() {
        assert_eq!(
            normalized_uuid("180f"),
            "0000180f-0000-1000-8000-00805f9b34fb"
        );
    }

    #[test]
    fn identifies_openglass_from_its_image_stream_protocol() {
        assert!(is_open_glass_characteristic(
            OMI_SERVICE,
            OMI_IMAGE_DATA_STREAM_CHARACTERISTIC
        ));
        assert!(!is_open_glass_characteristic(
            OMI_SERVICE,
            FIRMWARE_REVISION_CHARACTERISTIC
        ));
    }

    #[test]
    fn encodes_characteristic_bytes_as_hex() {
        assert_eq!(platform::encode_bytes(&[0, 15, 255]), "000fff");
    }

    #[test]
    fn encodes_storage_transfer_commands_with_a_big_endian_offset() {
        assert_eq!(
            storage_command(1, 0, 0x1020_3040),
            [0, 1, 0x10, 0x20, 0x30, 0x40]
        );
    }

    #[test]
    fn decodes_storage_file_lengths_as_little_endian_i32_values() {
        assert_eq!(
            storage_file_lengths(&[1, 0, 0, 0, 255, 255, 255, 255, 7]),
            vec![1, -1]
        );
    }

    #[test]
    fn encodes_wifi_setup_with_the_firmware_packet_layout() {
        assert_eq!(
            wifi_setup_command("omi", "password").unwrap(),
            vec![0x01, 3, b'o', b'm', b'i', 8, b'p', b'a', b's', b's', b'w', b'o', b'r', b'd']
        );
    }

    #[test]
    fn rejects_wifi_credentials_that_do_not_fit_the_protocol() {
        assert_eq!(
            wifi_setup_command("omi", "short").unwrap_err(),
            "Password must be at least 8 characters"
        );
    }

    #[test]
    fn rejects_wifi_passwords_that_meet_byte_length_but_not_character_length() {
        assert_eq!(
            wifi_setup_command("omi", "😀😀").unwrap_err(),
            "Password must be at least 8 characters"
        );
    }

    #[test]
    fn reports_firmware_wifi_setup_failures() {
        assert_eq!(wifi_error_message(0x04), "Password must be 8-63 characters");
    }

    #[test]
    fn omits_absent_wifi_setup_errors_from_tauri_responses() {
        assert_eq!(
            serde_json::to_value(WifiSyncSetupResult {
                success: true,
                error_code: None,
                error_message: None,
            })
            .unwrap(),
            serde_json::json!({ "success": true })
        );
    }

    #[test]
    fn decodes_trimmed_device_information() {
        assert_eq!(
            platform::decode_device_info(b" Omi 2.1.1\0".to_vec()),
            Some("Omi 2.1.1".to_string())
        );
        assert_eq!(platform::decode_device_info(vec![0, 0]), None);
    }

    #[test]
    fn stopping_scan_clears_the_scan_state() {
        SCAN_STATE.lock().unwrap().is_scanning = true;
        mark_scan_stopped();
        assert!(!SCAN_STATE.lock().unwrap().is_scanning);
    }
}
