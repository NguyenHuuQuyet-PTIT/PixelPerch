//! Sleep on Windows events while Chromium has an opt-in native port open.
//! A request identifies a provider and a fixed action. No URLs or commands
//! can cross this channel. Each copy has its own events in this login session.
use super::{Feed, Modes, PROVIDERS, Provider};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{self, Read, Write};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Duration;
use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows::Win32::System::Threading::{CreateEventW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, SetEvent, WaitForMultipleObjects};
use windows::core::{HSTRING, PCWSTR};

fn prefix(exe: &Path) -> String {
    let mut h = DefaultHasher::new();
    exe.to_string_lossy().to_lowercase().hash(&mut h);
    format!(r"Local\PixelPerchQuota.v1.{:016x}", h.finish())
}

fn event(base: &str, provider: Provider, force: bool) -> String {
    format!("{base}.{}.{}", provider.name(), u8::from(force))
}

fn channel(exe: &Path, feed: Feed) -> String {
    format!("{}.{feed:?}", prefix(exe))
}

fn notify(name: &str) -> bool {
    unsafe {
        let Ok(raw) = OpenEventW(EVENT_MODIFY_STATE, false, &HSTRING::from(name)) else {
            return false;
        };
        let _owner = OwnedHandle::from_raw_handle(raw.0);
        SetEvent(raw).is_ok()
    }
}

pub(super) fn request(provider: Provider, feed: Feed, force: bool) -> bool {
    std::env::current_exe().is_ok_and(|exe| notify(&event(&channel(&exe, feed), provider, force)))
}

fn interactive_event(base: &str, provider: Provider) -> String {
    format!("{base}.{}.show", provider.name())
}

/// Only called by a click. A missing or old extension falls back to the
/// system browser. Background checks can never signal this event.
pub(super) fn show_usage(provider: Provider, feed: Feed) -> bool {
    std::env::current_exe().is_ok_and(|exe| notify(&interactive_event(&channel(&exe, feed), provider)))
}

/// Look for a live browser subscription without waking it, opening a site or
/// treating yesterday's cached report as evidence of an active connection.
pub(super) fn subscriptions(exe: &Path, feed: Feed) -> u8 {
    let base = channel(exe, feed);
    let mut mask = 0;
    for provider in PROVIDERS {
        let name = HSTRING::from(event(&base, provider, false));
        if let Ok(raw) = unsafe { OpenEventW(EVENT_MODIFY_STATE, false, &name) } {
            let _owner = unsafe { OwnedHandle::from_raw_handle(raw.0) };
            mask |= 1 << provider as usize;
        }
    }
    mask
}

fn updated(exe: &Path, provider: Provider, feed: Feed) -> String {
    format!("{}.{}.updated", channel(exe, feed), provider.name())
}

pub(super) fn changed(provider: Provider, feed: Feed) {
    if let Ok(exe) = std::env::current_exe() {
        notify(&updated(&exe, provider, feed));
    }
}

pub(super) fn claude_changed() {
    if let Ok(exe) = std::env::current_exe() {
        notify(&format!("{}.claude", prefix(&exe)));
    }
}

// While the dashboard is visible, a completed write wakes the panel for
// just that source. The wait is cancelled immediately on close or switch.
pub(super) struct Stop {
    stop: Option<Arc<OwnedHandle>>,
    deadline: Arc<AtomicI64>,
    control: mpsc::Sender<()>,
}

impl Stop {
    // Share the existing auto-reset event. A reading can change our next
    // wake-up while the thread is asleep. No per-provider timer threads.
    pub(super) fn arm(&self, time: Option<i64>) {
        let next = time.unwrap_or(0);
        if self.deadline.swap(next, Ordering::AcqRel) != next {
            if let Some(signal) = &self.stop {
                let _ = unsafe { SetEvent(HANDLE(signal.as_raw_handle())) };
            } else {
                let _ = self.control.send(());
            }
        }
    }
}

impl Drop for Stop {
    fn drop(&mut self) {
        self.arm(Some(-1));
    }
}

pub(super) struct Clock {
    stop: Option<Arc<OwnedHandle>>,
    cancel: mpsc::Receiver<()>,
    deadline: Arc<AtomicI64>,
    slots: Vec<(OwnedHandle, Wake)>,
}

