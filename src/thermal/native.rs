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
    // Both call sites supply a live NUL-terminated string.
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
                Some(input.as_ptr().cast()),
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
