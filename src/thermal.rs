//! Opt-in, read-only sensor snapshots. Each tick has at most one worker.
//! A board/ACPI thermal zone isn't necessarily the CPU. Only use readings
//! whose device can be identified, and never show a missing sensor as 0 °C.
use crate::events::{AppEvent, EventSender};
use crate::i18n::tr;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, CoCreateInstance, CoSetProxyBlanket, EOAC_NONE, RPC_C_AUTHN_LEVEL_CALL,
    RPC_C_IMP_LEVEL_IMPERSONATE,
};
use windows::Win32::System::Rpc::{RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::System::Wmi::{
    IWbemClassObject, IWbemLocator, WBEM_FLAG_FORWARD_ONLY, WBEM_FLAG_RETURN_IMMEDIATELY,
    WbemLocator,
};
use windows::core::{BSTR, PCWSTR, w};

pub type Readings = [Option<u32>; 3];

mod hwinfo;
mod native;
mod zenbook;

#[derive(Default, Debug, Clone, Copy)]
pub struct Sample {
    values: Readings,
    ec: bool,
    pmt: bool,
}
impl From<Readings> for Sample {
    fn from(values: Readings) -> Self {
        Self {
            values,
            ..Default::default()
        }
    }
}
impl Sample {
    fn labels(self) -> [&'static str; 3] {
        [
            if self.ec { "CPU (EC)" } else { tr("CPU") },
            if self.pmt { "GPU (PMT)" } else { tr("GPU") },
            tr("Battery"),
        ]
    }
}

#[derive(Clone, Copy)]
enum Snapshot {
    Off,
    Waiting(Instant),
    Ready(Instant, Sample, Duration),
}
static CURRENT: Mutex<Snapshot> = Mutex::new(Snapshot::Off);
const MAX_LATENCY: Duration = Duration::from_secs(20);

#[derive(Default)]
pub struct Monitor {
    interval: u32,
    limits: [u32; 3],
    generation: u64,
    since: Option<Instant>,
    hot: [bool; 3],
}
impl Monitor {
    /// Returns true only when the Windows timer must change. A foreground
    /// transition must never postpone a deadline or reset warning latches.
    pub fn configure(&mut self, interval: u32, limits: [u32; 3]) -> bool {
        for (i, v) in limits.iter().enumerate() {
            if self.limits[i] != *v {
                self.hot[i] = false;
            }
        }
        self.limits = limits;
        if self.interval == interval {
            return false;
        }
        let enabled = self.interval != 0;
        self.interval = interval;
        if enabled != (interval != 0) {
            self.generation = self.generation.wrapping_add(1);
            self.since = None;
            self.hot = [false; 3];
            if let Ok(mut state) = CURRENT.lock() {
                *state = if interval == 0 {
                    Snapshot::Off
                } else {
                    Snapshot::Waiting(Instant::now())
                };
            }
        }
        true
    }

    pub fn awaiting_result(&self) -> bool {
        self.since.is_some()
    }

    pub fn sample(&mut self, tx: &EventSender) {
        if self.interval == 0 || self.since.is_some() {
            return;
        }
        let epoch = self.generation;
        let tx = tx.clone();
        // One lock even across rapid off/on toggles. Never pile up workers
        // behind a blocked firmware call.
        static ACTIVE: Mutex<()> = Mutex::new(());
        let worker = std::thread::Builder::new()
            .name("sensors".into())
            .spawn(move || {
                let values = if let Ok(_guard) = ACTIVE.try_lock() {
                    read()
                } else {
                    Sample::default()
                };
                tx.send(AppEvent::Temperatures(epoch, values));
            });
        if worker.is_ok() {
            self.since = Some(Instant::now());
        }
    }

    pub fn accept(&mut self, epoch: u64, sample: impl Into<Sample>) -> Option<String> {
        if self.interval == 0 || epoch != self.generation {
            return None;
        }
        let at = self.since.take()?;
        if at.elapsed() > MAX_LATENCY {
            return None;
        }
        let sample = sample.into();
        let readings = sample.values;
        let ttl = Duration::from_secs(u64::from(self.interval)) + MAX_LATENCY;
        if let Ok(mut state) = CURRENT.lock() {
            *state = Snapshot::Ready(at, sample, ttl);
        }
        let mut alerts = readings;
        for (i, value) in readings.into_iter().enumerate() {
            if let Some(v) = value
                && v + 5 <= self.limits[i]
            {
                self.hot[i] = false;
            }
            if !self.hot[i] && value.is_some_and(|v| v >= self.limits[i]) {
                self.hot[i] = true;
            } else {
                alerts[i] = None;
            }
        }
        let msg = summary(Sample {
            values: alerts,
            ..sample
        });
        (!msg.is_empty()).then_some(msg)
    }
}

fn summary(sample: Sample) -> String {
    sample
        .values
        .iter()
        .zip(sample.labels())
        .filter_map(|(val, name)| val.map(|v| format!("{name} {v}°C")))
        .collect::<Vec<_>>()
        .join("  ·  ")
}
fn snapshot() -> Snapshot {
    CURRENT.lock().map_or(Snapshot::Off, |s| *s)
}
fn description(state: Snapshot, index: usize) -> String {
    let labels = match state {
        Snapshot::Ready(_, s, _) => s.labels(),
        _ => Sample::default().labels(),
    };
    let Some(&name) = labels.get(index) else {
        return String::new();
    };
    let msg = match state {
        Snapshot::Off => tr("Off"),
        Snapshot::Waiting(at) if at.elapsed() <= MAX_LATENCY => tr("Waiting"),
        Snapshot::Ready(at, values, ttl) if at.elapsed() <= ttl => {
            if let Some(v) = values.values[index] {
                return format!("{name} · {v}°C");
            }
            tr("No reading")
        }
        _ => tr("Outdated"),
    };
    format!("{name} · {msg}")
}
pub fn sensor_status(index: usize) -> String {
    description(snapshot(), index)
}
pub fn status() -> Option<String> {
    let Snapshot::Ready(at, values, ttl) = snapshot() else {
        return None;
    };
    if at.elapsed() > ttl {
        return None;
    }
    let msg = summary(values);
    Some(if msg.is_empty() {
        tr("No temperature sensor").into()
    } else {
        msg
    })
}

fn sensor(id: &str) -> Option<usize> {
    let id = id.to_ascii_lowercase();
    let device = id.trim_start_matches('/').split('/').next()?;
    if matches!(device, "amdcpu" | "intelcpu" | "cpu") {
        Some(0)
    } else if matches!(
        device,
        "gpu-nvidia" | "gpu-amd" | "gpu-intel" | "nvidiagpu" | "atigpu"
    ) {
        Some(1)
    } else if device == "battery" {
        Some(2)
    } else {
        None
    }
}

// Temperature channels can also report headroom, memory and hot spots.
// A device identifier alone cannot distinguish these from a current reading.
fn direct_sensor(slot: usize, name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    let n = lower.as_str();
    match slot {
        0 => {
            matches!(
                n,
                "cpu package"
                    | "core max"
                    | "cpu core"
                    | "cpu cores"
                    | "cpu (tctl/tdie)"
                    | "core (tctl/tdie)"
                    | "core (tdie)"
                    | "cpu die (average)"
                    | "cpu temperature"
                    | "core average"
                    | "package"
            ) || ["cpu core #", "core #", "cpu core ", "core "]
                .iter()
                .any(|prefix| {
                    n.strip_prefix(prefix)
                        .is_some_and(|v| !v.is_empty() && v.bytes().all(|c| c.is_ascii_digit()))
                })
        }
        1 => matches!(
            n,
            "gpu" | "gpu core" | "gpu temperature" | "gpu edge" | "gpu gt"
        ),
        2 => matches!(n, "battery temperature" | "battery" | "temperature"),
        _ => false,
    }
}

fn update(values: &mut Readings, slot: usize, celsius: f64) {
    let max = if slot == 2 { 90.0 } else { 135.0 };
    if celsius.is_finite() && (1.0..=max).contains(&celsius) {
        values[slot] = Some(values[slot].unwrap_or_default().max(celsius.round() as u32));
    }
}
fn property(row: &IWbemClassObject, key: PCWSTR) -> Option<VARIANT> {
    let mut v = VARIANT::default();
    unsafe { row.Get(key, 0, &mut v, None, None) }.ok()?;
    Some(v)
}

fn query(namespace: &str, sql: &str, mut f: impl FnMut(&IWbemClassObject)) -> Option<()> {
    unsafe {
        let loc: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER).ok()?;
        let svc = loc
            .ConnectServer(
                &BSTR::from(namespace),
                &BSTR::new(),
                &BSTR::new(),
                &BSTR::new(),
                0,
                &BSTR::new(),
                None,
            )
            .ok()?;
        CoSetProxyBlanket(
            &svc,
            RPC_C_AUTHN_WINNT,
            RPC_C_AUTHZ_NONE,
            None,
            RPC_C_AUTHN_LEVEL_CALL,
            RPC_C_IMP_LEVEL_IMPERSONATE,
            None,
            EOAC_NONE,
        )
        .ok()?;
        let rows = svc
            .ExecQuery(
                &BSTR::from("WQL"),
                &BSTR::from(sql),
                WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
                None,
            )
            .ok()?;
        let started = Instant::now();
        for _ in 0..96 {
            let mut buf = [None];
            let mut got = 0;
            rows.Next(400, &mut buf, &mut got).ok().ok()?;
            if got == 0 || started.elapsed() > Duration::from_secs(2) {
                break;
            }
            f(buf[0].as_ref()?);
        }
    }
    Some(())
}