#[derive(Clone, Copy)]
pub(super) enum Wake {
    Cancel,
    Tick,
    Claude,
    Changed(Provider, Feed),
}

pub(super) fn clock(modes: Modes) -> (Stop, Clock) {
    clock_for(modes, std::env::current_exe().as_deref().ok())
}

fn clock_for(modes: Modes, path: Option<&Path>) -> (Stop, Clock) {
    let mut slots = Vec::new();
    if let Some(exe) = path {
        if modes[Provider::Claude as usize].feed(false).is_none() {
            watch_claude(&mut slots, exe);
        }
        for feed in [Feed::Web, Feed::Profile] {
            if feed == Feed::Profile && !modes.contains(&super::Mode::Profile) {
                continue;
            }
            watch_link(&mut slots, exe, feed);
            for provider in PROVIDERS {
                if feed == Feed::Profile && modes[provider as usize].feed(false) != Some(feed) {
                    continue;
                }
                // A cancelled thread may still hold the previous handle briefly.
                if let Some(handle) = event_handle(Some(&updated(exe, provider, feed)), false) {
                    slots.push((handle, Wake::Changed(provider, feed)));
                }
            }
        }
    }
    with_slots(slots)
}

/// A single wait covers every pinned provider. Each native port supplies
/// one link event even when several items use that browser profile.
pub(super) fn pin_clock(sources: &[(Provider, Option<Feed>)]) -> (Stop, Clock) {
    let mut slots = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        for feed in [Feed::Web, Feed::Profile] {
            if sources.iter().any(|(_, kind)| *kind == Some(feed)) {
                watch_link(&mut slots, &exe, feed);
            }
        }
        for &(provider, feed) in sources {
            if let Some(feed) = feed {
                if let Some(handle) = event_handle(Some(&updated(&exe, provider, feed)), false) {
                    slots.push((handle, Wake::Changed(provider, feed)));
                }
            } else if provider == Provider::Claude {
                watch_claude(&mut slots, &exe);
            }
        }
    }
    with_slots(slots)
}

fn watch_claude(slots: &mut Vec<(OwnedHandle, Wake)>, exe: &Path) {
    if let Some(handle) = event_handle(Some(&format!("{}.claude", prefix(exe))), false) {
        slots.push((handle, Wake::Claude));
    }
}

// Reuse the existing cancellable wait. No event exists while the view is
// closed without a pin, so a browser startup cannot launch a background read.
fn watch_link(slots: &mut Vec<(OwnedHandle, Wake)>, exe: &Path, feed: Feed) {
    if let Some(handle) = event_handle(Some(&format!("{}.link", channel(exe, feed))), false) {
        slots.push((handle, Wake::Tick));
    }
}

fn with_slots(slots: Vec<(OwnedHandle, Wake)>) -> (Stop, Clock) {
    let (tx, cancel) = mpsc::channel();
    let deadline = Arc::new(AtomicI64::new(0));
    let stop = if slots.is_empty() { None } else { create(None).map(Arc::new) };
    (
        Stop {
            stop: stop.clone(),
            deadline: deadline.clone(),
            control: tx,
        },
        Clock {
            stop,
            cancel,
            slots,
            deadline,
        },
    )
}

impl Clock {
    pub(super) fn wait(&self, timeout: Duration) -> Wake {
        let start = std::time::Instant::now();
        loop {
            let epoch = self.deadline.load(Ordering::Acquire);
            if epoch < 0 {
                return Wake::Cancel;
            }
            let mut delay = timeout.saturating_sub(start.elapsed());
            if epoch > 0 {
                let millis = epoch.saturating_mul(1000).saturating_sub(chrono::Utc::now().timestamp_millis());
                if millis <= 0 {
                    return Wake::Tick;
                }
                delay = delay.min(Duration::from_millis(millis as u64));
            }
            match self.wait_once(delay) {
                // Handle zero is shared by cancellation and deadline updates.
                Wake::Cancel => continue,
                other => return other,
            }
        }
    }

