//! Raw readers for the task manager sampler: processes, CPU, memory, GPU,
//! disk, network, and names. Every reader fails soft (None / empty).

use std::collections::HashMap;
use std::ffi::c_void;
use std::time::Instant;

use windows::Wdk::System::SystemInformation::{NtQuerySystemInformation, SystemProcessInformation};
use windows::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, FILETIME, LUID, STATUS_INFO_LENGTH_MISMATCH, UNICODE_STRING,
};
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1};
use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows::Win32::System::Performance::{
    PDH_CSTATUS_NEW_DATA, PDH_CSTATUS_VALID_DATA,
    PDH_FMT_COUNTERVALUE, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY, PDH_MORE_DATA,
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
    PdhGetFormattedCounterValue, PdhOpenQueryW,
};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::{
    GetSystemTimes, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
    QueryFullProcessImageNameW,
};
use windows::core::{HSTRING, PCWSTR, PWSTR, w};

use super::calc::{ProcId, ProcRaw};

/// The documented head of SYSTEM_PROCESS_INFORMATION. windows-rs hides the
/// private working set and the times inside `Reserved1`.
#[repr(C)]
struct SpiHead {
    next_entry_offset: u32,
    number_of_threads: u32,
    working_set_private_size: i64,
    hard_fault_count: u32,
    number_of_threads_high_watermark: u32,
    cycle_time: u64,
    create_time: i64,
    user_time: i64,
    kernel_time: i64,
    image_name: UNICODE_STRING,
    base_priority: i32,
    unique_process_id: usize,
}
const _: () = assert!(std::mem::offset_of!(SpiHead, image_name) == 56);
const _: () = assert!(std::mem::offset_of!(SpiHead, unique_process_id) == 80);

/// Reusable buffer for the process snapshot (one syscall per tick).
#[derive(Default)]
pub struct ProcReader {
    buf: Vec<u64>,
}

impl ProcReader {
    /// Every process except the System Idle Process (pid 0).
    pub fn read(&mut self) -> Vec<ProcRaw> {
        if self.buf.is_empty() {
            self.buf = vec![0; 64 * 1024];
        }
        loop {
            let bytes = (self.buf.len() * 8) as u32;
            let mut needed = 0u32;
            let st = unsafe {
                NtQuerySystemInformation(SystemProcessInformation, self.buf.as_mut_ptr().cast(), bytes, &mut needed)
            };
            if st == STATUS_INFO_LENGTH_MISMATCH {
                // Processes can start between calls; leave headroom.
                self.buf = vec![0; (needed as usize + 64 * 1024) / 8];
                continue;
            }
            if st.is_err() {
                return Vec::new();
            }
            return unsafe { parse_spi(self.buf.as_ptr().cast(), bytes as usize) };
        }
    }
}

unsafe fn parse_spi(base: *const u8, len: usize) -> Vec<ProcRaw> {
    let mut out = Vec::with_capacity(400);
    let mut off = 0usize;
    loop {
        if off + size_of::<SpiHead>() > len {
            break;
        }
        let e = unsafe { &*(base.add(off) as *const SpiHead) };
        let pid = e.unique_process_id as u32;
        if pid != 0 {
            let name = &e.image_name;
            let image = if name.Buffer.is_null() || name.Length == 0 {
                if pid == 4 { "System".to_string() } else { String::new() }
            } else {
                let s = unsafe { std::slice::from_raw_parts(name.Buffer.0, name.Length as usize / 2) };
                String::from_utf16_lossy(s)
            };
            out.push(ProcRaw {
                id: ProcId { pid, create_time: e.create_time as u64 },
                image,
                cpu_100ns: (e.kernel_time + e.user_time) as u64,
                private_ws: e.working_set_private_size.max(0) as u64,
            });
        }
        if e.next_entry_offset == 0 {
            break;
        }
        off += e.next_entry_offset as usize;
    }
    out
}

