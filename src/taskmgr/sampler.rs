//! The sampling thread. Started when the task manager panel opens and
//! stopped when it closes, so it costs nothing the rest of the time.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use super::calc::{AppRow, ProcId, display_fallback, find_rows, group, top_n};
use super::sys::{self, Names, Pdh, ProcReader};
use crate::config::SortBy;
use crate::events::{AppEvent, EventSender};

const PERIOD: Duration = Duration::from_secs(1);
/// The first sample comes sooner so the panel fills almost at once.
const FIRST_SAMPLE_MS: u64 = 300;
/// The tab stays open this long before anything is read, so turning past it
/// costs nothing.
const SETTLE: Duration = Duration::from_millis(150);

#[derive(Clone, Debug, Default)]
pub struct SystemSample {
    /// A reading in the UI queue may outlive its panel.
    pub generation: u64,
    pub cpu: Option<f32>,
    pub mem_used: u64,
    pub mem_total: u64,
    pub gpu: Option<f32>,
    pub gpu_temp_c: Option<u32>,
    pub has_npu: bool,
    /// A missing reading on an installed NPU is different from an idle one.
    pub npu: Option<f32>,
    pub disk_bps: Option<u64>,
    pub net_bps: Option<u64>,
    pub apps: Vec<AppRow>,
    /// A new timed reading; false for rows sent again after a sort or a
    /// search, which must not move the graphs (#39).
    pub reading: bool,
}

enum Cmd {
    Sort(SortBy),
    /// Rows for what was typed, from every app; empty: the top ones again.
    Find(String),
    Stop,
}

pub struct Sampler {
    cmd: Sender<Cmd>,
    generation: u64,
}

impl Sampler {
    pub fn start(tx: EventSender, rows: usize, sort: SortBy) -> Sampler {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let generation = NEXT.fetch_add(1, Ordering::Relaxed);
        let (cmd, rx) = channel();
        let spawned = std::thread::Builder::new().name("taskmgr-sampler".into()).spawn(move || {
            let Some((sort, query)) = settled(&rx, SETTLE, sort) else { return };
            let mut st = State { query, ..State::new(rows, sort, generation) };
            st.prime();
            let mut due = Instant::now() + Duration::from_millis(FIRST_SAMPLE_MS);
            let mut measured = false;
            loop {
                match wait_for_input(&rx, due) {
                    Ok(Cmd::Sort(s)) => st.sort = s,
                    Ok(Cmd::Find(q)) => st.query = q,
                    Ok(Cmd::Stop) | Err(RecvTimeoutError::Disconnected) => break,
                    Err(RecvTimeoutError::Timeout) => {
                        tx.send(AppEvent::TaskSample(st.sample()));
                        measured = true;
                        due = next_tick(due, Instant::now());
                        continue;
                    }
                }
                // While warming up, keep the new query without sending made-up zeroes.
                if measured {
                    tx.send(AppEvent::TaskSample(st.resend()));
                }
            }
        });
        if let Err(e) = spawned {
            crate::log::debug(&format!("task manager sampler failed to start: {e}"));
        }
        Sampler { cmd, generation }
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn set_sort(&self, s: SortBy) {
        let _ = self.cmd.send(Cmd::Sort(s));
    }

    pub fn find(&self, typed: &str) {
        let _ = self.cmd.send(Cmd::Find(typed.to_string()));
    }

    /// Signals the thread and returns at once; it exits within one wait.
    pub fn stop(self) {
        let _ = self.cmd.send(Cmd::Stop);
    }
}

/// A queued keystroke must not take priority over a reading that is already due.
fn wait_for_input(rx: &Receiver<Cmd>, due: Instant) -> Result<Cmd, RecvTimeoutError> {
    let wait = due.saturating_duration_since(Instant::now());
    if wait.is_zero() {
        return Err(RecvTimeoutError::Timeout);
    }
    rx.recv_timeout(wait)
}

/// Keep the original cadence. After suspend or a slow counter, skip missed ticks.
fn next_tick(due: Instant, finished: Instant) -> Instant {
    if finished >= due + PERIOD { finished + PERIOD } else { due + PERIOD }
}

/// Waits until the tab has been open for `time`: what is asked for by then
/// (how to sort, what was typed), or None when it closed again.
fn settled(rx: &Receiver<Cmd>, time: Duration, mut sort: SortBy) -> Option<(SortBy, String)> {
    let until = Instant::now() + time;
    let mut query = String::new();
    loop {
        match wait_for_input(rx, until) {
            Ok(Cmd::Sort(s)) => sort = s,
            Ok(Cmd::Find(q)) => query = q,
            Ok(Cmd::Stop) | Err(RecvTimeoutError::Disconnected) => return None,
            Err(RecvTimeoutError::Timeout) => return Some((sort, query)),
        }
    }
}

struct State {
    rows: usize,
    sort: SortBy,
    /// What was typed in the search box.
    query: String,
    procs: ProcReader,
    names: Names,
    pdh: Option<Pdh>,
    npu_luids: Vec<super::calc::AdapterId>,
    nvidia: Option<windows::Win32::Foundation::LUID>,
    prev_cpu: HashMap<ProcId, u64>,
    prev_sys: Option<(u64, u64)>,
    net: sys::NetMeter,
    prev_at: Instant,
    cpus: u32,
    last: SystemSample,
    all_rows: Vec<AppRow>,
}

impl State {
    fn new(rows: usize, sort: SortBy, generation: u64) -> State {
        State {
            rows,
            sort,
            query: String::new(),
            procs: ProcReader::default(),
            names: Names::default(),
            pdh: Pdh::open(),
            npu_luids: sys::npu_luids(),
            nvidia: sys::nvidia_luid(),
            prev_cpu: HashMap::new(),
            prev_sys: None,
            net: sys::NetMeter::default(),
            prev_at: Instant::now(),
            cpus: std::thread::available_parallelism().map_or(1, |n| n.get() as u32),
            last: SystemSample { generation, ..Default::default() },
            all_rows: Vec::new(),
        }
    }