    fn wait_once(&self, timeout: Duration) -> Wake {
        let Some(stop) = &self.stop else {
            return if self.cancel.recv_timeout(timeout) == Err(mpsc::RecvTimeoutError::Timeout) {
                Wake::Tick
            } else {
                Wake::Cancel
            };
        };
        // Stop + local Claude + two browser links and their service slots.
        let mut handles = [HANDLE::default(); (PROVIDERS.len() + 1) * 2 + 2];
        handles[0] = HANDLE(stop.as_raw_handle());
        for (i, (handle, ..)) in self.slots.iter().enumerate() {
            handles[i + 1] = HANDLE(handle.as_raw_handle());
        }
        let ms = timeout.as_nanos().div_ceil(1_000_000).min((INFINITE - 1) as u128) as u32;
        let status = unsafe { WaitForMultipleObjects(&handles[..=self.slots.len()], false, ms) };
        if status == WAIT_TIMEOUT {
            return Wake::Tick;
        }
        if status == WAIT_OBJECT_0 {
            return Wake::Cancel;
        }
        let Some(i) = status.0.checked_sub(WAIT_OBJECT_0.0 + 1) else {
            return Wake::Tick;
        };
        match self.slots.get(i as usize) {
            Some((_, wake)) => *wake,
            _ => Wake::Cancel,
        }
    }
}

pub(crate) fn stop(exe: &Path) {
    for feed in [Feed::Web, Feed::Profile] {
        notify(&channel(exe, feed));
    }
}

fn create(name: Option<&str>) -> Option<OwnedHandle> {
    event_handle(name, true)
}

fn event_handle(name: Option<&str>, exclusive: bool) -> Option<OwnedHandle> {
    let text = name.map(HSTRING::from);
    let key = text.as_ref().map(|s| PCWSTR(s.as_ptr())).unwrap_or(PCWSTR::null());
    unsafe {
        let handle = CreateEventW(None, false, false, key).ok()?;
        let existing = GetLastError() == ERROR_ALREADY_EXISTS;
        let owner = OwnedHandle::from_raw_handle(handle.0);
        (!exclusive || !existing || name.is_none()).then_some(owner)
    }
}