fn ft(f: FILETIME) -> u64 {
    (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64
}

/// (idle, kernel + user) in 100 ns units; kernel includes idle.
pub fn system_times() -> Option<(u64, u64)> {
    let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
    unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.ok()?;
    Some((ft(idle), ft(kernel) + ft(user)))
}

/// Machine CPU % between two `system_times` readings.
pub fn system_cpu(prev: (u64, u64), cur: (u64, u64)) -> Option<f32> {
    let idle = cur.0.checked_sub(prev.0)?;
    let total = cur.1.checked_sub(prev.1)?;
    let busy = total.checked_sub(idle)?;
    (total > 0).then(|| (busy as f64 * 100.0 / total as f64) as f32)
}

/// (used, total) physical memory in bytes.
pub fn memory() -> (u64, u64) {
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    match unsafe { GlobalMemoryStatusEx(&mut m) } {
        Ok(()) => (m.ullTotalPhys - m.ullAvailPhys, m.ullTotalPhys),
        Err(_) => (0, 0),
    }
}

/// Bytes received and sent on each interface, keyed by its LUID.
type NetCounters = HashMap<u64, (u64, u64)>;

#[derive(Default)]
pub(crate) struct NetMeter {
    last: Option<(Instant, NetCounters)>,
}

impl NetMeter {
    /// Total bytes per second for the island.
    pub fn sample(&mut self, now: Instant) -> Option<u64> {
        self.rates(now).map(|(down, up)| (down + up) as u64)
    }

    /// Separate download and upload speeds for the dock.
    pub fn rates(&mut self, now: Instant) -> Option<(f64, f64)> {
        self.update(now, net_counters())
    }

    fn update(&mut self, now: Instant, counters: Option<NetCounters>) -> Option<(f64, f64)> {
        // A missed read breaks the baseline. Never interpret lifetime bytes
        // after a reconnect as traffic from just the last second.
        let before = std::mem::replace(&mut self.last, counters.map(|c| (now, c)));
        let (at, previous) = before?;
        let (_, current) = self.last.as_ref()?;
        let secs = now.checked_duration_since(at)?.as_secs_f64();
        if secs == 0.0 {
            return None;
        }
        let (mut down, mut up) = (0.0, 0.0);
        let mut measured = false;
        for (id, &(rx, tx)) in current {
            let Some(&(old_rx, old_tx)) = previous.get(id) else { continue };
            // One counter can reset while the other keeps going.
            if let Some(delta) = rx.checked_sub(old_rx) {
                down += delta as f64;
                measured = true;
            }
            if let Some(delta) = tx.checked_sub(old_tx) {
                up += delta as f64;
                measured = true;
            }
        }
        measured.then_some((down / secs, up / secs))
    }
}

/// Octets received and sent on hardware interfaces that are up. Filter-layer
/// duplicates (QoS, WFP) and loopback are skipped so nothing counts twice.
fn net_counters() -> Option<NetCounters> {
    const HARDWARE: u8 = 1;
    const FILTER: u8 = 2;
    const LOOPBACK: u32 = 24;
    let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
    if unsafe { GetIfTable2(&mut table) }.is_err() || table.is_null() {
        return None;
    }
    let counters = unsafe {
        let t = &*table;
        std::slice::from_raw_parts(t.Table.as_ptr(), t.NumEntries as usize)
            .iter()
            .filter(|r| {
                let f = r.InterfaceAndOperStatusFlags._bitfield;
                r.Type != LOOPBACK && r.OperStatus == IfOperStatusUp && f & HARDWARE != 0 && f & FILTER == 0
            })
            .map(|r| (r.InterfaceLuid.Value, (r.InOctets, r.OutOctets)))
            .collect()
    };
    unsafe { FreeMibTable(table as *const c_void) };
    Some(counters)
}

/// PDH query for GPU engines and total disk throughput.
pub struct Pdh {
    query: PDH_HQUERY,
    gpu: Option<PDH_HCOUNTER>,
    disk: Option<PDH_HCOUNTER>,
}

/// A successful query can still contain failed counters. Both readers ask for doubles.
fn counter_value(v: &PDH_FMT_COUNTERVALUE) -> Option<f64> {
    if !matches!(v.CStatus, PDH_CSTATUS_VALID_DATA | PDH_CSTATUS_NEW_DATA) {
        return None;
    }
    let value = unsafe { v.Anonymous.doubleValue };
    (value.is_finite() && value >= 0.0).then_some(value)
}

/// The set of engines can grow between calls. Only a fresh size probe is reliable.
fn engine_buffer(
    mut read: impl FnMut(&mut u32, &mut u32, Option<*mut PDH_FMT_COUNTERVALUE_ITEM_W>) -> u32,
) -> Option<(Vec<u64>, usize)> {
    for _ in 0..3 {
        let (mut size, mut count) = (0, 0);
        if read(&mut size, &mut count, None) != PDH_MORE_DATA || size == 0 || size > 16 * 1024 * 1024 {
            return None;
        }
        // The array needs 8-byte alignment. Its names live in the same buffer.
        let mut buf = vec![0u64; (size as usize).div_ceil(8)];
        match read(&mut size, &mut count, Some(buf.as_mut_ptr().cast())) {
            PDH_MORE_DATA => continue,
            0 if count as usize <= size_of_val(&buf[..]) / size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>() => {
                return Some((buf, count as usize));
            }
            _ => return None,
        }
    }
    None
}

impl Pdh {
    pub fn open() -> Option<Pdh> {
        let mut query = PDH_HQUERY::default();
        if unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &mut query) } != 0 {
            return None;
        }
        let add = |path: PCWSTR| {
            let mut c = PDH_HCOUNTER::default();
            (unsafe { PdhAddEnglishCounterW(query, path, 0, &mut c) } == 0).then_some(c)
        };
        let gpu = add(w!("\\GPU Engine(*)\\Utilization Percentage"));
        let disk = add(w!("\\PhysicalDisk(_Total)\\Disk Bytes/sec"));
        Some(Pdh { query, gpu, disk })
    }

    pub fn collect(&self) -> bool {
        unsafe { PdhCollectQueryData(self.query) == 0 }
    }

    pub fn disk_bps(&self) -> Option<u64> {
        let c = self.disk?;
        let mut v = PDH_FMT_COUNTERVALUE::default();
        if unsafe { PdhGetFormattedCounterValue(c, PDH_FMT_DOUBLE, None, &mut v) } != 0 {
            return None;
        }
        counter_value(&v).map(|bps| bps as u64)
    }

    /// (instance name, utilisation %) for every GPU engine instance.
    pub fn gpu_instances(&self) -> Vec<(String, f64)> {
        let Some(c) = self.gpu else { return Vec::new() };
        let Some((buf, count)) = engine_buffer(|size, count, items| unsafe {
            PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, size, count, items)
        }) else { return Vec::new() };
        let items = unsafe { std::slice::from_raw_parts(buf.as_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>(), count) };
        items.iter()
            .filter_map(|i| {
                let value = counter_value(&i.FmtValue)?;
                if i.szName.is_null() {
                    return None;
                }
                Some((unsafe { i.szName.to_string() }.ok()?, value))
            })
            .collect()
    }
}

