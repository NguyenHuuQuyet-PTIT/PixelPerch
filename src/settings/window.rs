//! The Settings window: a normal app window with Windows 11 acrylic glass,
//! a sidebar of pages with coloured icons, and rows of switches, choices
//! and sliders grouped into glass cards. Every change is
//! written straight into config.toml, which the island already watches, so
//! it applies live.

mod studio;

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::ops::Range;
use std::time::{Duration, Instant};

use windows::Foundation::Numerics::Vector2;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{CompositionDrawingSurface, CompositionStretch, SpriteVisual};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMSBT_MAINWINDOW, DWMWA_CAPTION_COLOR, DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_TEXT_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE,
    DwmExtendFrameIntoClientArea,
    DwmSetWindowAttribute,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetCapture, ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    CS_HREDRAW, CS_VREDRAW, KillTimer, SetTimer, WM_TIMER, HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOMOVE, SWP_NOSIZE, CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, DestroyWindow, GWLP_USERDATA, GetClientRect,
    GetSystemMetrics, GetWindowLongPtrW, HICON, IDC_ARROW, PostMessageW, IMAGE_ICON, IsIconic, LR_DEFAULTCOLOR, LoadCursorW, LoadIconW, LoadImageW, MINMAXINFO,
    SM_CXSMICON, SM_CYSMICON, RegisterClassExW, SW_RESTORE, SW_SHOWNORMAL,
    SWP_NOACTIVATE, SWP_NOZORDER, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, SetWindowTextW, ShowWindow, WM_ACTIVATE, WM_CAPTURECHANGED,
    WM_APP, WM_CLOSE, WM_DPICHANGED, WM_GETMINMAXINFO, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCDESTROY,
    WM_SIZE, WNDCLASSEXW, WS_EX_NOREDIRECTIONBITMAP, WS_OVERLAPPEDWINDOW,
};
use windows::core::{BOOL, HSTRING, Interface, PCWSTR, Result, w};

use super::apps::{self, AppsHit};
use super::calendars::{self, CalHit, PROVIDERS};
use super::edit::{SaveError, toml_array, toml_string};
use crate::calendar::feeds::{self, Check};
use super::notes::{self, Release};
use super::notes_view::{self, NotesHit};
use super::tray::{self, TrayApp, TrayHit};
use super::model::{Control, Page, Row, cards, chosen_language, languages, needs, pages, slider_toml, slider_value, toggle_panel};
use super::widgets::{self, INSET, Look, Pointer, R_CARD, R_CONTROL, WHITE, faint, ink, lit};
use crate::backup;
use crate::config::{self, Config, Rgba, Theme};
use crate::i18n::{tr, trf};
use crate::layout::RectF;
use crate::log;
use crate::render::device::RenderDevice;
use crate::update::Status;
use crate::ui::painter::{Align, Painter, TextCache, TextStyle, draw_on};
use crate::ui::touch;

const CLASS: PCWSTR = w!("PixelPerchSettings");
const START_W: f32 = 940.0;
const START_H: f32 = 660.0;
const MIN_W: f32 = 780.0;
const MIN_H: f32 = 520.0;
const SIDEBAR_W: f32 = 236.0;
const PAD: f32 = 32.0;
/// Where the page's title and the line under it sit.
const TITLE_Y: f32 = 26.0;
const SUBTITLE_Y: f32 = 64.0;
/// The colour of what went wrong.
const TROUBLE: Rgba = Rgba(0xFF, 0x8A, 0x8A, 0xFF);
/// Where the page's cards start to show (they scroll under the title).
const TOP: f32 = 104.0;
/// Pages get no wider than this, however wide the window.
const CONTENT_MAX_W: f32 = 1400.0;
/// Between two cards.
const CARD_GAP: f32 = 18.0;
/// Room left under the last card when scrolled to the end.
const BOTTOM_ROOM: f32 = 28.0;
const WHEEL_STEP: f32 = 60.0;
/// The sidebar's pages: where the first is, how far apart, how tall.
const NAV_TOP: f32 = 82.0;
const NAV_STEP: f32 = 40.0;
const NAV_H: f32 = 36.0;
/// From the window's side to a sidebar line.
const NAV_X: f32 = 8.0;
/// A sidebar line's icon, and the accent bar of the chosen one.
const NAV_ICON: f32 = 16.0;
const NAV_BAR_W: f32 = 3.0;
const NAV_BAR_H: f32 = 16.0;
/// The island preview at the top of Appearance.
const PREVIEW_H: f32 = 122.0;
/// Windows' message when the pointer leaves the window.
const WM_MOUSELEAVE: u32 = 0x02A3;
/// Set in a mouse message's wparam while the left button is down.
const MK_LBUTTON: usize = 0x0001;

thread_local! {
    /// The open window, so the tray brings it forward instead of opening a second.
    static OPEN: Cell<isize> = const { Cell::new(0) };
    /// True while `Win::handle` runs. Windows calls the window again from
    /// inside it (SetWindowPos, ReleaseCapture), and a second `&mut Win` then
    /// would alias the first (GHSA-rfh6-5x47-2vq6).
    static BUSY: Cell<bool> = const { Cell::new(false) };
    /// Messages that came while busy, handled as soon as it is done.
    static LATER: RefCell<VecDeque<(u32, WPARAM, LPARAM)>> = const { RefCell::new(VecDeque::new()) };
    /// The window's state when it was destroyed while busy: freed once
    /// `handle` has returned.
    static DOOMED: Cell<*mut Win> = const { Cell::new(std::ptr::null_mut()) };
}

/// What `refresh` and `reread` ask for, as messages so they wait their turn.
const WM_REDRAW_NOW: u32 = WM_APP + 1;
const WM_REREAD_NOW: u32 = WM_APP + 2;
/// The icons by the clock, or what is known of them, may have changed.
const WM_TRAY_NOW: u32 = WM_APP + 3;
const WM_TEMPERATURES_NOW: u32 = WM_APP + 4;
/// Enough for a resize's nested messages; anything past it is dropped.
const MAX_LATER: usize = 64;

#[derive(Clone, Debug)]
enum Hit {
    Nav(usize),
    Toggle(&'static str, &'static str, bool),
    Choice(&'static str, &'static str, &'static str),
    Language(&'static str),
    Slider(usize, RectF),
    Panel(&'static str, bool),
    Theme(String),
    Studio(studio::Action),
    ThemeGroup(ThemeGroup),
    ThemePage(usize),
    Unmute(String),
    /// Keep the clipboard copies of this app again.
    Unskip(String),
    OpenData,
    OpenConfig,
    /// Save a backup, choose one, put the chosen one in place, or not.
    Export,
    ChooseBackup,
    Restore,
    ForgetBackup,
    Project,
    Channel,
    Discord,
    CheckUpdate,
    InstallUpdate,
    /// Open What's new, on the newest version.
    WhatsNew,
    Notes(NotesHit),
    /// From What's new back to Data & about.
    NotesBack,
    Cal(CalHit),
    Apps(AppsHit),
    Tray(TrayHit),
}

/// Looks again while a calendar link is being checked.
const TIMER_CHECK: usize = 1;
/// Looks again while the apps on this PC are being read.
const TIMER_APPS: usize = 2;
const CHECK_MS: u32 = 250;
/// Redraws a switch while it slides.
const TIMER_SLIDE: usize = 3;
/// Looks again while Windows' dialog for a backup is up.
const TIMER_BACKUP: usize = 4;
const TIMER_STUDIO: usize = 5;
const SLIDE_FRAME_MS: u32 = 15;

struct Win {
    hwnd: HWND,
    dev: RenderDevice,
    _target: DesktopWindowTarget,
    content: SpriteVisual,
    surface: CompositionDrawingSurface,
    text: TextCache,
    view: View,
    hits: Vec<(RectF, Hit)>,
    /// A finger down: where, its last height, and whether it has dragged.
    finger: Option<((f32, f32), f32, bool)>,
    /// Windows will say when the mouse leaves.
    tracking: bool,
    scale: f32,
    /// The title bar and Mica are light.
    light: bool,
    _closed: Closed,
    studio_job: Option<std::sync::mpsc::Receiver<studio::Reply>>,
}

/// Queue cleanup on the island thread, after any nested WM_NCDESTROY.
struct Closed(crate::events::EventSender);

impl Drop for Closed {
    fn drop(&mut self) {
        self.0.send(crate::events::AppEvent::AuxiliaryClosed);
    }
}

pub fn is_open() -> bool {
    OPEN.get() != 0
}

/// What the window shows, and everything needed to draw it.
struct View {
    pages: Vec<Page>,
    theme_group: ThemeGroup,
    /// Index of the first swatch requested, or follow the active theme.
    theme_page: Option<usize>,
    studio_notice: Option<&'static str>,
    page: usize,
    cfg: Config,
    scroll: f32,
    /// Slider being dragged: (row index, track, value shown).
    drag: Option<(usize, RectF, f32)>,
    /// Whose steps "Your calendars" shows.
    provider: usize,
    /// What the last Paste link found wrong.
    apps_said: Option<&'static str>,
    /// Why the last change wasn't saved, until one is.
    unsaved: Option<String>,
    /// The mouse, for what lights up under it.
    ptr: Pointer,
    /// The client area in DIPs.
    size: (f32, f32),
    /// The switch flipped last: its table, key, the side it went to, and when.
    flip: Option<(&'static str, &'static str, bool, Instant)>,
    /// What's new is open, on this version (its place in `releases`).
    notes: Option<usize>,
    /// The versions' notes, read while What's new is open.
    releases: Vec<Release>,
    /// How tall What's new was drawn, for its scrolling.
    notes_h: Cell<f32>,
    /// The icons by the clock, as last looked at.
    tray: Vec<TrayApp>,
}

/// Opens the Settings window, or brings it forward if it is already open.
pub fn open(dev: &RenderDevice, tx: &crate::events::EventSender) {
    let open = OPEN.with(|o| o.get());
    if open != 0 {
        let h = HWND(open as *mut _);
        unsafe {
            if IsIconic(h).as_bool() {
                let _ = ShowWindow(h, SW_RESTORE);
            }
            raise(h);
        }
        return;
    }
    if let Err(e) = create(dev, tx) {
        log::debug(&format!("settings window failed: {e}"));
    }
}

/// Something it shows has changed elsewhere.
pub fn refresh() {
    tell(WM_REDRAW_NOW);
}

/// Called on the UI thread after a reading, with no Settings polling timer.
pub fn temperatures_changed() {
    tell(WM_TEMPERATURES_NOW);
}

/// The settings themselves mean something else now.
pub fn reread() {
    tell(WM_REREAD_NOW);
}

/// The icons by the clock may be others now.
pub fn tray_changed() {
    tell(WM_TRAY_NOW);
}

fn tell(msg: u32) {
    let open = OPEN.get();
    if open != 0 {
        let _ = run(HWND(open as *mut _), msg, WPARAM(0), LPARAM(0));
    }
}

fn create(dev: &RenderDevice, tx: &crate::events::EventSender) -> Result<()> {
    unsafe {
        let instance = GetModuleHandleW(None)?;
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wndproc),
            hInstance: instance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            // The app icon (resource 1) on the title bar and taskbar button.
            hIcon: LoadIconW(Some(instance.into()), PCWSTR(1 as _)).unwrap_or_default(),
            hIconSm: LoadImageW(Some(instance.into()), PCWSTR(1 as _), IMAGE_ICON, GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON), LR_DEFAULTCOLOR)
                .map(|h| HICON(h.0))
                .unwrap_or_default(),
            lpszClassName: CLASS,
            ..Default::default()
        };
        RegisterClassExW(&wc);
        let hwnd = CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP,
            CLASS,
            &HSTRING::from(tr("PixelPerch Settings")),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            START_W as i32,
            START_H as i32,
            None,
            None,
            Some(instance.into()),
            None,
        )?;
        let scale = GetDpiForWindow(hwnd) as f32 / 96.0;
        let _ = SetWindowPos(hwnd, None, 0, 0, (START_W * scale) as i32, (START_H * scale) as i32, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOMOVE);
        glass(hwnd, false);
        // Large Settings surfaces must not share the long-lived island's atlas.
        let win = Win::new(hwnd, dev.apart(), scale, Closed(tx.clone()))?;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(Box::new(win)) as isize);
        OPEN.with(|o| o.set(hwnd.0 as isize));
        let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
        raise(hwnd);
        let _ = run(hwnd, WM_SIZE, WPARAM(0), LPARAM(0));
    }
    Ok(())
}

/// Brings the window to the front. Windows may refuse focus to a process
/// the user isn't using, so it is also lifted in the z-order directly.
pub fn raise(h: HWND) {
    unsafe {
        let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
        let _ = SetWindowPos(h, Some(HWND_NOTOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
        let _ = SetForegroundWindow(h);
    }
}

/// The title bar and its title: Windows' own, so the Mica behind the window
/// runs up through it as in Windows' Settings.
const CAPTION: u32 = 0xFFFF_FFFF;
const CAPTION_TEXT: u32 = 0xFFFF_FFFF;

/// The window's colour where Windows shows no Mica (transparency off).
const SOLID: Rgba = Rgba(0x20, 0x20, 0x20, 0xFF);
const SOLID_LIGHT: Rgba = Rgba(0xF3, 0xF3, 0xF3, 0xFF);
/// `TROUBLE` on a light window.
const TROUBLE_LIGHT: Rgba = Rgba(0xC4, 0x2B, 0x1C, 0xFF);

/// Dark or light title bar and Windows 11's Mica behind the whole window.
pub fn glass(hwnd: HWND, light: bool) {
    unsafe {
        let dark = BOOL::from(!light);
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, (&dark as *const BOOL).cast(), size_of::<BOOL>() as u32);
        // Older Windows 11 builds ignore these and keep the dark title bar.
        for (attr, color) in [(DWMWA_CAPTION_COLOR, CAPTION), (DWMWA_TEXT_COLOR, CAPTION_TEXT)] {
            let _ = DwmSetWindowAttribute(hwnd, attr, (&color as *const u32).cast(), size_of::<u32>() as u32);
        }
        if !crate::winver::is_11() {
            // No Mica: the window paints its own background.
            return;
        }
        let kind = DWMSBT_MAINWINDOW;
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, &kind as *const _ as *const std::ffi::c_void, size_of_val(&kind) as u32);
        let m = MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 };
        let _ = DwmExtendFrameIntoClientArea(hwnd, &m);
    }
}