pub(super) fn watch(services: &[Provider], feed: Feed, interactive: bool, out: &mut impl Write) -> io::Result<()> {
    let base = channel(&std::env::current_exe()?, feed);
    // Only one browser profile may feed each slot at a time. Never silently
    // merge two sessions. Drop all handles on EOF or a setup/uninstall signal.
    let Some(stop) = create(Some(&base)) else {
        return super::bridge::reply(out, serde_json::json!({"ready":false}));
    };
    let Some(closed) = create(None).map(Arc::new) else {
        return Ok(());
    };
    let mut handles = vec![HANDLE(stop.as_raw_handle()), HANDLE(closed.as_raw_handle())];
    let mut channels = Vec::new();
    for &provider in services {
        for force in [false, true] {
            let Some(owner) = create(Some(&event(&base, provider, force))) else {
                return Ok(());
            };
            handles.push(HANDLE(owner.as_raw_handle()));
            channels.push((owner, provider, Some(force)));
        }
        if interactive {
            let Some(owner) = create(Some(&interactive_event(&base, provider))) else {
                return Ok(());
            };
            handles.push(HANDLE(owner.as_raw_handle()));
            channels.push((owner, provider, None));
        }
    }
    std::thread::Builder::new().name("quota-port".into()).spawn(move || {
        // All readings use separate, short-lived messages. End this listener
        // on EOF, pipe error or any unexpected second frame.
        let _ = std::io::stdin().read(&mut [0]);
        let _ = unsafe { SetEvent(HANDLE(closed.as_raw_handle())) };
    })?;
    super::bridge::reply(out, serde_json::json!({"ready":true}))?;
    let link = format!("{base}.link");
    notify(&link);
    let result = loop {
        let status = unsafe { WaitForMultipleObjects(&handles, false, INFINITE) };
        let Some(i) = status.0.checked_sub(WAIT_OBJECT_0.0 + 2) else {
            break Ok(());
        };
        let Some((_, provider, force)) = channels.get(i as usize) else {
            break Ok(());
        };
        let message = match force {
            Some(force) => serde_json::json!({"provider":provider, "force":force}),
            None => serde_json::json!({"provider":provider, "show":true}),
        };
        if let Err(err) = super::bridge::reply(out, message) {
            break Err(err);
        }
    };
    // Subscribers must observe the new state when they wake.
    drop(channels);
    drop(stop);
    notify(&link);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Threading::WaitForSingleObject;

    #[test]
    fn changing_the_reset_deadline_wakes_a_sleeping_clock_without_a_poll_loop() {
        for path in [None, Some(Path::new("clock-rearm-test"))] {
            let (control, clock) = clock_for([super::super::Mode::Local; PROVIDERS.len()], path);
            control.arm(Some(super::super::now() + 3600));
            let reader = std::thread::spawn(move || matches!(clock.wait(Duration::from_secs(4)), Wake::Tick));
            std::thread::sleep(Duration::from_millis(20));
            let start = std::time::Instant::now();
            control.arm(Some(super::super::now()));
            assert!(reader.join().unwrap());
            assert!(start.elapsed() < Duration::from_secs(2));
        }
    }

    #[test]
    fn claude_writes_wake_the_local_reader_but_never_a_browser_account() {
        let exe = std::env::temp_dir().join(format!("claude-signal-{}.exe", std::process::id()));
        let signal = format!("{}.claude", prefix(&exe));
        for mode in [super::super::Mode::Profile, super::super::Mode::Shared, super::super::Mode::Local] {
            let (_control, clock) = clock_for([mode; PROVIDERS.len()], Some(&exe));
            if mode == super::super::Mode::Local {
                assert!(notify(&signal));
                assert!(matches!(clock.wait(Duration::from_millis(100)), Wake::Claude));
            } else {
                assert!(!notify(&signal));
            }
        }
    }

    #[test]
    fn connecting_a_browser_wakes_an_open_dashboard_without_polling() {
        let exe = std::env::temp_dir().join(format!("late-browser-{}.exe", std::process::id()));
        let name = format!("{}.link", channel(&exe, Feed::Web));
        assert!(!notify(&name));
        let (control, clock) = clock_for([super::super::Mode::Local; PROVIDERS.len()], Some(&exe));
        assert!(!notify(&format!("{}.link", channel(&exe, Feed::Profile))));
        assert!(notify(&name));
        let start = std::time::Instant::now();
        assert!(matches!(clock.wait(Duration::from_secs(3)), Wake::Tick));
        assert!(start.elapsed() < Duration::from_secs(1));
        drop(control);
        drop(clock);
        assert!(!notify(&name));
    }

    #[test]
    fn web_and_enabled_profiles_share_one_cancellable_wait() {
        let mut modes = [super::super::Mode::Local; PROVIDERS.len()];
        modes[Provider::Gemini as usize] = super::super::Mode::Profile;
        let exe = std::env::temp_dir().join(format!("test-clock-{}.exe", std::process::id()));
        let (stop, clock) = clock_for(modes, Some(&exe));
        let changed = |p, f| notify(&updated(&exe, p, f));
        changed(Provider::Gemini, Feed::Web);
        assert!(matches!(
            clock.wait(Duration::from_millis(30)),
            Wake::Changed(Provider::Gemini, Feed::Web)
        ));
        changed(Provider::Codex, Feed::Profile);
        assert!(matches!(clock.wait(Duration::ZERO), Wake::Tick));
        changed(Provider::Gemini, Feed::Profile);
        assert!(matches!(
            clock.wait(Duration::from_millis(30)),
            Wake::Changed(Provider::Gemini, Feed::Profile)
        ));
        assert!(matches!(clock.wait(Duration::ZERO), Wake::Tick));
        drop(stop);
        assert!(matches!(clock.wait(Duration::from_millis(30)), Wake::Cancel));
    }

    #[test]
    fn a_request_reaches_only_the_selected_service_and_installation_once() {
        let base = prefix(Path::new(r"C:\Test\one\pixelperch.exe"));
        assert_eq!(base, prefix(Path::new(r"c:\test\ONE\PixelPerch.exe")));
        assert_ne!(base, prefix(Path::new(r"C:\Test\two\pixelperch.exe")));
        let name = event(&format!("{base}.{}", std::process::id()), Provider::Codex, true);
        let listener = create(Some(&name)).unwrap();
        assert!(create(Some(&name)).is_none());
        let check = || unsafe { WaitForSingleObject(HANDLE(listener.as_raw_handle()), 0) };
        assert_eq!(check(), WAIT_TIMEOUT);
        assert!(notify(&name));
        assert_eq!(check(), WAIT_OBJECT_0);
        assert_eq!(check(), WAIT_TIMEOUT);
        drop(listener);
        assert!(!notify(&name));
        assert_ne!(event(&base, Provider::Codex, true), event(&base, Provider::Codex, false));
        assert_ne!(event(&base, Provider::Codex, true), event(&base, Provider::Gemini, true));
    }

    #[test]
    #[ignore = "spawns the built native host from PIXELPERCH_TEST_EXE using two temporary browser pipes"]
    fn real_native_ports_are_isolated_and_stop_without_a_poll_loop() {
        use std::os::windows::process::CommandExt;
        use std::process::{Child, Command, Stdio};
        use std::sync::mpsc;
        use std::time::Duration;
        let path = std::path::PathBuf::from(std::env::var_os("PIXELPERCH_TEST_EXE").unwrap());
        assert!(path.is_absolute() && path.is_file());
        let start = |target: &str| {
            let mut child = Command::new(&path)
                .arg(super::super::registration::ORIGIN)
                .creation_flags(0x08000000)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            let body =
                serde_json::to_vec(&serde_json::json!({"watch":["gemini","claude"],"target":target,"interactive":target=="web"})).unwrap();
            let stdin = child.stdin.as_mut().unwrap();
            stdin.write_all(&(body.len() as u32).to_le_bytes()).unwrap();
            stdin.write_all(&body).unwrap();
            stdin.flush().unwrap();
            let mut stdout = child.stdout.take().unwrap();
            let (tx, rx) = mpsc::channel();
            std::thread::spawn(move || {
                let mut header = [0; 4];
                while stdout.read_exact(&mut header).is_ok() {
                    let size = u32::from_le_bytes(header) as usize;
                    assert!((1..=200).contains(&size));
                    let mut data = vec![0; size];
                    stdout.read_exact(&mut data).unwrap();
                    tx.send(serde_json::from_slice::<serde_json::Value>(&data).unwrap()).unwrap();
                }
            });
            (child, rx)
        };
        let wait = Duration::from_secs(5);
        let exit = |child: &mut Child| {
            for _ in 0..100 {
                if let Some(code) = child.try_wait().unwrap() {
                    assert!(code.success());
                    return;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            let _ = child.kill();
            let _ = child.wait();
            panic!("native port did not exit");
        };
        let (mut web, w) = start("web");
        assert_eq!(w.recv_timeout(wait).unwrap()["ready"], true);
        let (mut app, a) = start("profile");
        assert_eq!(a.recv_timeout(wait).unwrap()["ready"], true);
        let expected = (1 << Provider::Gemini as usize) | (1 << Provider::Claude as usize);
        assert_eq!(subscriptions(&path, Feed::Web), expected);
        assert_eq!(subscriptions(&path, Feed::Profile), expected);
        assert!(w.try_recv().is_err() && a.try_recv().is_err());
        let show = |feed, id| notify(&interactive_event(&channel(&path, feed), id));
        assert!(!show(Feed::Profile, Provider::Gemini));
        assert!(!show(Feed::Web, Provider::Codex));
        assert!(show(Feed::Web, Provider::Gemini));
        assert_eq!(w.recv_timeout(wait).unwrap(), serde_json::json!({"provider":"gemini","show":true}));
        assert!(a.try_recv().is_err());
        let (mut conflict, c) = start("web");
        assert_eq!(c.recv_timeout(wait).unwrap()["ready"], false);
        exit(&mut conflict);
        let ask = |target, id, force| notify(&event(&channel(&path, target), id, force));
        assert!(!ask(Feed::Web, Provider::Codex, true));
        assert!(ask(Feed::Web, Provider::Claude, true));
        assert!(ask(Feed::Profile, Provider::Gemini, false));
        assert_eq!(w.recv_timeout(wait).unwrap(), serde_json::json!({"provider":"claude","force":true}));
        assert_eq!(
            a.recv_timeout(wait).unwrap(),
            serde_json::json!({"provider":"gemini","force":false})
        );
        drop(web.stdin.take());
        exit(&mut web);
        assert_eq!(subscriptions(&path, Feed::Web), 0);
        assert_eq!(subscriptions(&path, Feed::Profile), expected);
        assert!(!ask(Feed::Web, Provider::Claude, false));
        assert!(ask(Feed::Profile, Provider::Claude, false));
        assert_eq!(a.recv_timeout(wait).unwrap()["provider"], "claude");
        stop(&path);
        exit(&mut app);
        assert_eq!(subscriptions(&path, Feed::Profile), 0);
        assert!(!ask(Feed::Profile, Provider::Gemini, true));
    }
}