impl Drop for Pdh {
    fn drop(&mut self) {
        unsafe { PdhCloseQuery(self.query) };
    }
}

/// The LUID of the first NVIDIA adapter, if there is one.
pub fn nvidia_luid() -> Option<LUID> {
    const NVIDIA: u32 = 0x10DE;
    let f: IDXGIFactory1 = unsafe { CreateDXGIFactory1() }.ok()?;
    (0..8).find_map(|i| {
        let d = unsafe { f.EnumAdapters1(i).ok()?.GetDesc1().ok()? };
        (d.VendorId == NVIDIA).then_some(d.AdapterLuid)
    })
}

/// The full LUID of every NPU adapter, through DXCore. MCDM devices
/// never appear in DXGI, so the factory's hardware-type attribute is the
/// only way to find them. Empty without an NPU.
pub fn npu_luids() -> Vec<super::calc::AdapterId> {
    use windows::Win32::Graphics::DXCore::{DXCoreCreateAdapterFactory, IDXCoreAdapter, IDXCoreAdapterFactory, IDXCoreAdapterList, InstanceLuid};
    // dxcore_interface.h: the windows crate doesn't carry these constants.
    const NPU: windows::core::GUID = windows::core::GUID::from_values(0xd46140c4, 0xadd7, 0x451b, [0x9e, 0x56, 0x06, 0xfe, 0x8c, 0x3b, 0x58, 0xed]);
    unsafe {
        let Ok(factory) = DXCoreCreateAdapterFactory::<IDXCoreAdapterFactory>() else { return Vec::new() };
        let Ok(list) = factory.CreateAdapterList::<IDXCoreAdapterList>(&[NPU]) else { return Vec::new() };
        (0..list.GetAdapterCount())
            .filter_map(|i| {
                let adapter = list.GetAdapter::<IDXCoreAdapter>(i).ok()?;
                if !adapter.IsPropertySupported(InstanceLuid) {
                    return None;
                }
                let mut luid = windows::Win32::Foundation::LUID::default();
                adapter.GetProperty(InstanceLuid, size_of_val(&luid), (&mut luid as *mut _) as *mut c_void).ok()?;
                Some((luid.HighPart as u32, luid.LowPart))
            })
            .collect()
    }
}

