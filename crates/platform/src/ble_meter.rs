//! Native Windows WinRT Bluetooth LE reader for Nanshuo DLT645 electricity meters
//! and Mijia (`MJWSD06MMC`) indoor temperature/humidity sensors.
use smooth_core::meter;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};
use windows::core::{GUID, Ref};
use windows::Devices::Bluetooth::Advertisement::{
    BluetoothLEAdvertisementReceivedEventArgs, BluetoothLEAdvertisementWatcher, BluetoothLEScanningMode,
};
use windows::Devices::Bluetooth::GenericAttributeProfile::{
    GattCharacteristic, GattClientCharacteristicConfigurationDescriptorValue, GattCommunicationStatus,
    GattDeviceService, GattValueChangedEventArgs, GattWriteOption,
};
use windows::Devices::Bluetooth::{BluetoothAddressType, BluetoothCacheMode, BluetoothLEDevice};
use windows::Foundation::TypedEventHandler;
use windows::Storage::Streams::{DataReader, DataWriter, IBuffer};
use windows::Win32::Security::Cryptography::{
    BCryptCloseAlgorithmProvider, BCryptDecrypt, BCryptDestroyKey, BCryptGenerateSymmetricKey,
    BCryptOpenAlgorithmProvider, BCryptSetProperty, BCRYPT_AES_ALGORITHM, BCRYPT_ALG_HANDLE,
    BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO, BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO_VERSION,
    BCRYPT_CHAINING_MODE, BCRYPT_CHAIN_MODE_CCM, BCRYPT_FLAGS, BCRYPT_KEY_HANDLE,
    BCRYPT_OPEN_ALGORITHM_PROVIDER_FLAGS,
};
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

const NANSHUO_SERVICE: GUID = GUID::from_u128(0x0000fff0_0000_1000_8000_00805f9b34fb);
const NANSHUO_WRITE: GUID = GUID::from_u128(0x0000fff1_0000_1000_8000_00805f9b34fb);
const NANSHUO_NOTIFY: GUID = GUID::from_u128(0x0000fff2_0000_1000_8000_00805f9b34fb);

const MIJIA_SERVICE: GUID = GUID::from_u128(0xebe0ccb0_7a0a_4b0c_8a1a_6ff2997da3a6);
const MIJIA_READING: GUID = GUID::from_u128(0xebe0ccc1_7a0a_4b0c_8a1a_6ff2997da3a6);

/// Serialize BLE GATT access so meter polls and indoor sensor reads never contend on the adapter.
static BLE_LOCK: Mutex<()> = Mutex::new(());

fn ensure_winrt() {
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }
}

fn read_ibuffer(buf: &IBuffer) -> Result<Vec<u8>, String> {
    let len = buf.Length().map_err(|e| format!("BLE buffer length failed: {e}"))? as usize;
    if len == 0 {
        return Ok(vec![]);
    }
    let reader = DataReader::FromBuffer(buf).map_err(|e| format!("BLE DataReader failed: {e}"))?;
    let mut out = vec![0u8; len];
    reader.ReadBytes(&mut out).map_err(|e| format!("BLE ReadBytes failed: {e}"))?;
    Ok(out)
}

fn write_ibuffer(bytes: &[u8]) -> Result<IBuffer, String> {
    let writer = DataWriter::new().map_err(|e| format!("BLE DataWriter failed: {e}"))?;
    writer.WriteBytes(bytes).map_err(|e| format!("BLE WriteBytes failed: {e}"))?;
    writer.DetachBuffer().map_err(|e| format!("BLE DetachBuffer failed: {e}"))
}

