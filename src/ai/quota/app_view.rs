//! Opt-in, read-only Usage reader. The short-lived helper only accepts
//! known apps and visible, named usage panes. No OCR, keyboard automation,
//! browser windows, network traffic, arbitrary executables or raw text output.
use super::{Failure, PROVIDERS, Provider, Snapshot, bridge, now, process, usage_text};
use std::path::Path;
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{
    CUIAutomation8, IUIAutomation, IUIAutomation2, IUIAutomationCondition, IUIAutomationElement, PropertyConditionFlags_IgnoreCase,
    TreeScope_Descendants, TreeScope_Subtree, UIA_CONTROLTYPE_ID, UIA_ControlTypePropertyId, UIA_DocumentControlTypeId,
    UIA_EditControlTypeId, UIA_GroupControlTypeId, UIA_HeaderControlTypeId, UIA_IsOffscreenPropertyId, UIA_IsPasswordPropertyId,
    UIA_NamePropertyId, UIA_PaneControlTypeId, UIA_ProgressBarControlTypeId, UIA_TabControlTypeId, UIA_TextControlTypeId,
    UIA_WindowControlTypeId,
};
use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowThreadProcessId, IsIconic, IsWindowVisible};
use windows::core::{BOOL, Interface};

pub(super) const ARG: &str = "--app-usage";

pub(super) fn read(provider: Provider) -> Result<Snapshot, Failure> {
    let exe = std::env::current_exe().map_err(|_| Failure::Unavailable)?;
    let data = process::app_helper(&exe, &[ARG, provider.name()])?;
    let s: Snapshot = serde_json::from_str(&data).map_err(|_| Failure::Missing)?;
    if !bridge::valid(provider, &s.limits) || s.at.abs_diff(now()) > 30 {
        return Err(Failure::Unsupported);
    }
    Ok(s)
}

fn matches_app(provider: Provider, path: &str) -> bool {
    let Some(file) = Path::new(path).file_name().and_then(|s| s.to_str()) else {
        return false;
    };
    let names: &[&str] = match provider {
        Provider::Codex => &["ChatGPT.exe", "Codex.exe"],
        Provider::Claude => &["Claude.exe"],
        Provider::Antigravity => &["Antigravity.exe"],
        Provider::Gemini => &["Gemini.exe", "Google Gemini.exe"],
        Provider::Grok => &["Grok.exe"],
    };
    names.iter().any(|s| file.eq_ignore_ascii_case(s))
}

fn is_app(hwnd: HWND, provider: Provider) -> bool {
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
            return false;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        crate::taskmgr::sys::exe_path(pid).is_some_and(|s| matches_app(provider, &s))
    }
}

fn app_windows(provider: Provider) -> Vec<HWND> {
    struct Search {
        provider: Provider,
        windows: Vec<HWND>,
    }
    unsafe extern "system" fn each(hwnd: HWND, data: LPARAM) -> BOOL {
        // The enumeration is synchronous and runs on this same thread.
        let search = unsafe { &mut *(data.0 as *mut Search) };
        if is_app(hwnd, search.provider) {
            search.windows.push(hwnd);
        }
        BOOL((search.windows.len() <= 6) as i32)
    }
    let mut search = Search {
        provider,
        windows: Vec::new(),
    };
    if unsafe { EnumWindows(Some(each), LPARAM(&raw mut search as isize)) }.is_err() {
        return Vec::new();
    }
    search.windows
}

fn any_type(uia: &IUIAutomation, ids: &[UIA_CONTROLTYPE_ID]) -> windows::core::Result<IUIAutomationCondition> {
    unsafe {
        let mut test = uia.CreateFalseCondition()?;
        for id in ids {
            let t = uia.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(id.0))?;
            test = uia.CreateOrCondition(&test, &t)?;
        }
        Ok(test)
    }
}

fn pane(uia: &IUIAutomation, root: &IUIAutomationElement) -> windows::core::Result<Option<IUIAutomationElement>> {
    unsafe {
        let mut title = uia.CreateFalseCondition()?;
        for name in [
            "Usage",
            "Usage limits",
            "Usage and limits",
            "Models & usage",
            "Plan usage",
            "Plan usage limits",
            "Model quotas",
            "Hạn mức sử dụng",
            "Giới hạn sử dụng",
            "Mức sử dụng",
            "Mức sử dụng và giới hạn",
            "Mức dùng",
            "Hạn mức mô hình",
        ] {
            let named = uia.CreatePropertyConditionEx(UIA_NamePropertyId, &VARIANT::from(name), PropertyConditionFlags_IgnoreCase)?;
            title = uia.CreateOrCondition(&title, &named)?;
        }
        let panel = any_type(
            uia,
            &[
                UIA_GroupControlTypeId,
                UIA_PaneControlTypeId,
                UIA_TabControlTypeId,
                UIA_WindowControlTypeId,
            ],
        )?;
        let visible = uia.CreatePropertyCondition(UIA_IsOffscreenPropertyId, &VARIANT::from(false))?;
        let filter = uia.CreateAndCondition(&uia.CreateAndCondition(&panel, &title)?, &visible)?;
        let matches = root.FindAll(TreeScope_Subtree, &filter)?;
        Ok(match matches.Length()? {
            0 => None,
            1 => Some(matches.GetElement(0)?),
            _ => return Err(windows::core::Error::from(windows::Win32::Foundation::E_INVALIDARG)),
        })
    }
}