/// What Windows' own Task Manager reads (documented in d3dkmthk.h).
/// NVIDIA's library gives the same, but leaves 20 MB behind when unloaded.
pub fn gpu_temperature(luid: LUID) -> Option<u32> {
    #[repr(C)]
    struct Open {
        luid: LUID,
        adapter: u32,
    }
    #[repr(C)]
    struct Query {
        adapter: u32,
        kind: u32,
        data: *mut c_void,
        size: u32,
    }
    /// D3DKMT_ADAPTER_PERFDATA
    #[repr(C)]
    #[derive(Default)]
    struct Perf {
        index: u32,
        memory: [u64; 5],
        fan_rpm: u32,
        power: u32,
        /// In tenths of a degree.
        temperature: u32,
        power_state_override: u8,
    }
    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn D3DKMTOpenAdapterFromLuid(open: *mut Open) -> i32;
        fn D3DKMTQueryAdapterInfo(query: *const Query) -> i32;
        fn D3DKMTCloseAdapter(adapter: *const u32) -> i32;
    }
    const ADAPTER_PERF_DATA: u32 = 62;
    let mut open = Open { luid, adapter: 0 };
    let mut perf = Perf::default();
    let read = unsafe {
        if D3DKMTOpenAdapterFromLuid(&mut open) < 0 {
            return None;
        }
        let query = Query { adapter: open.adapter, kind: ADAPTER_PERF_DATA, data: (&raw mut perf).cast(), size: size_of::<Perf>() as u32 };
        let read = D3DKMTQueryAdapterInfo(&query) >= 0;
        D3DKMTCloseAdapter(&open.adapter);
        read
    };
    // Drivers that can't tell say 0.
    (read && (10..=1350).contains(&perf.temperature)).then(|| (perf.temperature + 5) / 10)
}

/// Full Win32 path of a process's exe (None for protected processes).
pub fn exe_path(pid: u32) -> Option<String> {
    let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    let r = unsafe { QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len) };
    unsafe {
        let _ = CloseHandle(h);
    }
    r.ok()?;
    Some(String::from_utf16_lossy(&buf[..len as usize]))
}

/// True when we are denied PROCESS_TERMINATE (the process runs elevated or
/// belongs to another user).
pub fn needs_admin(pid: u32) -> bool {
    match unsafe { OpenProcess(PROCESS_TERMINATE, false, pid) } {
        Ok(h) => {
            unsafe {
                let _ = CloseHandle(h);
            }
            false
        }
        Err(e) => e.code() == ERROR_ACCESS_DENIED.to_hresult(),
    }
}

/// The exe's FileDescription ("Google Chrome"), if it has one.
pub fn file_description(path: &str) -> Option<String> {
    let p = HSTRING::from(path);
    let size = unsafe { GetFileVersionInfoSizeW(&p, None) };
    if size == 0 {
        return None;
    }
    let mut data = vec![0u8; size as usize];
    unsafe { GetFileVersionInfoW(&p, None, size, data.as_mut_ptr().cast()) }.ok()?;
    let block = data.as_ptr() as *const c_void;
    let mut ptr: *mut c_void = std::ptr::null_mut();
    let mut len = 0u32;
    let lang = if unsafe { VerQueryValueW(block, w!("\\VarFileInfo\\Translation"), &mut ptr, &mut len) }.as_bool()
        && len >= 4
    {
        let pair = unsafe { std::slice::from_raw_parts(ptr as *const u16, 2) };
        format!("{:04x}{:04x}", pair[0], pair[1])
    } else {
        "040904b0".to_string()
    };
    let sub = HSTRING::from(format!("\\StringFileInfo\\{lang}\\FileDescription"));
    if !unsafe { VerQueryValueW(block, &sub, &mut ptr, &mut len) }.as_bool() || len == 0 {
        return None;
    }
    let text = unsafe { std::slice::from_raw_parts(ptr as *const u16, len as usize) };
    first_string(text)
}