/// Briefly watch BLE advertisements so Windows populates its BLE cache and reports the address type.
/// When `connectable_only` is true, ignores non-connectable beacon-only packets.
fn wait_for_advertisement(target_addr: u64, timeout: Duration, connectable_only: bool) -> Option<BluetoothAddressType> {
    let watcher = BluetoothLEAdvertisementWatcher::new().ok()?;
    let _ = watcher.SetScanningMode(BluetoothLEScanningMode::Active);
    let signal = Arc::new((Mutex::new(Option::<BluetoothAddressType>::None), Condvar::new()));
    let sig = signal.clone();
    let token = watcher
        .Received(&TypedEventHandler::new(
            move |_: Ref<BluetoothLEAdvertisementWatcher>, args: Ref<BluetoothLEAdvertisementReceivedEventArgs>| {
                if let Ok(a) = args.ok() {
                    if a.BluetoothAddress().ok() == Some(target_addr) {
                        if connectable_only && a.IsConnectable().ok() == Some(false) {
                            return Ok(());
                        }
                        let kind = a.BluetoothAddressType().unwrap_or(BluetoothAddressType::Public);
                        let (lock, cv) = &*sig;
                        if let Ok(mut found) = lock.lock() {
                            *found = Some(kind);
                            cv.notify_all();
                        }
                    }
                }
                Ok(())
            },
        ))
        .ok()?;
    if watcher.Start().is_err() {
        let _ = watcher.RemoveReceived(token);
        return None;
    }
    let (lock, cv) = &*signal;
    let deadline = Instant::now() + timeout;
    let mut found = lock.lock().unwrap_or_else(|e| e.into_inner());
    while found.is_none() {
        let Some(rem) = deadline.checked_duration_since(Instant::now()) else { break };
        let (g, res) = cv.wait_timeout(found, rem).unwrap_or_else(|e| e.into_inner());
        found = g;
        if res.timed_out() {
            break;
        }
    }
    let hit = *found;
    drop(found);
    let _ = watcher.Stop();
    let _ = watcher.RemoveReceived(token);
    hit
}

fn open_service(device: &BluetoothLEDevice, uuid: GUID) -> Result<GattDeviceService, String> {
    for mode in [BluetoothCacheMode::Uncached, BluetoothCacheMode::Cached] {
        let res = device
            .GetGattServicesForUuidWithCacheModeAsync(uuid, mode)
            .map_err(|e| format!("BLE GetGattServices failed: {e}"))?
            .join()
            .map_err(|e| format!("BLE service lookup failed: {e}"))?;
        if res.Status().ok() == Some(GattCommunicationStatus::Success) {
            if let Ok(list) = res.Services() {
                if list.Size().unwrap_or(0) > 0 {
                    if let Ok(svc) = list.GetAt(0) {
                        return Ok(svc);
                    }
                }
            }
        }
    }
    Err("BLE GATT service unreachable".into())
}

fn open_char(service: &GattDeviceService, uuid: GUID) -> Result<GattCharacteristic, String> {
    for mode in [BluetoothCacheMode::Uncached, BluetoothCacheMode::Cached] {
        let res = service
            .GetCharacteristicsForUuidWithCacheModeAsync(uuid, mode)
            .map_err(|e| format!("BLE GetCharacteristics failed: {e}"))?
            .join()
            .map_err(|e| format!("BLE characteristic lookup failed: {e}"))?;
        if res.Status().ok() == Some(GattCommunicationStatus::Success) {
            if let Ok(list) = res.Characteristics() {
                if list.Size().unwrap_or(0) > 0 {
                    if let Ok(ch) = list.GetAt(0) {
                        return Ok(ch);
                    }
                }
            }
        }
    }
    Err("BLE GATT characteristic not found".into())
}

fn connect_device(addr: u64, addr_type: Option<BluetoothAddressType>, scan_timeout: Duration) -> Result<BluetoothLEDevice, String> {
    let try_open = |kind: Option<BluetoothAddressType>| -> Result<BluetoothLEDevice, String> {
        let op = match kind {
            Some(t) => BluetoothLEDevice::FromBluetoothAddressWithBluetoothAddressTypeAsync(addr, t),
            None => BluetoothLEDevice::FromBluetoothAddressAsync(addr),
        }
        .map_err(|e| format!("BLE open failed: {e}"))?;
        op.join().map_err(|e| format!("BLE connect failed: {e}"))
    };
    if let Ok(dev) = try_open(addr_type) {
        return Ok(dev);
    }
    let detected = wait_for_advertisement(addr, scan_timeout, true);
    try_open(detected.or(addr_type))
}

