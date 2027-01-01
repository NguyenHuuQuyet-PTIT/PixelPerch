//! App icons shared by notifications, AI, Screen time and Task Manager.
//! Read on demand by one worker. Until an icon is ready callers draw a glyph.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::time::Duration;

use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};

use crate::events::{AppEvent, EventSender};
use crate::log;
use crate::render::device::RenderDevice;
use crate::render::image::upload_pbgra;
use crate::taskbar::icon_helper::icon_pixels_aside;
use crate::taskbar::pins::valid_app_id;

/// Pictures are read at this size (px) and drawn smaller.
const PX: i32 = 64;
const MAX_ICONS: usize = 96;
const REST_ICONS: usize = 24;

/// A cache entry with no picture is a pending or unsuccessful lookup.
/// Age by use, so a stream of new processes cannot displace visible rows.
#[derive(Default)]
struct Icons {
    entries: HashMap<String, (u64, Option<ID2D1Bitmap1>)>,
    clock: u64,
}

impl Icons {
    fn get(&mut self, key: &str) -> Option<Option<ID2D1Bitmap1>> {
        let (used, picture) = self.entries.get_mut(key)?;
        self.clock += 1;
        *used = self.clock;
        Some(picture.clone())
    }

    fn requested(&mut self, key: String) {
        self.retain_recent(MAX_ICONS - 1);
        self.clock += 1;
        self.entries.insert(key, (self.clock, None));
    }

    fn retain_recent(&mut self, keep: usize) {
        if self.entries.len() <= keep {
            return;
        }
        let mut times: Vec<_> = self.entries.values().map(|v| v.0).collect();
        let cut = *times.select_nth_unstable_by(keep, |a, b| b.cmp(a)).1;
        self.entries.retain(|_, (used, _)| *used > cut);
    }
}

thread_local! {
    static ICONS: RefCell<Icons> = RefCell::new(Icons::default());
    static READER: Reader = Reader::default();
}

pub fn rest() {
    ICONS.with_borrow_mut(|icons| icons.retain_recent(REST_ICONS));
}

/// Where Windows keeps the picture of the app `aumid`; a `shell:` entry or
/// a program's full path (the AI tab's apps) is that place already.
pub fn icon_source(aumid: &str) -> Option<String> {
    let b = aumid.as_bytes();
    let path = b.len() > 3 && b[0].is_ascii_alphabetic() && &b[1..3] == b":\\";
    if aumid.starts_with("shell:") || path {
        return Some(aumid.to_string());
    }
    valid_app_id(aumid).then(|| format!("shell:AppsFolder\\{aumid}"))
}

/// Register the destination, even when a notification is the first thing to
/// need an icon. No worker or queue is allocated until there is a cache miss.
pub fn start(tx: EventSender) {
    READER.with(|reader| *reader.tx.borrow_mut() = Some(tx));
}

struct Request {
    key: String,
    executable: bool,
}

type Queue = Mutex<Option<SyncSender<Request>>>;

#[derive(Default)]
struct Reader {
    tx: RefCell<Option<EventSender>>,
    queue: Arc<Queue>,
}

impl Reader {
    fn ask(&self, request: Request) -> bool {
        let mut slot = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        if slot.is_none() {
            let Some(tx) = self.tx.borrow().clone() else { return false };
            let queue = self.queue.clone();
            let (ask, asked) = sync_channel(MAX_ICONS);
            let spawned = std::thread::Builder::new().name("app-icons".into()).spawn(move || {
                let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
                while let Some(Request { key, executable }) = next_request(&queue, &asked, Duration::from_secs(5)) {
                    let source = if executable { Some(key.clone()) } else { icon_source(&key) };
                    if let Some(source) = source && let Some((w, h, pixels)) = icon_pixels_aside(&source, PX) {
                        tx.send(AppEvent::AppIcon { aumid: key, size: (w, h), pixels });
                    }
                }
                if com { unsafe { CoUninitialize(); } }
            });
            if let Err(e) = spawned {
                log::debug(&format!("app icon thread failed: {e}"));
                return false;
            }
            *slot = Some(ask);
        }
        slot.as_ref().is_some_and(|ask| ask.try_send(request).is_ok())
    }
}

fn next_request(queue: &Queue, asked: &Receiver<Request>, idle: Duration) -> Option<Request> {
    if let Ok(request) = asked.recv_timeout(idle) {
        return Some(request);
    }
    // Serialize only the handoff with ask(). An arrival racing the timeout
    // must either reach this worker or start another one. Never lock during I/O.
    let mut slot = queue.lock().unwrap_or_else(PoisonError::into_inner);
    let last = asked.try_recv().ok();
    if last.is_none() {
        *slot = None;
    }
    last
}

