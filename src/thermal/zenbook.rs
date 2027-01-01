//! A board-specific CPU estimate from the ASUS embedded controller.
//! The same THRM name on another board can mean a completely different
//! sensor. Only accept firmware whose temperature method reads ECPU.
//! GetSystemFirmwareTable reads static metadata. Windows owns all sensor
//! access, including the EC's own refresh policy and last-good-value cache.

use std::sync::OnceLock;
use windows::Win32::System::Performance::{
    PDH_CSTATUS_NEW_DATA, PDH_CSTATUS_VALID_DATA, PDH_FMT_COUNTERVALUE, PDH_FMT_DOUBLE,
    PDH_HCOUNTER, PDH_HQUERY, PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData,
    PdhGetFormattedCounterValue, PdhOpenQueryW,
};
use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
use windows::Win32::System::SystemInformation::{ACPI, GetSystemFirmwareTable};
use windows::core::{PCWSTR, w};

fn bios(key: PCWSTR) -> Option<String> {
    let mut text = [0u16; 128];
    let mut size = size_of_val(&text) as u32;
    unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!(r"HARDWARE\DESCRIPTION\System\BIOS"),
            key,
            RRF_RT_REG_SZ,
            None,
            Some(text.as_mut_ptr().cast()),
            Some(&mut size),
        )
    }
    .ok()
    .ok()?;
    let n = text.iter().position(|b| *b == 0)?;
    String::from_utf16(&text[..n]).ok()
}

fn supported_board(vendor: &str, board: &str) -> bool {
    vendor.trim().eq_ignore_ascii_case("ASUSTeK COMPUTER INC.")
        && board.trim().eq_ignore_ascii_case("UX3405MA")
}

// Match the narrow AML layout verified for this board, without evaluating
// firmware methods in user mode. _TMP stores RTMP in Local0 then converts
// it to kelvin. The passive cooling list references processors. RTMP gets
// Local0 from the EC's ECPU field, distinct from the critical limit ECRT.
const TMP: &[u8] = b"\x14\x2e_TMP\0\x70\x0a\x05\x61\xa2\x1d\x61\x70RTMP\x60";
const RET: &[u8] = b"\xa4KELV\x60\x08_PSL\x12\x2a\x04\\\x2e_SB_PR00\\\x2e_SB_PR01";
const READER: &[u8] = b"\x14\x49\x09RTMP\0\xa0\x4c\x08\\\x2f\x05_SB_PC00LPCBEC0_ECAV";
const EC: &[u8] = b"\x70\\\x2f\x05_SB_PC00LPCBEC0_ECPU\x60\x5b\x27\\\x2f\x05_SB_PC00LPCBEC0_CMUT";

fn attributed(table: &[u8]) -> bool {
    if table.len() < 36
        || !table.starts_with(b"DSDT")
        || u32::from_le_bytes(table[4..8].try_into().unwrap()) as usize != table.len()
        || &table[10..24] != b"_ASUS_Notebook"
        || table.iter().copied().fold(0u8, u8::wrapping_add) != 0
    {
        return false;
    }
    let mut methods = table
        .windows(TMP.len())
        .enumerate()
        .filter_map(|(i, bytes)| (bytes == TMP).then_some(i));
    let Some(pos) = methods.next() else {
        return false;
    };
    if methods.next().is_some() || pos < 32 {
        return false;
    }
    // All offsets are relative to this exact method, never to a particular
    // BIOS image. A changed layout requires a new board validation.
    table[pos - 30..].starts_with(b"THRM")
        && table[pos - 26..pos].windows(4).any(|n| n == b"_CRT")
        && table.get(pos + 41..).is_some_and(|s| s.starts_with(RET))
        && table
            .get(pos + 232..)
            .is_some_and(|s| s.starts_with(READER))
        && table.get(pos + 319..).is_some_and(|s| s.starts_with(EC))
}