/// Query remaining kWh directly from a Nanshuo BLE electricity meter via Windows native WinRT GATT.
pub fn query_nanshuo_kwh(mac: [u8; 6], timeout_ms: u64) -> Result<f64, String> {
    ensure_winrt();
    let _guard = BLE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let addr = meter::mac_to_u64(mac);
    let timeout = Duration::from_millis(timeout_ms.clamp(3_000, 20_000));

    let mut device = connect_device(addr, None, Duration::from_secs(6))?;
    let service = match open_service(&device, NANSHUO_SERVICE) {
        Ok(s) => s,
        Err(_) => {
            let _ = device.Close();
            let detected = wait_for_advertisement(addr, Duration::from_secs(6), true);
            device = connect_device(addr, detected, Duration::from_secs(3))?;
            open_service(&device, NANSHUO_SERVICE)?
        }
    };

    let result = (|| -> Result<f64, String> {
        let notify_ch = open_char(&service, NANSHUO_NOTIFY)?;
        let write_ch = open_char(&service, NANSHUO_WRITE)?;

        let shared = Arc::new((Mutex::new((Vec::<u8>::new(), Option::<Result<f64, String>>::None)), Condvar::new()));
        let sink = shared.clone();
        let token = notify_ch
            .ValueChanged(&TypedEventHandler::new(
                move |_: Ref<GattCharacteristic>, args: Ref<GattValueChangedEventArgs>| {
                    if let Ok(a) = args.ok() {
                        if let Ok(buf) = a.CharacteristicValue() {
                            if let Ok(bytes) = read_ibuffer(&buf) {
                                let (lock, cv) = &*sink;
                                if let Ok(mut state) = lock.lock() {
                                    state.0.extend_from_slice(&bytes);
                                    for frame in meter::extract_dlt645_frames(&mut state.0) {
                                        let decoded = meter::decode_dlt645_kwh(&frame, mac);
                                        if decoded.is_ok() || state.1.is_none() {
                                            state.1 = Some(decoded);
                                        }
                                        if matches!(state.1, Some(Ok(_))) {
                                            cv.notify_all();
                                            break;
                                        }
                                    }
                                }
                            }
                        }
                    }
                    Ok(())
                },
            ))
            .map_err(|e| format!("BLE notify attach failed: {e}"))?;

        let cleanup = |ch: &GattCharacteristic| {
            let _ = ch.RemoveValueChanged(token);
            if let Ok(op) = ch.WriteClientCharacteristicConfigurationDescriptorAsync(
                GattClientCharacteristicConfigurationDescriptorValue::None,
            ) {
                let _ = op.join();
            }
        };

        let cccd_status = notify_ch
            .WriteClientCharacteristicConfigurationDescriptorAsync(
                GattClientCharacteristicConfigurationDescriptorValue::Notify,
            )
            .map_err(|e| format!("BLE enable notify failed: {e}"))?
            .join()
            .map_err(|e| format!("BLE enable notify join failed: {e}"))?;
        if cccd_status != GattCommunicationStatus::Success {
            cleanup(&notify_ch);
            return Err(format!("BLE notify rejected ({cccd_status:?})"));
        }

        let frame = meter::build_dlt645_query(mac);
        let buf = write_ibuffer(&frame)?;
        let write_status = write_ch
            .WriteValueWithOptionAsync(&buf, GattWriteOption::WriteWithoutResponse)
            .map_err(|e| format!("BLE write failed: {e}"))?
            .join()
            .map_err(|e| format!("BLE write join failed: {e}"))?;
        if write_status != GattCommunicationStatus::Success {
            cleanup(&notify_ch);
            return Err(format!("BLE write rejected ({write_status:?})"));
        }

        let (lock, cv) = &*shared;
        let deadline = Instant::now() + timeout;
        let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
        while !matches!(guard.1, Some(Ok(_))) {
            let Some(rem) = deadline.checked_duration_since(Instant::now()) else { break };
            let (g, res) = cv.wait_timeout(guard, rem).unwrap_or_else(|e| e.into_inner());
            guard = g;
            if res.timed_out() {
                break;
            }
        }
        let outcome = guard.1.take();
        drop(guard);
        cleanup(&notify_ch);

        outcome.unwrap_or_else(|| Err("BLE meter response timed out".into()))
    })();

    let _ = service.Close();
    let _ = device.Close();
    result
}