fn state(hwnd: HWND) -> Option<&'static mut Win> {
    let p = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut Win;
    // SAFETY: set from Box::into_raw in `create`, cleared in WM_NCDESTROY; only
    // `run` calls this, on the one UI thread, and `BUSY` keeps it to one
    // `&mut Win` at a time.
    unsafe { p.as_mut() }
}

extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_NCDESTROY {
        let p = unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) } as *mut Win;
        if !p.is_null() {
            if BUSY.get() {
                DOOMED.set(p);
            } else {
                drop(unsafe { Box::from_raw(p) });
            }
        }
        OPEN.with(|o| o.set(0));
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    if msg == WM_GETMINMAXINFO {
        let scale = unsafe { GetDpiForWindow(hwnd) } as f32 / 96.0;
        let info = unsafe { &mut *(lparam.0 as *mut MINMAXINFO) };
        info.ptMinTrackSize.x = (MIN_W * scale) as i32;
        info.ptMinTrackSize.y = (MIN_H * scale) as i32;
        return LRESULT(0);
    }
    if msg == WM_CLOSE {
        // Outside `handle`: destroying frees the `Win` it would be using.
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
        return LRESULT(0);
    }
    run(hwnd, msg, wparam, lparam).unwrap_or_else(|| unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) })
}

/// Hands one message to the window, or keeps it for later when the window is
/// in the middle of another; `None` leaves it to Windows.
fn run(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
    if BUSY.get() {
        // Only what `handle` does something with; Windows does the rest now.
        // (WM_DPICHANGED's lparam points at a RECT that is gone by then.)
        if matches!(msg, WM_SIZE | WM_CAPTURECHANGED | WM_ACTIVATE | WM_TIMER | WM_REDRAW_NOW | WM_REREAD_NOW | WM_TRAY_NOW | WM_TEMPERATURES_NOW) {
            LATER.with_borrow_mut(|q| q.push_back((msg, wparam, lparam)));
        }
        return None;
    }
    BUSY.set(true);
    let answer = state(hwnd).and_then(|w| w.handle(msg, wparam, lparam));
    for _ in 0..MAX_LATER {
        let Some((m, w, l)) = LATER.with_borrow_mut(|q| q.pop_front()) else { break };
        // Losing the mouse is old news once a new drag has taken it again.
        if m == WM_CAPTURECHANGED && unsafe { GetCapture() } == hwnd {
            continue;
        }
        if let Some(win) = state(hwnd) {
            let _ = win.handle(m, w, l);
        }
    }
    LATER.with_borrow_mut(|q| q.clear());
    BUSY.set(false);
    let doomed = DOOMED.replace(std::ptr::null_mut());
    if !doomed.is_null() {
        // SAFETY: from Box::into_raw in `create`, taken out of the window in
        // WM_NCDESTROY, and no `&mut Win` is left now.
        drop(unsafe { Box::from_raw(doomed) });
    }
    answer
}

impl Win {
    fn new(hwnd: HWND, dev: RenderDevice, scale: f32, closed: Closed) -> Result<Win> {
        // What an earlier window was told is no news; a dialog still up is.
        backup::forget();
        if backup::state() == backup::State::Choosing {
            unsafe {
                SetTimer(Some(hwnd), TIMER_BACKUP, CHECK_MS, None);
            }
        }
        let c = &dev.compositor;
        let interop: ICompositorDesktopInterop = c.cast()?;
        let target = unsafe { interop.CreateDesktopWindowTarget(hwnd, false)? };
        let root = c.CreateContainerVisual()?;
        root.SetRelativeSizeAdjustment(Vector2 { x: 1.0, y: 1.0 })?;
        target.SetRoot(&root)?;
        let content = c.CreateSpriteVisual()?;
        root.Children()?.InsertAtTop(&content)?;
        let surface = dev.create_surface(1.0, 1.0)?;
        Ok(Win {
            hwnd,
            _closed: closed,
            studio_job: None,
            dev,
            _target: target,
            content,
            surface,
            text: TextCache::default(),
            view: View { pages: pages(), theme_group: ThemeGroup::All, theme_page: None, studio_notice: None, page: 0, cfg: read_config(), scroll: 0.0, drag: None, provider: 0, apps_said: None, unsaved: None, ptr: Pointer::default(), size: (0.0, 0.0), flip: None, notes: None, releases: Vec::new(), notes_h: Cell::new(0.0), tray: Vec::new() },
            hits: Vec::new(),
            finger: None,
            tracking: false,
            scale,
            light: false,
        })
    }

    fn handle(&mut self, msg: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
        match msg {
            WM_SIZE => self.layout(),
            WM_DPICHANGED => {
                self.scale = (wparam.0 & 0xFFFF) as f32 / 96.0;
                let r = unsafe { &*(lparam.0 as *const RECT) };
                unsafe {
                    let _ = SetWindowPos(self.hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                }
                self.layout();
            }
            WM_ACTIVATE => {
                // Pick up edits made in the file or the island meanwhile.
                self.view.cfg = read_config();
                self.redraw();
                return None;
            }
            WM_LBUTTONDOWN => {
                let at = self.dip(lparam);
                // A finger lost on the way never lifted: start afresh.
                self.finger = None;
                self.view.ptr = Pointer { at: Some(at), down: true };
                // A finger may be scrolling: its tap counts when it lifts.
                if touch::from_finger() && !matches!(self.hit_at(at), Some(Hit::Slider(..))) {
                    self.finger = Some((at, at.1, false));
                    unsafe {
                        SetCapture(self.hwnd);
                    }
                    self.redraw();
                } else {
                    self.on_down(at);
                }
            }
            WM_MOUSEMOVE if self.finger.is_some() => {
                let (x, y) = self.dip(lparam);
                if let Some(((sx, sy), last, moved)) = self.finger.as_mut() {
                    *moved = *moved || touch::is_drag(x - *sx, y - *sy);
                    if *moved {
                        // The page follows the finger, and nothing stays pressed.
                        self.view.scroll -= y - *last;
                        *last = y;
                        self.view.ptr = Pointer::default();
                        self.redraw();
                    }
                }
            }
            WM_LBUTTONUP if self.finger.is_some() => {
                // Taken first: letting go of the mouse sends WM_CAPTURECHANGED
                // straight away, and that clears it.
                let finger = self.finger.take();
                unsafe {
                    let _ = ReleaseCapture();
                }
                self.view.ptr = Pointer::default();
                match finger {
                    Some((at, _, false)) => self.on_down(at),
                    _ => self.redraw(),
                }
            }
            // Taken away (Alt+Tab, a dialog): no button-up follows.
            WM_CAPTURECHANGED => {
                self.finger = None;
                if self.view.drag.is_some() {
                    self.on_drag_end();
                }
            }
            WM_MOUSEMOVE if self.view.drag.is_some() => self.on_drag(self.dip(lparam).0),
            WM_LBUTTONUP if self.view.drag.is_some() => self.on_drag_end(),
            WM_MOUSEMOVE => self.on_hover(self.dip(lparam), wparam.0 & MK_LBUTTON != 0),
            WM_LBUTTONUP => {
                if self.view.ptr.down {
                    self.view.ptr.down = false;
                    self.redraw();
                }
            }
            WM_MOUSELEAVE => self.on_leave(),
            WM_MOUSEWHEEL => {
                let delta = ((wparam.0 >> 16) & 0xFFFF) as i16 as f32;
                self.view.scroll -= delta / 120.0 * WHEEL_STEP;
                self.redraw();
            }
            WM_TIMER if wparam.0 == TIMER_APPS => {
                if !apps::looking() {
                    unsafe {
                        let _ = KillTimer(Some(self.hwnd), TIMER_APPS);
                    }
                }
                self.redraw();
            }
            WM_TIMER if wparam.0 == TIMER_SLIDE => {
                let done = self.view.flip.is_none_or(|(.., at)| at.elapsed() >= Duration::from_millis(widgets::SWITCH_MS));
                if done {
                    self.view.flip = None;
                    unsafe {
                        let _ = KillTimer(Some(self.hwnd), TIMER_SLIDE);
                    }
                }
                self.redraw();
            }
            WM_TIMER if wparam.0 == TIMER_CHECK => {
                if feeds::check() != Check::Checking {
                    unsafe {
                        let _ = KillTimer(Some(self.hwnd), TIMER_CHECK);
                    }
                }
                self.redraw();
            }
            WM_TIMER if wparam.0 == TIMER_BACKUP => {
                if backup::state() != backup::State::Choosing {
                    unsafe {
                        let _ = KillTimer(Some(self.hwnd), TIMER_BACKUP);
                    }
                }
                self.redraw();
            }
            WM_TIMER if wparam.0 == TIMER_STUDIO => self.receive_studio(),
            WM_REDRAW_NOW => self.redraw(),
            WM_TEMPERATURES_NOW => {
                if self.view.shows_temperatures(&self.hits) && !unsafe { IsIconic(self.hwnd) }.as_bool() {
                    self.redraw();
                }
            }
            WM_TRAY_NOW => {
                if self.look_at_tray() {
                    self.view.clamp_scroll();
                    self.redraw();
                }
            }
            WM_REREAD_NOW => {
                self.view.cfg = read_config();
                self.retitle();
                self.redraw();
            }
            _ => return None,
        }
        Some(LRESULT(0))
    }

    fn dip(&self, lparam: LPARAM) -> (f32, f32) {
        let x = (lparam.0 & 0xFFFF) as i16 as f32;
        let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
        let x = x / self.scale;
        // Mirrored as the drawing is.
        (if crate::i18n::rtl() { self.view.size.0 - x } else { x }, y / self.scale)
    }

    /// The mouse moved: redraws only when it is over something else now.
    fn on_hover(&mut self, at: (f32, f32), down: bool) {
        if touch::from_finger() {
            return;
        }
        self.track_leave();
        let was = (under(&self.hits, self.view.ptr.at), self.view.ptr.down);
        self.view.ptr = Pointer { at: Some(at), down };
        if (under(&self.hits, self.view.ptr.at), down) != was {
            self.redraw();
        }
    }

    fn on_leave(&mut self) {
        self.tracking = false;
        let was = under(&self.hits, self.view.ptr.at);
        self.view.ptr = Pointer::default();
        if was.is_some() {
            self.redraw();
        }
    }

    /// Asks Windows for WM_MOUSELEAVE, once each time the mouse comes in.
    fn track_leave(&mut self) {
        if self.tracking {
            return;
        }
        let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: self.hwnd, dwHoverTime: 0 };
        self.tracking = unsafe { TrackMouseEvent(&mut t).is_ok() };
    }