/// Up to the first zero: some programs give a wrong length, and what follows
/// in their resources comes along.
fn first_string(text: &[u16]) -> Option<String> {
    let s = String::from_utf16_lossy(text.split(|c| *c == 0).next()?).trim().to_string();
    (!s.is_empty()).then_some(s)
}

/// Keep the description only while the process that supplied it is alive.
#[derive(Default)]
pub struct Names {
    descriptions: HashMap<ProcId, (Option<String>, Option<String>)>,
    admin: HashMap<ProcId, bool>,
}

impl Names {
    /// (exe path, FileDescription) for a group; tries each pid until one opens.
    pub fn resolve(&mut self, procs: &[ProcId]) -> (Option<String>, Option<String>) {
        if let Some(v) = procs.iter().find_map(|id| self.descriptions.get(id)) {
            return v.clone();
        }
        let Some(&first) = procs.first() else { return (None, None) };
        let (owner, path) = procs.iter().find_map(|&p| exe_path(p.pid).map(|path| (p, Some(path)))).unwrap_or((first, None));
        let desc = path.as_deref().and_then(file_description);
        self.descriptions.insert(owner, (path.clone(), desc.clone()));
        (path, desc)
    }

    pub fn admin(&mut self, id: ProcId) -> bool {
        *self.admin.entry(id).or_insert_with(|| needs_admin(id.pid))
    }