/// Read temperature (°C) and humidity (%) directly from a Mijia `MJWSD06MMC` BLE sensor via GATT.
pub fn read_mijia_gatt(mac: [u8; 6], scan_timeout_ms: u64) -> Result<(f64, f64), String> {
    ensure_winrt();
    let _guard = BLE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let addr = meter::mac_to_u64(mac);
    let scan = Duration::from_millis(scan_timeout_ms.clamp(2_000, 15_000));

    // MJWSD06MMC alternates between non-connectable MiBeacon and connectable GATT advertisements.
    let detected = wait_for_advertisement(addr, scan, true);
    if detected.is_none() {
        return Err("BLE sensor not advertising connectable GATT".into());
    }
    let device = connect_device(addr, detected, Duration::from_secs(3))?;
    let service = open_service(&device, MIJIA_SERVICE);
    let result = match service {
        Ok(svc) => {
            let r = (|| -> Result<(f64, f64), String> {
                let ch = open_char(&svc, MIJIA_READING)?;
                let read = ch
                    .ReadValueWithCacheModeAsync(BluetoothCacheMode::Uncached)
                    .map_err(|e| format!("BLE sensor read failed: {e}"))?
                    .join()
                    .map_err(|e| format!("BLE sensor read join failed: {e}"))?;
                if read.Status().ok() != Some(GattCommunicationStatus::Success) {
                    return Err("BLE sensor read unsuccessful".into());
                }
                let buf = read.Value().map_err(|e| format!("BLE sensor value missing: {e}"))?;
                let raw = read_ibuffer(&buf)?;
                meter::parse_mijia_reading(&raw).ok_or_else(|| format!("Unexpected Mijia payload length {}", raw.len()))
            })();
            let _ = svc.Close();
            r
        }
        Err(e) => Err(e),
    };
    let _ = device.Close();
    result
}

/// Decrypt AES-128-CCM using Windows CNG (`BCryptDecrypt`), with zero third-party crypto crates.
fn aes_128_ccm_decrypt(key: &[u8; 16], nonce: &[u8], aad: &[u8], ciphertext: &[u8], tag: &[u8]) -> Option<Vec<u8>> {
    unsafe {
        let mut alg = BCRYPT_ALG_HANDLE::default();
        if BCryptOpenAlgorithmProvider(&mut alg, BCRYPT_AES_ALGORITHM, None, BCRYPT_OPEN_ALGORITHM_PROVIDER_FLAGS(0)).is_err() {
            return None;
        }
        let chain_bytes: Vec<u8> = BCRYPT_CHAIN_MODE_CCM.as_wide().iter().chain(&[0u16]).flat_map(|w| w.to_le_bytes()).collect();
        let set_ok = BCryptSetProperty(alg.into(), BCRYPT_CHAINING_MODE, &chain_bytes, 0).is_ok();
        let mut hkey = BCRYPT_KEY_HANDLE::default();
        let key_ok = set_ok && BCryptGenerateSymmetricKey(alg, &mut hkey, None, key, 0).is_ok();
        let result = if key_ok {
            let mut nonce_buf = nonce.to_vec();
            let mut aad_buf = aad.to_vec();
            let mut tag_buf = tag.to_vec();
            let mut info = BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO {
                cbSize: size_of::<BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO>() as u32,
                dwInfoVersion: BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO_VERSION,
                pbNonce: nonce_buf.as_mut_ptr(),
                cbNonce: nonce_buf.len() as u32,
                pbAuthData: aad_buf.as_mut_ptr(),
                cbAuthData: aad_buf.len() as u32,
                pbTag: tag_buf.as_mut_ptr(),
                cbTag: tag_buf.len() as u32,
                ..Default::default()
            };
            let mut plain = vec![0u8; ciphertext.len()];
            let mut written = 0u32;
            let ok = BCryptDecrypt(
                hkey,
                Some(ciphertext),
                Some(&mut info as *mut _ as *const _),
                None,
                Some(&mut plain),
                &mut written,
                BCRYPT_FLAGS(0),
            )
            .is_ok();
            ok.then(|| {
                plain.truncate(written as usize);
                plain
            })
        } else {
            None
        };
        if !hkey.0.is_null() {
            let _ = BCryptDestroyKey(hkey);
        }
        let _ = BCryptCloseAlgorithmProvider(alg, 0);
        result
    }
}