/// The picture of `aumid` if it is ready. On a cache miss, ask for it.
pub fn get(aumid: &str) -> Option<ID2D1Bitmap1> {
    lookup(aumid, false)
}

/// Screen time records executable paths, including UNC paths. Never resolve
/// them as app IDs. A path already seen in Task Manager reuses the same image.
pub fn get_exe(path: &str) -> Option<ID2D1Bitmap1> {
    if path.is_empty() { return None; }
    lookup(path, true)
}

fn lookup(key: &str, executable: bool) -> Option<ID2D1Bitmap1> {
    ICONS.with_borrow_mut(|icons| {
        if let Some(found) = icons.get(key) {
            return found;
        }
        // Never stall a draw if the shell is slow. Retry a full queue on
        // the next draw instead of marking the skipped request as pending.
        if READER.with(|reader| reader.ask(Request { key: key.to_string(), executable })) {
            icons.requested(key.to_string());
        }
        None
    })
}

/// A picture read on the thread, made ready to draw.
pub fn add(dev: &RenderDevice, aumid: String, size: (u32, u32), pixels: &[u8]) -> bool {
    ICONS.with_borrow_mut(|icons| {
        // A slow answer must not put an evicted icon back into the cache.
        let Some((_, bitmap)) = icons.entries.get_mut(&aumid) else { return false };
        match upload_pbgra(dev, size.0, size.1, pixels) {
            Ok(bmp) => {
                *bitmap = Some(bmp);
                true
            }
            Err(e) => {
                log::debug(&format!("app icon failed: {e}"));
                false
            }
        }
    })
}

#[cfg(test)]
pub fn fixture(key: &str, bmp: ID2D1Bitmap1) {
    ICONS.with_borrow_mut(|icons| {
        icons.requested(key.to_string());
        icons.entries.get_mut(key).unwrap().1 = Some(bmp);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reader_stays_lazy_and_retires_only_after_the_last_request() {
        let reader = Reader::default();
        let request = || Request { key: "picture".into(), executable: false };
        assert!(!reader.ask(request()));
        let (ask, asked) = sync_channel(1);
        *reader.queue.lock().unwrap() = Some(ask);
        assert!(reader.ask(request()));
        assert!(!reader.ask(request()));
        assert_eq!(next_request(&reader.queue, &asked, Duration::ZERO).unwrap().key, "picture");
        assert!(reader.ask(request()));
        assert!(next_request(&reader.queue, &asked, Duration::ZERO).is_some());
        assert!(next_request(&reader.queue, &asked, Duration::ZERO).is_none());
        assert!(reader.queue.lock().unwrap().is_none());
    }

    #[test]
    fn screen_time_and_task_manager_share_one_request_per_executable() {
        let (ask, asked) = sync_channel(4);
        READER.with(|reader| *reader.queue.lock().unwrap() = Some(ask));
        let exe = r"C:\Example\shared.exe";
        assert!(get_exe("").is_none());
        assert!(get_exe(exe).is_none());
        assert!(get(exe).is_none());
        let request = asked.try_recv().unwrap();
        assert!(request.executable);
        assert_eq!(request.key, exe);
        assert!(asked.try_recv().is_err());
        READER.with(|reader| *reader.queue.lock().unwrap() = None);
        ICONS.with_borrow_mut(|icons| icons.entries.remove(exe));
    }

    #[test]
    fn icon_cache_bounds_even_failed_requests_and_keeps_visible_rows() {
        let mut icons = Icons::default();
        icons.requested("visible".into());
        for i in 0..MAX_ICONS * 10 {
            assert!(icons.get("visible").is_some());
            icons.requested(format!("process{i}"));
            assert!(icons.entries.len() <= MAX_ICONS);
        }
        assert!(icons.get("process0").is_none());
        icons.retain_recent(REST_ICONS);
        assert_eq!(icons.entries.len(), REST_ICONS);
        assert!(icons.get("visible").is_some());
        assert!(icons.get(&format!("process{}", MAX_ICONS * 10 - 1)).is_some());
    }

    #[test]
    fn an_app_is_found_in_windows_apps_folder_and_odd_ids_are_not_asked_for() {
        assert_eq!(icon_source("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App").as_deref(), Some("shell:AppsFolder\\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"));
        assert_eq!(icon_source(""), None);
        assert_eq!(icon_source(" padded "), None);
        assert_eq!(icon_source("A你.exe").as_deref(), Some("shell:AppsFolder\\A你.exe"));
        // The AI tab's own apps name their place in full.
        assert_eq!(icon_source(r"C:\Apps\Jan.exe").as_deref(), Some(r"C:\Apps\Jan.exe"));
        assert_eq!(icon_source(r"shell:AppsFolder\Claude_pzs8sxrjxfjjc!Claude").as_deref(), Some(r"shell:AppsFolder\Claude_pzs8sxrjxfjjc!Claude"));
    }
}