    pub fn retain(&mut self, alive: &HashMap<ProcId, u64>) {
        self.descriptions.retain(|id, _| alive.contains_key(id));
        self.admin.retain(|id, _| alive.contains_key(id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_cpu_delta_is_not_an_idle_pc() {
        assert_eq!(system_cpu((0, 0), (100, 100)), Some(0.0));
        assert_eq!(system_cpu((0, 0), (1, 4)), Some(75.0));
        assert_eq!(system_cpu((0, 0), (0, 0)), None);
        assert_eq!(system_cpu((4, 8), (3, 9)), None);
        assert_eq!(system_cpu((4, 8), (7, 9)), None);
    }

    #[test]
    fn a_reused_pid_does_not_inherit_icons_or_access_rights() {
        let old = ProcId { pid: 10, create_time: 1 };
        let new = ProcId { pid: 10, create_time: 2 };
        let mut names = Names::default();
        names.descriptions.insert(old, (None, Some("Old".into())));
        names.admin.insert(old, true);
        names.retain(&HashMap::from([(new, 0)]));
        assert!(names.descriptions.is_empty() && names.admin.is_empty());
    }

    #[test]
    fn both_new_and_unchanged_counters_are_read_but_missing_is_not_idle() {
        use windows::Win32::System::Performance::PDH_CSTATUS_INVALID_DATA;
        let read = |status, value| {
            let mut v = PDH_FMT_COUNTERVALUE { CStatus: status, ..Default::default() };
            v.Anonymous.doubleValue = value;
            counter_value(&v)
        };
        assert_eq!(read(PDH_CSTATUS_VALID_DATA, 0.0), Some(0.0));
        assert_eq!(read(PDH_CSTATUS_NEW_DATA, 73.25), Some(73.25));
        assert_eq!(read(PDH_CSTATUS_INVALID_DATA, 0.0), None);
        for bad in [-1.0, f64::NAN, f64::INFINITY] {
            assert_eq!(read(PDH_CSTATUS_NEW_DATA, bad), None);
        }
    }

    #[test]
    fn a_growing_engine_list_is_measured_again_before_retrying() {
        let mut attempts = 0;
        let (_, count) = engine_buffer(|size, count, items| {
            if items.is_none() {
                assert_eq!(*size, 0);
                attempts += 1;
                *size = attempts * 128;
                return PDH_MORE_DATA;
            }
            if attempts == 1 {
                *size = 0;
                return PDH_MORE_DATA;
            }
            assert_eq!(*size, 256);
            *count = 2;
            0
        }).unwrap();
        assert_eq!((attempts, count), (2, 2));
    }

    #[test]
    fn a_broken_counter_cannot_retry_forever_or_overrun_its_buffer() {
        let mut calls = 0;
        assert!(engine_buffer(|size, _, _| {
            calls += 1;
            *size = 128;
            PDH_MORE_DATA
        }).is_none());
        assert_eq!(calls, 6);
        assert!(engine_buffer(|size, count, items| {
            *size = 128;
            *count = u32::MAX;
            if items.is_none() { PDH_MORE_DATA } else { 0 }
        }).is_none());
    }

    #[test]
    fn a_reconnected_adapter_starts_at_its_own_baseline() {
        let mut meter = NetMeter::default();
        let start = Instant::now();
        let at = |s| start + std::time::Duration::from_secs(s);
        let wifi = |rx, tx| Some(NetCounters::from([(1, (rx, tx))]));
        assert_eq!(meter.update(at(0), wifi(500, 200)), None);
        assert_eq!(meter.update(at(2), wifi(2_500, 210)), Some((1_000.0, 5.0)));
        assert_eq!(meter.update(at(3), Some(NetCounters::new())), None);
        assert_eq!(meter.update(at(4), wifi(9_000_000, 8_000_000)), None);
        assert_eq!(meter.update(at(5), wifi(9_000_005, 8_000_002)), Some((5.0, 2.0)));
        assert_eq!(meter.update(at(6), None), None);
        assert_eq!(meter.update(at(7), wifi(12_000_000, 9_000_000)), None);
        assert_eq!(meter.update(at(8), wifi(12_000_000, 9_000_000)), Some((0.0, 0.0)));
    }

    #[test]
    fn changing_adapters_does_not_mask_other_traffic() {
        let mut meter = NetMeter::default();
        let mut t = Instant::now();
        let mut tick = |pairs: &[(u64, (u64, u64))]| {
            t += std::time::Duration::from_secs(1);
            meter.update(t, Some(pairs.iter().copied().collect()))
        };
        assert_eq!(tick(&[(1, (80, 60))]), None);
        assert_eq!(tick(&[(2, (8_000, 9_000)), (1, (90, 80))]), Some((10.0, 20.0)));
        assert_eq!(tick(&[(1, (95, 85)), (2, (8_001, 9_002))]), Some((6.0, 7.0)));
        assert_eq!(tick(&[(1, (100, 90))]), Some((5.0, 5.0)));
        assert_eq!(tick(&[(3, (8_001, 9_002))]), None);
    }

    #[test]
    fn counter_resets_are_handled_each_way_and_zero_time_is_not_a_speed() {
        let mut meter = NetMeter::default();
        let t = Instant::now();
        let mut tick = |s, rx, tx| {
            meter.update(t + std::time::Duration::from_secs(s), Some(NetCounters::from([(1, (rx, tx))])))
        };
        assert_eq!(tick(0, 50, 50), None);
        assert_eq!(tick(0, 70, 70), None);
        assert_eq!(tick(1, 0, 77), Some((0.0, 7.0)));
        assert_eq!(tick(2, 9, 0), Some((9.0, 0.0)));
        assert_eq!(tick(3, 50, 50), Some((41.0, 50.0)));
        assert_eq!(tick(4, 0, 0), None);
        assert_eq!(tick(5, 6, 3), Some((6.0, 3.0)));
    }

    /// What opening each source again and again leaves behind:
    /// cargo test live_memory_of_the_sources -- --ignored --nocapture
    #[test]
    #[ignore]
    fn live_memory_of_the_sources() {
        use crate::render::device::tests::memory;
        fn many(what: &str, job: impl Fn() + Copy + Send + 'static) {
            for round in 1..=3 {
                let t = std::time::Instant::now();
                for _ in 0..20 {
                    std::thread::spawn(job).join().unwrap();
                }
                println!("{what} {}: {} ({} ms each)", round * 20, memory(), t.elapsed().as_millis() / 20);
            }
        }
        println!("at first: {}", memory());
        many("thread", || {});
        many("processes", || drop(ProcReader::default().read()));
        many("graphics card", || { let _ = nvidia_luid(); });
        many("npu", || { let _ = npu_luids(); });
        many("network", || { let _ = net_counters(); });
        many("counters opened", || { let _ = Pdh::open(); });
        many("counters read", || {
            if let Some(p) = Pdh::open() {
                p.collect();
            }
        });
        many("temperature", || { let _ = nvidia_luid().and_then(gpu_temperature); });
    }

    #[test]
    fn a_name_ends_at_its_first_zero() {
        let name = |t: &str| first_string(&t.encode_utf16().collect::<Vec<u16>>());
        assert_eq!(name("Some App\0\08\u{18}\u{1}FileVer").as_deref(), Some("Some App"));
        assert_eq!((name("Other").as_deref(), name("\0x"), name("")), (Some("Other"), None, None));
    }
}
