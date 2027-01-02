//! Antigravity renders Usage only in a visible, active tab on some systems.
//! Chromium supplies the extension popup's native parent on the command line.
//! Never search desktop windows by title or accept handles from a web message.

use crate::{layout::RectI, monitors, taskbar::winwatch};
use serde::{Deserialize, Deserializer};
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromWindow};
use windows::Win32::UI::Shell::{QUNS_ACCEPTS_NOTIFICATIONS, QUNS_BUSY, SHQueryUserNotificationState};
use windows::Win32::UI::WindowsAndMessaging::{
    GA_ROOT, GWL_STYLE, GetAncestor, GetCursorPos, GetForegroundWindow, GetWindowLongW, GetWindowRect,
    GetWindowTextW, GetWindowThreadProcessId, WS_CAPTION, WS_MAXIMIZEBOX, WS_THICKFRAME,
    HWND_TOP, IsIconic, IsZoomed, SWP_NOACTIVATE, SWP_NOOWNERZORDER, SWP_NOSIZE, SetWindowPos,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Request {
    #[serde(rename = "antigravityWindow", deserialize_with = "action")]
    action: Action,
}

enum Action {
    Available,
    Place,
}

fn action<'de, D: Deserializer<'de>>(input: D) -> Result<Action, D::Error> {
    match String::deserialize(input)?.as_str() {
        "available" => Ok(Action::Available),
        "place" => Ok(Action::Place),
        _ => Err(serde::de::Error::custom("unsupported usage window action")),
    }
}

fn parent(args: &[String]) -> Option<usize> {
    let [arg] = args else { return None };
    let value = arg.strip_prefix("--parent-window=")?;
    if !value.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    value.parse::<u32>().ok().map(|n| n as usize)
}

impl Request {
    pub(super) fn run(self, args: &[String]) -> bool {
        let Some(id) = parent(args) else { return false };
        match self.action {
            Action::Available => id == 0 && available(),
            Action::Place => id != 0 && place(HWND(id as *mut _)).is_some(),
        }
    }
}

// With a replacement taskbar the work area may be the entire monitor.
// Windows can report BUSY even for a restored, normally framed desktop app.
// Do not treat maximization with a title bar as a borderless fullscreen game.
fn permits(state: i32, covers: bool, framed: bool, zoomed: bool, full_work_area: bool) -> bool {
    if covers && !(framed && zoomed && full_work_area) {
        return false;
    }
    state == QUNS_ACCEPTS_NOTIFICATIONS.0 || (state == QUNS_BUSY.0 && framed && full_work_area)
}

// Some maximized Chromium apps draw their own caption. GetWindowRect
// includes a transparent resize border which can span the whole display
// while the visible DWM frame leaves room for the auto-hidden taskbar.
fn desktop_frame(style: u32, class: &str, screen: RectI, visible: RECT) -> bool {
    let required = (WS_THICKFRAME | WS_MAXIMIZEBOX).0;
    style & required == required && class == "Chrome_WidgetWin_1"
        && visible.left >= screen.left && visible.right <= screen.right
        && visible.top >= screen.top && visible.bottom <= screen.bottom
        && visible.right > visible.left && visible.bottom > visible.top
        && (visible.left > screen.left || visible.right < screen.right
            || visible.top > screen.top || visible.bottom < screen.bottom)
}

fn available() -> bool {
    let front = unsafe { GetForegroundWindow() };
    let Ok(state) = (unsafe { SHQueryUserNotificationState() }) else { return false };
    if front.is_invalid() || unsafe { IsIconic(front).as_bool() } {
        return false;
    }
    let bits = (WS_CAPTION | WS_THICKFRAME).0;
    let style = unsafe { GetWindowLongW(front, GWL_STYLE) } as u32;
    let mut framed = style & bits == bits;
    let zoomed = unsafe { IsZoomed(front) }.as_bool();
    let Some(m) = monitors::info_for(unsafe { MonitorFromWindow(front, MONITOR_DEFAULTTONEAREST) }) else {
        return false;
    };
    let covers = monitors::fills_its_screen(front);
    let full_work = monitors::work_area(m.rect) == Some(m.rect);
    if !framed && zoomed && full_work {
        let mut seen = RECT::default();
        let bounds = unsafe {
            DwmGetWindowAttribute(front, DWMWA_EXTENDED_FRAME_BOUNDS, (&raw mut seen).cast(), size_of::<RECT>() as u32)
        };
        framed = bounds.is_ok() && desktop_frame(style, &winwatch::class_of(front), m.rect, seen);
    }
    permits(state.0, covers, framed, zoomed, full_work) && unsafe { GetForegroundWindow() } == front
}

fn staging_title(title: &str) -> bool {
    title.strip_prefix("PixelPerch · Antigravity Usage")
        .is_some_and(|s| s.is_empty() || s.starts_with(" - ") || s.starts_with(" – ") || s.starts_with(" — "))
}

fn eligible(root: HWND) -> Option<(u32, RECT)> {
    if root.is_invalid() || unsafe { GetForegroundWindow() } == root
        || unsafe { IsIconic(root).as_bool() || IsZoomed(root).as_bool() }
        || crate::taskbar::is_topmost(root.0 as isize)
    {
        return None;
    }
    let facts = winwatch::facts(root);
    if !facts.visible || facts.cloaked || facts.class != "Chrome_WidgetWin_1" {
        return None;
    }
    let mut title = [0u16; 256];
    let n = unsafe { GetWindowTextW(root, &mut title) };
    if !staging_title(&String::from_utf16_lossy(&title[..n.max(0) as usize])) {
        return None;
    }
    let mut pid = 0;
    let mut bounds = RECT::default();
    unsafe {
        GetWindowThreadProcessId(root, Some(&mut pid));
        GetWindowRect(root, &mut bounds).ok()?;
    }
    (pid != 0).then_some((pid, bounds))
}

/// The popup is 540 × 440 DIPs. Allow for Chromium's minimum window size,
/// frame borders and DPI rounding, but never reposition a full-size browser.
fn corner(work: RectI, size: (i32, i32), scale: f32, cursor: POINT) -> Option<(i32, i32)> {
    let (w, h) = size;
    let margin = (8.0 * scale).round() as i32;
    if !(300.0..=780.0).contains(&(w as f32 / scale)) || !(240.0..=800.0).contains(&(h as f32 / scale))
        || w + 2 * margin > work.width() || h + 2 * margin > work.height()
    {
        return None;
    }
    let x = if cursor.x <= work.left + work.width() / 2 { work.right - w - margin } else { work.left + margin };
    let y = if cursor.y <= work.top + work.height() / 2 { work.bottom - h - margin } else { work.top + margin };
    // On a small screen even the farthest corner could cover the pointer.
    let area = RectI { left: x, top: y, right: x + w, bottom: y + h };
    (!area.contains(cursor.x, cursor.y)).then_some((x, y))
}

fn place(parent: HWND) -> Option<()> {
    let root = unsafe { GetAncestor(parent, GA_ROOT) };
    let (pid, bounds) = eligible(root)?;
    let path = crate::taskmgr::sys::exe_path(pid)?;
    let name = std::path::Path::new(&path).file_name()?.to_str()?;
    if !["chrome.exe", "msedge.exe", "brave.exe"].iter().any(|exe| name.eq_ignore_ascii_case(exe)) {
        return None;
    }
    let monitor = monitors::info_for(unsafe { MonitorFromWindow(root, MONITOR_DEFAULTTONEAREST) })?;
    let work = monitors::work_area(monitor.rect)?;
    let mut cursor = POINT::default();
    unsafe { GetCursorPos(&mut cursor) }.ok()?;
    let (x, y) = corner(work, (bounds.right - bounds.left, bounds.bottom - bounds.top), monitor.scale, cursor)?;
    // Abort if the user took over, navigation started, or Chromium replaced
    // the caller during our checks. HWND_TOP stays below topmost windows.
    if !available() || unsafe { GetAncestor(parent, GA_ROOT) } != root || eligible(root)? != (pid, bounds) {
        return None;
    }
    unsafe { SetWindowPos(root, Some(HWND_TOP), x, y, 0, 0, SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOOWNERZORDER) }.ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unavailable_desktop_and_fullscreen_are_not_normal_maximization() {
        use windows::Win32::UI::Shell::{QUNS_NOT_PRESENT, QUNS_PRESENTATION_MODE, QUNS_QUIET_TIME, QUNS_RUNNING_D3D_FULL_SCREEN};
        for blocked in [QUNS_NOT_PRESENT, QUNS_PRESENTATION_MODE, QUNS_QUIET_TIME, QUNS_RUNNING_D3D_FULL_SCREEN] {
            assert!(!permits(blocked.0, false, true, true, true));
        }
        for normal in [QUNS_ACCEPTS_NOTIFICATIONS, QUNS_BUSY] {
            assert!(!permits(normal.0, true, false, true, true));
            assert!(!permits(normal.0, true, true, false, true));
            assert!(permits(normal.0, false, true, false, true));
            assert!(permits(normal.0, true, true, true, true));
        }
        assert!(!permits(QUNS_BUSY.0, false, false, false, true));
        assert!(!permits(QUNS_BUSY.0, false, true, false, false));
    }

    #[test]
    fn custom_chromium_caption_requires_visible_space_and_a_resizable_frame() {
        let rect = RectI { left: -1920, right: 0, top: 0, bottom: 1080 };
        let full = RECT { left: -1920, right: 0, top: 0, bottom: 1080 };
        let desktop = RECT { bottom: 1078, ..full };
        let class = "Chrome_WidgetWin_1";
        let style = (WS_THICKFRAME | WS_MAXIMIZEBOX).0;
        assert!(desktop_frame(style, class, rect, desktop));
        assert!(!desktop_frame(style, class, rect, full));
        assert!(!desktop_frame(style, class, rect, RECT::default()));
        assert!(!desktop_frame(style, class, rect, RECT { left: -1921, ..desktop }));
        assert!(!desktop_frame(style, "Game", rect, desktop));
        assert!(!desktop_frame(WS_MAXIMIZEBOX.0, class, rect, desktop));
        assert!(!desktop_frame(WS_THICKFRAME.0, class, rect, desktop));
    }

    #[test]
    fn chrome_parent_is_a_single_decimal_argument() {
        assert_eq!(parent(&["--parent-window=0".into()]), Some(0));
        assert_eq!(parent(&["--parent-window=321".into()]), Some(321));
        for bad in ["", "-1", "+1", "0xFF", "4294967296", "1 ", "42 --parent-window=2"] {
            assert_eq!(parent(&[format!("--parent-window={bad}")]), None);
        }
        assert_eq!(parent(&["--parent-window=1".into(), "--parent-window=2".into()]), None);
        assert!(!Request { action: Action::Place }.run(&[]));
        assert!(!Request { action: Action::Place }.run(&["--parent-window=0".into()]));
    }

    #[test]
    fn only_the_extension_staging_title_is_eligible() {
        assert!(staging_title("PixelPerch · Antigravity Usage"));
        assert!(staging_title("PixelPerch · Antigravity Usage - Google Chrome"));
        assert!(!staging_title("Antigravity - Google Chrome"));
        assert!(!staging_title("x PixelPerch · Antigravity Usage"));
        assert!(!staging_title("PixelPerch · Antigravity Usage Notes"));
    }

    #[test]
    fn popup_respects_work_area_negative_coordinates_dpi_and_cursor() {
        let work = RectI { left: -1920, top: 60, right: 0, bottom: 1080 };
        assert_eq!(corner(work, (810, 660), 1.5, POINT { x: -1600, y: 120 }), Some((-822, 408)));
        assert_eq!(corner(work, (810, 660), 1.5, POINT { x: -120, y: 790 }), Some((-1908, 72)));
        assert_eq!(corner(work, (1800, 900), 1.5, POINT::default()), None);
        assert_eq!(corner(work, (810, 1020), 1.5, POINT::default()), None);
        let tiny = RectI { left: 0, top: 0, right: 700, bottom: 500 };
        assert_eq!(corner(tiny, (540, 440), 1.0, POINT { x: 350, y: 250 }), None);
    }
}
