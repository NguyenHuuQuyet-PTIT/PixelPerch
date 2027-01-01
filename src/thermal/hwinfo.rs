//! Optional, local HWiNFO Sensors Shared Memory v2 (hwisenssm2.h).
//! Open an existing publication only. No driver, remote map, or retained handles.
use super::{Readings, update};
use std::os::windows::io::{FromRawHandle, OwnedHandle};
use windows::Win32::Foundation::{HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0};
use windows::Win32::System::Memory::{
    FILE_MAP_READ, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile, OpenFileMappingW, UnmapViewOfFile,
};
use windows::Win32::System::Threading::{
    MUTEX_MODIFY_STATE, OpenMutexW, ReleaseMutex, SYNCHRONIZATION_SYNCHRONIZE, WaitForSingleObject,
};
use windows::core::w;

pub(super) fn fill(values: &mut Readings) {
    if values.contains(&None)
        && let Some(found) = snapshot()
    {
        for (slot, value) in values.iter_mut().zip(found) {
            *slot = slot.or(value);
        }
    }
}

struct View(MEMORY_MAPPED_VIEW_ADDRESS, usize);

impl View {
    fn open(handle: HANDLE, len: usize) -> Option<Self> {
        let view = unsafe { MapViewOfFile(handle, FILE_MAP_READ, 0, 0, len) };
        (!view.Value.is_null()).then(|| Self(view, len))
    }
}

impl Drop for View {
    fn drop(&mut self) {
        let _ = unsafe { UnmapViewOfFile(self.0) };
    }
}

trait Source {
    fn read<const N: usize>(&self, offset: usize) -> Option<[u8; N]>;
}

impl Source for View {
    fn read<const N: usize>(&self, offset: usize) -> Option<[u8; N]> {
        if offset.checked_add(N)? > self.1 {
            return None;
        }
        // Copy only the packed prefix needed. Never borrow mutable external bytes
        // as a Rust slice or allocate a buffer sized by the publisher.
        Some(unsafe {
            self.0
                .Value
                .cast::<u8>()
                .add(offset)
                .cast::<[u8; N]>()
                .read_volatile()
        })
    }
}

fn snapshot() -> Option<Readings> {
    unsafe {
        let file = OpenFileMappingW(FILE_MAP_READ.0, false, w!("Global\\HWiNFO_SENS_SM2")).ok()?;
        let _file = OwnedHandle::from_raw_handle(file.0);
        let Ok(lock) = OpenMutexW(
            SYNCHRONIZATION_SYNCHRONIZE | MUTEX_MODIFY_STATE,
            false,
            w!("Global\\HWiNFO_SM2_MUTEX"),
        ) else {
            // A publisher can expose the read-only map to standard users without
            // sharing its mutex. Only accept two matching, stable observations.
            let first = read_map(file)?;
            return (first == read_map(file)?).then_some(first);
        };
        let _lock = OwnedHandle::from_raw_handle(lock.0);
        let wait = WaitForSingleObject(lock, 25);
        if !matches!(wait, WAIT_OBJECT_0 | WAIT_ABANDONED) {
            return None;
        }
        let result = if wait == WAIT_OBJECT_0 {
            read_map(file)
        } else {
            None
        };
        let _ = ReleaseMutex(lock);
        result
    }
}

fn read_map(file: HANDLE) -> Option<Readings> {
    let header = View::open(file, 48)?.read::<48>(0)?;
    let layout = Layout::parse(&header, chrono::Utc::now().timestamp())?;
    let data = View::open(file, layout.end)?;
    let result = layout.temperatures(&data)?;
    (data.read::<48>(0)? == header).then_some(result)
}

struct Layout {
    sensors: usize,
    sensor_size: usize,
    sensor_count: usize,
    readings: usize,
    reading_size: usize,
    end: usize,
}

impl Layout {
    fn parse(bytes: &[u8; 48], now: i64) -> Option<Self> {
        let field = |i: usize| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap()) as usize;
        let polled = i64::from_le_bytes(bytes[12..20].try_into().ok()?);
        let sensors = field(20);
        let sensor_size = field(24);
        let sensor_count = field(28);
        let readings = field(32);
        let reading_size = field(36);
        let reading_count = field(40);
        let header_size = if field(8) == 0 { 44 } else { 48 };
        let end = readings.checked_add(reading_size.checked_mul(reading_count)?)?;
        if !matches!(&bytes[..4], b"HWiS" | b"SiWH")
            || !matches!(field(4), 1 | 2)
            || !(0..=30).contains(&now.checked_sub(polled)?)
            || sensors < header_size
            || sensor_size < 264
            || reading_size < 316
            || sensors.checked_add(sensor_size.checked_mul(sensor_count)?)? > readings
            || end > 4 * 1024 * 1024
        {
            return None;
        }
        Some(Self {
            sensors,
            sensor_size,
            sensor_count,
            readings,
            reading_size,
            end,
        })
    }

    fn temperatures(&self, data: &impl Source) -> Option<Readings> {
        let mut values = [None; 3];
        // Strides include fields appended in newer revisions. The offsets below
        // are the original ANSI fields and the current (not min/max/mean) value.
        for pos in (self.readings..self.end).step_by(self.reading_size) {
            if u32::from_le_bytes(data.read(pos)?) != 1 {
                continue;
            }
            let index = u32::from_le_bytes(data.read(pos + 4)?) as usize;
            if index >= self.sensor_count {
                return None;
            }
            let device = data.read::<128>(self.sensors + self.sensor_size * index + 8)?;
            let label = data.read::<128>(pos + 12)?;
            let Some(slot) = identify(text(&device), text(&label)) else {
                continue;
            };
            let value = f64::from_le_bytes(data.read(pos + 284)?);
            let mut unit = data.read::<16>(pos + 268)?;
            if self.reading_size >= 460 {
                let utf8 = data.read::<16>(pos + 444)?;
                if !text(&utf8).is_empty() {
                    unit = utf8;
                }
            }
            let celsius = match text(&unit) {
                b"C" | b"\xb0C" | b"\xc2\xb0C" => value,
                b"F" | b"\xb0F" | b"\xc2\xb0F" => (value - 32.0) / 1.8,
                _ => continue,
            };
            update(&mut values, slot, celsius);
        }
        Some(values)
    }
}

