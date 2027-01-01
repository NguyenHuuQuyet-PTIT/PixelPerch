//! Optional device queries only. No control, calibration or firmware writes.
use super::{Readings, update};
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_GET_DEVICE_INTERFACE_LIST_PRESENT, CM_Get_Device_Interface_ListW, CR_SUCCESS,
};
use windows::Win32::Foundation::{CloseHandle, GENERIC_READ, HANDLE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::System::Power::{
    BatteryTemperature, GUID_DEVICE_BATTERY, IOCTL_BATTERY_QUERY_INFORMATION,
    IOCTL_BATTERY_QUERY_TAG,
};
use windows::core::{PCWSTR, w};

struct Device(HANDLE);
impl Drop for Device {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
impl Device {
    // All call sites supply a live NUL-terminated string.
    unsafe fn open(path: PCWSTR) -> Option<Self> {
        unsafe {
            CreateFileW(
                path,
                GENERIC_READ.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                None,
            )
            .ok()
            .map(Self)
        }
    }

    fn query<const N: usize>(&self, code: u32, input: &[u32]) -> Option<u32> {
        let mut out = [0u32; N];
        let mut n = 0;
        unsafe {
            DeviceIoControl(
                self.0,
                code,
                (!input.is_empty()).then_some(input.as_ptr().cast()),
                size_of_val(input) as u32,
                Some(out.as_mut_ptr().cast()),
                size_of_val(&out) as u32,
                Some(&mut n),
                None,
            )
            .ok()?;
        }
        (n >= 4 && n as usize <= size_of_val(&out)).then_some(out[0])
    }
}

// Intel PMT discovery and read-only DWORD request, as defined by
// intel/compute-runtime: level_zero/sysman/source/shared/windows/pmt.
// Only the production Meteor Lake PUNIT layout is supported here.
// intel/Intel-PMT xml/MTL/0/mtl_aggregator.xml, container 20 (64 bits),
// GCD_MIN [7:0] and GCD_MAX [15:8] in signed whole degrees Celsius.
const MTL_PUNIT: u32 = 0x1306_70b2;
const GRAPHICS_DWORD: u32 = 20 * 2;

fn graphics_region(table: &[u32]) -> Option<u32> {
    let (&[0, count], entries) = table.split_at_checked(2)? else {
        return None;
    };
    if count as usize != entries.len() / 4 || entries.len() % 4 != 0 {
        return None;
    }
    entries.chunks_exact(4).find_map(|e| match *e {
        [0, index, MTL_PUNIT, length] if index < count && length > GRAPHICS_DWORD => Some(index),
        _ => None,
    })
}

fn graphics_max(value: u32) -> Option<u32> {
    let min = value & 0xff;
    let max = (value >> 8) & 0xff;
    (min > 0 && min <= max && max <= 125).then_some(max)
}

fn read_graphics(dev: &Device) -> Option<u32> {
    let size = dev.query::<1>(0x9998_4000, &[])?;
    let mut table = [0u32; 1024];
    if !(8..=size_of_val(&table) as u32).contains(&size) || size % 4 != 0 {
        return None;
    }
    let mut n = 0;
    unsafe {
        DeviceIoControl(
            dev.0,
            0x9998_4004,
            None,
            0,
            Some(table.as_mut_ptr().cast()),
            size,
            Some(&mut n),
            None,
        )
        .ok()?;
    }
    if n != size {
        return None;
    }
    let index = graphics_region(&table[..n as usize / 4])?;
    graphics_max(dev.query::<1>(0x9998_4008, &[0, index, GRAPHICS_DWORD, 1])?)
}

pub(super) fn graphics_die() -> Option<u32> {
    const PMT: windows::core::GUID =
        windows::core::GUID::from_u128(0x3dfb2563_5c44_4c59_8d80_baea7d06e6b8);
    let mut paths = [0u16; 2048];
    if unsafe {
        CM_Get_Device_Interface_ListW(&PMT, None, &mut paths, CM_GET_DEVICE_INTERFACE_LIST_PRESENT)
    } != CR_SUCCESS
    {
        return None;
    }
    paths
        .split_inclusive(|c| *c == 0)
        .take(8)
        .take_while(|p| p.len() >= 2 && p.last() == Some(&0))
        .filter_map(|path| {
            let dev = unsafe { Device::open(PCWSTR(path.as_ptr())) }?;
            read_graphics(&dev)
        })
        .max()
}

#[cfg(test)]
mod pmt_tests {
    use super::*;

    #[test]
    fn exact_layout_and_complete_region_required() {
        assert_eq!(
            graphics_region(&[0, 2, 0, 0, 1, 838, 0, 1, MTL_PUNIT, 838]),
            Some(1)
        );
        for table in [
            &[][..],
            &[0],
            &[0, 2, 0, 0, MTL_PUNIT, 838],
            &[0, 1, 0, 0, MTL_PUNIT, 40],
            &[0, 1, 0, 0, MTL_PUNIT + 1, 838],
            &[0, 1, 0, 1, MTL_PUNIT, 838],
            &[1, 1, 0, 0, MTL_PUNIT, 838],
            &[0, 1, 0, 0, MTL_PUNIT, 838, 0],
        ] {
            assert_eq!(graphics_region(table), None);
        }
    }

    #[test]
    fn die_max_excludes_sentinels_reversed_and_unrelated_fields() {
        assert_eq!(graphics_max(0xff00_3533), Some(53));
        for word in [0, 0xffff, 0x3031, 0x7f25, 0x8005, 0x6400, 0x0123_0000] {
            assert_eq!(graphics_max(word), None);
        }
    }
}

fn asus_temperature(status: u32) -> Option<f64> {
    // ASUS DSTS status includes the present bit. Reject unsupported codes,
    // sentinel temperatures and arbitrary flag combinations.
    let c = status.checked_sub(0x10000)?;
    (1..=135).contains(&c).then_some(f64::from(c))
}

fn battery(values: &mut Readings) {
    let mut paths = [0u16; 2048];
    if unsafe {
        CM_Get_Device_Interface_ListW(
            &GUID_DEVICE_BATTERY,
            None,
            &mut paths,
            CM_GET_DEVICE_INTERFACE_LIST_PRESENT,
        )
    } != CR_SUCCESS
    {
        return;
    }
    for path in paths.split_inclusive(|c| *c == 0).take(8) {
        if path.len() < 2 || path.last() != Some(&0) {
            break;
        }
        let Some(dev) = (unsafe { Device::open(PCWSTR(path.as_ptr())) }) else {
            continue;
        };
        let Some(tag) = dev
            .query::<1>(IOCTL_BATTERY_QUERY_TAG, &[0])
            .filter(|t| *t != 0)
        else {
            continue;
        };
        // BATTERY_QUERY_INFORMATION { BatteryTag, InformationLevel, AtRate }
        if let Some(k) = dev.query::<1>(
            IOCTL_BATTERY_QUERY_INFORMATION,
            &[tag, BatteryTemperature.0 as u32, 0],
        ) {
            update(values, 2, f64::from(k) / 10.0 - 273.15);
        }
    }
}

pub(super) fn fill(values: &mut Readings) {
    if values[2].is_none() {
        battery(values);
    }
    if (values[0].is_none() || values[1].is_none())
        && let Some(asus) = unsafe { Device::open(w!(r"\\.\ATKACPI")) }
    {
        for (slot, id) in [0x00120094, 0x00120097].into_iter().enumerate() {
            if values[slot].is_none()
                && let Some(c) = asus
                    .query::<4>(0x0022240c, &[u32::from_le_bytes(*b"DSTS"), 8, id, 0])
                    .and_then(asus_temperature)
            {
                update(values, slot, c);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn require_device_present_and_sane_temperature() {
        assert_eq!(asus_temperature(0x10049), Some(73.0));
        for raw in [0, 1, 55, 0x10000, 0x100ff, 0x20030, u32::MAX] {
            assert_eq!(asus_temperature(raw), None);
        }
        let mut v = [None; 3];
        for k in [0u32, 3032, 2950, u32::MAX] {
            update(&mut v, 2, f64::from(k) / 10.0 - 273.15);
        }
        assert_eq!(v, [None, None, Some(30)]);
    }
}