    /// Baseline counters so the first real sample has deltas.
    fn prime(&mut self) {
        self.prev_at = Instant::now();
        self.prev_cpu = self.procs.read().into_iter().map(|p| (p.id, p.cpu_100ns)).collect();
        self.prev_sys = sys::system_times();
        let _ = self.net.sample(Instant::now());
        if let Some(p) = &self.pdh {
            p.collect();
        }
    }

    fn sample(&mut self) -> SystemSample {
        let now = Instant::now();
        let elapsed_100ns = (now - self.prev_at).as_nanos() as u64 / 100;
        self.prev_at = now;

        let raw = self.procs.read();
        self.all_rows = group(&self.prev_cpu, &raw, elapsed_100ns, self.cpus);
        self.prev_cpu.clear();
        self.prev_cpu.extend(raw.iter().map(|p| (p.id, p.cpu_100ns)));
        self.names.retain(&self.prev_cpu);

        let sys_now = sys::system_times();
        let cpu = match (self.prev_sys, sys_now) {
            (Some(a), Some(b)) => sys::system_cpu(a, b),
            _ => None,
        };
        self.prev_sys = sys_now;

        let net_bps = self.net.sample(Instant::now());

        let (gpu, gpu_temp_c, npu, disk_bps) = self.gpu_and_disk();
        let (mem_used, mem_total) = sys::memory();
        self.last = SystemSample {
            generation: self.last.generation, cpu, mem_used, mem_total, gpu, gpu_temp_c,
            has_npu: !self.npu_luids.is_empty(), npu, disk_bps, net_bps, ..Default::default()
        };
        SystemSample { reading: true, ..self.resend() }
    }

    /// The last machine totals with the rows re-sorted (after a sort change).
    fn resend(&mut self) -> SystemSample {
        let searching = !self.query.trim().is_empty();
        // A search looks through every app, by the names people know them by.
        let mut rows = if searching { self.all_rows.clone() } else { top_n(self.all_rows.clone(), self.sort, self.rows) };
        for row in &mut rows {
            let (path, desc) = self.names.resolve(&row.procs);
            row.display = desc.unwrap_or_else(|| display_fallback(&row.display));
            row.exe_path = path;
            row.admin = !row.protected && row.procs.iter().any(|&id| self.names.admin(id));
        }
        if searching {
            rows = find_rows(rows, &self.query, self.sort, self.rows);
        }
        SystemSample { apps: rows, ..self.last.clone() }
    }

