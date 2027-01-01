//! Ending an app: the confirm → polite close → force flow (pure), and the
//! Win32 calls that carry it out.

use std::collections::HashMap;

use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE, HWND, LPARAM, WAIT_TIMEOUT, WPARAM};
use windows::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
    TerminateProcess, WaitForSingleObject,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowThreadProcessId, IsWindowVisible, PostMessageW, SW_SHOWNORMAL, WM_CLOSE,
};
use windows::core::{BOOL, w};

use super::calc::ProcId;

/// How long a polite close may take before Force end is offered.
pub const FORCE_AFTER_MS: u64 = 3000;

#[derive(Clone, Debug, PartialEq)]
pub enum EndState {
    Idle,
    Confirm { key: String },
    Closing { key: String, since_ms: u64 },
    OfferForce { key: String },
    Done,
}

#[derive(Clone, Debug, PartialEq)]
pub enum EndEvent {
    Request(String),
    Confirm,
    Force,
    Cancel,
    Tick,
    AllExited,
}

pub fn end_step(s: &EndState, ev: EndEvent, now_ms: u64) -> EndState {
    use EndState::*;
    match (s, ev) {
        (_, EndEvent::Cancel) => Idle,
        (_, EndEvent::Request(key)) => Confirm { key },
        (Confirm { key }, EndEvent::Confirm) => Closing { key: key.clone(), since_ms: now_ms },
        (Closing { key, since_ms }, EndEvent::Tick) if now_ms.saturating_sub(*since_ms) >= FORCE_AFTER_MS => {
            OfferForce { key: key.clone() }
        }
        (OfferForce { key }, EndEvent::Force) => Closing { key: key.clone(), since_ms: now_ms },
        (Closing { .. } | OfferForce { .. }, EndEvent::AllExited) => Done,
        (Done, EndEvent::Tick) => Idle,
        (other, _) => other.clone(),
    }
}

/// The key of the row the flow is about, if any.
pub fn target(s: &EndState) -> Option<&str> {
    match s {
        EndState::Confirm { key } | EndState::Closing { key, .. } | EndState::OfferForce { key } => Some(key),
        EndState::Idle | EndState::Done => None,
    }
}

/// Opens a process only if it is still the one we sampled (same creation time).
fn open_same(id: ProcId, access: windows::Win32::System::Threading::PROCESS_ACCESS_RIGHTS) -> Option<HANDLE> {
    let h = unsafe { OpenProcess(access | PROCESS_QUERY_LIMITED_INFORMATION, false, id.pid) }.ok()?;
    let (mut created, mut a, mut b, mut c) = Default::default();
    let same = unsafe { GetProcessTimes(h, &mut created, &mut a, &mut b, &mut c) }.is_ok()
        && filetime(created) == id.create_time;
    if same {
        Some(h)
    } else {
        unsafe {
            let _ = CloseHandle(h);
        }
        None
    }
}

fn filetime(f: FILETIME) -> u64 {
    (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64
}

/// Asks every visible top-level window of these processes to close (the app
/// can still show its own "save changes?" prompt). Returns how many were asked.
pub fn polite_close(procs: &[ProcId]) -> usize {
    struct Search {
        targets: HashMap<u32, ProcId>,
        found: Vec<(HWND, ProcId)>,
    }
    unsafe extern "system" fn each(hwnd: HWND, lp: LPARAM) -> BOOL {
        let s = unsafe { &mut *(lp.0 as *mut Search) };
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
        if let Some(&id) = s.targets.get(&pid)
            && unsafe { IsWindowVisible(hwnd) }.as_bool()
        {
            s.found.push((hwnd, id));
        }
        BOOL(1)
    }
    let mut s = Search { targets: procs.iter().map(|p| (p.pid, *p)).collect(), found: Vec::new() };
    let mut asked = 0;
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut s as *mut Search as isize));
        for (h, id) in s.found {
            // A PID may have been recycled while the confirmation was open.
            // Hold the verified process handle and recheck the window owner before posting.
            let Some(process) = open_same(id, PROCESS_SYNCHRONIZE) else { continue };
            let mut owner = 0;
            GetWindowThreadProcessId(h, Some(&mut owner));
            if owner == id.pid
                && WaitForSingleObject(process, 0) == WAIT_TIMEOUT
                && PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)).is_ok()
            {
                asked += 1;
            }
            let _ = CloseHandle(process);
        }
    }
    asked
}

/// Terminates the processes that are still the ones we sampled.
pub fn force_end(procs: &[ProcId]) {
    for &id in procs {
        if let Some(h) = open_same(id, PROCESS_TERMINATE) {
            unsafe {
                let _ = TerminateProcess(h, 1);
                let _ = CloseHandle(h);
            }
        }
    }
}

/// True while any of these processes is still running.
pub fn any_alive(procs: &[ProcId]) -> bool {
    procs.iter().any(|&id| match open_same(id, PROCESS_SYNCHRONIZE) {
        Some(h) => {
            let running = unsafe { WaitForSingleObject(h, 0) } == WAIT_TIMEOUT;
            unsafe {
                let _ = CloseHandle(h);
            }
            running
        }
        None => false,
    })
}

/// The ProcId of a running process (pid + creation time).
pub fn proc_id(pid: u32) -> Option<ProcId> {
    let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let (mut created, mut a, mut b, mut c) = Default::default();
    let ok = unsafe { GetProcessTimes(h, &mut created, &mut a, &mut b, &mut c) }.is_ok();
    unsafe {
        let _ = CloseHandle(h);
    }
    ok.then(|| ProcId { pid, create_time: filetime(created) })
}