/// Decode a Xiaomi MiBeacon (`0xFE95` service data) advertisement packet for `mac`, decrypting v4/v5 if `bindkey` is provided.
pub fn decode_mibeacon(mac: [u8; 6], service_data: &[u8], bindkey: Option<[u8; 16]>) -> Option<(Option<f64>, Option<f64>)> {
    if service_data.len() < 5 {
        return None;
    }
    let fc = u16::from_le_bytes([service_data[0], service_data[1]]);
    let encrypted = (fc & 0x0008) != 0;
    let has_mac = (fc & 0x0010) != 0;
    let has_cap = (fc & 0x0020) != 0;
    let has_obj = (fc & 0x0040) != 0;
    let version = (fc >> 12) & 0x0F;
    if !has_obj {
        return None;
    }
    let mut pos = 5usize;
    let mut mac_rev = [mac[5], mac[4], mac[3], mac[2], mac[1], mac[0]];
    if has_mac {
        if pos + 6 > service_data.len() {
            return None;
        }
        mac_rev.copy_from_slice(&service_data[pos..pos + 6]);
        pos += 6;
    }
    if has_cap {
        if pos >= service_data.len() {
            return None;
        }
        let cap = service_data[pos];
        pos += 1;
        if (cap & 0x20) != 0 {
            pos += 2;
        }
    }
    if pos >= service_data.len() {
        return None;
    }
    let payload = if encrypted {
        let key = bindkey?;
        if version < 4 || service_data.len() < pos + 7 {
            return None;
        }
        let tag_start = service_data.len() - 4;
        let ext_start = tag_start - 3;
        let ciphertext = &service_data[pos..ext_start];
        let ext_cnt = &service_data[ext_start..tag_start];
        let tag = &service_data[tag_start..];
        let mut nonce = [0u8; 12];
        nonce[0..6].copy_from_slice(&mac_rev);
        nonce[6..8].copy_from_slice(&service_data[2..4]); // product_id
        nonce[8] = service_data[4]; // frame counter
        nonce[9..12].copy_from_slice(ext_cnt);
        aes_128_ccm_decrypt(&key, &nonce, &[0x11], ciphertext, tag)?
    } else {
        service_data[pos..].to_vec()
    };
    let (t, h) = meter::parse_mibeacon_objects(&payload);
    (t.is_some() || h.is_some()).then_some((t, h))
}

/// Background passive BLE watcher for Mijia MiBeacon `0xFE95` advertisements.
/// Stops and unregisters cleanly on drop.
pub struct SensorWatcher {
    watcher: BluetoothLEAdvertisementWatcher,
    token: i64,
}

impl Drop for SensorWatcher {
    fn drop(&mut self) {
        let _ = self.watcher.Stop();
        let _ = self.watcher.RemoveReceived(self.token);
    }
}