fn text(bytes: &[u8]) -> &[u8] {
    bytes
        .split(|&b| b == 0)
        .next()
        .unwrap_or_default()
        .trim_ascii()
}

fn identify(device: &[u8], label: &[u8]) -> Option<usize> {
    // Never use editable sensor names or user labels. In particular, GPU memory,
    // hot spot, CPU distance to TjMAX, and motherboard probes are different metrics.
    if device.starts_with(b"CPU [#") || device.starts_with(b"CPU (#") {
        match label {
            b"CPU Package" | b"CPU (Tctl/Tdie)" | b"CPU Die (average)" | b"Core Max" => Some(0),
            b"CPU GT Cores" | b"GT Cores" | b"GPU Temperature" => Some(1),
            _ => None,
        }
    } else if device.starts_with(b"GPU [#") && label == b"GPU Temperature" {
        Some(1)
    } else if (device.starts_with(b"Smart Battery") || device.starts_with(b"Battery [#"))
        && matches!(label, b"Battery Temperature" | b"Temperature")
    {
        Some(2)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    impl Source for Vec<u8> {
        fn read<const N: usize>(&self, offset: usize) -> Option<[u8; N]> {
            self.get(offset..offset.checked_add(N)?)?.try_into().ok()
        }
    }

    fn put(bytes: &mut [u8], offset: usize, field: &[u8]) {
        bytes[offset..offset + field.len()].copy_from_slice(field);
    }

    fn fixture(sensor: u32, reading: u32) -> Vec<u8> {
        let start = 48 + 2 * sensor;
        let mut data = vec![0; (start + 3 * reading) as usize];
        put(&mut data, 0, b"HWiS");
        put(&mut data, 12, &100i64.to_le_bytes());
        for (offset, field) in [
            (4, 2u32),
            (8, 1),
            (20, 48),
            (24, sensor),
            (28, 2),
            (32, start),
            (36, reading),
            (40, 3),
        ] {
            put(&mut data, offset, &field.to_le_bytes());
        }
        put(&mut data, 56, b"CPU [#0]: Intel Core Ultra 7");
        put(&mut data, 56 + sensor as usize, b"Smart Battery: ASUSTeK");
        for (row, label, value) in [
            (0, "CPU Package", 68.25f64),
            (1, "CPU GT Cores", 48.6),
            (2, "Battery Temperature", 86.0),
        ] {
            let pos = (start + row * reading) as usize;
            data[pos] = 1;
            data[pos + 4] = u8::from(row == 2);
            put(&mut data, pos + 12, label.as_bytes());
            put(
                &mut data,
                pos + 268,
                if row == 2 { b"\xb0F" } else { b"\xb0C" },
            );
            put(&mut data, pos + 284, &value.to_le_bytes());
        }
        data
    }

    #[test]
    fn unicode_units_can_override_unrepresentable_ansi() {
        let mut data = fixture(392, 460);
        let pos = 48 + 2 * 392;
        put(&mut data, pos + 268, b"?C");
        put(&mut data, pos + 444, b"\xc2\xb0C");
        assert_eq!(decode(&data, 100), Some([Some(68), Some(49), Some(30)]));
    }

    fn decode(data: &Vec<u8>, now: i64) -> Option<Readings> {
        Layout::parse(&data.read::<48>(0)?, now)?.temperatures(data)
    }

    #[test]
    fn both_strides_supply_current_values_and_keep_gt_separate() {
        for (sensor, reading) in [(264, 316), (392, 460)] {
            let data = fixture(sensor, reading);
            assert_eq!(decode(&data, 105), Some([Some(68), Some(49), Some(30)]));
        }
        assert_eq!(
            identify(b"GPU [#0]: Intel Arc", b"GPU Temperature"),
            Some(1)
        );
        assert_eq!(
            identify(b"GPU [#0]: Intel Arc", b"GPU Memory Junction Temperature"),
            None
        );
        assert_eq!(identify(b"ASUS EC", b"CPU Package"), None);
    }

    #[test]
    fn ignores_custom_names_non_temperatures_and_unknown_units() {
        let mut data = fixture(264, 316);
        let row = 48 + 2 * 264;
        put(&mut data, row + 12, b"Core Distance to TjMAX");
        put(&mut data, row + 140, b"CPU Package");
        data[row + 316] = 3;
        put(&mut data, row + 632 + 268, b"??");
        assert_eq!(decode(&data, 105), Some([None; 3]));
    }

    #[test]
    fn rejects_inactive_expired_and_out_of_bounds_data() {
        let mut data = fixture(264, 316);
        assert_eq!(decode(&data, 131), None);
        assert_eq!(decode(&data, 99), None);
        for offset in [0, 24, 28, 32, 36, 40, 48 + 2 * 264 + 4] {
            let mut bad = data.clone();
            put(&mut bad, offset, &u32::MAX.to_le_bytes());
            assert_eq!(decode(&bad, 102), None);
        }
        data.truncate(data.len() - 32);
        assert_eq!(decode(&data, 102), None);
    }
}