pub fn open_task_manager() {
    unsafe { ShellExecuteW(None, w!("open"), w!("taskmgr.exe"), None, None, SW_SHOWNORMAL) };
}

#[cfg(test)]
mod tests {
    use super::*;

    fn closing(at: u64) -> EndState {
        EndState::Closing { key: "notepad.exe".into(), since_ms: at }
    }

    #[test]
    fn request_then_confirm_enters_closing() {
        let s = end_step(&EndState::Idle, EndEvent::Request("notepad.exe".into()), 0);
        assert_eq!(s, EndState::Confirm { key: "notepad.exe".into() });
        assert_eq!(end_step(&s, EndEvent::Confirm, 500), closing(500));
    }

    #[test]
    fn closing_offers_force_after_3s() {
        assert_eq!(end_step(&closing(1000), EndEvent::Tick, 3999), closing(1000));
        assert_eq!(end_step(&closing(1000), EndEvent::Tick, 4000), EndState::OfferForce { key: "notepad.exe".into() });
    }

    #[test]
    fn force_restarts_the_wait() {
        let offer = EndState::OfferForce { key: "notepad.exe".into() };
        assert_eq!(end_step(&offer, EndEvent::Force, 9000), closing(9000));
    }

    #[test]
    fn all_exited_finishes() {
        assert_eq!(end_step(&closing(0), EndEvent::AllExited, 10), EndState::Done);
        let offer = EndState::OfferForce { key: "notepad.exe".into() };
        assert_eq!(end_step(&offer, EndEvent::AllExited, 10), EndState::Done);
        assert_eq!(end_step(&EndState::Done, EndEvent::Tick, 20), EndState::Idle);
    }

    #[test]
    fn cancel_returns_idle_from_any_state() {
        let states = [
            EndState::Idle,
            EndState::Confirm { key: "a".into() },
            closing(0),
            EndState::OfferForce { key: "a".into() },
            EndState::Done,
        ];
        for s in states {
            assert_eq!(end_step(&s, EndEvent::Cancel, 1), EndState::Idle, "{s:?}");
        }
    }

    #[test]
    fn request_for_other_row_resets() {
        let s = end_step(&closing(0), EndEvent::Request("chrome.exe".into()), 5);
        assert_eq!(s, EndState::Confirm { key: "chrome.exe".into() });
    }

    #[test]
    fn stray_events_leave_state_alone() {
        assert_eq!(end_step(&EndState::Idle, EndEvent::Confirm, 0), EndState::Idle);
        assert_eq!(end_step(&EndState::Idle, EndEvent::AllExited, 0), EndState::Idle);
        let c = EndState::Confirm { key: "a".into() };
        assert_eq!(end_step(&c, EndEvent::Force, 0), c);
    }

    /// A disposable child owns a real window. Avoid Notepad, which can
    /// hand off to an existing user process. Run with --ignored.
    #[test]
    #[ignore]
    fn live_polite_and_forced_end() {
        use std::os::windows::process::CommandExt;
        use std::process::Command;
        use std::time::{Duration, Instant};
        use windows::Win32::System::Threading::CREATE_NO_WINDOW;
        use windows::Win32::UI::WindowsAndMessaging::*;

        const CHILD: &str = "PIXELPERCH_TEST_CLOSE_CHILD";
        if std::env::var_os(CHILD).is_some() {
            unsafe {
                let hwnd = CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, w!("STATIC"), w!("Test"),
                    WS_POPUP | WS_VISIBLE, -32000, -32000, 1, 1, None, None, None, None).unwrap();
                let mut msg = MSG::default();
                let until = Instant::now() + Duration::from_secs(10);
                while Instant::now() < until {
                    if PeekMessageW(&mut msg, Some(hwnd), WM_CLOSE, WM_CLOSE, PM_REMOVE).as_bool() {
                        DestroyWindow(hwnd).unwrap();
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(5));
                }
            }
            panic!("test child did not receive WM_CLOSE");
        }
        let id = |child: &std::process::Child| proc_id(child.id()).expect("process times");
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", "taskmgr::endtask::tests::live_polite_and_forced_end"])
            .env(CHILD, "1").creation_flags(CREATE_NO_WINDOW.0).spawn().unwrap();
        let current = id(&child);
        let until = Instant::now() + Duration::from_secs(8);
        loop {
            assert_eq!(polite_close(&[ProcId { create_time: current.create_time ^ 1, ..current }]), 0);
            if polite_close(&[current]) == 1 {
                break;
            }
            assert!(Instant::now() < until && child.try_wait().unwrap().is_none());
            std::thread::sleep(Duration::from_millis(25));
        }
        assert!(child.wait().unwrap().success());

        let mut ping = Command::new("ping.exe").creation_flags(CREATE_NO_WINDOW.0).args(["-n", "60", "127.0.0.1"]).spawn().unwrap();
        std::thread::sleep(Duration::from_millis(300));
        let pid = id(&ping);
        assert_eq!(polite_close(&[pid]), 0, "a console child has no window of its own");
        assert!(any_alive(&[pid]));
        force_end(&[pid]);
        let _ = ping.wait();
        assert!(!any_alive(&[pid]));
        // A stale ProcId (same pid, other creation time) is never touched.
        assert!(!any_alive(&[ProcId { pid: pid.pid, create_time: 1 }]));
    }
}