fn contents(uia: &IUIAutomation, area: &IUIAutomationElement, provider: Provider) -> Option<Snapshot> {
    unsafe {
        // Even a matching name must not allow reading a form, editor or document.
        let form = any_type(uia, &[UIA_EditControlTypeId, UIA_DocumentControlTypeId]).ok()?;
        let password = uia.CreatePropertyCondition(UIA_IsPasswordPropertyId, &VARIANT::from(true)).ok()?;
        let block = uia.CreateOrCondition(&form, &password).ok()?;
        if area.FindAll(TreeScope_Descendants, &block).ok()?.Length().ok()? != 0 {
            return None;
        }
        let labels = any_type(uia, &[UIA_TextControlTypeId, UIA_HeaderControlTypeId, UIA_ProgressBarControlTypeId]).ok()?;
        let nodes = area.FindAll(TreeScope_Descendants, &labels).ok()?;
        let len = nodes.Length().ok()?;
        if !(1..=160).contains(&len) {
            return None;
        }
        let mut input = String::new();
        for i in 0..len {
            let node = nodes.GetElement(i).ok()?;
            if node.CurrentIsOffscreen().ok()?.as_bool() || node.CurrentIsPassword().ok()?.as_bool() {
                continue;
            }
            let name = node.CurrentName().ok()?;
            if name.len() > 1024 || input.len() > 32768 {
                return None;
            }
            input.push_str(&String::from_utf16(&name).ok()?);
            input.push('\n');
        }
        if area.CurrentIsOffscreen().ok()?.as_bool() {
            return None;
        }
        usage_text::parse(provider, &input, now())
    }
}

fn capture(provider: Provider, windows: &[HWND]) -> Option<Snapshot> {
    let uia: IUIAutomation = unsafe { CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER) }.ok()?;
    if let Ok(v2) = uia.cast::<IUIAutomation2>() {
        unsafe {
            let _ = v2.SetConnectionTimeout(800);
            let _ = v2.SetTransactionTimeout(1100);
        }
    }
    let mut found = None;
    for &hwnd in windows {
        if !is_app(hwnd, provider) {
            return None;
        }
        let root = unsafe { uia.ElementFromHandle(hwnd) }.ok()?;
        if let Some(area) = pane(&uia, &root).ok()? {
            if found.is_some() {
                return None;
            }
            found = Some(contents(&uia, &area, provider)?);
        }
    }
    found
}

pub(super) fn handle(name: &str) -> Option<Snapshot> {
    let provider = PROVIDERS.into_iter().find(|p| p.name().eq_ignore_ascii_case(name))?;
    let windows = app_windows(provider);
    if windows.is_empty() {
        return None;
    }
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok().ok()? };
    let result = capture(provider, &windows);
    unsafe { CoUninitialize() };
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "Windows UI Automation integration with a temporary, non-activating test window"]
    fn usage_pane_fixture_reads_only_its_own_static_labels() {
        use std::sync::mpsc;
        use std::time::Duration;
        use windows::Win32::Foundation::COLORREF;
        use windows::Win32::UI::WindowsAndMessaging::*;
        use windows::core::w;

        // Serve a synthetic accessibility tree on a separate GUI thread.
        // No other windows or application processes are enumerated.
        let (ready, receive) = mpsc::channel();
        let (stop, done) = mpsc::channel();
        let thread = std::thread::spawn(move || unsafe {
            let win = CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_LAYERED,
                w!("STATIC"),
                w!("Test quota window"),
                WS_POPUP,
                32,
                32,
                360,
                160,
                None,
                None,
                None,
                None,
            )
            .unwrap();
            SetLayeredWindowAttributes(win, COLORREF(0), 1, LWA_ALPHA).unwrap();
            let group = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("BUTTON"),
                w!("Usage limits"),
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_GROUPBOX as u32),
                5,
                5,
                300,
                104,
                Some(win),
                None,
                None,
                None,
            )
            .unwrap();
            for (i, text) in [w!("Weekly limit"), w!("17% used")].into_iter().enumerate() {
                CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    w!("STATIC"),
                    text,
                    WS_CHILD | WS_VISIBLE,
                    10,
                    20 + i as i32 * 24,
                    200,
                    20,
                    Some(group),
                    None,
                    None,
                    None,
                )
                .unwrap();
            }
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                w!("Weekly limit: 2% used"),
                WS_CHILD | WS_VISIBLE,
                10,
                120,
                240,
                22,
                Some(win),
                None,
                None,
                None,
            )
            .unwrap();
            let _ = ShowWindow(win, SW_SHOWNOACTIVATE);
            ready.send(win.0 as isize).unwrap();
            let start = std::time::Instant::now();
            let mut msg = MSG::default();
            while start.elapsed() < Duration::from_secs(10) && matches!(done.try_recv(), Err(mpsc::TryRecvError::Empty)) {
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&msg);
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            DestroyWindow(win).unwrap();
        });
        let hwnd = HWND(receive.recv_timeout(Duration::from_secs(5)).unwrap() as *mut _);
        let report = unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
            let uia: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).unwrap();
            let root = uia.ElementFromHandle(hwnd).unwrap();
            let panel = pane(&uia, &root).unwrap().expect("named panel");
            contents(&uia, &panel, Provider::Gemini)
        };
        unsafe { CoUninitialize() };
        let _ = stop.send(());
        thread.join().unwrap();
        let s = report.unwrap();
        assert_eq!(s.limits.len(), 1);
        assert_eq!((s.limits[0].minutes, s.limits[0].left), (10080, 83.));
    }

    #[test]
    fn app_origin_is_a_fixed_executable_not_a_page_title_or_browser() {
        assert!(matches_app(Provider::Gemini, r"C:\Apps\GEMINI.exe"));
        assert!(matches_app(Provider::Codex, r"C:\Apps\ChatGPT.exe"));
        for path in [
            r"C:\Gemini.exe\chrome.exe",
            "msedge.exe",
            "Claude.exe",
            "Gemini Helper.exe",
            "Gemini.exe.bak",
        ] {
            assert!(!matches_app(Provider::Gemini, path));
        }
    }
}