    /// Matches the drawing surface to the client area and redraws.
    fn layout(&mut self) {
        let mut r = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut r);
        }
        let (pw, ph) = ((r.right - r.left).max(1) as f32, (r.bottom - r.top).max(1) as f32);
        if (pw, ph) != (self.view.size.0 * self.scale, self.view.size.1 * self.scale) || self.view.size.0 == 0.0 {
            if let Err(e) = self.resize(pw, ph) {
                log::debug(&format!("settings resize failed: {e}"));
                return;
            }
            self.view.size = (pw / self.scale, ph / self.scale);
        }
        self.redraw();
    }

    fn resize(&mut self, pw: f32, ph: f32) -> Result<()> {
        self.surface = self.dev.create_surface(pw, ph)?;
        let brush = self.dev.compositor.CreateSurfaceBrushWithSurface(&self.surface)?;
        brush.SetStretch(CompositionStretch::None)?;
        brush.SetHorizontalAlignmentRatio(0.0)?;
        brush.SetVerticalAlignmentRatio(0.0)?;
        self.content.SetBrush(&brush)?;
        self.content.SetSize(Vector2 { x: pw, y: ph })
    }

    /// Slides the switch for `table`.`key` over to `on`.
    fn start_slide(&mut self, table: &'static str, key: &'static str, on: bool) {
        if !crate::motion::enabled() {
            self.view.flip = None;
            return;
        }
        self.view.flip = Some((table, key, on, Instant::now()));
        unsafe {
            SetTimer(Some(self.hwnd), TIMER_SLIDE, SLIDE_FRAME_MS, None);
        }
    }

    fn redraw(&mut self) {
        // A theme with dark words is a light one, and the window follows it.
        let active = self.view.cfg.active_theme();
        let accent = active.accent;
        let light = is_light_theme(active);
        if light != self.light {
            self.light = light;
            glass(self.hwnd, light);
        }
        widgets::set_light(light);
        let theme = Theme { text: ink(), subtext: faint(0x9E), accent: widgets::window_accent(accent), ..Theme::default() };
        let mut hits = Vec::new();
        let surface = self.surface.clone();
        let dwrite = self.dev.dwrite.clone();
        self.view.clamp_scroll();
        let blur = crate::render::blur_behind();
        let view = &self.view;
        let res = draw_on(&surface, &dwrite, &self.text, &theme, self.scale, |p| view.draw(p, !blur, &mut hits));
        if let Err(e) = res {
            log::debug(&format!("settings draw failed: {e}"));
        }
        // The setup's window shares the controls and is always dark.
        widgets::set_light(false);
        self.hits = hits;
    }

    /// What is under (`x`, `y`): the topmost hit.
    fn hit_at(&self, (x, y): (f32, f32)) -> Option<Hit> {
        self.hits.iter().rev().find(|(r, _)| x >= r.x && x <= r.x + r.w && y >= r.y && y <= r.y + r.h).map(|(_, h)| h.clone())
    }

    fn on_down(&mut self, (x, y): (f32, f32)) {
        let Some(hit) = self.hit_at((x, y)) else {
            return;
        };
        match hit {
            Hit::Nav(i) => {
                self.view.close_notes();
                self.view.page = i;
                if self.view.pages[i].rows.iter().any(|r| matches!(r.control, Control::Themes)) {
                    // Read the swatch only when the gallery is actually visible.
                    crate::wallpaper::colours::look(false, self._closed.0.clone());
                }
                self.view.scroll = 0.0;
                self.view.apps_said = None;
                self.view.tray.clear();
                self.look_at_tray();
                if self.view.pages[i].rows.iter().any(|r| matches!(r.control, Control::AiAdd)) {
                    // What was installed since is found too.
                    apps::look_again();
                    unsafe {
                        SetTimer(Some(self.hwnd), TIMER_APPS, CHECK_MS, None);
                    }
                }
            }
            Hit::Toggle(t, k, on) => {
                self.start_slide(t, k, on);
                let value = on.to_string();
                match needs(t, k, on) {
                    Some(other) => self.write_all(t, &[(k, &value), (other, "true")]),
                    None => self.write(t, k, &value),
                }
            }
            Hit::Choice(t, k, v) => self.write(t, k, &toml_string(v)),
            Hit::Panel(name, on) => {
                let list = toggle_panel(&self.view.cfg.panels, name, on);
                if list.is_empty() {
                    // At least one tab stays.
                    self.redraw();
                    return;
                }
                self.start_slide("panels", name, on);
                self.write_all("", &[("panels", &toml_array(&list)), ("panels_version", &config::PANELS_VERSION.to_string())]);
            }
            Hit::Theme(name) => {
                self.view.theme_page = None;
                self.view.studio_notice = None;
                let (table, key) = self.studio_selection();
                self.write(table, key, &toml_string(&name));
            }
            Hit::Studio(action) => self.on_studio(action),
            Hit::ThemeGroup(group) => {
                self.view.theme_group = group;
                self.view.theme_page = Some(0);
                self.view.scroll = 0.0;
            }
            Hit::ThemePage(first) => self.view.theme_page = Some(first),
            Hit::Language(code) => self.write("general", "language", &toml_string(code)),
            Hit::Unmute(app) => {
                let list: Vec<String> = self.view.cfg.notifications.muted_apps.iter().filter(|a| **a != app).cloned().collect();
                self.write("notifications", "muted_apps", &toml_array(&list));
            }
            Hit::Unskip(app) => {
                let list: Vec<String> = self.view.cfg.clipboard.skip_apps.iter().filter(|a| **a != app).cloned().collect();
                self.write("clipboard", "skip_apps", &toml_array(&list));
            }
            Hit::OpenData => shell_open(&config::data_dir().to_string_lossy()),
            Hit::OpenConfig => shell_open(&config::config_path().to_string_lossy()),
            Hit::Export | Hit::ChooseBackup => {
                if matches!(hit, Hit::Export) { backup::export() } else { backup::choose() }
                unsafe {
                    SetTimer(Some(self.hwnd), TIMER_BACKUP, CHECK_MS, None);
                }
            }
            Hit::Restore => {
                if backup::restore() {
                    crate::update::ask_restart();
                }
            }
            Hit::ForgetBackup => backup::forget(),
            Hit::WhatsNew => {
                self.view.releases = notes::releases();
                self.view.notes = Some(0);
                self.view.scroll = 0.0;
            }
            Hit::Notes(NotesHit::Version(i)) => {
                self.view.notes = Some(i);
                self.view.scroll = 0.0;
            }
            Hit::NotesBack => self.view.close_notes(),
            Hit::Project => shell_open(crate::update::PAGE),
            Hit::Channel => shell_open(crate::update::CHANNEL),
            Hit::Discord => shell_open(crate::update::DISCORD),
            Hit::CheckUpdate => crate::update::check_now(),
            Hit::InstallUpdate => crate::update::ask_install(),
            Hit::Slider(i, track) => {
                unsafe {
                    SetCapture(self.hwnd);
                }
                self.view.drag = Some((i, track, 0.0));
                self.on_drag(x);
                return;
            }
            Hit::Cal(h) => self.on_calendar(h),
            Hit::Apps(h) => self.on_apps(h),
            Hit::Tray(h) => {
                let (shown, hidden) = h.lists(&self.view.cfg.taskbar);
                self.write_all("taskbar", &[("tray_shown", &toml_array(&shown)), ("tray_hidden", &toml_array(&hidden))]);
            }
        }
        self.redraw();
    }

    fn on_apps(&mut self, h: AppsHit) {
        let cfg = &self.view.cfg;
        let add = |w: &mut Self, new: config::AiApp| match apps::apps_after_adding(&w.view.cfg, new) {
            Some(list) => {
                w.write("ai", "apps", &crate::ai::apps_toml(&list));
                w.view.apps_said = None;
            }
            None => w.view.apps_said = Some(k!("It is in the AI tab already.")),
        };
        match h {
            AppsHit::Show(id, show) => {
                if let Some(list) = apps::hidden_after(cfg, id, show) {
                    self.write("ai", "hidden", &toml_array(&list));
                }
            }
            AppsHit::Remove(i) => {
                let list: Vec<config::AiApp> = cfg.ai.apps.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, a)| a.clone()).collect();
                self.write("ai", "apps", &crate::ai::apps_toml(&list));
            }
            AppsHit::Add(new) => add(self, new),
            AppsHit::Paste => {
                // Only on a press: the clipboard is read once and not kept.
                let text = crate::clipboard::watch::read_text(self.hwnd).unwrap_or_default();
                match crate::ai::from_paste(&text) {
                    Some(new) => add(self, new),
                    None => self.view.apps_said = Some(k!("The clipboard has no link or program path.")),
                }
            }
            AppsHit::Player(id) => self.write("music", "player", &toml_string(&id)),
        }
    }

    fn on_calendar(&mut self, h: CalHit) {
        match h {
            CalHit::Provider(i) => self.view.provider = i,
            CalHit::Open(i) => shell_open(PROVIDERS[i.min(PROVIDERS.len() - 1)].page),
            CalHit::Paste => {
                // Only on a press: the clipboard is read once and not kept.
                let text = crate::clipboard::watch::read_text(self.hwnd).unwrap_or_default();
                feeds::add(&text);
                unsafe {
                    SetTimer(Some(self.hwnd), TIMER_CHECK, CHECK_MS, None);
                }
            }
            CalHit::Remove(i) => feeds::remove(i),
        }
    }

    fn on_drag(&mut self, x: f32) {
        let Some((i, track, _)) = self.view.drag else { return };
        let Some((_, _, min, max, step)) = self.view.slider_of(i) else { return };
        let v = slider_value((x - track.x) / track.w, min, max, step);
        self.view.drag = Some((i, track, v));
        self.redraw();
    }

    fn on_drag_end(&mut self) {
        // Taken before letting go, which runs WM_CAPTURECHANGED at once.
        let drag = self.view.drag.take();
        unsafe {
            let _ = ReleaseCapture();
        }
        // A finger leaves nothing under it to light up.
        self.view.ptr = if touch::from_finger() { Pointer::default() } else { Pointer { down: false, ..self.view.ptr } };
        let Some((i, _, v)) = drag else { return };
        if let Some((t, k, _, _, step)) = self.view.slider_of(i) {
            if t != "island" || !self.studio_slide(k, v) {
                self.write(t, k, &slider_toml(v, step));
            }
        }
        self.redraw();
    }

    /// Sets one key in config.toml (the island reloads it by itself).
    /// Looks at the icons by the clock again, on the page that lists them;
    /// whether the list has changed.
    fn look_at_tray(&mut self) -> bool {
        let v = &mut self.view;
        if !v.pages[v.page].rows.iter().any(|r| matches!(r.control, Control::TrayIcons)) {
            return false;
        }
        let hwnd = self.hwnd.0 as isize;
        let named = move || unsafe {
            let _ = PostMessageW(Some(HWND(hwnd as *mut _)), WM_TRAY_NOW, WPARAM(0), LPARAM(0));
        };
        tray::look(&mut v.tray, &self.dev, self.scale, !self.light, named)
    }

    fn write(&mut self, table: &str, key: &str, value: &str) {
        self.write_all(table, &[(key, value)]);
    }

    /// The title bar, in the current language.
    fn retitle(&self) {
        unsafe {
            let _ = SetWindowTextW(self.hwnd, &HSTRING::from(tr("PixelPerch Settings")));
        }
    }

    fn write_all(&mut self, table: &str, keys: &[(&str, &str)]) {
        match super::edit::save_keys(table, keys) {
            Ok(c) => {
                // The words change at once; the island follows when it reads the file.
                if crate::i18n::apply(&c.general.language) {
                    self.retitle();
                }
                self.view.cfg = c;
                self.view.unsaved = None;
            }
            Err(e) => {
                log::debug(&format!("settings: {e}"));
                self.view.unsaved = Some(why_unsaved(&e));
            }
        }
    }
}

impl View {
    /// The whole window; `backdrop` when Windows paints no glass behind it.
    fn draw(&self, p: &mut Painter, backdrop: bool, hits: &mut Vec<(RectF, Hit)>) {
        let (w, h) = self.size;
        if crate::i18n::rtl() {
            p.mirror(w);
        }
        if backdrop {
            p.round_rect(RectF { x: 0.0, y: 0.0, w, h }, 0.0, if widgets::is_light() { SOLID_LIGHT } else { SOLID });
        }
        self.draw_sidebar(p, hits);
        let area = RectF { x: SIDEBAR_W, y: 0.0, w: w - SIDEBAR_W, h };
        match self.notes {
            Some(shown) => self.draw_notes(p, area, shown, hits),
            None => self.draw_page(p, area, hits),
        }
    }

    /// What's new: its title and Back, then the versions and one's notes.
    fn draw_notes(&self, p: &mut Painter, area: RectF, shown: usize, hits: &mut Vec<(RectF, Hit)>) {
        let (x, w) = (area.x + PAD, self.content_w());
        let title = TextStyle { size: 28.0, weight: 600, color: ink(), ..TextStyle::default() };
        p.text(tr("What's new"), RectF { x, y: TITLE_Y, w, h: 38.0 }, &title);
        let sub = TextStyle { size: 13.0, color: faint(0xA8), ..TextStyle::default() };
        p.text(tr("Everything that changed in each version"), RectF { x, y: SUBTITLE_Y, w, h: 20.0 }, &sub);
        let back = tr("Back");
        let b = widgets::button(p, &self.ptr, x + w - widgets::button_w(p, back), TITLE_Y + 4.0, back);
        hits.push((b, Hit::NotesBack));
        let view = RectF { x: area.x, y: TOP, w: area.w, h: area.h - TOP };
        if self.scroll > 0.0 {
            widgets::hairline(p, area.x, TOP - 1.0, area.w);
        }
        p.push_clip(view);
        let mut got = Vec::new();
        let used = notes_view::draw(p, &self.ptr, x, TOP - self.scroll, w, &self.releases, shown, &mut got);
        p.pop_clip();
        self.notes_h.set(used);
        let shows = |r: RectF| r.y + r.h > view.y && r.y < view.y + view.h;
        hits.extend(got.into_iter().filter(|(r, _)| shows(*r)).map(|(r, h)| (r, Hit::Notes(h))));
    }

    /// Back from What's new to the page it was opened from.
    fn close_notes(&mut self) {
        self.notes = None;
        self.releases = Vec::new();
        self.notes_h.set(0.0);
        self.scroll = 0.0;
    }

    fn draw_sidebar(&self, p: &mut Painter, hits: &mut Vec<(RectF, Hit)>) {
        draw_brand(p);
        for (i, page) in self.pages.iter().enumerate() {
            let r = RectF { x: NAV_X, y: NAV_TOP + i as f32 * NAV_STEP, w: SIDEBAR_W - 2.0 * NAV_X, h: NAV_H };
            nav_item(p, r, self.ptr.look(r), i == self.page, page);
            hits.push((r, Hit::Nav(i)));
        }
    }

    fn row_height(&self, r: &Row) -> f32 {
        match r.control {
            Control::TrayIcons => tray::height(&self.tray, self.content_w()),
            Control::Themes => theme_height(self.content_w(), self.size.1, self.gallery().len()),
            _ => row_height(r, self.content_w(), &self.cfg),
        }
    }

    /// How wide the page's cards are.
    fn content_w(&self) -> f32 {
        (self.size.0 - SIDEBAR_W - 2.0 * PAD).min(CONTENT_MAX_W)
    }

    /// The preview's height and the gap under it, on the page that has one
    /// (the one with the themes).
    fn preview_room(page: &Page) -> f32 {
        if page.rows.iter().any(|r| matches!(r.control, Control::Themes)) { PREVIEW_H + CARD_GAP } else { 0.0 }
    }