    fn gpu_and_disk(&mut self) -> (Option<f32>, Option<u32>, Option<f32>, Option<u64>) {
        let Some(pdh) = self.pdh.as_ref().filter(|p| p.collect()) else { return (None, None, None, None) };
        let inst = pdh.gpu_instances();
        let disk = pdh.disk_bps();
        let load = super::calc::engine_load(&inst, &self.npu_luids);
        // Query only the active adapter whose percentage the tile displays.
        let temp = self.nvidia
            .filter(|id| load.active_gpu == Some((id.HighPart as u32, id.LowPart)))
            .and_then(sys::gpu_temperature);
        (load.gpu, temp, load.npu, disk)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_cannot_starve_the_sampler_even_with_input_in_the_queue() {
        let (tx, rx) = channel();
        tx.send(Cmd::Find("abc".into())).unwrap();
        let due = Instant::now();
        assert!(matches!(wait_for_input(&rx, due), Err(RecvTimeoutError::Timeout)));
        assert!(matches!(wait_for_input(&rx, due + PERIOD), Ok(Cmd::Find(q)) if q == "abc"));
    }

    #[test]
    fn reading_counters_does_not_add_to_the_period_or_cause_bursts_after_sleep() {
        let due = Instant::now();
        let mut next = due;
        for _ in 0..60 {
            next = next_tick(next, next + Duration::from_millis(14));
        }
        assert_eq!(next, due + Duration::from_secs(60));
        let wake = next + Duration::from_secs(90);
        assert_eq!(next_tick(next, wake), wake + PERIOD);
    }

    #[test]
    #[ignore = "reads live Windows counters for four seconds"]
    fn live_typing_and_sorting_keep_the_graphs_moving() {
        let (tx, rx) = EventSender::new(Default::default());
        let sampler = Sampler::start(tx, 8, SortBy::Cpu);
        let receive = || {
            let AppEvent::TaskSample(s) = rx.recv_timeout(Duration::from_secs(10)).unwrap() else { panic!() };
            assert_eq!(s.generation, sampler.generation());
            s
        };
        assert!(receive().reading);
        let mut readings = 0;
        let mut redraws = 0;
        for i in 0..16 {
            match i % 4 {
                0 => sampler.find("system"),
                1 => sampler.set_sort(SortBy::Memory),
                2 => sampler.find(""),
                _ => sampler.set_sort(SortBy::Cpu),
            }
            std::thread::sleep(Duration::from_millis(250));
            for event in rx.try_iter() {
                if let AppEvent::TaskSample(s) = event {
                    if s.reading { readings += 1; } else { redraws += 1; }
                }
            }
        }
        sampler.stop();
        assert!(readings >= 3, "only {readings} readings during continuous input");
        assert!(redraws >= 12, "only {redraws} responses to input");
    }

    #[test]
    fn a_tab_only_turned_past_reads_nothing() {
        let (tx, rx) = channel();
        tx.send(Cmd::Stop).unwrap();
        assert!(settled(&rx, Duration::from_secs(5), SortBy::Cpu).is_none());
        // Gone without a word is the same.
        let (tx, rx) = channel();
        drop(tx);
        assert!(settled(&rx, Duration::from_secs(5), SortBy::Cpu).is_none());
    }

    #[test]
    fn what_was_asked_for_meanwhile_is_kept() {
        let (tx, rx) = channel();
        tx.send(Cmd::Sort(SortBy::Memory)).unwrap();
        tx.send(Cmd::Find("note".into())).unwrap();
        let (sort, query) = settled(&rx, Duration::from_millis(20), SortBy::Cpu).unwrap();
        assert!(sort == SortBy::Memory && query == "note");
    }
}