/// Start a low-overhead background BLE watcher that decodes configured MiBeacon sensors as broadcasts arrive.
pub fn watch_mibeacon_sensors(
    specs: Vec<meter::SensorSpec>,
    on_reading: crate::Post<([u8; 6], Option<f64>, Option<f64>)>,
) -> Option<SensorWatcher> {
    use std::collections::HashMap;
    if specs.is_empty() {
        return None;
    }
    ensure_winrt();
    let targets: HashMap<u64, ([u8; 6], Option<[u8; 16]>)> = specs.into_iter().map(|s| (meter::mac_to_u64(s.mac), (s.mac, s.bindkey))).collect();
    let watcher = BluetoothLEAdvertisementWatcher::new().ok()?;
    let _ = watcher.SetScanningMode(BluetoothLEScanningMode::Passive);
    let token = watcher
        .Received(&TypedEventHandler::new(
            move |_: Ref<BluetoothLEAdvertisementWatcher>, args: Ref<BluetoothLEAdvertisementReceivedEventArgs>| {
                let Ok(a) = args.ok() else { return Ok(()) };
                let Ok(addr) = a.BluetoothAddress() else { return Ok(()) };
                let Some(&(mac, key)) = targets.get(&addr) else { return Ok(()) };
                let Ok(adv) = a.Advertisement() else { return Ok(()) };
                let Ok(sections) = adv.DataSections() else { return Ok(()) };
                let count = sections.Size().unwrap_or(0);
                for i in 0..count {
                    let Ok(sec) = sections.GetAt(i) else { continue };
                    if sec.DataType().ok() != Some(0x16) {
                        continue;
                    }
                    let Ok(buf) = sec.Data() else { continue };
                    let Ok(bytes) = read_ibuffer(&buf) else { continue };
                    if bytes.len() > 2 && bytes[0] == 0x95 && bytes[1] == 0xFE {
                        if let Some((t, h)) = decode_mibeacon(mac, &bytes[2..], key) {
                            on_reading((mac, t, h));
                        }
                    }
                }
                Ok(())
            },
        ))
        .ok()?;
    if watcher.Start().is_err() {
        let _ = watcher.RemoveReceived(token);
        return None;
    }
    Some(SensorWatcher { watcher, token })
}