    /// How tall each row of the page is.
    fn row_heights(&self) -> Vec<f32> {
        self.pages[self.page].rows.iter().map(|r| self.row_height(r)).collect()
    }

    /// Keeps the page's scroll within its content.
    fn clamp_scroll(&mut self) {
        let view_h = self.size.1 - TOP;
        if self.notes.is_some() {
            self.scroll = self.scroll.clamp(0.0, (self.notes_h.get() - view_h + BOTTOM_ROOM).max(0.0));
            return;
        }
        let page = &self.pages[self.page];
        let (_, rows) = stack(&self.row_heights(), &cards(&page.rows));
        let total = Self::preview_room(page) + rows;
        self.scroll = self.scroll.clamp(0.0, (total - view_h + BOTTOM_ROOM).max(0.0));
    }

    fn draw_page(&self, p: &mut Painter, area: RectF, hits: &mut Vec<(RectF, Hit)>) {
        let page = &self.pages[self.page];
        let (x, w) = (area.x + PAD, self.content_w());
        draw_head(p, page, self.unsaved.as_deref(), x, w);
        let view = RectF { x: area.x, y: TOP, w: area.w, h: area.h - TOP };
        if self.scroll > 0.0 {
            // A fine line where the cards slide under the title.
            widgets::hairline(p, area.x, TOP - 1.0, area.w);
        }
        p.push_clip(view);
        let mut y = TOP - self.scroll;
        if Self::preview_room(page) > 0.0 {
            self.draw_preview(p, RectF { x, y, w, h: PREVIEW_H });
            y += Self::preview_room(page);
        }
        let heights = self.row_heights();
        let groups = cards(&page.rows);
        let (ys, _) = stack(&heights, &groups);
        let shows = |r: RectF| r.y + r.h > view.y && r.y < view.y + view.h;
        for g in groups {
            let last = g.end - 1;
            for i in g.clone() {
                let r = RectF { x, y: y + ys[i], w, h: heights[i] };
                if !shows(r) {
                    continue;
                }
                // Each setting on a card of its own, a little apart.
                let c = row_card(r, i == g.start, i == last);
                widgets::card(p, c);
                if page.rows[i].control.flips() {
                    widgets::card_lit(p, c, self.ptr.look(r));
                }
                self.draw_row(p, r, i, &page.rows[i], hits);
            }
        }
        p.pop_clip();
        hits.retain(|(r, h)| matches!(h, Hit::Nav(_)) || shows(*r));
    }

    /// The island as it will look: closed and open, in the current theme.
    fn draw_preview(&self, p: &mut Painter, r: RectF) {
        let grid = RectF { y: r.y + PREVIEW_H + CARD_GAP, ..r };
        let names = self.gallery();
        let page = self.gallery_page(&names);
        let hovered = names[page.range].iter().copied().enumerate()
            .find(|(i, _)| self.ptr.look(swatch(grid, *i)) != Look::Idle);
        let name = hovered.map(|(_, key)| key).unwrap_or(&self.cfg.theme);
        let t = self.cfg.themes.get(name).unwrap_or_else(|| self.cfg.active_theme());
        let isl = &self.cfg.island;
        widgets::card(p, r);
        p.round_rect(r, R_CARD, translucent(t.accent, 22));
        p.sheen(r, R_CARD, t.accent, 49);

        let cw = isl.collapsed_w.min(r.w * 0.44 - 20.0);
        let ch = isl.collapsed_h.min(r.h - 46.0);
        let cx = r.x + r.w * 0.243;
        let cy = r.y + r.h * 0.41;
        let closed = RectF { x: cx - cw / 2.0, y: cy - ch / 2.0, w: cw, h: ch };
        let k = ((r.h - 24.0) / isl.expanded_h).min((r.w * 0.49 - 16.0) / isl.expanded_w);
        let open = RectF {
            w: isl.expanded_w * k, h: isl.expanded_h * k,
            x: r.x + r.w * 0.735 - isl.expanded_w * k / 2.0, y: r.y + (r.h - isl.expanded_h * k) / 2.0,
        };
        for (item, radius) in [(closed, isl.radius_collapsed.min(ch / 2.0)), (open, isl.radius_expanded * k)] {
            p.round_rect(RectF { y: item.y + 3.0, ..item }, radius, Rgba(12, 19, 44, 21));
            theme_fill(p, item, radius, t, t.tint.3.max(0xDA));
            p.round_rect_stroke(item, radius, 1.0, translucent(t.text, 21));
        }
        wave(p, cx - 16.0, cy, 1.0, t.accent);
        if cw > 105.0 {
            p.circle(closed.x + closed.w - 17.0, cy, 3.2, t.accent);
            p.icon('\u{E8D6}', RectF { x: closed.x + 10.0, w: 16.0, ..closed }, 12.0, t.text);
        }
        let st = TextStyle { size: 12.5, weight: 600, align: Align::Center, color: ink(), ..TextStyle::default() };
        p.text(&theme_name(name), RectF { x: cx - r.w * 0.22, y: closed.y + ch + 7.0, w: r.w * 0.44, h: 20.0 }, &st);
        if open.h > 49.0 {
            p.text(&format!("{}   ·   {}   ·   {}", tr("Music"), tr("AI"), tr("Clipboard")),
                RectF { y: open.y + 5.0, h: 17.0, ..open }, &TextStyle { color: t.subtext, size: 10.5, weight: 500, ..st });
        }
        if open.h > 66.0 {
            for (i, glyph) in ['\u{E892}', '\u{E768}', '\u{E893}'].into_iter().enumerate() {
                let x = open.x + open.w / 2.0 + (i as f32 - 1.0) * 33.0;
                let y = open.y + open.h / 2.0;
                if i == 1 { p.circle(x, y, 13.0, translucent(t.accent, 48)); }
                p.icon(glyph, RectF { x: x - 10.0, y: y - 10.0, w: 20.0, h: 20.0 }, 12.0, t.accent);
            }
        }
        let bar = RectF { x: open.x + 16.0, y: open.y + open.h - 16.0, w: open.w - 32.0, h: 3.5 };
        p.round_rect(bar, 2.0, translucent(t.text, 38));
        p.round_rect(RectF { w: bar.w * 0.56, ..bar }, 2.0, t.accent);
    }

    /// The hit list is already clipped to the current page and scroll position.
    fn shows_temperatures(&self, hits: &[(RectF, Hit)]) -> bool {
        hits.iter().any(|(_, hit)| match hit {
            Hit::Toggle("general", "temperature_alerts", _) => true,
            Hit::Slider(i, _) => self.pages[self.page].rows.get(*i).is_some_and(|row| row.sensor.is_some()),
            _ => false,
        })
    }

    /// Keep room for a live reading even at minimum window width.
    fn slider_width(&self, row: &Row) -> f32 {
        if matches!(row.control, Control::Slider { table: "general", .. }) {
            (self.content_w() - 340.).clamp(140., SLIDER_W)
        } else {
            SLIDER_W
        }
    }

    /// How wide a row's control is, so its words stop short of it.
    fn control_w(&self, p: &Painter, row: &Row) -> f32 {
        match &row.control {
            Control::Themes => widgets::segments_width(p, &gallery_filters()),
            Control::ThemeSchedule => 62.,
            Control::Toggle { .. } | Control::Panel(_) => {
                let st = TextStyle { size: 14.0, ..TextStyle::default() };
                let words = p.text_width(tr("On"), &st).max(p.text_width(tr("Off"), &st)).ceil();
                widgets::SWITCH_W + widgets::SWITCH_WORDS_GAP + words
            }
            Control::Choice { options, .. } => widgets::segments_width(p, &labels(options)),
            Control::Slider { .. } => self.slider_width(row) + VALUE_W,
            _ => 0.0,
        }
    }

    /// How far on the switch for `table`.`key` is drawn, from 0 to 1: `on`,
    /// unless it was just flipped there and is still sliding.
    fn slid(&self, table: &str, key: &str, on: bool) -> f32 {
        let settled = if on { 1.0 } else { 0.0 };
        match self.flip {
            Some((t, k, to, at)) if t == table && k == key && to == on => {
                let s = widgets::slide(at.elapsed().as_millis() as u64);
                if on { s } else { 1.0 - s }
            }
            _ => settled,
        }
    }

    fn draw_row(&self, p: &mut Painter, r: RectF, i: usize, row: &Row, hits: &mut Vec<(RectF, Hit)>) {
        // A switch's whole card is pressed to flip it, so the whole card lights up.
        let look = if row.control.flips() { self.ptr.look(r) } else { Look::Idle };
        self.draw_label(p, r, row);
        let cy = r.y + r.h / 2.0;
        let right = r.x + r.w - INSET;
        match &row.control {
            Control::Toggle { table, key, get } => {
                let on = get(&self.cfg);
                widgets::switch_at(p, right, cy, self.slid(table, key, on), look);
                widgets::switch_words(p, right, cy, tr(if on { "On" } else { "Off" }));
                hits.push((r, Hit::Toggle(table, key, !on)));
            }
            Control::Panel(name) => {
                let on = self.cfg.panels.iter().any(|p| p == name);
                widgets::switch_at(p, right, cy, self.slid("panels", name, on), look);
                widgets::switch_words(p, right, cy, tr(if on { "On" } else { "Off" }));
                hits.push((r, Hit::Panel(name, !on)));
            }
            Control::Choice { table, key, options, get } => {
                let names = labels(options);
                let cur = get(&self.cfg);
                let chosen = options.iter().position(|(v, _)| *v == cur);
                let x = right - widgets::segments_width(p, &names);
                let segs = widgets::segments(p, &self.ptr, x, cy, &names, chosen);
                hits.extend(segs.into_iter().zip(options.iter()).map(|(s, (v, _))| (s, Hit::Choice(table, key, v))));
            }
            Control::Slider { .. } => self.draw_slider(p, right, cy, i, row, hits),
            Control::Themes => self.draw_themes(p, r, hits),
            Control::ThemeStudio => self.draw_studio(p, r, hits),
            Control::ThemeSchedule => self.draw_schedule(p, r, hits),
            Control::Muted => {
                let hint = tr("None. Use the bell-off button on a notification to mute its app.");
                self.draw_chips(p, r, &self.cfg.notifications.muted_apps, hint, Hit::Unmute, hits);
            }
            Control::Skipped => {
                let hint = tr("None. Use the button on a clipboard item to skip its app.");
                self.draw_chips(p, r, &self.cfg.clipboard.skip_apps, hint, Hit::Unskip, hits);
            }
            Control::DataFolder => draw_data(p, &self.ptr, r, hits),
            Control::Backup => draw_backup(p, &self.ptr, r, &backup::state(), hits),
            Control::Updates => draw_updates(p, &self.ptr, r, &crate::update::status(), hits),
            Control::Language => self.draw_languages(p, r, hits),
            Control::Calendars => {
                let mut cal = Vec::new();
                calendars::draw(p, &self.ptr, r, self.provider, &mut cal);
                hits.extend(cal.into_iter().map(|(r, h)| (r, Hit::Cal(h))));
            }
            Control::TrayIcons => {
                let mut got = Vec::new();
                tray::draw(p, &self.ptr, r, &self.tray, &self.cfg.taskbar, &mut got);
                hits.extend(got.into_iter().map(|(r, h)| (r, Hit::Tray(h))));
            }
            Control::AiAssistants | Control::AiAdd | Control::Player => {
                let mut got = Vec::new();
                match row.control {
                    Control::AiAssistants => apps::draw_assistants(p, &self.ptr, r, &self.cfg, &mut got),
                    Control::AiAdd => apps::draw_add(p, &self.ptr, r, &self.cfg, self.apps_said.map(tr), &mut got),
                    _ => apps::draw_player(p, &self.ptr, r, &self.cfg, &mut got),
                }
                hits.extend(got.into_iter().map(|(r, h)| (r, Hit::Apps(h))));
            }
        }
    }

    /// The row's name, and what it does under it; a block's sit at its top.
    fn draw_label(&self, p: &mut Painter, r: RectF, row: &Row) {
        let room = self.control_w(p, row);
        let w = r.w - 2.0 * INSET - if room > 0.0 { room + 16.0 } else { 0.0 };
        let has_desc = !row.desc.is_empty();
        let top = if row.control.is_block() || has_desc { r.y + 12.0 } else { r.y + (r.h - 20.0) / 2.0 };
        let label = TextStyle { size: 14.0, color: ink(), ..TextStyle::default() };
        // Cache only. Drawing and scrolling must never open hardware or start a worker.
        let status = row.sensor.map(|index| crate::thermal::sensor_status(usize::from(index)));
        let title = status.as_deref().unwrap_or_else(|| tr(row.label));
        p.text(title, RectF { x: r.x + INSET, y: top, w, h: 20.0 }, &label);
        if has_desc {
            let d = TextStyle { size: 12.0, color: faint(0xA8), ..TextStyle::default() };
            p.text(tr(row.desc), RectF { x: r.x + INSET, y: top + 21.0, w, h: 18.0 }, &d);
        }
    }

    fn draw_slider(&self, p: &mut Painter, right: f32, cy: f32, i: usize, row: &Row, hits: &mut Vec<(RectF, Hit)>) {
        let Control::Slider { min, max, step, unit, get, .. } = &row.control else { return };
        let dragged = matches!(self.drag, Some((di, _, _)) if di == i);
        let v = match self.drag {
            Some((di, _, dv)) if di == i => dv,
            _ => get(&self.cfg),
        };
        let width = self.slider_width(row);
        let track = RectF { x: right - width, y: cy - 10.0, w: width, h: 20.0 };
        let hit = RectF { x: track.x - 10.0, y: cy - 14.0, w: track.w + 20.0, h: 28.0 };
        let look = if dragged { Look::Pressed } else { self.ptr.look(hit) };
        widgets::slider(p, track, (v - min) / (max - min), look);
        let st = TextStyle { size: 12.0, color: faint(0xC8), align: Align::Right, mono: true, ..TextStyle::default() };
        p.text(&format!("{}{unit}", slider_toml(v, *step)), RectF { x: track.x - VALUE_W, y: cy - 9.0, w: VALUE_W - 16.0, h: 18.0 }, &st);
        hits.push((hit, Hit::Slider(i, track)));
    }