fn verified() -> bool {
    static VERIFIED: OnceLock<bool> = OnceLock::new();
    *VERIFIED.get_or_init(|| {
        let Some(vendor) = bios(w!("SystemManufacturer")) else {
            return false;
        };
        let Some(board) = bios(w!("BaseBoardProduct")) else {
            return false;
        };
        if !supported_board(&vendor, &board) {
            return false;
        }
        let id = u32::from_le_bytes(*b"DSDT");
        let n = unsafe { GetSystemFirmwareTable(ACPI, id, None) };
        if !(36..=2_097_152).contains(&n) {
            return false;
        }
        let mut table = vec![0; n as usize];
        let got = unsafe { GetSystemFirmwareTable(ACPI, id, Some(&mut table)) };
        got == n && attributed(&table)
    })
}

fn celsius(tenths_kelvin: f64) -> Option<f64> {
    let c = tenths_kelvin / 10.0 - 273.15;
    // This EC only caches readings below 0x80. Don't report invalid codes.
    (tenths_kelvin.fract() == 0.0 && (1.0..128.0).contains(&c)).then_some(c)
}

pub(super) fn cpu() -> Option<f64> {
    if !verified() {
        return None;
    }
    let mut query = PDH_HQUERY::default();
    let mut counter = PDH_HCOUNTER::default();
    let mut value = PDH_FMT_COUNTERVALUE::default();
    let path = w!(r"\Thermal Zone Information(\_TZ.THRM)\High Precision Temperature");
    unsafe {
        if PdhOpenQueryW(PCWSTR::null(), 0, &mut query) != 0 {
            return None;
        }
        let valid = PdhAddEnglishCounterW(query, path, 0, &mut counter) == 0
            && PdhCollectQueryData(query) == 0
            && PdhGetFormattedCounterValue(counter, PDH_FMT_DOUBLE, None, &mut value) == 0
            && matches!(value.CStatus, PDH_CSTATUS_VALID_DATA | PDH_CSTATUS_NEW_DATA);
        PdhCloseQuery(query);
        if !valid {
            return None;
        }
        celsius(value.Anonymous.doubleValue)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn checksum(table: &mut [u8]) {
        table[9] = 0;
        table[9] = table.iter().copied().fold(0u8, u8::wrapping_sub);
    }

    #[test]
    fn generic_zone_names_and_unrelated_boards_never_count() {
        assert!(supported_board("ASUSTeK COMPUTER INC.", "UX3405MA"));
        assert!(!supported_board("Other", "UX3405MA"));
        assert!(!supported_board("ASUSTeK COMPUTER INC.", "UX3405"));
        let mut dsdt = [0u8; 512];
        dsdt[..4].copy_from_slice(b"DSDT");
        dsdt[4..8].copy_from_slice(&512u32.to_le_bytes());
        dsdt[10..24].copy_from_slice(b"_ASUS_Notebook");
        for (offset, field) in [
            (70, b"THRM".as_slice()),
            (76, b"_CRT"),
            (100, TMP),
            (141, RET),
            (332, READER),
            (419, EC),
        ] {
            dsdt[offset..offset + field.len()].copy_from_slice(field);
        }
        checksum(&mut dsdt);
        assert!(attributed(&dsdt));
        assert!(!attributed(&dsdt[..30]));
        let mut invalid = dsdt;
        invalid[480] ^= 1;
        assert!(!attributed(&invalid));
        for offset in [70, 76, 100, 141, 332, 435] {
            let mut wrong = dsdt;
            wrong[offset] ^= 1;
            checksum(&mut wrong);
            assert!(!attributed(&wrong));
        }
    }

    #[test]
    fn high_precision_counter_is_in_tenths_of_kelvin() {
        for (raw, expected) in [(3612., 88.), (3732., 100.), (3752., 102.)] {
            assert_eq!(celsius(raw).unwrap().round(), expected);
        }
        for raw in [f64::NAN, 0., 374., 2732., 4012., 65535.] {
            assert!(celsius(raw).is_none());
        }
    }
}