/// Listen passively for MiBeacon `0xFE95` BLE broadcasts for the configured sensors up to `duration_ms`.
/// Updates `(temperature_c, humidity_pct)` per sensor MAC as packets arrive.
pub fn listen_mibeacon_sensors(
    specs: &[meter::SensorSpec],
    duration_ms: u64,
) -> std::collections::HashMap<[u8; 6], (Option<f64>, Option<f64>)> {
    use std::collections::HashMap;
    let mut results: HashMap<[u8; 6], (Option<f64>, Option<f64>)> = HashMap::new();
    if specs.is_empty() {
        return results;
    }
    ensure_winrt();
    let targets: HashMap<u64, ([u8; 6], Option<[u8; 16]>)> = specs.iter().map(|s| (meter::mac_to_u64(s.mac), (s.mac, s.bindkey))).collect();
    let Ok(watcher) = BluetoothLEAdvertisementWatcher::new() else { return results };
    let _ = watcher.SetScanningMode(BluetoothLEScanningMode::Passive);

    let shared = Arc::new((Mutex::new(HashMap::<[u8; 6], (Option<f64>, Option<f64>)>::new()), Condvar::new()));
    let sink = shared.clone();
    let expected = specs.len();
    let token = watcher.Received(&TypedEventHandler::new(
        move |_: Ref<BluetoothLEAdvertisementWatcher>, args: Ref<BluetoothLEAdvertisementReceivedEventArgs>| {
            let Ok(a) = args.ok() else { return Ok(()) };
            let Ok(addr) = a.BluetoothAddress() else { return Ok(()) };
            let Some(&(mac, key)) = targets.get(&addr) else { return Ok(()) };
            let Ok(adv) = a.Advertisement() else { return Ok(()) };
            let Ok(sections) = adv.DataSections() else { return Ok(()) };
            let count = sections.Size().unwrap_or(0);
            for i in 0..count {
                let Ok(sec) = sections.GetAt(i) else { continue };
                // BLE AD type 0x16 = Service Data - 16-bit UUID (little-endian 0xFE95 = [0x95, 0xFE])
                if sec.DataType().ok() != Some(0x16) {
                    continue;
                }
                let Ok(buf) = sec.Data() else { continue };
                let Ok(bytes) = read_ibuffer(&buf) else { continue };
                if bytes.len() > 2 && bytes[0] == 0x95 && bytes[1] == 0xFE {
                    if let Some((t, h)) = decode_mibeacon(mac, &bytes[2..], key) {
                        let (lock, cv) = &*sink;
                        if let Ok(mut map) = lock.lock() {
                            let entry = map.entry(mac).or_insert((None, None));
                            if t.is_some() {
                                entry.0 = t;
                            }
                            if h.is_some() {
                                entry.1 = h;
                            }
                            if map.len() >= expected && map.values().all(|(tt, hh)| tt.is_some() && hh.is_some()) {
                                cv.notify_all();
                            }
                        }
                    }
                }
            }
            Ok(())
        },
    ));
    let Ok(token) = token else { return results };
    if watcher.Start().is_err() {
        let _ = watcher.RemoveReceived(token);
        return results;
    }
    let (lock, cv) = &*shared;
    let deadline = Instant::now() + Duration::from_millis(duration_ms.clamp(2_000, 30_000));
    let mut map = lock.lock().unwrap_or_else(|e| e.into_inner());
    loop {
        if map.len() >= expected && map.values().all(|(t, h)| t.is_some() && h.is_some()) {
            break;
        }
        let Some(rem) = deadline.checked_duration_since(Instant::now()) else { break };
        let (g, res) = cv.wait_timeout(map, rem).unwrap_or_else(|e| e.into_inner());
        map = g;
        if res.timed_out() {
            break;
        }
    }
    results = std::mem::take(&mut *map);
    drop(map);
    let _ = watcher.Stop();
    let _ = watcher.RemoveReceived(token);
    results
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decrypts_mibeacon_v5_temperature_and_humidity_vectors() {
        let mac = meter::parse_ble_mac("A4:C1:38:80:15:07").unwrap();
        let key = meter::parse_bindkey("4d8f1373fb4d3bab557d0ebd1c78f8c4").unwrap();
        let temp_pkt: [u8; 19] = [0x48, 0x59, 0xb5, 0x55, 0x3a, 0x86, 0x99, 0xbd, 0xa0, 0x53, 0x44, 0x8f, 0x12, 0x00, 0x00, 0x5b, 0x04, 0x6d, 0x6a];
        let hum_pkt: [u8; 22] = [0x58, 0x59, 0xb5, 0x55, 0x34, 0x07, 0x15, 0x80, 0x38, 0xc1, 0xa4, 0xbc, 0xc7, 0x32, 0x98, 0x0e, 0x00, 0x00, 0x66, 0x96, 0x0f, 0x10];
        let t = decode_mibeacon(mac, &temp_pkt, Some(key));
        let h = decode_mibeacon(mac, &hum_pkt, Some(key));
        assert_eq!(t, Some((Some(25.2), None)), "temp packet failed");
        assert_eq!(h, Some((None, Some(39.0))), "humidity packet failed");
    }

    /// Manual live hardware check: set `SMOOTH_TEST_METER_MAC` (and optional `SMOOTH_TEST_SENSORS` as `Label=MAC#KEY,...`)
    /// and run `cargo test --locked -p smooth-platform --lib ble_meter::tests::live_ble_probe -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn live_ble_probe() {
        if let Ok(raw) = std::env::var("SMOOTH_TEST_METER_MAC") {
            let mac = meter::parse_ble_mac(&raw).expect("valid meter MAC");
            let kwh = query_nanshuo_kwh(mac, 10_000).expect("live meter BLE query");
            println!("LIVE METER {raw} => {kwh:.2} kWh");
            assert!(kwh >= 0.0 && kwh < 100_000.0);
        }
        if let Ok(raw) = std::env::var("SMOOTH_TEST_SENSORS") {
            let specs = meter::parse_sensor_list(&raw, "Sensor");
            let got = listen_mibeacon_sensors(&specs, 20_000);
            for s in &specs {
                println!("LIVE SENSOR {} ({}) => {:?}", s.label, meter::format_mac(s.mac), got.get(&s.mac));
            }
            assert!(!got.is_empty(), "expected at least one live MiBeacon reading");
        }
    }
}