    fn gallery(&self) -> Vec<&str> {
        let (earlier, latest) = config::GALLERY.split_at(config::NEW_THEMES_START);
        let featured = ["liquid", "aurora", "black", config::WALLPAPER_THEME];
        let names = self.cfg.theme_names();
        let mut ordered: Vec<_> = featured.into_iter().chain(latest.iter().copied())
            .chain(earlier.iter().copied().filter(|key| !featured.contains(key)))
            .chain(names.into_iter().filter(|key| !config::GALLERY.contains(key) && !featured.contains(key)))
            .filter(|key| self.theme_group != ThemeGroup::New || featured.contains(key) || latest.contains(key))
            .filter(|key| self.cfg.themes.get(*key).is_some_and(|t| match self.theme_group {
                ThemeGroup::All | ThemeGroup::New => true,
                ThemeGroup::Light => is_light_theme(t),
                ThemeGroup::Dark => !is_light_theme(t),
            }))
            .collect();
        if !self.cfg.studio.favorites.is_empty() || !self.cfg.studio.designs.is_empty() {
            ordered.sort_by_key(|key| {
                if self.cfg.studio.favorites.iter().any(|f| f == *key) { 0 }
                else if self.cfg.studio.designs.contains_key(*key) { 1 }
                else { 2 }
            });
        }
        ordered
    }

    fn gallery_page(&self, names: &[&str]) -> GalleryPage {
        let anchor = self.theme_page.unwrap_or_else(|| names.iter().position(|&key| key == self.cfg.theme).unwrap_or(0));
        let per_page = gallery_rows(self.size.1) * themes_in_row(self.content_w());
        let pages = names.len().div_ceil(per_page).max(1);
        let current = (anchor / per_page).min(pages - 1);
        let start = current * per_page;
        GalleryPage { current, per_page, pages, range: start..(start + per_page).min(names.len()) }
    }

    fn draw_themes(&self, p: &mut Painter, r: RectF, hits: &mut Vec<(RectF, Hit)>) {
        let filters = [ThemeGroup::All, ThemeGroup::New, ThemeGroup::Light, ThemeGroup::Dark];
        let labels = gallery_filters();
        let x = r.x + r.w - INSET - widgets::segments_width(p, &labels);
        let selected = filters.iter().position(|g| *g == self.theme_group);
        let buttons = widgets::segments(p, &self.ptr, x, r.y + 29.0, &labels, selected);
        hits.extend(buttons.into_iter().zip(filters).map(|(b, g)| (b, Hit::ThemeGroup(g))));
        let names = self.gallery();
        let page = self.gallery_page(&names);
        if page.pages > 1 {
            self.draw_theme_pages(p, r, &page, names.len(), hits);
        }
        for (i, &name) in names[page.range].iter().enumerate() {
            let t = &self.cfg.themes[name];
            let card = swatch(r, i);
            if card.y + card.h < TOP || card.y > self.size.1 {
                continue;
            }
            let look = self.ptr.look(card);
            let on = name == self.cfg.theme;
            if on || look != Look::Idle {
                let c = if on { p.theme.accent } else { lit(0x50, look) };
                p.round_rect_stroke(card.inset(-3.0), 12.0, if on { 2.0 } else { 1.5 }, c);
            }
            let (x, y) = (card.x + 11.0, card.y + 17.0);
            theme_fill(p, card, 9.0, t, 255);
            p.sheen(card, 9.0, t.accent, if look == Look::Idle { 31 } else { 53 });
            p.round_rect_stroke(card, 9.0, 1.0, translucent(t.text, 23));
            p.round_rect(RectF { x, y: y - 6.5, w: 37.0, h: 13.0 }, 6.5, translucent(t.text, 26));
            p.circle(x + 7.0, y, 2.7, t.accent);
            wave(p, x + 15.0, y, 0.51, t.text);
            if on {
                p.circle(card.x + card.w - 41.0, y, 8.0, t.accent);
                p.icon('\u{E73E}', RectF { x: card.x + card.w - 49.0, y: y - 8.0, w: 16.0, h: 16.0 },
                    9.0, if is_light_theme(t) { WHITE } else { translucent(t.tint, 255) });
            } else {
                p.circle(card.x + card.w - 41.0, y, 4.6, t.accent);
            }
            let label = theme_name(name);
            let room = card.w - 17.0;
            let mut st = TextStyle { size: 12.0, weight: 600, color: t.text, ..TextStyle::default() };
            if label.chars().count() > 10 && p.text_width(&label, &st) > room {
                st.size = 10.0;
            }
            p.text(&label, RectF { x, y: card.y + 31.0, w: room, h: 21.0 }, &st);
            if look == Look::Pressed {
                p.round_rect(card, 9.0, translucent(t.text, 29));
            }
            hits.push((card, Hit::Theme(name.to_string())));
            let star = RectF { x: card.x + card.w - 29., y: y - 13., w: 26., h: 26. };
            let pinned = self.cfg.studio.favorites.iter().any(|f| f == name);
            let star_look = self.ptr.look(star);
            if star_look != Look::Idle {
                p.round_rect(star, 9., translucent(t.text, 32));
            }
            p.icon(if pinned { '\u{E735}' } else { '\u{E734}' }, star, 14.,
                if pinned { t.accent } else { translucent(t.text, if star_look == Look::Idle { 166 } else { 255 }) });
            hits.push((star, Hit::Studio(studio::Action::Favorite(name.to_owned()))));
        }
    }

    fn draw_theme_pages(&self, p: &mut Painter, r: RectF, page: &GalleryPage, count: usize, hits: &mut Vec<(RectF, Hit)>) {
        let y = r.y + r.h - 25.0;
        let label = format!("{}–{} / {count}", page.range.start + 1, page.range.end);
        let st = TextStyle { size: 12.0, weight: 600, color: faint(0xB8), ..TextStyle::default() };
        p.text(&label, RectF { x: r.x + INSET, y: y - 12.0, w: 130.0, h: 24.0 }, &st);

        // Keep the arrows in place even when the user adds many custom themes.
        let shown = page.pages.min(5);
        let first = page.current.saturating_sub(2).min(page.pages - shown);
        let numbers: Vec<_> = (first..first + shown).map(|n| (n + 1).to_string()).collect();
        let labels: Vec<_> = numbers.iter().map(String::as_str).collect();
        let right = r.x + r.w - INSET - 30.0;
        let x = right - 6.0 - widgets::segments_width(p, &labels);
        let buttons = widgets::segments(p, &self.ptr, x, y, &labels, Some(page.current - first));
        for (i, b) in buttons.into_iter().enumerate() {
            hits.push((b, Hit::ThemePage((first + i) * page.per_page)));
        }
        let prev = (page.current + page.pages - 1) % page.pages;
        let next = (page.current + 1) % page.pages;
        for (x, glyph, index) in [(x - 36.0, '\u{E76B}', prev), (right, '\u{E76C}', next)] {
            let b = RectF { x, y: y - 15.0, w: 30.0, h: 30.0 };
            p.round_rect(b, R_CONTROL, lit(0x08, self.ptr.look(b)));
            p.icon(glyph, b, 11.0, ink());
            hits.push((b, Hit::ThemePage(index * page.per_page)));
        }
    }

    /// Every language as a chip; "Same as Windows" says which one that is.
    fn draw_languages(&self, p: &mut Painter, r: RectF, hits: &mut Vec<(RectF, Hit)>) {
        let in_row = languages_in_row(r.w);
        // The chips share the card's width.
        let w = (r.w - 2.0 * INSET - (in_row - 1) as f32 * LANG_GAP) / in_row as f32;
        let chosen = chosen_language(&self.cfg.general.language);
        for (i, (code, name)) in languages().into_iter().enumerate() {
            let x = r.x + INSET + (i % in_row) as f32 * (w + LANG_GAP);
            let chip = RectF { x, y: r.y + LANG_TOP + (i / in_row) as f32 * LANG_STEP, w, h: LANG_H };
            let system = code == crate::i18n::SYSTEM;
            let sub = system.then(|| crate::i18n::windows_lang().native_name());
            widgets::chip(p, &self.ptr, chip, if system { tr(name) } else { name }, sub, code == chosen);
            hits.push((chip, Hit::Language(code)));
        }
    }

    /// A list of apps as chips, each with × to take it off; `hint` when empty.
    fn draw_chips(&self, p: &mut Painter, r: RectF, list: &[String], hint: &str, off: fn(String) -> Hit, hits: &mut Vec<(RectF, Hit)>) {
        let y = r.y + 58.0;
        if list.is_empty() {
            let st = TextStyle { size: 12.0, color: faint(0x80), ..TextStyle::default() };
            p.text(hint, RectF { x: r.x + INSET, y, w: r.w - 2.0 * INSET, h: 20.0 }, &st);
            return;
        }
        let st = TextStyle { size: 12.0, color: ink(), ..TextStyle::default() };
        let mut x = r.x + INSET;
        for app in list {
            let w = p.text_width(app, &st).ceil() + 40.0;
            let chip = RectF { x, y, w, h: 28.0 };
            p.round_rect(chip, R_CONTROL, faint(0x14));
            p.round_rect_stroke(chip, R_CONTROL, 1.0, faint(0x14));
            p.text(app, RectF { x: chip.x + 12.0, w: chip.w - 34.0, ..chip }, &st);
            let x_btn = RectF { x: chip.x + chip.w - 26.0, w: 24.0, ..chip };
            widgets::cross(p, &self.ptr, x_btn, 9.0);
            hits.push((x_btn, off(app.clone())));
            x += w + 8.0;
        }
    }

    fn slider_of(&self, i: usize) -> Option<(&'static str, &'static str, f32, f32, f32)> {
        match self.pages[self.page].rows.get(i)?.control {
            Control::Slider { table, key, min, max, step, .. } => Some((table, key, min, max, step)),
            _ => None,
        }
    }
}

/// Each page lights up on hover. The chosen page has a short accent bar.
fn nav_item(p: &mut Painter, r: RectF, look: Look, on: bool, page: &Page) {
    let fill = match (on, look) {
        (true, Look::Pressed) | (false, Look::Hover) => 0x0A,
        (true, _) => 0x0F,
        (false, Look::Pressed) => 0x06,
        (false, Look::Idle) => 0x00,
    };
    if fill > 0 {
        p.round_rect(r, R_CONTROL, faint(fill));
    }
    if on {
        let bar = RectF { x: r.x, y: r.y + (r.h - NAV_BAR_H) / 2.0, w: NAV_BAR_W, h: NAV_BAR_H };
        p.round_rect(bar, NAV_BAR_W / 2.0, p.theme.accent);
    }
    p.icon(page.glyph, RectF { x: r.x + 14.0, w: NAV_ICON, ..r }, NAV_ICON, page.colour);
    let st = TextStyle { size: 14.0, color: ink(), ..TextStyle::default() };
    p.text(tr(page.title), RectF { x: r.x + 44.0, w: r.w - 50.0, ..r }, &st);
}

/// The app's name over "Settings", beside its little notch.
fn draw_brand(p: &mut Painter) {
    let accent = p.theme.accent;
    p.round_rect(RectF { x: 20.0, y: 32.0, w: 26.0, h: 10.0 }, 5.0, Rgba(0, 0, 0, 0xFF));
    p.circle(41.0, 37.0, 2.0, accent);
    let title = TextStyle { size: 14.0, weight: 600, color: ink(), ..TextStyle::default() };
    p.text("PixelPerch", RectF { x: 56.0, y: 22.0, w: 160.0, h: 20.0 }, &title);
    let sub = TextStyle { size: 12.0, color: faint(0xA8), ..TextStyle::default() };
    p.text(tr("Settings"), RectF { x: 56.0, y: 41.0, w: 160.0, h: 16.0 }, &sub);
}

/// The page's title, large as Windows' Settings has it, with its one line under it.
/// What the window says when a change couldn't be saved.
fn why_unsaved(e: &SaveError) -> String {
    match e {
        SaveError::Disk(_) => trf("Not saved. PixelPerch can't write to its folder: {}", &[&config::data_dir().display()]),
        SaveError::Refused(_) => tr("Not saved. There is a mistake in config.toml.").into(),
    }
}

/// The page's title and what it is about, or `trouble` in its place.
fn draw_head(p: &mut Painter, page: &Page, trouble: Option<&str>, x: f32, w: f32) {
    let title = TextStyle { size: 28.0, weight: 600, color: ink(), ..TextStyle::default() };
    p.text(tr(page.title), RectF { x, y: TITLE_Y, w, h: 38.0 }, &title);
    let sub = TextStyle { size: 13.0, color: match trouble {
        Some(_) if widgets::is_light() => TROUBLE_LIGHT,
        Some(_) => TROUBLE,
        None => faint(0xA8),
    }, ..TextStyle::default() };
    p.text(trouble.unwrap_or(tr(page.subtitle)), RectF { x, y: SUBTITLE_Y, w, h: 20.0 }, &sub);
}

/// Between two settings' cards in a group.
const ROW_GAP: f32 = 4.0;