fn read() -> Sample {
    let mut values = [None; 3];
    hwinfo::fill(&mut values);
    if values.iter().all(Option::is_some) {
        return values.into();
    }
    native::fill(&mut values);
    if values.iter().all(Option::is_some) {
        return values.into();
    }
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
    if unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok() {
        // Discover a newly started external monitor on the very next poll.
        // Never open a WMI namespace once a full set is already available.
        for root in [r"ROOT\LibreHardwareMonitor", r"ROOT\OpenHardwareMonitor"] {
            let missing = values.map(|v| v.is_none());
            query(
                root,
                "SELECT Identifier,Name,Value FROM Sensor WHERE SensorType='Temperature'",
                |row| {
                    let Some(id) =
                        property(row, w!("Identifier")).and_then(|v| BSTR::try_from(&v).ok())
                    else {
                        return;
                    };
                    let Some(index) = sensor(&String::from_utf16_lossy(&id)) else {
                        return;
                    };
                    if missing[index]
                        && let Some(label) =
                            property(row, w!("Name")).and_then(|v| BSTR::try_from(&v).ok())
                        && direct_sensor(index, &String::from_utf16_lossy(&label))
                        && let Some(t) =
                            property(row, w!("Value")).and_then(|v| f64::try_from(&v).ok())
                    {
                        update(&mut values, index, t);
                    }
                },
            );
            if values.iter().all(Option::is_some) {
                break;
            }
        }
        if values[2].is_none() {
            query(
                r"ROOT\WMI",
                "SELECT Temperature FROM BatteryTemperature WHERE Active=TRUE",
                |row| {
                    if let Some(t) =
                        property(row, w!("Temperature")).and_then(|v| u32::try_from(&v).ok())
                    {
                        update(&mut values, 2, f64::from(t) / 10.0 - 273.15);
                    }
                },
            );
        }
        unsafe {
            CoUninitialize();
        }
    }
    if values[1].is_none() {
        use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1};
        if let Ok(f) = unsafe { CreateDXGIFactory1::<IDXGIFactory1>() } {
            for index in 0..8 {
                let Ok(adapter) = (unsafe { f.EnumAdapters1(index) }) else {
                    break;
                };
                if let Ok(desc) = unsafe { adapter.GetDesc1() }
                    && let Some(t) = crate::taskmgr::sys::gpu_temperature(desc.AdapterLuid)
                {
                    update(&mut values, 1, f64::from(t));
                }
            }
        }
    }
    // Keep existing package / discrete GPU readings when available.
    let mut sample = Sample::from(values);
    if values[0].is_none()
        && let Some(c) = zenbook::cpu()
    {
        update(&mut sample.values, 0, c);
        sample.ec = sample.values[0].is_some();
    }
    if values[1].is_none()
        && let Some(c) = native::graphics_die()
    {
        sample.values[1] = Some(c);
        sample.pmt = true;
    }
    sample
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn board_sensors_are_not_cpu_readings() {
        assert_eq!(sensor("/intelcpu/0/temperature/1"), Some(0));
        assert_eq!(sensor("/gpu-amd/2/temperature/0"), Some(1));
        assert_eq!(sensor("/battery/0/temperature/1"), Some(2));
        assert_eq!(sensor("/lpc/0/temperature/0"), None);
        let mut v = [None; 3];
        for x in [f64::NAN, 0.0, 999.0, -31.0] {
            update(&mut v, 0, x);
        }
        assert_eq!(v, [None; 3]);
    }
    #[test]
    fn wmi_ignores_temperature_delta_and_memory_probes() {
        assert!(direct_sensor(0, "CPU Core #12"));
        assert!(direct_sensor(0, "CPU Package"));
        assert!(direct_sensor(1, "GPU Core"));
        assert!(direct_sensor(2, "Battery Temperature"));
        assert!(!direct_sensor(0, "Core #1 Distance to TjMax"));
        assert!(!direct_sensor(1, "GPU Memory Junction"));
        assert!(!direct_sensor(1, "GPU Hot Spot"));
        assert!(!direct_sensor(0, "System"));
    }

    #[test]
    fn warning_needs_valid_reading_and_hysteresis() {
        let mut m = Monitor::default();
        assert!(m.configure(30, [90, 85, 45]));
        let epoch = m.generation;
        for (value, warn) in [
            (Some(89), false),
            (Some(90), true),
            (None, false),
            (Some(89), false),
            (Some(91), false),
            (Some(85), false),
            (Some(92), true),
        ] {
            m.since = Some(Instant::now());
            assert_eq!(m.accept(epoch, [value, None, None]).is_some(), warn);
        }
        m.configure(0, [90, 85, 45]);
        assert!(m.accept(epoch, [Some(98); 3]).is_none());
    }
    #[test]
    fn interval_and_limits_change_independently() {
        let mut m = Monitor::default();
        let limits = [80, 77, 42];
        assert!(m.configure(10, limits));
        let e = m.generation;
        m.since = Some(Instant::now());
        assert!(m.accept(e, [None, Some(77), Some(42)]).is_some());
        assert_eq!(m.hot, [false, true, true]);
        assert!(!m.configure(10, limits));
        assert!(m.configure(120, limits));
        assert_eq!(m.generation, e);
        m.since = Some(Instant::now());
        assert!(m.accept(e, [None, Some(78), Some(44)]).is_none());
        assert!(!m.configure(120, [80, 79, 42]));
        assert_eq!(m.hot, [false, false, true]);
        m.since = Some(Instant::now() - Duration::from_secs(21));
        assert!(m.accept(e, [Some(99); 3]).is_none());
        assert!(m.configure(0, limits));
        assert!(m.configure(30, limits));
        m.since = Some(Instant::now());
        assert!(m.accept(e, [Some(99); 3]).is_none());
        assert!(m.accept(m.generation, [Some(99), None, None]).is_some());
        m.configure(0, limits);
    }

    #[test]
    fn missing_and_expired_are_distinct_from_current() {
        let t = Instant::now();
        let ready = Snapshot::Ready(t, [None, Some(77), None].into(), MAX_LATENCY);
        assert!(description(ready, 1).contains("77°C"));
        assert!(description(ready, 0).contains(tr("No reading")));
        assert!(description(Snapshot::Off, 2).contains(tr("Off")));
        let old = Snapshot::Ready(
            t - Duration::from_secs(25),
            [Some(99); 3].into(),
            MAX_LATENCY,
        );
        assert!(description(old, 0).contains(tr("Outdated")));
        assert!(!description(old, 1).contains("99"));
        assert!(description(ready, 9).is_empty());
    }

    #[test]
    fn named_sources_follow_the_sample_including_alerts() {
        let s = Sample {
            values: [Some(87), Some(65), None],
            ec: true,
            pmt: true,
        };
        let state = Snapshot::Ready(Instant::now(), s, MAX_LATENCY);
        assert!(description(state, 0).contains("CPU (EC)"));
        assert!(description(state, 1).contains("GPU (PMT)"));
        assert!(description(state, 2).contains(tr("No reading")));
        assert!(summary(s).contains("GPU (PMT) 65°C"));
        assert!(!summary(Sample::from(s.values)).contains("(EC)"));
    }

    #[test]
    #[ignore]
    fn live_supported_temperature_sources_only() {
        let sample = read();
        println!("Supported sensors, CPU/GPU/battery: {sample:?}");
        let v = sample.values;
        assert!(v.iter().flatten().all(|x| (1..=135).contains(x)));
        if v.iter().all(Option::is_none) {
            println!("UNAVAILABLE: no attributable readings. Range test only.");
        }
    }
}