/// A row's card: its rect, a little in from the next row on each side it has one.
fn row_card(r: RectF, first: bool, last: bool) -> RectF {
    let top = if first { 0.0 } else { ROW_GAP / 2.0 };
    let bottom = if last { 0.0 } else { ROW_GAP / 2.0 };
    RectF { y: r.y + top, h: r.h - top - bottom, ..r }
}

/// A row: without a description, and with one.
const ROW_H: f32 = 50.0;
const ROW_DESC_H: f32 = 64.0;

/// A slider's track, and the room for its value to its left.
const SLIDER_W: f32 = 220.0;
const VALUE_W: f32 = 80.0;

/// Theme cards.
const SWATCH_W: f32 = 102.0;
const SWATCH_GAP: f32 = 12.0;
const SWATCH_STEP: f32 = 72.0;
const GALLERY_HEADER: f32 = 66.0;
const GALLERY_PAGER: f32 = 34.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum ThemeGroup { All, New, Light, Dark }

struct GalleryPage {
    current: usize,
    per_page: usize,
    pages: usize,
    range: Range<usize>,
}

fn gallery_filters() -> [&'static str; 4] {
    [tr("All"), tr("New"), tr("Light"), tr("Dark")]
}

/// Keep the page controls in view below the preview even at minimum height.
fn gallery_rows(h: f32) -> usize {
    let room = h - TOP - PREVIEW_H - CARD_GAP - GALLERY_HEADER - GALLERY_PAGER;
    (room / SWATCH_STEP).clamp(2.0, 3.0) as usize
}

fn theme_height(w: f32, h: f32, count: usize) -> f32 {
    let rows = count.div_ceil(themes_in_row(w));
    let limit = gallery_rows(h);
    GALLERY_HEADER + rows.min(limit) as f32 * SWATCH_STEP + if rows > limit { GALLERY_PAGER } else { 0.0 }
}

fn swatch(r: RectF, i: usize) -> RectF {
    let cols = themes_in_row(r.w);
    let step = (r.w - 2.0 * INSET + SWATCH_GAP) / cols as f32;
    RectF {
        x: r.x + INSET + (i % cols) as f32 * step,
        y: r.y + 60.0 + (i / cols) as f32 * SWATCH_STEP,
        w: step - SWATCH_GAP, h: SWATCH_STEP - SWATCH_GAP,
    }
}

fn translucent(c: Rgba, alpha: u8) -> Rgba { Rgba(c.0, c.1, c.2, alpha) }

fn theme_fill(p: &mut Painter, r: RectF, radius: f32, t: &Theme, alpha: u8) {
    let start = translucent(t.tint, alpha);
    let left = (r.x, r.y);
    let right = (r.x + r.w, r.y);
    match (t.tint_mid, t.tint_end) {
        (Some(mid), Some(end)) => {
            // The first wash holds the middle colour through the right half.
            // Fade the third colour in over it without a seam at the centre.
            let centre = (r.x + r.w * 0.5, r.y);
            p.wash(r, radius, start, translucent(mid, alpha), left, centre);
            p.wash(r, radius, translucent(end, 0), translucent(end, alpha), centre, right);
        }
        (_, Some(end)) => p.wash(r, radius, start, translucent(end, alpha), left, right),
        _ => p.round_rect(r, radius, start),
    }
}

fn wave(p: &mut Painter, x: f32, y: f32, scale: f32, c: Rgba) {
    for (i, h) in [6.0, 11.0, 17.0, 8.0, 13.0, 9.0, 5.0].into_iter().enumerate() {
        let x = x + i as f32 * 5.0 * scale;
        let h = h * scale;
        p.round_rect(RectF { x, y: y - h / 2.0, w: 2.8 * scale, h }, 1.4 * scale, c);
    }
}

/// Language chips: from the row's top to the first, their least width and
/// their height, and the step from one line of them to the next.
const LANG_TOP: f32 = 60.0;
const LANG_W: f32 = 130.0;
const LANG_H: f32 = 42.0;
const LANG_GAP: f32 = 10.0;
const LANG_STEP: f32 = LANG_H + LANG_GAP;

fn languages_in_row(w: f32) -> usize {
    ((w - 2.0 * INSET + LANG_GAP) / (LANG_W + LANG_GAP)).max(1.0) as usize
}

/// The language row's height in a card this wide.
fn language_height(w: f32) -> f32 {
    LANG_TOP + languages().len().div_ceil(languages_in_row(w)) as f32 * LANG_STEP - LANG_GAP + 20.0
}

/// How many fit side by side in a row this wide.
fn themes_in_row(w: f32) -> usize {
    ((w - 2.0 * INSET + SWATCH_GAP) / (SWATCH_W + SWATCH_GAP)).max(1.0) as usize
}

fn row_height(r: &Row, w: f32, cfg: &Config) -> f32 {
    match r.control {
        Control::Themes => theme_height(w, START_H, cfg.themes.len()),
        Control::ThemeStudio => 226.,
        Control::ThemeSchedule => 178.,
        Control::AiAssistants => apps::assistants_height(cfg, w),
        Control::AiAdd => apps::add_height(cfg, w),
        Control::Player => apps::player_height(cfg, w),
        Control::Muted | Control::Skipped => 100.0,
        Control::DataFolder => 150.0,
        Control::Backup => if backup_words(&backup::state()).is_some() { 134.0 } else { 108.0 },
        Control::Updates => {
            let rows = button_rows(&update_buttons(&crate::update::status()).map(|(label, _)| label), w - 2.0 * INSET).last().map_or(0, |last| *last);
            112.0 + rows as f32 * BUTTON_ROW
        }
        Control::Calendars => calendars::height(feeds::feeds().len()),
        Control::Language => language_height(w),
        _ if r.desc.is_empty() => ROW_H,
        _ => ROW_DESC_H,
    }
}

/// The words of a choice's options, in the current language.
fn labels(options: &[(&'static str, &'static str)]) -> Vec<&'static str> {
    options.iter().map(|(_, l)| tr(l)).collect()
}

/// With Windows' transparency off there is no acrylic: paint a deep
/// background with soft colour glows so the frosted cards still read as glass.
pub fn aurora(p: &mut Painter, w: f32, h: f32) {
    p.round_rect(RectF { x: 0.0, y: 0.0, w, h }, 0.0, Rgba(0x0E, 0x0E, 0x14, 0xFF));
    let a = p.theme.accent;
    for (cx, cy, r, c) in [
        (w * 0.85, h * 0.10, h * 0.70, Rgba(a.0, a.1, a.2, 0x40)),
        (w * 0.30, h * 1.00, h * 0.80, Rgba(0x8A, 0x3F, 0xFC, 0x55)),
        (w * 0.02, h * 0.15, h * 0.45, Rgba(0xFF, 0x3D, 0x9A, 0x38)),
    ] {
        p.glow(cx, cy, r, c);
    }
}

fn draw_data(p: &mut Painter, ptr: &Pointer, r: RectF, hits: &mut Vec<(RectF, Hit)>) {
    let mono = TextStyle { size: 12.0, color: faint(0xD8), mono: true, ..TextStyle::default() };
    let dir = config::data_dir();
    p.text(&dir.to_string_lossy(), RectF { x: r.x + INSET, y: r.y + 58.0, w: r.w - 2.0 * INSET, h: 18.0 }, &mono);
    draw_buttons(p, ptr, r.x + INSET, r.y + 86.0, [(tr("Open data folder"), Hit::OpenData), (tr("Open config file"), Hit::OpenConfig)], hits);
    let ident = if crate::notifications::listener::has_package_identity() { tr("Notifications: set up") } else { tr("Notifications: not set up yet: see the Notifications tab") };
    let st = TextStyle { size: 11.5, color: faint(0x88), ..TextStyle::default() };
    p.text(ident, RectF { x: r.x + INSET, y: r.y + 124.0, w: r.w - 2.0 * INSET, h: 18.0 }, &st);
}

fn draw_buttons<const N: usize>(p: &mut Painter, ptr: &Pointer, mut x: f32, y: f32, all: [(&str, Hit); N], hits: &mut Vec<(RectF, Hit)>) {
    for (label, hit) in all {
        let b = widgets::button(p, ptr, x, y, label);
        hits.push((b, hit));
        x += b.w + 10.0;
    }
}

fn backup_words(s: &backup::State) -> Option<&'static str> {
    use backup::State;
    match s {
        State::Idle | State::Choosing => None,
        State::Saved => Some(tr("Saved. Anyone with this file can read your data.")),
        State::Ready => Some(tr("This replaces your saved data, including AI history if present.")),
        State::Trouble(t) => Some(tr(t)),
    }
}

fn draw_backup(p: &mut Painter, ptr: &Pointer, r: RectF, s: &backup::State, hits: &mut Vec<(RectF, Hit)>) {
    let buttons = match s {
        backup::State::Ready => [(tr("Restore and restart"), Hit::Restore), (tr("Cancel"), Hit::ForgetBackup)],
        _ => [(tr("Export"), Hit::Export), (tr("Restore"), Hit::ChooseBackup)],
    };
    draw_buttons(p, ptr, r.x + INSET, r.y + 62.0, buttons, hits);
    if let Some(words) = backup_words(s) {
        let st = TextStyle { size: 12.0, color: faint(0xD8), ..TextStyle::default() };
        p.text(words, RectF { x: r.x + INSET, y: r.y + 104.0, w: r.w - 2.0 * INSET, h: 18.0 }, &st);
    }
}

/// Where things stand (if there is anything to say), and what the button is for.
fn update_words(s: &Status) -> (Option<String>, &'static str, Hit) {
    let check = |words: &str| ((!words.is_empty()).then(|| words.to_string()), tr("Check for updates"), Hit::CheckUpdate);
    match s {
        Status::Unknown if crate::store::STORE => check(tr("Updates come from the Microsoft Store")),
        Status::Unknown => check(""),
        Status::Looking => check(tr("Looking…")),
        Status::Latest => check(tr("This is the newest")),
        Status::Trouble => check(tr("GitHub couldn't be asked")),
        Status::Ready(o) => (Some(trf("{} is ready", &[&o.version])), tr("Install and restart"), Hit::InstallUpdate),
    }
}

fn draw_updates(p: &mut Painter, ptr: &Pointer, r: RectF, status: &Status, hits: &mut Vec<(RectF, Hit)>) {
    let (words, ..) = update_words(status);
    let st = TextStyle { size: 12.0, color: faint(0xD8), ..TextStyle::default() };
    let version = trf("Version {}", &[&env!("CARGO_PKG_VERSION")]);
    let line = match words {
        Some(w) => format!("{version} · {w}"),
        None => version,
    };
    p.text(&line, RectF { x: r.x + INSET, y: r.y + 40.0, w: r.w - 2.0 * INSET, h: 18.0 }, &st);
    let all = update_buttons(status);
    let rows = button_rows(&all.each_ref().map(|(label, _)| *label), r.w - 2.0 * INSET);
    let mut x = r.x + INSET;
    for (i, (label, hit)) in all.into_iter().enumerate() {
        if i > 0 && rows[i] != rows[i - 1] {
            x = r.x + INSET;
        }
        let b = widgets::button(p, ptr, x, r.y + 68.0 + rows[i] as f32 * BUTTON_ROW, label);
        hits.push((b, hit));
        x += b.w + BUTTON_GAP;
    }
}

const BUTTON_GAP: f32 = 10.0;
/// From one line of buttons to the next.
const BUTTON_ROW: f32 = 40.0;

/// The buttons under the version.
fn update_buttons(status: &Status) -> [(&'static str, Hit); 5] {
    let (_, label, hit) = update_words(status);
    [(label, hit), (tr("What's new"), Hit::WhatsNew), (tr("Project page"), Hit::Project), ("YouTube", Hit::Channel), ("Discord", Hit::Discord)]
}

/// Which line each button goes on in a card `w` wide. The widths are
/// estimates on the large side, so none reaches past the card.
fn button_rows(labels: &[&str], w: f32) -> Vec<usize> {
    let width = |s: &str| 40.0 + s.chars().map(|c| if c as u32 >= 0x2E80 { 13.5 } else { 7.5 }).sum::<f32>();
    let (mut x, mut row) = (0.0, 0);
    labels
        .iter()
        .map(|s| {
            let b = width(s);
            if x > 0.0 && x + b > w {
                (x, row) = (0.0, row + 1);
            }
            x += b + BUTTON_GAP;
            row
        })
        .collect()
}

/// What a theme card says: the built-in ones in the current language,
/// one of the user's own as it is named.
fn theme_name(name: &str) -> String {
    let builtin = match name {
        config::WALLPAPER_THEME => k!("Adaptive"),
        "liquid" => k!("Liquid Glass"),
        "glass" => k!("Glass"),
        "mono" => k!("Mono"),
        "black" => k!("OLED Black"),
        "graphite" => k!("Graphite"),
        "light" => k!("Light"),
        "ocean" => k!("Ocean"),
        "forest" => k!("Forest"),
        "sunset" => k!("Sunset"),
        "rose" => k!("Rose"),
        "violet" => k!("Violet"),
        "mist" => k!("Mist"),
        "mint" => k!("Mint"),
        "sakura" => k!("Sakura"),
        "honey" => k!("Honey"),
        "lilac" => k!("Lilac"),
        "aurora" => k!("Aurora"),
        "nebula" => k!("Nebula"),
        "abyss" => k!("Deep sea"),
        "ember" => k!("Ember"),
        "berry" => k!("Berry"),
        "lagoon" => k!("Lagoon"),
        "matcha" => k!("Matcha"),
        "apricot" => k!("Apricot"),
        "pearl" => k!("Pearl"),
        "blush" => k!("Blush"),
        "cosmos" => k!("Cosmos"),
        "jade" => k!("Jade"),
        "espresso" => k!("Espresso"),
        "midnight" => k!("Midnight"),
        "plum" => k!("Plum"),
        "paper" => k!("Paper"),
        "carbon" => k!("Carbon"),
        "linen" => k!("Linen"),
        "neon" => k!("Neon"),
        "glacier" => k!("Glacier"),
        "bamboo" => k!("Bamboo"),
        "dawn" => k!("Dawn"),
        "lotus" => k!("Lotus"),
        "iris" => k!("Iris"),
        "sapphire" => k!("Sapphire"),
        "emerald" => k!("Emerald"),
        "amber" => k!("Amber"),
        "ruby" => k!("Ruby"),
        "amethyst" => k!("Amethyst"),
        "sky" => k!("Sky"),
        "seafoam" => k!("Seafoam"),
        "citrus" => k!("Citrus"),
        "coral" => k!("Coral"),
        "orchid" => k!("Orchid"),
        "denim" => k!("Denim"),
        "moss" => k!("Moss"),
        "maple" => k!("Maple"),
        "velvet" => k!("Velvet"),
        "dusk" => k!("Dusk"),
        "porcelain" => k!("Porcelain"),
        "sage" => k!("Sage"),
        "dune" => k!("Dune"),
        "peach" => k!("Peach"),
        "haze" => k!("Haze"),
        "slate" => k!("Slate"),
        "pine" => k!("Pine"),
        "cocoa" => k!("Cocoa"),
        "wine" => k!("Wine"),
        "twilight" => k!("Twilight"),
        "ice" => k!("Ice"),
        "lime" => k!("Lime"),
        "ivory" => k!("Ivory"),
        "poppy" => k!("Poppy"),
        "silver" => k!("Silver"),
        "cobalt" => k!("Cobalt"),
        "firefly" => k!("Firefly"),
        "copper" => k!("Copper"),
        "flame" => k!("Flame"),
        "onyx" => k!("Onyx"),
        "prism" => k!("Prism"),
        "sorbet" => k!("Sorbet"),
        "oasis" => k!("Oasis"),
        "candy" => k!("Candy"),
        "sunrise" => k!("Sunrise"),
        "eclipse" => k!("Eclipse"),
        "reef" => k!("Reef"),
        "volcano" => k!("Volcano"),
        "jungle" => k!("Jungle"),
        "galaxy" => k!("Galaxy"),
        "tulip" => k!("Tulip"),
        "melon" => k!("Melon"),
        "wisteria" => k!("Wisteria"),
        "polar" => k!("Polar"),
        "macaron" => k!("Macaron"),
        "comet" => k!("Comet"),
        "canyon" => k!("Canyon"),
        "tide" => k!("Tide"),
        "carnival" => k!("Carnival"),
        "mirage" => k!("Mirage"),
        "rainbow" => k!("Rainbow"),
        "lemonade" => k!("Lemonade"),
        "butterfly" => k!("Butterfly"),
        "opal" => k!("Opal"),
        "confetti" => k!("Confetti"),
        "peacock" => k!("Peacock"),
        "dragon" => k!("Dragon"),
        "magma" => k!("Magma"),
        "meteor" => k!("Meteor"),
        "royal" => k!("Royal"),
        "kiwi" => k!("Kiwi"),
        "snowdrop" => k!("Snowdrop"),
        "paradise" => k!("Paradise"),
        "supernova" => k!("Supernova"),
        "laser" => k!("Laser"),
        _ => return capitalise(name),
    };
    tr(builtin).to_string()
}

fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

fn is_light_theme(t: &Theme) -> bool {
    let Rgba(r, g, b, _) = t.text;
    u32::from(r) * 3 + u32::from(g) * 6 + u32::from(b) < 1280
}

fn read_config() -> Config {
    let text = std::fs::read_to_string(config::config_path()).unwrap_or_default();
    config::parse(&text).unwrap_or_default()
}

fn shell_open(path: &str) {
    unsafe {
        ShellExecuteW(None, w!("open"), &HSTRING::from(path), None, None, SW_SHOWNORMAL);
    }
}

/// Where each row starts below the top of the page's content, and how tall
/// it all is: the rows of a card touch, and cards stand `CARD_GAP` apart.
fn stack(heights: &[f32], cards: &[Range<usize>]) -> (Vec<f32>, f32) {
    let mut ys = vec![0.0; heights.len()];
    let mut y = 0.0;
    for (k, card) in cards.iter().enumerate() {
        if k > 0 {
            y += CARD_GAP;
        }
        for i in card.clone() {
            ys[i] = y;
            y += heights[i];
        }
    }
    (ys, y)
}

/// The place of the topmost thing under the pointer, if any.
fn under(hits: &[(RectF, Hit)], at: Option<(f32, f32)>) -> Option<RectF> {
    let (x, y) = at?;
    hits.iter().rev().map(|(r, _)| *r).find(|r| x >= r.x && x <= r.x + r.w && y >= r.y && y <= r.y + r.h)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The window at its first size, less the title bar.
    const W: f32 = START_W;
    const H: f32 = START_H - 32.0;

    fn view(title: &str, ptr: Pointer) -> View {
        let pages = pages();
        let page = pages.iter().position(|p| p.title == title).expect("page");
        let mut v = View { pages, theme_group: ThemeGroup::All, theme_page: None, studio_notice: None, page, cfg: Config::default(), scroll: 0.0, drag: None, provider: 0, apps_said: None, unsaved: None, ptr, size: (W, H), flip: None, notes: None, releases: Vec::new(), notes_h: Cell::new(0.0), tray: Vec::new() };
        v.clamp_scroll();
        v
    }

    fn drawn(name: &str, v: &View) -> Vec<(RectF, Hit)> {
        let mut hits = Vec::new();
        crate::ui::painter::shot::take(name, W as u32, H as u32, |p| v.draw(p, true, &mut hits));
        hits
    }

    #[test]
    fn gallery_filters_use_the_effective_palette_and_keep_custom_themes() {
        let mut v = view("Appearance", Pointer::default());
        v.cfg.themes.insert("Blue".into(), v.cfg.themes["mist"].clone());
        assert_eq!(v.gallery().len(), 112);
        v.theme_group = ThemeGroup::New;
        let latest = v.gallery();
        assert_eq!(latest.len(), 19);
        assert_eq!(latest[..4], ["liquid", "aurora", "black", config::WALLPAPER_THEME]);
        assert_eq!(latest[4..].iter().filter(|&&key| is_light_theme(&v.cfg.themes[key])).count(), 8);
        assert!(latest[4..].iter().all(|&key| v.cfg.themes[key].tint_mid.is_some() && v.cfg.themes[key].tint_end.is_some()));
        assert!(!latest.contains(&"Blue"));
        v.theme_group = ThemeGroup::Light;
        assert!(v.gallery().contains(&"Blue"));
        let n = v.gallery().len();
        v.theme_group = ThemeGroup::Dark;
        assert_eq!(n + v.gallery().len(), 112);
    }

    #[test]
    fn favorites_come_first_without_duplicating_an_existing_theme() {
        let mut v = view("Appearance", Pointer::default());
        v.cfg.studio.favorites = vec!["violet".into(), "violet".into(), "absent".into()];
        let gallery = v.gallery();
        assert_eq!(gallery[0], "violet");
        assert_eq!(gallery.len(), v.cfg.themes.len());
        assert_eq!(gallery.iter().filter(|k| **k == "violet").count(), 1);
    }

    #[test]
    fn gallery_pages_show_every_theme_once_and_reopen_on_the_selected_theme() {
        let mut v = view("Appearance", Pointer::default());
        v.cfg.themes.insert("Blue".into(), v.cfg.themes["mist"].clone());
        v.cfg.theme = "Blue".into();
        for size in [(MIN_W, MIN_H - 32.0), (START_W, H), (1450.0, 810.0)] {
            v.size = size;
            v.theme_page = None;
            v.theme_group = ThemeGroup::All;
            let names = v.gallery();
            assert!(names[v.gallery_page(&names).range].contains(&"Blue"));
            for group in [ThemeGroup::All, ThemeGroup::New, ThemeGroup::Light, ThemeGroup::Dark] {
                v.theme_group = group;
                let count = v.gallery().len();
                let r = RectF { x: 0.0, y: 0.0, w: v.content_w(), h: theme_height(v.content_w(), v.size.1, count) };
                assert!(TOP + PREVIEW_H + CARD_GAP + r.h <= v.size.1);
                let mut seen = std::collections::BTreeSet::new();
                let mut start = 0;
                while start < count {
                    v.theme_page = Some(start);
                    let names = v.gallery();
                    let page = v.gallery_page(&names);
                    assert_eq!(page.range.start, start);
                    assert!(!page.range.is_empty());
                    start = page.range.end;
                    for (i, &name) in names[page.range].iter().enumerate() {
                        assert!(seen.insert(name.to_owned()));
                        let c = swatch(r, i);
                        assert!(c.x >= INSET && c.x + c.w <= r.w - INSET + 0.01 && c.y + c.h < r.h);
                    }
                }
                assert_eq!(seen.len(), count);
            }
        }
    }

    #[test]
    fn the_studio_and_hours_fit_the_smallest_page_and_have_separate_hit_targets() {
        let mut v = view("Appearance", Pointer::default());
        v.size = (MIN_W, MIN_H - 32.);
        let mut all = Vec::new();
        crate::ui::painter::shot::take("settings-studio-hits", v.content_w() as u32, 411, |p| {
            let studio = RectF { x: 0., y: 0., w: v.content_w(), h: 226. };
            v.draw_studio(p, studio, &mut all);
            v.draw_schedule(p, RectF { y: 233., h: 178., ..studio }, &mut all);
        });
        assert_eq!(all.len(), 16);
        for (i, (r, h)) in all.iter().enumerate() {
            assert!(r.x >= 0. && r.y >= 0. && r.x + r.w <= v.content_w() && r.y + r.h <= 411., "{h:?}");
            for (s, other) in &all[..i] {
                assert!(s.x + s.w <= r.x || r.x + r.w <= s.x || s.y + s.h <= r.y || r.y + r.h <= s.y,
                    "{h:?} {r:?} overlaps {other:?} {s:?}");
            }
        }
    }

    #[test]
    #[ignore = "picture"]
    fn picture_ai_themes() {
        let lang = crate::i18n::current();
        crate::i18n::apply("vi");
        let mut v = view("Appearance", Pointer::default());
        v.size.1 = 670.0;
        for (key, name, group) in [
            ("rainbow", "themes", ThemeGroup::All),
            ("meteor", "themes-dark", ThemeGroup::New),
            ("laser", "themes-new", ThemeGroup::Dark),
        ] {
            v.theme_group = group;
            v.cfg.theme = key.into();
            let active = v.cfg.active_theme();
            widgets::set_light(is_light_theme(active));
            let t = Theme { text: ink(), subtext: faint(0x9E), accent: widgets::window_accent(active.accent), ..Theme::default() };
            crate::ui::painter::shot::take(name, W as u32, v.size.1 as u32, |p| {
                p.with_theme(&t, |p| v.draw(p, true, &mut Vec::new()))
            });
        }
        v.theme_group = ThemeGroup::All;
        v.cfg.theme = "aurora".into();
        v.cfg.studio.schedule = true;
        v.cfg.studio.favorites = vec!["liquid".into(), "aurora".into()];
        let narrow = std::env::var_os("NP_AS_10").is_some();
        v.size = (if narrow { MIN_W } else { W }, 736.);
        let t = Theme { text: ink(), subtext: faint(0x9E), accent: widgets::window_accent(v.cfg.active_theme().accent), ..Theme::default() };
        for (name, scroll) in [("themes-featured", 0.), ("themes-studio", PREVIEW_H + 2. * CARD_GAP + v.row_heights()[0])] {
            v.scroll = scroll;
            crate::ui::painter::shot::take(name, v.size.0 as u32, v.size.1 as u32, |p| {
                p.with_theme(&t, |p| v.draw(p, true, &mut Vec::new()))
            });
        }
        widgets::set_light(false);
        crate::i18n::set(lang);
    }

    #[test]
    fn sidebar_contains_only_settings_pages_and_about_keeps_the_update_actions() {
        let v = view("Data & about", Pointer::default());
        let hits = drawn("settings-sidebar", &v);
        let sidebar: Vec<_> = hits.iter().filter(|(r, _)| r.x < SIDEBAR_W).collect();
        assert_eq!(sidebar.len(), v.pages.len());
        for (i, (_, hit)) in sidebar.into_iter().enumerate() {
            assert!(matches!(hit, Hit::Nav(n) if *n == i));
        }
        assert!(matches!(
            update_buttons(&Status::Unknown).map(|(_, hit)| hit),
            [Hit::CheckUpdate, Hit::WhatsNew, Hit::Project, Hit::Channel, Hit::Discord]
        ));
    }

    #[test]
    fn every_page_draws_inside_the_window() {
        for page in pages() {
            let hits = drawn("settings-any", &view(page.title, Pointer::default()));
            assert!(hits.iter().any(|(_, h)| !matches!(h, Hit::Nav(_))), "{}", page.title);
            for (r, h) in &hits {
                assert!(r.x >= 0.0 && r.x + r.w <= W && r.y + r.h > 0.0, "{}: {h:?} at {r:?}", page.title);
            }
        }
    }

    #[test]
    fn the_icons_by_the_clock_are_ticked_where_they_stay_on_the_dock() {
        use super::super::tray::tests::app;
        let mut v = view("Taskbar", Pointer::default());
        let tray = |v: &View| {
            let rows = &v.pages[v.page].rows;
            let i = rows.iter().position(|r| matches!(r.control, Control::TrayIcons)).expect("its row");
            let mut hits = Vec::new();
            let h = v.row_height(&rows[i]);
            crate::ui::painter::shot::take("settings-tray", 720, h as u32, |p| v.draw_row(p, RectF { x: 0.0, y: 0.0, w: v.content_w(), h }, i, &rows[i], &mut hits));
            (h, hits)
        };
        let (empty, hits) = tray(&v);
        assert!(hits.is_empty());
        v.tray = vec![
            app("chat.exe|1", "Chat", None, true),
            app("cloud.exe|1", "Cloud Drive with quite a long name", Some("Up to date"), true),
            app("hw.exe|1", "Sensors", Some("CPU 41 °C"), false),
            app("hw.exe|2", "Sensors", Some("GPU 50 °C"), false),
            app("vpn.exe|1", "VPN", None, false),
        ];
        v.cfg.taskbar.tray_hidden = vec!["chat.exe|1".into()];
        v.cfg.taskbar.tray_shown = vec!["vpn.exe|1".into()];
        let (full, hits) = tray(&v);
        assert!(full > empty && hits.len() == 5);
        for (r, _) in &hits {
            assert!(r.x >= 0.0 && r.x + r.w <= v.content_w() && r.y + r.h <= full, "{r:?}");
        }
        // A press on Chat brings it back, and nothing is kept for it any more.
        let Hit::Tray(h) = &hits[0].1 else { panic!("{:?}", hits[0].1) };
        assert_eq!(h.lists(&v.cfg.taskbar), (vec!["vpn.exe|1".to_string()], vec![]));
    }

    #[test]
    fn whats_new_shows_one_version_at_a_time_and_goes_back() {
        let mut v = view("Data & about", Pointer::default());
        let hits = drawn("settings-data", &v);
        assert!(hits.iter().any(|(_, h)| matches!(h, Hit::WhatsNew)), "the button is in Updates");
        v.releases = notes::releases();
        v.notes = Some(0);
        let hits = drawn("settings-whats-new", &v);
        assert!(hits.iter().any(|(_, h)| matches!(h, Hit::NotesBack)));
        let chips = hits.iter().filter(|(_, h)| matches!(h, Hit::Notes(_))).count();
        assert_eq!(chips, v.releases.len(), "a chip for every version");
        for (r, h) in &hits {
            assert!(r.x >= 0.0 && r.x + r.w <= W, "{h:?} at {r:?}");
        }
        // A short release can fit on one page. Also open the longest entry
        // so the scroll and clamp assertions always exercise a real overflow.
        assert!(v.notes_h.get() > 0.0);
        v.notes = v.releases.iter().enumerate().max_by_key(|(_, release)| release.blocks.len()).map(|(i, _)| i);
        drawn("settings-whats-new-long", &v);
        assert!(v.notes_h.get() > H, "expected scrollable release notes: {}", v.notes_h.get());
        // Scrolled to the end, and no further.
        v.scroll = 1.0e6;
        v.clamp_scroll();
        assert!((v.scroll - (v.notes_h.get() - (H - TOP) + BOTTOM_ROOM)).abs() < 0.5, "{}", v.scroll);
        drawn("settings-whats-new-end", &v);
        v.notes = Some(v.releases.len() - 1);
        v.scroll = 0.0;
        drawn("settings-whats-new-oldest", &v);
        v.close_notes();
        assert!(v.notes.is_none() && v.releases.is_empty());
    }

    #[test]
    fn a_change_that_was_not_saved_says_why() {
        assert!(why_unsaved(&SaveError::Disk("denied".into())).contains("folder"));
        assert!(why_unsaved(&SaveError::Refused("bad".into())).contains("config.toml"));
        let mut v = view("General", Pointer::default());
        v.unsaved = Some("Not saved. PixelPerch can't write to its folder: C:\\Program Files\\PixelPerch\\data".into());
        crate::ui::painter::shot::take("settings-unsaved", 900, 300, |p| v.draw(p, true, &mut Vec::new()));
    }

    #[test]
    fn a_flipped_switch_slides_from_its_old_side() {
        let mut v = view("General", Pointer::default());
        v.flip = Some(("general", "start_with_windows", true, Instant::now()));
        assert!(v.slid("general", "start_with_windows", true) < 0.2, "just flipped: still near off");
        assert_eq!(v.slid("general", "other", true), 1.0, "other switches stay put");
        assert_eq!(v.slid("general", "start_with_windows", false), 0.0, "the change did not take: no slide");
        v.flip = Some(("general", "start_with_windows", false, Instant::now() - Duration::from_secs(1)));
        assert_eq!(v.slid("general", "start_with_windows", false), 0.0, "settled off");
    }

    #[test]
    fn temperature_controls_fit_at_the_bottom_of_even_the_smallest_general_page() {
        let lang = crate::i18n::current();
        crate::i18n::apply("vi");
        let mut v = view("General", Pointer::default());
        v.size = (MIN_W, MIN_H - 32.);
        v.scroll = f32::MAX;
        v.clamp_scroll();
        let mut hits = Vec::new();
        crate::ui::painter::shot::take("settings-temperature", v.size.0 as u32, v.size.1 as u32, |p| v.draw(p, true, &mut hits));
        crate::i18n::set(lang);
        assert!(v.shows_temperatures(&hits));
        let mut bottom = TOP;
        let mut controls = 0;
        for (r, hit) in hits {
            if !matches!(hit, Hit::Toggle("general", "temperature_alerts", _) | Hit::Slider(..)) {
                continue;
            }
            assert!(r.x >= SIDEBAR_W && r.x + r.w <= v.size.0 && r.y >= bottom && r.y + r.h <= v.size.1, "{hit:?} {r:?}");
            bottom = r.y + r.h;
            controls += 1;
        }
        assert_eq!(controls, 5);
    }

    #[test]
    fn a_switch_flips_from_anywhere_on_its_row() {
        let v = view("General", Pointer::default());
        let hits = drawn("settings-general", &v);
        assert!(!v.shows_temperatures(&hits));
        let (r, _) = hits.iter().find(|(_, h)| matches!(h, Hit::Toggle("general", "start_with_windows", _))).expect("switch row");
        assert!(r.w > W - SIDEBAR_W - 2.0 * PAD - 1.0 && r.h >= ROW_H, "{r:?}");
    }

    /// Run with NP_SHOTS set to look at them.
    /// Long and non-Latin text in the Settings window. Run alone with NP_SHOTS
    /// set: it changes the app's language while it draws.
    #[test]
    #[ignore]
    fn picture_settings_languages() {
        use crate::i18n::{Lang, set};
        for (lang, name) in [(Lang::Ja, "ja"), (Lang::Hi, "hi"), (Lang::De, "de"), (Lang::Ru, "ru"), (Lang::ZhCn, "zh"), (Lang::Ko, "ko"), (Lang::Es, "es"), (Lang::He, "he")] {
            set(lang);
            drawn(&format!("settings-taskbar-{name}"), &view("Taskbar", Pointer::default()));
        }
        set(Lang::En);
    }

    /// Run alone with NP_SHOTS set: it changes the app's language.
    #[test]
    #[ignore = "pictures to look at"]
    fn picture_settings_hebrew() {
        use crate::i18n::{Lang, set};
        set(Lang::He);
        for (theme, light) in [("dark", false), ("light", true)] {
            widgets::set_light(light);
            for (title, name) in [("Appearance", "appearance"), ("General", "general")] {
                let mut v = view(title, Pointer::default());
                if light {
                    v.cfg = config::parse("theme = \"light\"").expect("config");
                }
                let mut hits = Vec::new();
                let accent = widgets::window_accent(v.cfg.active_theme().accent);
                crate::ui::painter::shot::take(&format!("settings-he-{theme}-{name}"), W as u32, H as u32, |p| {
                    let t = Theme { text: ink(), subtext: faint(0x9E), accent, ..Theme::default() };
                    let t: &'static Theme = Box::leak(Box::new(t));
                    p.theme = t;
                    v.draw(p, true, &mut hits);
                });
            }
        }
        widgets::set_light(false);
        set(Lang::En);
    }

    /// Run alone with NP_SHOTS set: it changes the app's language.
    #[test]
    #[ignore = "pictures to look at"]
    fn picture_whats_new_light_and_hebrew() {
        use crate::i18n::{Lang, set};
        for (lang, name) in [(Lang::En, "en"), (Lang::He, "he")] {
            set(lang);
            for (theme, light) in [("dark", false), ("light", true)] {
                widgets::set_light(light);
                let mut v = view("Data & about", Pointer::default());
                if light {
                    v.cfg = config::parse("theme = \"light\"").expect("config");
                }
                v.releases = notes::releases();
                v.notes = Some(0);
                let mut hits = Vec::new();
                let accent = widgets::window_accent(v.cfg.active_theme().accent);
                crate::ui::painter::shot::take(&format!("whats-new-{name}-{theme}"), W as u32, H as u32, |p| {
                    let t = Theme { text: ink(), subtext: faint(0x9E), accent, ..Theme::default() };
                    let t: &'static Theme = Box::leak(Box::new(t));
                    p.theme = t;
                    v.draw(p, true, &mut hits);
                });
            }
        }
        widgets::set_light(false);
        set(Lang::En);
    }

    #[test]
    #[ignore = "pictures to look at"]
    fn picture_settings_about() {
        drawn("settings-about", &view("Data & about", Pointer::default()));
        backup::pretend_chosen(&std::env::temp_dir().join("no-such-folder"));
        crate::i18n::set(crate::i18n::Lang::De);
        let mut narrow = view("Data & about", Pointer::default());
        narrow.size = (MIN_W, MIN_H - 32.0);
        crate::ui::painter::shot::take("settings-backup-narrow", MIN_W as u32, (MIN_H - 32.0) as u32, |p| narrow.draw(p, true, &mut Vec::new()));
        crate::i18n::set(crate::i18n::Lang::En);
        backup::forget();
    }

    #[test]
    #[ignore = "pictures to look at"]
    fn picture_settings_ai() {
        let mut v = view("AI", Pointer::default());
        v.cfg.ai.hidden = vec!["poe".into(), "kimi".into()];
        v.cfg.ai.apps = vec![
            config::AiApp { name: "Claude".into(), target: r"shell:AppsFolder\Claude_pzs8sxrjxfjjc!Claude".into() },
            config::AiApp { name: "Phind".into(), target: "https://www.phind.com/".into() },
        ];
        v.apps_said = Some("The clipboard has no link or program path.");
        drawn("settings-ai", &v);
        v.scroll = f32::MAX;
        v.clamp_scroll();
        drawn("settings-ai-end", &v);
        let mut m = view("Music", Pointer::default());
        m.cfg.music.player = "Spotify.exe".into();
        drawn("settings-music", &m);
    }

    #[test]
    #[ignore = "pictures to look at"]
    fn picture_settings() {
        let at = |x: f32, y: f32| Pointer { at: Some((x, y)), down: false };
        drawn("settings-general", &view("General", at(600.0, 140.0)));
        let mut language = view("General", at(560.0, 560.0));
        language.scroll = f32::MAX;
        language.clamp_scroll();
        drawn("settings-language", &language);
        drawn("settings-appearance", &view("Appearance", at(120.0, 98.0)));
        drawn("settings-taskbar", &view("Taskbar", Pointer { at: Some((697.0, 282.0)), down: true }));
        drawn("settings-tabs", &view("Tabs", at(780.0, 190.0)));
        drawn("settings-data", &view("Data & about", at(330.0, 205.0)));
        drawn("settings-calendar", &view("Calendar", Pointer::default()));
        let mut narrow = view("Taskbar", at(330.0, 210.0));
        narrow.size = (MIN_W, MIN_H - 32.0);
        let mut hits = Vec::new();
        crate::ui::painter::shot::take("settings-narrow", MIN_W as u32, (MIN_H - 32.0) as u32, |p| narrow.draw(p, true, &mut hits));
    }

    #[test]
    fn buttons_that_dont_fit_go_on_the_next_line() {
        let labels = ["Check for updates", "What's new", "Project page", "YouTube", "Discord"];
        assert_eq!(button_rows(&labels, 900.0), [0, 0, 0, 0, 0]);
        assert_eq!(button_rows(&labels, 460.0), [0, 0, 0, 1, 1]);
        assert_eq!(button_rows(&labels, 10.0), [0, 1, 2, 3, 4], "one a line at worst, never an empty line");
    }

    #[test]
    fn rows_of_a_card_touch_and_cards_stand_apart() {
        let (ys, total) = stack(&[50.0, 64.0, 50.0, 120.0], &[0..2, 2..3, 3..4]);
        assert_eq!(ys, [0.0, 50.0, 114.0 + CARD_GAP, 164.0 + 2.0 * CARD_GAP]);
        assert_eq!(total, 284.0 + 2.0 * CARD_GAP);
        assert_eq!(stack(&[], &[]), (vec![], 0.0));
    }

    #[test]
    fn the_pointer_is_over_the_topmost_thing() {
        let a = RectF { x: 0.0, y: 0.0, w: 100.0, h: 40.0 };
        let b = RectF { x: 60.0, y: 10.0, w: 20.0, h: 20.0 };
        let hits = [(a, Hit::Nav(0)), (b, Hit::OpenData)];
        assert_eq!(under(&hits, Some((70.0, 20.0))), Some(b));
        assert_eq!(under(&hits, Some((10.0, 20.0))), Some(a));
        assert_eq!(under(&hits, Some((10.0, 50.0))), None);
        assert_eq!(under(&hits, None), None);
    }
}
