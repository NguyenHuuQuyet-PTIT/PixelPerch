//! The AI launcher stays the default. Only the quota view starts workers.
mod comparison;
pub(super) mod insights;
mod pins;
mod sync;
use super::{Failure, Limit, LinkState, Mode, Modes, PROVIDERS, Provider, Report, Snapshot, next_generation, now, refresh};
use crate::config::{AiCfg, QuotaAppearance, QuotaLayout, Rgba, Theme};
use crate::events::{AppEvent, EventSender};
use crate::i18n::{tr, trf};
use crate::layout::RectF;
use crate::panels::StripIndicator;
use crate::ui::brand::{Brand, Brands};
use crate::ui::hit::{Action, HitRegion};
use crate::ui::painter::{Align, Painter, TextStyle};
use chrono::{DateTime, Local};
use std::time::{Duration, Instant};
use windows::Foundation::Numerics::Vector2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Choice {
    Apps,
    Quota,
    Source(bool),
    Period(u32),
    Refresh,
    Details(Provider),
    Import,
    ReadApp,
    Paste,
    Extension,
    Sync,
    Manage,
    Connect(bool),
    Transfer,
    Mode(Mode),
    Accept,
    Cancel,
    Clear,
    Back,
    Usage(Provider),
    Pin(Provider, usize),
    Unpin,
    UnpinProvider(Provider),
    History,
    HistoryDays(u8),
    HistoryDay(u8),
    HistoryNext,
    ClearHistory,
    Page,
}

#[derive(Clone, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct Pin {
    web: bool,
    provider: Provider,
    period: u32,
    group: String,
}

#[derive(Debug)]
enum Import {
    Start,
    Waiting(u64),
    Preview(Snapshot),
    Failed,
}

#[derive(Default)]
pub struct Dashboard {
    appearance: QuotaAppearance,
    layout: QuotaLayout,
    visible: bool,
    web: bool,
    weekly: bool,
    both: bool,
    detail: Option<Provider>,
    import: Option<Import>,
    sync: bool,
    managing: bool,
    show_guide_after_link: bool,
    modes: Modes,
    connection: LinkState,
    link_generation: u64,
    save_failed: bool,
    // Explicit app imports are memory-only and take priority until removed.
    imported: [Option<Result<Snapshot, Failure>>; PROVIDERS.len()],
    page: usize,
    pins: Vec<Pin>,
    pin_read: [Option<Instant>; PROVIDERS.len()],
    insights: insights::Insights,

    reports: [[Option<Result<Snapshot, Failure>>; PROVIDERS.len()]; 2],
    generation: u64,
    // Dropping the stop signal interrupts the wait on close or source switch.
    timer: Option<super::listener::Stop>,
    pin_timer: Option<super::listener::Stop>,
    reset_seen: [[i64; PROVIDERS.len()]; 2],
    retry_reset: [[bool; PROVIDERS.len()]; 2],
    pin_generation: u64,
    requested: [Option<Instant>; 2],
    forced: [[Option<Instant>; PROVIDERS.len()]; 2],
    pending: [[bool; PROVIDERS.len()]; 2],
    // An unchanged local tool may still be running across a mode edit or
    // the transition from a collapsed pin to a full scheduled refresh.
    carried: [Option<u64>; PROVIDERS.len()],
    source_generation: [u64; 2],
}

fn stamp(time: i64, date: bool) -> String {
    DateTime::from_timestamp(time, 0)
        .map(|dt| {
            dt.with_timezone(&Local)
                .format(if date { "%d/%m · %H:%M" } else { "%H:%M" })
                .to_string()
        })
        .unwrap_or_else(|| "—".into())
}

/// The short form is safe only on the same local calendar day. A reset in
/// just a few minutes may already fall on tomorrow's date.
fn reset_stamp(limit: &Limit, at: i64) -> String {
    let Some(reset) = limit.reset.filter(|&reset| reset > at) else {
        return "—".into();
    };
    let (Some(time), Some(base)) = (DateTime::from_timestamp(reset, 0), DateTime::from_timestamp(at, 0)) else {
        return "—".into();
    };
    let local = time.with_timezone(&Local);
    let same_day = local.date_naive() == base.with_timezone(&Local).date_naive();
    local.format(if same_day { "%H:%M" } else { "%d/%m %H:%M" }).to_string()
}

fn pct(left: f64) -> String {
    if left > 0.0 && left < 1.0 {
        "<1%".into()
    } else if left < 100.0 && left > 99.0 {
        ">99%".into()
    } else {
        format!("{left:.0}%")
    }
}

fn window(w: &Limit) -> String {
    let duration = match w.minutes {
        300 => tr("5 h").to_owned(),
        10080 => tr("7 d").to_owned(),
        0 => String::new(),
        m => trf("{} min", &[&m]),
    };
    [w.label.as_str(), duration.as_str()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

fn soon(delta: i64) -> String {
    let minutes = (delta.max(1) + 59) / 60;
    if minutes >= 1440 {
        format!("{} {}", trf("{}d", &[&(minutes / 1440)]), trf("{}h", &[&(minutes % 1440 / 60)]))
    } else if minutes >= 60 {
        format!("{} {}", trf("{}h", &[&(minutes / 60)]), trf("{}m", &[&(minutes % 60)]))
    } else {
        trf("{}m", &[&minutes])
    }
}

fn color(provider: Provider, value: f64, light: bool) -> Rgba {
    if value <= 20.0 {
        return if light { Rgba(190, 51, 66, 255) } else { Rgba(255, 147, 153, 255) };
    }
    match (provider, light) {
        (Provider::Codex, false) => Rgba(130, 239, 197, 255),
        (Provider::Claude, false) => Rgba(255, 183, 136, 255),
        (Provider::Antigravity, false) => Rgba(160, 172, 255, 255),
        (Provider::Gemini, false) => Rgba(122, 207, 255, 255),
        (Provider::Codex, true) => Rgba(0, 122, 88, 255),
        (Provider::Claude, true) => Rgba(178, 80, 42, 255),
        (Provider::Antigravity, true) => Rgba(69, 73, 189, 255),
        (Provider::Gemini, true) => Rgba(20, 98, 179, 255),
    }
}

fn problem(p: Provider, web: bool, e: Failure) -> &'static str {
    match e {
        Failure::Missing if web => tr("Set up sync"),
        Failure::BrowserSync => tr("Check extension"),
        Failure::Plan => tr("Check plan"),
        Failure::Missing if p == Provider::Claude => tr("Connect Claude Code"),
        Failure::Missing if p == Provider::Gemini => tr("Set up sync"),
        Failure::Missing => tr("Install CLI"),
        Failure::SignIn => tr("Sign in"),
        Failure::Unavailable => tr("Unavailable"),
        Failure::Timeout => tr("Timed out"),
        Failure::Unsupported => tr("Not supported"),
    }
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> RectF {
    RectF {
        x,
        y,
        w: w.max(0.0),
        h: h.max(0.0),
    }
}
fn tint(ink: Rgba, a: u8) -> Rgba {
    Rgba(ink.0, ink.1, ink.2, a)
}
fn text(p: &mut Painter, r: RectF, s: &str, size: f32, weight: u16, ink: Rgba, align: Align) {
    p.text(
        s,
        r,
        &TextStyle {
            size,
            weight,
            color: ink,
            align,
            ..TextStyle::default()
        },
    );
}
fn hit(hits: &mut Vec<HitRegion>, rect: RectF, choice: Choice) {
    hits.push(HitRegion {
        rect,
        action: Action::Quota(choice),
        drag: false,
    });
}

fn button(p: &mut Painter, hits: &mut Vec<HitRegion>, r: RectF, s: &str, choice: Choice, selected: bool) {
    let ink = p.theme.text;
    let accent = p.theme.accent;
    p.round_rect(r, 8.0, if selected { tint(accent, 48) } else { tint(ink, 14) });
    if selected {
        p.round_rect_stroke(r.inset(0.5), 8.0, 1.0, tint(accent, 100));
    }
    let weight = if selected { 650 } else { 500 };
    let measured = p.text_width(
        s,
        &TextStyle {
            size: 11.5,
            weight,
            ..TextStyle::default()
        },
    );
    let size = (11.5 * (r.w - 6.) / measured.max(1.)).clamp(9.0, 11.5);
    text(p, r, s, size, weight, if selected { ink } else { p.theme.subtext }, Align::Center);
    hit(hits, r, choice);
}

impl Dashboard {
    pub fn configure(&mut self, cfg: &AiCfg) {
        self.appearance = cfg.quota_appearance;
        if self.layout != cfg.quota_layout {
            self.layout = cfg.quota_layout;
            self.both = self.layout == QuotaLayout::Both;
        }
        let next = Mode::configured(cfg);
        if self.modes != next {
            for provider in PROVIDERS {
                let i = provider as usize;
                if next[i] != self.modes[i] {
                    self.replace_manual(provider, None);
                    self.reports[0][i] = None;
                    self.carried[i] = None;
                    self.reset_seen[0][i] = 0;
                    self.retry_reset[0][i] = false;
                    self.forced[0][i] = None;
                }
            }
            self.modes = next;
            self.source_generation[0] = next_generation();
            self.pending[0].fill(false);
            self.requested[0] = None;
        }
    }

    /// Rebuild the visible subscription after a settings edit. Keep the
    /// ordinary schedule for unchanged providers, including native tools.
    pub fn reconfigure(&mut self, cfg: &AiCfg, tx: &EventSender) {
        let previous = self.modes;
        let requested = self.requested[0];
        let pending = self.pending[0];
        let generation = self.source_generation[0];
        self.configure(cfg);
        if previous != self.modes && self.timer.is_none() && !self.pins.is_empty() {
            self.watch_pin(tx);
        }
        if previous == self.modes || self.timer.is_none() {
            return;
        }
        self.close();
        self.requested[0] = requested;
        self.start(tx, false);
        if requested.is_none() || self.requested[0] != requested {
            // The regular refresh already covers all of them.
            return;
        }
        for provider in PROVIDERS {
            let i = provider as usize;
            if previous[i] == self.modes[i] && pending[i] && self.modes[i].feed(false).is_none() {
                self.carried[i].get_or_insert(generation);
                self.pending[0][i] = true;
            } else if self.imported[i].is_none() && (previous[i] != self.modes[i] || pending[i]) {
                self.refresh_one(tx, provider, false, false, now());
            }
        }
    }

    fn change_mode(&mut self, provider: Provider, mode: Mode, tx: &EventSender) {
        use crate::settings::edit::{save_keys, toml_array};
        let mut next = self.modes;
        next[provider as usize] = mode;
        let list = |wanted| {
            toml_array(
                &PROVIDERS
                    .into_iter()
                    .filter(|p| next[*p as usize] == wanted)
                    .map(|p| p.name().to_ascii_lowercase())
                    .collect::<Vec<_>>(),
            )
        };
        match save_keys(
            "ai",
            &[
                ("quota_read_apps", &list(Mode::Visible)),
                ("quota_linked", &list(Mode::Shared)),
                ("quota_app_profile", &list(Mode::Profile)),
            ],
        ) {
            Ok(cfg) => {
                self.save_failed = false;
                if self.imported[provider as usize].is_some() {
                    self.replace_manual(provider, None);
                }
                self.reconfigure(&cfg.ai, tx);
                self.sync = false;
            }
            Err(_) => self.save_failed = true,
        }
    }

    fn register(&mut self, command: Option<bool>, tx: &EventSender) {
        self.register_with(tx, move || super::registration::apply(command));
    }

    fn register_with(&mut self, tx: &EventSender, operation: impl FnOnce() -> LinkState + Send + 'static) {
        if self.connection == LinkState::Busy {
            return;
        }
        self.connection = LinkState::Busy;
        let id = next_generation();
        self.link_generation = id;
        let tx = tx.clone();
        crate::net::spawn("quota-link", move || {
            tx.send(AppEvent::AiQuotaConnection(id, operation()));
        });
    }

    pub fn connection(&mut self, id: u64, state: LinkState) -> bool {
        if id != self.link_generation {
            return false;
        }
        self.connection = state;
        if std::mem::take(&mut self.show_guide_after_link)
            && matches!(state, LinkState::On | LinkState::Watching { .. })
            && self.sync
            && self.visible
        {
            Self::guide();
        }
        self.visible && (self.web || self.detail.is_some() || self.modes.iter().any(|m| m.feed(false).is_some()))
    }

    fn linked(&self, p: Provider) -> bool {
        self.web_available(p) || (!self.web && self.modes[p as usize].feed(false).is_some() && self.imported[p as usize].is_none())
    }

    fn badge(&self, p: Provider) -> &'static str {
        if self.modes[p as usize] == Mode::Profile {
            tr("Profile")
        } else {
            tr("Web")
        }
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }

    // A statusLine write may arrive between scheduled app reads or while
    // collapsed. Only consume the small local file, never rerun the CLI.
    fn read_claude(tx: &EventSender, generation: u64) {
        if let Ok(snapshot) = super::bridge::load(Provider::Claude, false)
            && snapshot.limits.iter().any(|limit| !snapshot.expired(limit, now()))
        {
            tx.send(AppEvent::AiQuota(Report {
                provider: Provider::Claude,
                web: false,
                generation,
                result: Ok(snapshot),
            }));
        }
    }

    pub(crate) fn open_pin(&mut self) {
        if !self.visible && let Some(pin) = self.pins.first() {
            self.visible = true;
            self.web = pin.web;
            self.weekly = pin.period == 10080;
            self.both = self.layout == QuotaLayout::Both;
            self.detail = None;
        }
    }

    pub fn open(&mut self, tx: &EventSender) {
        if self.visible {
            self.start(tx, false);
        }
    }
    pub fn close(&mut self) {
        self.timer = None;
    }
    pub fn collapse(&mut self, tx: &EventSender) {
        self.close();
        self.insights.rest();
        if !self.pins.is_empty() && self.pin_timer.is_none() {
            self.watch_pin(tx);
        }
    }

    pub fn tick(&self) -> Option<u32> {
        self.visible.then(|| if self.insights.moving() { 16 } else { 10_000 })
    }

    fn interval(web: bool) -> u64 {
        match (web, crate::motion::saving()) {
            (true, false) => 30,
            (true, true) => 60,
            (false, false) => 90,
            (false, true) => 180,
        }
    }

    fn start(&mut self, tx: &EventSender, manual: bool) {
        use super::listener::{Wake, clock};

        // The extension signals every write. The slower scheduled check also
        // covers newly connected browsers and elapsed reset times.
        let source = self.web as usize;
        let opened = self.timer.is_none();
        if (opened || manual)
            && (self.web || self.sync || self.modes.iter().any(|m| m.feed(false).is_some())
                || self.detail.is_some_and(|p| self.browser_needed(p)))
        {
            self.register(None, tx);
        }
        if manual && !opened && self.requested[source].is_some() {
            // A click in Details never runs an unrelated CLI or opens other
            // sites. The manual cooldown is independent of scheduled reads.
            let only = self.detail;
            if !self.web {
                let mut enabled = [false; PROVIDERS.len()];
                for id in PROVIDERS {
                    let i = id as usize;
                    if only.is_none_or(|p| id == p)
                        && (self.web_available(id) || self.local_missing(id) && self.modes[i] == Mode::Local)
                        && !self.pending[1][i]
                        && self.forced[1][i].is_none_or(|at| at.elapsed().as_secs() >= 5)
                    {
                        self.forced[1][i] = Some(Instant::now());
                        enabled[i] = true;
                        self.begin_read(id, true, now());
                    }
                }
                refresh(tx, true, self.source_generation[1], enabled, self.modes, true);
            }
            self.refresh_slots(tx, self.web, only, true);
            return;
        }
        // A single cancellable wait covers both views. Each source has its own
        // cadence and generation so switching tabs never restarts a CLI.
        let remaining = [0, 1].map(|i| {
            let interval = Self::interval(i == 1);
            interval.saturating_sub(self.requested[i].map_or(interval, |t| t.elapsed().as_secs()))
        });
        if !opened && !remaining.contains(&0) {
            return;
        }
        self.pin_timer = None;
        let (stop, wait) = clock(self.modes);
        self.timer = Some(stop);
        let mut first = Self::interval(false);
        for (i, left) in remaining.into_iter().enumerate() {
            let web = i == 1;
            if left == 0 {
                if !web {
                    let at = now();
                    for p in PROVIDERS {
                        let j = p as usize;
                        // Don't launch a second CLI alongside a pin or
                        // recent manual read. Bound this grace period in
                        // case a thread failed to start or send its result.
                        if self.pending[0][j] && self.modes[j].feed(false).is_none()
                            && self.imported[j].is_none() && at.abs_diff(self.reset_seen[0][j]) < 60
                        {
                            self.carried[j].get_or_insert(self.source_generation[0]);
                        } else {
                            self.carried[j] = None;
                        }
                    }
                }
                self.source_generation[i] = next_generation();
                self.requested[i] = Some(Instant::now());
                self.pending[i] = self.carried.map(|generation| !web && generation.is_some());
                self.refresh_slots(tx, web, None, manual && i == source);
            }
            first = first.min(if left > 0 { left } else { Self::interval(web) });
        }
        self.generation = self.source_generation[source];
        self.refresh_resets(tx, now());
        self.arm_reset();
        let generations = self.source_generation;
        let generation = self.generation;
        let tx = tx.clone();
        let modes = self.modes;
        let claude = Provider::Claude as usize;
        let replay_claude = modes[claude].feed(false).is_none() && self.imported[claude].is_none() && !self.pending[0][claude];
        crate::net::spawn("quota-watch", move || {
            let deadline = Instant::now() + Duration::from_secs(first);
            let read = |provider: Provider, feed: super::Feed, reopening: bool| {
                // A port can appear between two scheduled reads. Recheck
                // due data now, but never request a new read in response
                // to a write (an unreadable page would create a loop).
                let result = if reopening && (feed != super::Feed::Web || remaining[1] > 0) {
                    super::web_reading(provider, feed, false)
                } else {
                    super::bridge::browser_reading(provider, feed)
                };
                for (i, generation) in generations.into_iter().enumerate() {
                    let web = i == 1;
                    if (reopening && remaining[i] == 0) || modes[provider as usize].feed(web) != Some(feed) {
                        continue;
                    }
                    tx.send(AppEvent::AiQuota(Report {
                        provider,
                        web,
                        generation,
                        result: result.clone(),
                    }));
                }
            };
            if opened {
                // A browser write or reconnection may have occurred while
                // collapsed. The extension throttles actual site visits.
                if remaining[0] > 0 && replay_claude {
                    Self::read_claude(&tx, generations[0]);
                }
                for provider in PROVIDERS {
                    let mode = modes[provider as usize];
                    if remaining[1] > 0 || (remaining[0] > 0 && mode == Mode::Shared) {
                        read(provider, super::Feed::Web, true);
                    }
                    if remaining[0] > 0 && mode == Mode::Profile {
                        read(provider, super::Feed::Profile, true);
                    }
                }
            }
            loop {
                match wait.wait(deadline.saturating_duration_since(Instant::now())) {
                    Wake::Claude => Self::read_claude(&tx, generations[0]),
                    Wake::Changed(provider, feed) => read(provider, feed, false),
                    Wake::Cancel => return,
                    Wake::Tick => break,
                }
            }
            tx.send(AppEvent::AiQuotaTick(generation));
        });
    }
    fn automatic_slots(&self, web: bool) -> [bool; PROVIDERS.len()] {
        PROVIDERS.map(|id| web || self.imported[id as usize].is_none())
    }

    // A request only covers deadlines already reached when it starts.
    // A response can arrive seconds later, on the other side of a reset.
    fn begin_read(&mut self, provider: Provider, web: bool, at: i64) {
        let (slot, i) = (web as usize, provider as usize);
        self.pending[slot][i] = true;
        self.reset_seen[slot][i] = at;
        self.retry_reset[slot][i] = false;
    }

    fn refresh_one(&mut self, tx: &EventSender, provider: Provider, web: bool, manual: bool, at: i64) {
        self.begin_read(provider, web, at);
        refresh(tx, web, self.source_generation[web as usize], PROVIDERS.map(|p| p == provider), self.modes, manual);
    }

    // A manual app import shadows its own provider. Avoid running an
    // invisible CLI or opening its usage page until the import is removed.
    fn refresh_slots(&mut self, tx: &EventSender, web: bool, only: Option<Provider>, manual: bool) {
        let slot = web as usize;
        let generation = self.source_generation[slot];
        let mut enabled = self.automatic_slots(web);
        let at = now();
        for p in PROVIDERS {
            let i = p as usize;
            enabled[i] &= web || self.carried[i].is_none();
            if manual {
                enabled[i] &= !self.pending[slot][i] && self.forced[slot][i].is_none_or(|t| t.elapsed().as_secs() >= 5);
            }
            enabled[i] &= only.is_none_or(|id| id == p);
            if enabled[i] {
                if manual {
                    self.forced[slot][i] = Some(Instant::now());
                }
                self.begin_read(p, web, at);
            }
        }
        refresh(tx, web, generation, enabled, self.modes, manual);
    }

    fn next_reset(&self, provider: Provider, web: bool) -> Option<i64> {
        let i = provider as usize;
        if !web && self.imported[i].is_some() {
            return None;
        }
        if self.retry_reset[web as usize][i] {
            return Some(self.reset_seen[web as usize][i]);
        }
        let snapshot = self.source(provider, web)?.as_ref().ok()?;
        let after = self.reset_seen[web as usize][i].max(snapshot.at);
        snapshot.limits.iter().filter_map(|w| w.reset).filter(|&t| t > after).min()
    }

    fn arm_reset(&self) {
        // Still wake to hide an expired value, even during a slow read.
        // Once elapsed, let receive() rearm it instead of waking in a loop.
        let at = now();
        let deadline = |provider: Provider, web: bool| {
            self.next_reset(provider, web)
                .filter(|&t| t > at || !self.pending[web as usize][provider as usize])
        };
        if let Some(timer) = &self.timer {
            let next = PROVIDERS
                .iter()
                .flat_map(|&p| [deadline(p, false), deadline(p, true)])
                .flatten()
                .min();
            timer.arm(next);
        } else if let Some(timer) = &self.pin_timer {
            let next = self.pins.iter().filter_map(|pin| {
                let snapshot = self.source(pin.provider, pin.web).and_then(|r| r.as_ref().ok());
                let ttl = snapshot.map(|s| s.at.saturating_add(900)).filter(|&t| t > at);
                let reset = if self.manual_pin(pin) {
                    snapshot.and_then(|s| s.limits.iter().find(|w| pin.matches(w))?.reset).filter(|&t| t > at)
                } else {
                    deadline(pin.provider, pin.web)
                };
                ttl.into_iter().chain(reset).min()
            }).min();
            timer.arm(next);
        }
    }

    // Claim an elapsed reset once even if the provider returns the old
    // snapshot again. Never poll every second or infer the new allowance.
    fn refresh_resets(&mut self, tx: &EventSender, at: i64) {
        for provider in PROVIDERS {
            let i = provider as usize;
            for web in [false, true] {
                let slot = web as usize;
                if !self.pending[slot][i] && self.next_reset(provider, web).is_some_and(|t| t <= at) {
                    self.refresh_one(tx, provider, web, false, at);
                }
            }
        }
    }

    pub fn wake(&mut self, id: u64, tx: &EventSender) -> bool {
        if self.timer.is_some() && self.generation == id {
            self.close();
            self.start(tx, false);
            return true;
        }
        if self.pin_timer.is_some() && self.timer.is_none() && self.pin_generation == id {
            self.wake_pins(tx);
            return true;
        }
        false
    }
    pub fn receive(&mut self, r: &Report) -> bool {
        if let Some(Import::Waiting(id)) = self.import
            && id == r.generation
            && !self.web
            && !r.web
            && self.detail == Some(r.provider)
        {
            self.review(r.result.as_ref().ok().cloned());
            return true;
        }
        let pinned = self.pins.iter().any(|p| p.provider == r.provider && p.web == r.web);
        if self.pin_timer.is_some() && pinned && r.generation == self.pin_generation {
            // The open view has its own, more frequent refresh.
            if self.timer.is_some() {
                return false;
            }
        } else if self.source_generation[r.web as usize] != r.generation
            && (r.web || self.carried[r.provider as usize] != Some(r.generation))
        {
            return false;
        } else {
            if !r.web {
                self.carried[r.provider as usize] = None;
            }
            let (slot, i) = (r.web as usize, r.provider as usize);
            let at = now();
            if self.pending[slot][i] && let Some(reset) = self.next_reset(r.provider, r.web).filter(|&t| t <= at) {
                // A pre-reset request may return a stale window, only its
                // weekly sibling, or an error. Retry the missing window once.
                let updated = r.result.as_ref().ok().filter(|s| s.at >= reset);
                let missing = |w: &Limit| {
                    w.reset.is_some_and(|time| (reset..=at).contains(&time))
                        && !updated.is_some_and(|s| s.limits.iter().any(|v| {
                            v.label == w.label && v.minutes == w.minutes && !s.expired(v, at)
                        }))
                };
                let old = self.source(r.provider, r.web).and_then(|v| v.as_ref().ok());
                self.retry_reset[slot][i] = old.is_some_and(|s| s.limits.iter().any(missing));
            }
            self.pending[slot][i] = false;
        }
        let cache = &mut self.reports[r.web as usize][r.provider as usize];
        // Once a named Usage pane closes, keep its reading for its real lifetime.
        // Never re-date it or revive it after the reset.
        let keep = !r.web
            && self.modes[r.provider as usize] == Mode::Visible
            && matches!(r.result, Err(Failure::Missing))
            && cache.as_ref().is_some_and(|v| super::fresh(v, now()));
        if !keep {
            if let Ok(snapshot) = &r.result {
                // A delayed file read must not replace a newer message from
                // the same source, or rewind an alert or animation.
                if cache.as_ref().and_then(|v| v.as_ref().ok()).is_some_and(|s| s.at > snapshot.at) {
                    self.arm_reset();
                    return false;
                }
                if r.web || self.imported[r.provider as usize].is_none() {
                    let mode = self.modes[r.provider as usize];
                    let pin = self.pins.iter().find(|p| p.provider == r.provider && p.web == r.web);
                    self.insights.observe(r.provider, r.web, mode, snapshot, pin, self.timer.is_some());
                }
            }
            *cache = Some(r.result.clone());
        }
        self.arm_reset();
        if self.web == r.web
            && self.detail == Some(r.provider)
            && !self.managing
            && super::fresh(&r.result, now())
            && !self.show_guide_after_link
        {
            self.sync = false;
        }
        (self.visible
            && (self.web == r.web
                || (r.web
                    && !self.web
                    && self.modes[r.provider as usize] == Mode::Local
                    && self.source(r.provider, false).is_some_and(|s| !super::fresh(s, now())))))
            || pinned
    }

    fn review(&mut self, snapshot: Option<Snapshot>) {
        self.page = 0;
        self.import = Some(snapshot.map(Import::Preview).unwrap_or(Import::Failed));
    }

    pub fn paste(&mut self, hwnd: windows::Win32::Foundation::HWND) {
        if self.visible
            && let Some(provider) = self.detail
        {
            self.sync = false;
            let sample = crate::clipboard::watch::read_text(hwnd).and_then(|text| {
                if text.trim_start().starts_with("PixelPerch/") {
                    return self.web.then(|| super::bridge::copied(provider, &text, now())).flatten();
                }
                super::usage_text::parse(provider, &text, now())
            });
            self.review(sample);
        }
    }

    fn replace_manual(&mut self, provider: Provider, snapshot: Option<Snapshot>) {
        // Switching accounts or data sources never silently retargets a pin.
        if self.pins.iter().any(|pin| !pin.web && pin.provider == provider) {
            self.pins.retain(|pin| pin.provider != provider);
            self.pin_timer = None;
            self.save_pins();
        }
        self.imported[provider as usize] = snapshot.map(Ok);
        self.page = 0;
        self.import = None;
    }

    pub fn choose(&mut self, c: Choice, tx: &EventSender) {
        if matches!(c, Choice::Apps | Choice::Quota | Choice::Details(_) | Choice::Back | Choice::Cancel)
            || matches!(c, Choice::Source(web) if web != self.web)
        {
            self.insights.close_chart();
            self.import = None;
            self.sync = false;
            self.managing = false;
            self.show_guide_after_link = false;
            self.save_failed = false;
        }
        match c {
            Choice::Apps => {
                self.collapse(tx);
                self.visible = false;
                self.detail = None;
            }
            Choice::Quota => {
                self.visible = true;
                self.detail = None;
                self.start(tx, false);
            }
            Choice::Source(web) if web != self.web => {
                self.web = web;
                self.close();
                self.page = 0;
                self.start(tx, false);
                if self.detail.is_some() {
                    self.register(None, tx);
                }
            }
            Choice::Source(_) => {}
            Choice::Refresh => self.start(tx, true),
            Choice::Details(p) => {
                self.detail = Some(p);
                self.page = 0;
                self.register(None, tx);
            }
            Choice::Import => {
                if self.detail.is_some() {
                    self.managing = false;
                    self.sync = false;
                    self.import = Some(Import::Start);
                }
            }
            Choice::Sync => {
                if let Some(id) = self.detail {
                    self.import = None;
                    self.managing = false;
                    self.save_failed = false;
                    if self.browser_needed(id) && (self.web || !self.get(id).is_some_and(|r| super::fresh(r, now()))) {
                        if self.local_missing(id) {
                            self.choose(Choice::Source(true), tx);
                        }
                        self.sync = false;
                        if self.connection != LinkState::Busy {
                            self.register(None, tx);
                        }
                        self.open_usage(id, tx);
                    } else {
                        self.sync = false;
                        self.start(tx, true);
                    }
                }
            }
            Choice::Manage => {
                if self.detail.is_some() {
                    self.import = None;
                    self.save_failed = false;
                    self.sync = true;
                    self.managing = true;
                    self.register(None, tx);
                }
            }
            Choice::Connect(on) if self.detail.is_some() && (on || self.web && self.managing) && self.connection != LinkState::Busy => {
                self.sync = true;
                self.show_guide_after_link = on;
                self.managing = false;
                self.register(Some(on), tx);
            }
            Choice::Transfer => {
                if self.detail.is_some() && self.connection == LinkState::Previous {
                    self.sync = true;
                    self.show_guide_after_link = true;
                    self.managing = false;
                    self.register_with(tx, super::registration::migrate);
                }
            }
            Choice::Mode(mode) if !self.web && self.managing => {
                if let Some(id) = self.detail {
                    self.change_mode(id, mode, tx);
                    if !self.save_failed {
                        self.managing = false;
                    }
                }
            }
            Choice::Mode(_) | Choice::Connect(_) => {}
            Choice::ReadApp => {
                if !self.web
                    && let Some(provider) = self.detail
                    && !matches!(self.import, Some(Import::Waiting(_)))
                {
                    let generation = next_generation();
                    self.import = Some(Import::Waiting(generation));
                    let tx = tx.clone();
                    crate::net::spawn("quota-usage-pane", move || {
                        let result = super::app_view::read(provider);
                        tx.send(AppEvent::AiQuota(Report {
                            provider,
                            web: false,
                            generation,
                            result,
                        }));
                    });
                }
            }
            Choice::Accept => {
                if let Some(p) = self.detail
                    && let Some(Import::Preview(s)) = self.import.take()
                {
                    let t = now();
                    if s.at.abs_diff(t) > 60 || s.limits.iter().all(|w| s.expired(w, t)) {
                        self.import = Some(Import::Failed);
                    } else if !self.web {
                        self.replace_manual(p, Some(s));
                    } else if super::bridge::save_web(p, &s) {
                        self.page = 0;
                        self.reports[1][p as usize] = Some(Ok(s));
                        self.requested[1] = None;
                        self.start(tx, false);
                    } else {
                        self.import = Some(Import::Failed);
                    }
                }
            }
            Choice::Extension => {
                Self::guide();
                tx.send(AppEvent::CloseIsland);
            }
            Choice::Clear => {
                if !self.web
                    && let Some(p) = self.detail
                {
                    self.replace_manual(p, None);
                    if self.timer.is_some() && !self.pending[0][p as usize] {
                        self.refresh_one(tx, p, false, false, now());
                    }
                }
            }
            Choice::Cancel => self.page = 0,
            Choice::Paste => {} // Only the click handler has the clipboard owner HWND.
            Choice::Back => self.detail = None,
            Choice::Period(m) => {
                self.both = m == 0;
                self.weekly = m == 10080;
            }
            Choice::Page => self.page += 1,
            Choice::Usage(provider) => self.open_usage(provider, tx),
            Choice::History => self.insights.toggle_chart(),
            Choice::HistoryDay(day) => self.insights.select_day(day),
            Choice::HistoryDays(days) => self.insights.select_range(days),
            Choice::HistoryNext => self.insights.next_chart(),
            Choice::ClearHistory => {
                if let Some(id) = self.detail {
                    let source = self.channel(id);
                    self.insights.clear_history(id, source);
                }
            }
            Choice::Unpin | Choice::UnpinProvider(_) => {
                self.pins.retain(|pin| matches!(c, Choice::UnpinProvider(p) if p != pin.provider));
                self.pins_changed(tx);
            }
            Choice::Pin(provider, i) => {
                self.toggle_pin(provider, i, tx);
                // The next scheduled sample may arrive after a reset. Check
                // the selected window right away without requesting a reload.
                let web = self.web || self.web_available(provider);
                if let Some(pin) = self.pins.iter().find(|p| p.provider == provider && p.web == web)
                    && !self.manual_pin(pin)
                    && let Some(Ok(snapshot)) = &self.reports[pin.web as usize][provider as usize]
                    && snapshot.limits.get(i).is_some_and(|w| pin.matches(w) && w.left <= 20.)
                {
                    self.insights.observe(provider, pin.web, self.modes[provider as usize], snapshot, Some(pin), false);
                }
            }
        }
    }

    fn get(&self, p: Provider) -> Option<&Result<Snapshot, Failure>> {
        self.source(p, self.web || self.web_available(p))
    }
    fn source(&self, p: Provider, web: bool) -> Option<&Result<Snapshot, Failure>> {
        if !web && let Some(s) = &self.imported[p as usize] {
            return Some(s);
        }
        self.reports[web as usize][p as usize].as_ref()
    }
    // Always label the actual window. A weekly-only plan must not look like
    // it has zero quota or a five-hour quota.
    fn preferred<'a>(&self, s: &'a Snapshot, at: i64) -> Option<&'a Limit> {
        let minutes = if self.weekly { 10080 } else { 300 };
        s.limits.iter().min_by(|a, b| {
            let key = |w: &Limit| (s.expired(w, at), w.minutes != minutes);
            key(a).cmp(&key(b)).then_with(|| a.left.total_cmp(&b.left))
        })
    }

    fn is_pinned(&self, provider: Provider, w: &Limit) -> bool {
        self.pins.iter().any(|p| {
            p.provider == provider && p.web == (self.web || self.web_available(provider)) && p.group == w.label && p.period == w.minutes
        })
    }

    pub fn draw(&self, p: &mut Painter, area: RectF, hits: &mut Vec<HitRegion>, brands: &mut Brands) -> Option<RectF> {
        if !self.visible || self.appearance == QuotaAppearance::Auto {
            return self.draw_content(p, area, hits, brands);
        }
        let light = self.appearance == QuotaAppearance::Light;
        let palette = if light {
            Theme {
                text: Rgba(23, 39, 68, 255),
                subtext: Rgba(73, 91, 120, 255),
                accent: Rgba(48, 85, 200, 255),
                tint: Rgba(241, 246, 254, 255),
                ..Theme::default()
            }
        } else {
            Theme {
                text: Rgba(239, 244, 255, 255),
                subtext: Rgba(185, 199, 224, 255),
                accent: Rgba(152, 185, 255, 255),
                tint: Rgba(21, 28, 47, 255),
                ..Theme::default()
            }
        };
        p.with_theme(&palette, |p| {
            let outer = area.inset(-5.);
            p.round_rect(outer, 17., palette.tint);
            self.draw_content(p, area, hits, brands)
        })
    }

    fn draw_content(&self, p: &mut Painter, area: RectF, hits: &mut Vec<HitRegion>, brands: &mut Brands) -> Option<RectF> {
        let (x, y, width) = (area.x, area.y, area.w);
        let ink = p.theme.text;
        let k = (width / 504.).min(1.);
        let btn = |offset: f32, w: f32| rect(x + offset * k, y, w * k, 26.);
        // Navigation has an underline. The two independent filters are grouped switches.
        for (slot, label, action, active) in [
            (btn(0., 68.), tr("Assistants"), Choice::Apps, !self.visible),
            (btn(69., 91.), tr("AI quota"), Choice::Quota, self.visible),
        ] {
            let size = fit(p, label, 13., 650, slot.w - 6.);
            text(
                p,
                rect(slot.x, y, slot.w, 22.),
                label,
                size,
                650,
                if active { ink } else { p.theme.subtext },
                Align::Center,
            );
            if active {
                p.round_rect(rect(slot.x + slot.w * 0.18, y + 24., slot.w * 0.64, 2.5), 1.25, p.theme.accent);
            }
            p.light_as(slot, 8.);
            hit(hits, slot, action);
        }
        let body = rect(x, y + 34., width, area.h - 34.);
        if !self.visible {
            if let Some(pin) = self.pins.first() {
                let source = if pin.web { tr("Web") } else { tr("App") };
                let s = if self.pins.len() == 1 {
                    format!("{} · {} · {}   ×", tr("Pinned"), pin.provider.name(), source)
                } else {
                    format!("{} ({})   ×", tr("Unpin all"), self.pins.len())
                };
                button(p, hits, rect(x + width - 216. * k, y, 216. * k, 26.), &s, Choice::Unpin, false);
            }
            return Some(body);
        }
        let shift = width - 504. * k;
        let right = |offset: f32, w: f32| rect(x + shift + offset * k, y, w * k, 26.);
        p.round_rect(right(163., 110.), 10., tint(ink, 13));
        // These switches select a view. Both feeds keep refreshing automatically.
        let app = tr("App");
        let app_width = if app.chars().count() > 6 { 70. } else { 55. };
        switch(p, hits, right(163., app_width), app, Choice::Source(false), !self.web);
        switch(p, hits, right(163. + app_width, 110. - app_width), tr("Web"), Choice::Source(true), self.web);
        if self.detail.is_none() {
            p.round_rect(right(279., 146.), 10., tint(ink, 13));
            switch(
                p,
                hits,
                right(279., 44.),
                tr("5 h"),
                Choice::Period(300),
                !self.both && !self.weekly,
            );
            switch(
                p,
                hits,
                right(323., 51.),
                tr("7 d"),
                Choice::Period(10080),
                !self.both && self.weekly,
            );
            switch(p, hits, right(374., 51.), tr("Both"), Choice::Period(0), self.both);
        } else {
            let back = right(279., 146.);
            p.round_rect(back, 10., tint(ink, 16));
            p.icon('\u{E72B}', rect(back.x + 4., y, 19., 26.), 12., ink);
            let label = tr("Overview");
            let size = fit(p, label, 11.5, 600, back.w - 29.);
            text(p, rect(back.x + 21., y, back.w - 25., 26.), label, size, 600, ink, Align::Center);
            hit(hits, back, Choice::Back);
        }
        let refresh = right(429., 75.);
        let pending = &self.pending[self.web as usize];
        let busy = self
            .detail
            .map_or_else(|| pending.contains(&true), |provider| pending[provider as usize]);
        let caption = if busy { tr("Checking…") } else { tr("Refresh") };
        let size = fit(p, caption, 11.5, 550, refresh.w - 21.);
        let accent = p.theme.accent;
        p.icon(
            if busy { '\u{E823}' } else { '\u{E72C}' },
            rect(refresh.x, y, 18., 26.),
            12.,
            accent,
        );
        text(
            p,
            rect(refresh.x + 18., y, refresh.w - 18., 26.),
            caption,
            size,
            550,
            ink,
            Align::Center,
        );
        p.light_as(refresh, 9.);
        hit(hits, refresh, Choice::Refresh);
        if let Some(provider) = self.detail {
            self.details(p, body, hits, brands, provider);
        } else if self.both {
            self.comparison(p, body, hits, brands);
        } else if self.layout == QuotaLayout::Bars && body.h >= 100. {
            let gap = if body.h >= 145. { 4. } else { 2. };
            let step = (body.h + gap) / PROVIDERS.len() as f32;
            for (i, provider) in PROVIDERS.into_iter().enumerate() {
                self.row(p, rect(x, body.y + i as f32 * step, width, step - gap), hits, brands, provider);
            }
        } else {
            let gap = 6.;
            let col = (width + gap) / PROVIDERS.len() as f32;
            for (i, provider) in PROVIDERS.into_iter().enumerate() {
                self.summary(p, rect(x + i as f32 * col, body.y, col - gap, body.h), hits, brands, provider);
            }
        }
        None
    }

    fn reading(&self, provider: Provider, t: i64) -> Option<(&Snapshot, &Limit)> {
        let s = self.get(provider)?.as_ref().ok()?;
        self.preferred(s, t).map(|w| (s, w))
    }

    // Auto can present a complete Web result under its own label. Never
    // copy it into the app cache, combine periods or silently retarget a pin.
    fn local_missing(&self, id: Provider) -> bool {
        let i = id as usize;
        !self.web
            && self.imported[i].is_none()
            && self.modes[i].feed(false).is_none()
            && !self.pending[0][i]
            && !self.source(id, false).is_some_and(|r| super::fresh(r, now()))
    }

    fn web_available(&self, id: Provider) -> bool {
        let i = id as usize;
        !self.web
            && self.imported[i].is_none()
            && self.modes[i] == Mode::Local
            && self.source(id, false).is_some_and(|r| !super::fresh(r, now()))
            && self.source(id, true).is_some_and(|r| super::fresh(r, now()))
    }

    fn status(&self, provider: Provider) -> &'static str {
        let i = provider as usize;
        let slot = self.web as usize;
        let source = self.get(provider);
        let missing = matches!(source, Some(Err(Failure::Missing | Failure::BrowserSync)));
        let stale = source.is_some_and(|r| r.is_ok() && !super::fresh(r, now()));
        if (self.web || self.linked(provider)) && (missing || stale) {
            match self.connection {
                LinkState::Busy => return tr("Checking…"),
                LinkState::On => return tr("Check browser"),
                LinkState::Watching { .. } if !self.subscribed(provider) => return tr("Enable in extension"),
                LinkState::Watching { .. } if self.forced[slot][i].is_some_and(|t| t.elapsed().as_secs() < 20)
                    || self.requested[slot].is_some_and(|t| t.elapsed().as_secs() < 20) => return tr("Checking…"),
                LinkState::Watching { .. } => return tr("Check extension"),
                _ => {}
            }
        }
        match self.get(provider) {
            Some(Err(Failure::BrowserSync)) if self.requested[self.web as usize].is_some_and(|t| t.elapsed().as_secs() < 20) => {
                tr("Checking…")
            }
            Some(Err(Failure::Unsupported)) if self.web || self.linked(provider) => tr("No clear percentage"),
            Some(Err(Failure::Missing)) if !self.web && self.modes[provider as usize] == Mode::Visible => tr("Show app usage"),
            Some(Err(e)) => problem(provider, self.web || self.linked(provider), *e),
            Some(Ok(s)) if !s.limits.is_empty() => tr("Out of date"),
            Some(Ok(_)) => tr("No data"),
            None => tr("Checking…"),
        }
    }

    fn pin_button(&self, p: &mut Painter, pin: RectF, hits: &mut Vec<HitRegion>, id: Provider, paint: Rgba, t: i64) {
        if let Some((s, w)) = self.reading(id, t)
            && (self.is_pinned(id, w) || !s.expired(w, t))
        {
            let index = s.limits.iter().position(|v| std::ptr::eq(v, w)).unwrap();
            pin_icon(p, pin, paint, self.is_pinned(id, w));
            hit(hits, pin, Choice::Pin(id, index));
        } else {
            p.icon('\u{E76C}', pin, 10., p.theme.subtext);
        }
    }

    fn summary(&self, p: &mut Painter, r: RectF, hits: &mut Vec<HitRegion>, brands: &mut Brands, provider: Provider) {
        let (ink, soft) = (p.theme.text, p.theme.subtext);
        let t = now();
        let reading = self.reading(provider, t);
        let fresh = reading.filter(|(s, w)| !s.expired(w, t));
        let paint = color(provider, fresh.map_or(100., |(_, w)| w.left), ink.0 < 128);
        let pinned = reading.is_some_and(|(_, w)| self.is_pinned(provider, w));
        let slot = r;
        let r = raised_card(p, slot, paint, pinned);
        let cx = r.x + r.w * 0.5;
        let compact = r.h < 133.;
        let logo = if compact { 14. } else { 18. };
        let title = provider.title();
        hit(hits, slot, Choice::Details(provider));
        brands.draw(p, brand(provider), rect(cx - logo / 2., r.y + 6., logo, logo));
        if self.linked(provider) {
            text(
                p,
                rect(r.x + 3., r.y + 3., (r.w * 0.5 - 12.).max(25.), 19.),
                self.badge(provider),
                9.,
                650,
                paint,
                Align::Center,
            );
        }
        self.pin_button(p, rect(slot.x + slot.w - 25., slot.y, 25., 29.), hits, provider, paint, t);

        let size = fit(p, title, if compact { 11. } else { 12.5 }, 650, r.w - 10.);
        let title_y = r.y + logo + 6.;
        text(p, rect(r.x + 3., title_y, r.w - 6., 18.), title, size, 650, ink, Align::Center);
        let footer = r.y + r.h - if compact { 21. } else { 39. };
        let mid = (title_y + 18. + footer) * 0.5 + if compact { 1. } else { 4. };
        let radius = ((footer - title_y - 18.) * 0.5 - 2.).clamp(14., 46.).min(r.w * 0.395);
        if let Some((_, w)) = fresh {
            self.glow(p, r, provider, w, paint);
            gauge(p, cx, mid, radius, self.animated(provider, w), paint);
            let period = window(w);
            let size = fit(p, &period, 11.5, 600, r.w - 8.);
            text(
                p,
                rect(r.x + 3., footer - 3., r.w - 6., 16.),
                &period,
                size,
                600,
                ink,
                Align::Center,
            );
            if !compact {
                let caption = reset_stamp(w, t);
                let size = fit(p, &caption, 11., 500, r.w - 27.);
                let tone = if w.left <= 20. { paint } else { soft };
                let w = p
                    .text_width(
                        &caption,
                        &TextStyle {
                            size,
                            weight: 500,
                            ..TextStyle::default()
                        },
                    )
                    .ceil()
                    .min(r.w - 26.);
                let x = cx - (w + 14.) / 2.;
                p.round_rect(rect(x - 5., footer + 15., w + 24., 17.), 8.5, tint(paint, 19));
                p.icon('\u{E916}', rect(x, footer + 15., 11., 16.), 10., tone);
                text(p, rect(x + 14., footer + 15., w + 2., 16.), &caption, size, 500, tone, Align::Left);
            }
        } else {
            let label = self.status(provider);
            let rad = (radius * 0.55).min(22.);
            let mid = mid - if compact { 0. } else { 4. };
            if !compact {
                for (i, &(x, y)) in ARC.iter().enumerate().step_by(2) {
                    p.circle(
                        cx + x * radius * 0.87,
                        mid + y * radius * 0.87,
                        if i % 8 == 0 { 1.45 } else { 0.85 },
                        tint(paint, 84),
                    );
                }
            }
            p.circle(cx, mid, rad, tint(paint, 20));
            let glyph = if label == tr("Checking…") {
                '\u{E823}'
            } else if label == tr("Check browser") {
                '\u{E774}'
            } else if reading.is_some() {
                '\u{E72C}'
            } else {
                '\u{E710}'
            };
            p.icon(glyph, rect(cx - rad, mid - rad, rad * 2., rad * 2.), rad * 0.88, paint);
            if !compact && let Some((s, _)) = reading {
                let time = trf("Last read {}", &[&stamp(s.at, t.saturating_sub(s.at) > 86400)]);
                text(
                    p,
                    rect(r.x + 3., footer + 16., r.w - 6., 17.),
                    &time,
                    fit(p, &time, 10., 400, r.w - 6.),
                    400,
                    soft,
                    Align::Center,
                );
            }
            let label_area = rect(r.x + 4., footer, r.w - 8., 16.);
            let size = fit(p, label, 11., 550, label_area.w);
            if size <= 9.
                && !compact
                && reading.is_none()
                && let Some((first, last)) = split_label(label)
            {
                for (j, part) in [first, last].into_iter().enumerate() {
                    let size = fit(p, part, 11., 550, label_area.w);
                    text(
                        p,
                        RectF {
                            y: footer + j as f32 * 14.,
                            ..label_area
                        },
                        part,
                        size,
                        550,
                        soft,
                        Align::Center,
                    );
                }
            } else {
                text(p, label_area, label, size, 550, soft, Align::Center);
            }
        }
    }

    fn row(&self, p: &mut Painter, r: RectF, hits: &mut Vec<HitRegion>, brands: &mut Brands, provider: Provider) {
        let (ink, soft) = (p.theme.text, p.theme.subtext);
        let t = now();
        let reading = self.reading(provider, t);
        let fresh = reading.filter(|(s, w)| !s.expired(w, t));
        let paint = color(provider, fresh.map_or(100., |(_, w)| w.left), ink.0 < 128);
        let pinned = reading.is_some_and(|(_, w)| self.is_pinned(provider, w));
        let pin = rect(r.x + r.w - 28., r.y, 28., r.h);
        hit(hits, r, Choice::Details(provider));
        let r = raised_card(p, r, paint, pinned);
        let cy = r.y + r.h / 2.;
        let k = (r.w / 504.).min(1.);
        brands.draw(p, brand(provider), rect(r.x + 9., cy - 8., 16., 16.));
        self.pin_button(p, pin, hits, provider, paint, t);
        let label = if self.linked(provider) {
            format!("{} · {}", provider.name(), self.badge(provider))
        } else {
            provider.title().to_owned()
        };
        let start = r.x + 29.;
        text(
            p,
            rect(start, r.y, 82. * k, r.h),
            &label,
            fit(p, &label, 12., 650, 82. * k),
            650,
            ink,
            Align::Left,
        );
        let x = start + 88. * k;
        if let Some((_, w)) = fresh {
            let period = window(w);
            text(
                p,
                rect(x, r.y, 89. * k, r.h),
                &period,
                fit(p, &period, 11., 500, 88. * k),
                500,
                soft,
                Align::Left,
            );
            let time = reset_stamp(w, t);
            let end = pin.x - 91. * k;
            let a = x + 93. * k;
            let bar = rect(a, cy - 2.5, end - 53. * k - a, 5.);
            let animated = self.animated(provider, w);
            self.glow(p, r, provider, w, paint);
            meter(p, bar, paint, animated);
            text(
                p,
                rect(end - 49. * k, r.y, 47. * k, r.h),
                &pct(animated),
                12.5,
                700,
                paint,
                Align::Center,
            );
            let size = fit(p, &time, 11., 500, 72. * k);
            let measured = p.text_width(
                &time,
                &TextStyle {
                    size,
                    weight: 500,
                    ..TextStyle::default()
                },
            );
            p.icon('\u{E916}', rect(end + (72. * k - measured).max(0.), r.y, 14. * k, r.h), 10., soft);
            text(p, rect(end + 15. * k, r.y, 73. * k, r.h), &time, size, 500, soft, Align::Right);
        } else {
            text(
                p,
                rect(x, r.y, pin.x - x - 6., r.h),
                self.status(provider),
                11.5,
                500,
                soft,
                Align::Right,
            );
        }
    }

    fn import_view(&self, p: &mut Painter, r: RectF, hits: &mut Vec<HitRegion>, id: Provider, state: &Import) {
        let (ink, soft) = (p.theme.text, p.theme.subtext);
        let paint = color(id, 100., ink.0 < 128);
        card(p, r, paint, false);
        let mid = r.y + r.h / 2.;
        let cx = r.x + r.w / 2.;
        let h = r.h.min(130.);
        let compact = h < 96.;
        let row_y = mid + h / 2. - if compact { 29. } else { 35. };
        let slot = |x: f32, w| rect(x, row_y, w, 26.);
        let header = |s: &str, p: &mut Painter| {
            let line = rect(
                r.x + 8.,
                mid - h / 2. + if compact { 1. } else { 6. },
                r.w - 16.,
                if compact { 17. } else { 22. },
            );
            text(p, line, s, fit(p, s, 13., 600, line.w), 600, ink, Align::Center);
        };
        match state {
            Import::Waiting(_) => {
                header(tr("Checking…"), p);
                button(p, hits, slot(cx - 49., 98.), tr("Cancel"), Choice::Cancel, false);
            }
            Import::Preview(s) if s.at.abs_diff(now()) <= 60 => {
                header(tr("Check remaining quota"), p);
                let pages = s.limits.len().div_ceil(2);
                let page = self.page % pages;
                let per = (s.limits.len() - page * 2).min(2);
                for (j, w) in s.limits.iter().skip(page * 2).take(2).enumerate() {
                    let col = r.w / per as f32;
                    let label = format!("{}   {}", window(w), pct(w.left));
                    let line = rect(r.x + j as f32 * col + 4., mid - 18., col - 8., 26.);
                    text(p, line, &label, fit(p, &label, 15., 650, line.w), 650, paint, Align::Center);
                }
                let x = cx - if pages > 1 { 132. } else { 100. };
                button(p, hits, slot(x, 86.), tr("Cancel"), Choice::Cancel, false);
                button(p, hits, slot(x + 92., 110.), tr("Use reading"), Choice::Accept, true);
                if pages > 1 {
                    button(
                        p,
                        hits,
                        slot(x + 208., 58.),
                        &format!("{}/{} ›", page + 1, pages),
                        Choice::Page,
                        false,
                    );
                }
            }
            _ => {
                header(
                    if matches!(state, Import::Start) {
                        tr("Import usage")
                    } else {
                        tr("No clear percentage")
                    },
                    p,
                );
                let hint = if self.web {
                    tr("Send from browser")
                } else {
                    tr("Open Usage in the app or paste its limits.")
                };
                let line = rect(r.x + 6., mid - 15., r.w - 12., 20.);
                text(p, line, hint, fit(p, hint, 12., 450, line.w), 450, soft, Align::Center);
                let has = !self.web && self.imported[id as usize].is_some();
                let x = cx - if has { 165. } else { 129. };
                button(p, hits, slot(x, 80.), tr("Cancel"), Choice::Cancel, false);
                button(p, hits, slot(x + 86., 68.), tr("Paste"), Choice::Paste, false);
                if self.web {
                    button(p, hits, slot(x + 160., 98.), tr("Extension"), Choice::Extension, true);
                } else {
                    button(p, hits, slot(x + 160., 98.), tr("Read app"), Choice::ReadApp, true);
                }
                if has {
                    button(p, hits, slot(x + 264., 66.), tr("Remove"), Choice::Clear, false);
                }
            }
        }
    }

    fn browser_status(&self, provider: Provider) -> Option<String> {
        let (web, profile) = match self.connection {
            LinkState::On => (0, 0),
            LinkState::Watching { web, profile } => (web, profile),
            _ => return None,
        };
        let bit = 1 << provider as usize;
        let enabled = |feed: u8| {
            if feed & bit == 0 { tr("Not connected") } else { tr("Connected") }
        };
        Some(format!(
            "{} · {}   {}/{}     |     {} · {}   {}/{}",
            tr("Web"),
            enabled(web),
            web.count_ones(),
            PROVIDERS.len(),
            tr("App profile"),
            enabled(profile),
            profile.count_ones(),
            PROVIDERS.len()
        ))
    }

    fn details(&self, p: &mut Painter, r: RectF, hits: &mut Vec<HitRegion>, brands: &mut Brands, provider: Provider) {
        let (ink, soft) = (p.theme.text, p.theme.subtext);
        let (x, y) = (r.x, r.y);
        brands.draw(p, brand(provider), rect(x + 5., y + 3., 20., 20.));
        let label = if self.linked(provider) {
            format!("{} · {}", provider.name(), self.badge(provider))
        } else {
            provider.title().to_owned()
        };
        text(
            p,
            rect(x + 32., y, 103., 26.),
            &label,
            fit(p, &label, 15., 650, 102.),
            650,
            ink,
            Align::Left,
        );
        let box_r = rect(x, y + 32., r.w, r.h - 32.);
        let usage = rect(x + r.w - 100., y, 100., 26.);
        if let Some(view) = &self.import {
            self.import_view(p, box_r, hits, provider, view);
            return;
        }
        if self.sync {
            button(p, hits, rect(x + 136., y, 85., 26.), tr("Back"), Choice::Cancel, false);
        } else {
            let history = rect(x + 222., y, 72., 26.);
            button(p, hits, history, if self.chart_open() { tr("Back") } else { tr("History") }, Choice::History, self.chart_open());
            if self.chart_open() {
                self.chart(p, box_r, hits, provider);
                return;
            }
        }
        let (label, action) = if self.sync {
            (tr("Open usage"), Choice::Usage(provider))
        } else {
            (tr("Connection"), Choice::Manage)
        };
        button(p, hits, usage, label, action, false);
        if self.sync {
            self.sync_view(p, box_r, hits, provider);
            return;
        }
        let manual = !self.web && self.imported[provider as usize].is_some();
        let s = match self.get(provider) {
            Some(Ok(s)) if !s.limits.is_empty() && (manual || s.limits.iter().any(|w| !s.expired(w, now()))) => s,
            _ => {
                if self.pins.iter().any(|pin| pin.provider == provider) {
                    button(p, hits, rect(x + 136., y, 80., 26.), tr("Unpin"), Choice::UnpinProvider(provider), false);
                }
                self.empty_view(p, box_r, hits, provider);
                return;
            }
        };
        button(
            p,
            hits,
            rect(x + 136., y, 80., 26.),
            if manual { tr("Imported") } else { tr("Sync") },
            if manual { Choice::Import } else { Choice::Refresh },
            !manual,
        );
        let pages = s.limits.len().div_ceil(2);
        let page = self.page % pages;
        let more = if pages > 1 { (usage.x - x - 298.).clamp(40., 56.) } else { 0. };
        let t = now();
        let last_update = stamp(s.at, t.saturating_sub(s.at) > 86400);
        let room = usage.x - more - (x + 306.);
        if room > 36. {
            let time = if room >= 78. {
                trf("Updated {}", &[&last_update])
            } else {
                p.icon('\u{E72C}', rect(x + 298., y, 12., 26.), 9., soft);
                last_update
            };
            let inset = if room >= 78. { 0. } else { 13. };
            text(
                p,
                rect(x + 299. + inset, y, room - inset, 26.),
                &time,
                fit(p, &time, 11., 450, room - inset),
                450,
                soft,
                Align::Right,
            );
        }
        if pages > 1 {
            button(
                p,
                hits,
                rect(usage.x - more, y, more - 6., 26.),
                &format!("{}/{} ›", page + 1, pages),
                Choice::Page,
                false,
            );
        }
        let count = (s.limits.len() - page * 2).min(2);
        let col = (r.w + 8.) / count as f32;
        for (j, w) in s.limits.iter().skip(page * 2).take(2).enumerate() {
            let item = rect(x + j as f32 * col, y + 32., col - 8., r.h - 32.);
            let old = s.expired(w, t);
            let paint = color(provider, if old { 100. } else { w.left }, ink.0 < 128);
            let pinned = self.is_pinned(provider, w);
            let slot = item;
            let item = raised_card(p, slot, paint, pinned);
            let label = window(w);
            let title_width = item.w - 109.;
            let size = fit(p, &label, 13.5, 650, title_width);
            text(
                p,
                rect(item.x + 12., item.y + 4., title_width, 28.),
                &label,
                size,
                650,
                ink,
                Align::Left,
            );
            if !old || pinned {
                let pin = rect(slot.x + slot.w - 91., slot.y + 5., 84., 25.);
                p.round_rect(pin, 9., tint(if pinned { paint } else { ink }, if pinned { 42 } else { 18 }));
                pin_icon(p, rect(pin.x + 3., pin.y, 21., pin.h), paint, pinned);
                let label = if pinned { tr("Pinned") } else { tr("Pin") };
                let size = fit(p, label, 11.5, 600, pin.w - 29.);
                text(
                    p,
                    rect(pin.x + 23., pin.y, pin.w - 27., pin.h),
                    label,
                    size,
                    600,
                    if pinned { paint } else { ink },
                    Align::Center,
                );
                hit(hits, pin, Choice::Pin(provider, j + page * 2));
            }
            let mid = item.y + 33. + (item.h - 33.) * 0.5;
            let rad = ((item.h - 42.) * 0.5).clamp(14., 43.);
            let cx = item.x + if count == 1 { item.w * 0.28 } else { rad + 15. };
            let start = cx + rad + 15.;
            let width = item.x + item.w - start - 7.;
            if old {
                text(
                    p,
                    rect(item.x + 10., item.y + 34., item.w - 20., item.h - 34.),
                    tr("Out of date"),
                    14.,
                    550,
                    soft,
                    Align::Center,
                );
            } else {
                self.glow(p, item, provider, w, paint);
                gauge(p, cx, mid, rad, self.animated(provider, w), paint);
                let countdown = w.reset.map(|v| soon(v - t)).unwrap_or_default();
                let date = w.reset.map(|v| stamp(v, true)).unwrap_or_else(|| "—".into());
                if item.h < 98. {
                    let title = if countdown.is_empty() {
                        tr("Reset").to_string()
                    } else {
                        format!("{} · {}", tr("Reset"), countdown)
                    };
                    text(
                        p,
                        rect(start, mid - 19., width, 18.),
                        &title,
                        fit(p, &title, 11.5, 600, width),
                        600,
                        ink,
                        Align::Left,
                    );
                    text(p, rect(start, mid, width, 17.), &date, 11., 450, soft, Align::Left);
                } else {
                    text(p, rect(start, mid - 30., width, 16.), tr("Reset"), 11., 450, soft, Align::Left);
                    text(
                        p,
                        rect(start, mid - 14., width, 25.),
                        &date,
                        fit(p, &date, 15., 650, width),
                        650,
                        ink,
                        Align::Left,
                    );
                    if !countdown.is_empty() {
                        p.icon('\u{E916}', rect(start, mid + 12., 12., 18.), 10., soft);
                        text(
                            p,
                            rect(start + 15., mid + 12., width - 15., 18.),
                            &countdown,
                            11.5,
                            500,
                            soft,
                            Align::Left,
                        );
                    }
                }
            }
        }
    }
}

fn brand(provider: Provider) -> Brand {
    match provider {
        Provider::Codex => Brand::Codex,
        Provider::Claude => Brand::Claude,
        Provider::Antigravity => Brand::Antigravity,
        Provider::Gemini => Brand::Gemini,
    }
}

fn split_label(label: &str) -> Option<(&str, &str)> {
    let (at, _) = label.match_indices(' ').min_by_key(|(i, _)| i.abs_diff(label.len() / 2))?;
    Some((&label[..at], &label[at + 1..]))
}

fn fit(p: &Painter, s: &str, size: f32, weight: u16, width: f32) -> f32 {
    let measured = p.text_width(
        s,
        &TextStyle {
            size,
            weight,
            ..TextStyle::default()
        },
    );
    (size * width / measured.max(1.)).clamp(9., size)
}
fn switch(p: &mut Painter, hits: &mut Vec<HitRegion>, slot: RectF, s: &str, c: Choice, selected: bool) {
    let ink = p.theme.text;
    let r = slot.inset(2.);
    if selected {
        p.round_rect(r, 8., if ink.0 < 128 { Rgba(255, 255, 255, 255) } else { tint(ink, 35) });
        p.round_rect_stroke(r.inset(0.5), 8., 1., tint(p.theme.accent, 52));
    }
    let weight = if selected { 650 } else { 450 };
    let size = fit(p, s, 11.5, weight, r.w - 4.);
    text(p, r, s, size, weight, if selected { ink } else { p.theme.subtext }, Align::Center);
    p.light_as(slot, 9.);
    hit(hits, slot, c);
}
fn card(p: &mut Painter, r: RectF, paint: Rgba, selected: bool) {
    surface(p, r, r, paint, selected, 0.);
}

// Keep pointer targets at their original positions throughout the lift.
fn raised_card(p: &mut Painter, slot: RectF, paint: Rgba, selected: bool) -> RectF {
    let progress = crate::motion::lift(slot);
    let depth = if slot.h < 48. { 0.75 } else if crate::motion::advanced() { 2. } else { 1.4 };
    let r = RectF { y: slot.y - progress * depth, ..slot };
    surface(p, slot, r, paint, selected, progress);
    p.card_as(slot, if slot.h < 48. { 9. } else { 14. });
    r
}

fn surface(p: &mut Painter, slot: RectF, r: RectF, paint: Rgba, selected: bool, lift: f32) {
    let radius = if r.h < 48. { 9. } else { 14. };
    if lift > 0. {
        p.round_rect(slot, radius, tint(paint, (46. * lift) as u8));
    }
    if p.theme.text.0 < 128 {
        p.round_rect(r, radius, Rgba(255, 255, 255, 239));
        p.sheen(r, radius, paint, if selected { 22 } else { 9 });
    } else {
        p.round_rect(r, radius, tint(p.theme.text, 9));
        p.blend_rect(r, radius, tint(paint, if selected { 47 } else { 26 }), tint(paint, 5));
    }
    p.round_rect_stroke(r.inset(0.5), radius, 1., tint(paint, if selected { 135 } else { 27 }));
    if lift > 0. {
        p.round_rect_stroke(r.inset(0.75), radius, 1.5, tint(paint, (132. * lift) as u8));
        if r.w >= 2. * radius + 18. && let Some((x, y)) = crate::motion::pointer().filter(|&(x, y)| slot.contains(x, y)) {
            let width = (r.w * 0.23).clamp(18., 58.);
            let x = (x - width / 2.).clamp(r.x + radius, r.x + r.w - radius - width);
            let edge = if y <= r.y + r.h * 0.5 { r.y } else { r.y + r.h - 1.5 };
            p.round_rect(rect(x, edge, width, 1.5), 0.75, tint(paint, (211. * lift) as u8));
        }
    }
}
fn meter(p: &mut Painter, bar: RectF, paint: Rgba, left: f64) {
    p.round_rect(bar, bar.h * 0.5, tint(paint, 36));
    if left > 0. {
        let w = (bar.w * left as f32 * 0.01).max(1.).min(bar.w);
        p.round_rect(RectF { w, ..bar }, bar.h.min(w) * 0.5, paint);
    }
}
fn pin_icon(p: &mut Painter, r: RectF, paint: Rgba, pinned: bool) {
    let glyph = if pinned { '\u{E840}' } else { '\u{E718}' };
    if pinned && r.w >= 25. {
        p.circle(r.x + r.w / 2., r.y + r.h / 2., 10., tint(paint, 30));
    }
    p.icon(glyph, r, 12.5, if pinned { paint } else { p.theme.subtext });
    p.light_as(r, 8.);
}
// Unit arc shared by the compact, detailed and empty states. Never recompute
// trigonometric functions or allocate a vertex vector on an animation frame.
static ARC: std::sync::LazyLock<[(f32, f32); 65]> = std::sync::LazyLock::new(|| {
    std::array::from_fn(|i| {
        let (sin, cos) = (130_f32 + 280. * i as f32 / 64.).to_radians().sin_cos();
        (cos, sin)
    })
});

fn gauge(p: &mut Painter, cx: f32, cy: f32, radius: f32, left: f64, paint: Rgba) {
    let ink = p.theme.text;
    let soft = p.theme.subtext;
    let mut path = ARC.map(|(x, y)| Vector2 {
        x: cx + radius * x,
        y: cy + radius * y,
    });
    let stroke = (radius * 0.135).clamp(2.5, 5.6);
    p.stroke(&path, stroke, tint(paint, 29));
    if left > 0. {
        let part = (left / 100.).clamp(0., 1.) as f32 * 64.;
        let end = part.ceil().max(1.) as usize;
        let (a, b) = (path[end - 1], path[end]);
        let t = part - (end - 1) as f32;
        let tip = Vector2 {
            x: a.x + t * (b.x - a.x),
            y: a.y + t * (b.y - a.y),
        };
        path[end] = tip;
        p.stroke(&path[..=end], stroke, paint);
        if left < 100. {
            p.circle(tip.x, tip.y, stroke * 0.77, paint);
            p.circle(tip.x, tip.y, stroke * 0.36, Rgba(255, 255, 255, 245));
        }
    }
    let value = pct(left);
    let size = fit(p, &value, (radius * 0.58).clamp(13., 24.), 700, radius * 1.68);
    let label = radius >= 29.;
    let dy = if label { 6. } else { 1. };
    text(
        p,
        rect(cx - radius, cy - dy - 15., radius * 2., 30.),
        &value,
        size,
        700,
        if left <= 20. { paint } else { ink },
        Align::Center,
    );
    if label {
        let caption = tr("Remaining");
        let size = fit(p, caption, 10.5, 450, radius * 1.55);
        text(
            p,
            rect(cx - radius, cy + 6., radius * 2., 16.),
            caption,
            size,
            450,
            soft,
            Align::Center,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panels::PanelId;
    use crate::ui::painter::shot;

    fn sample(minutes: u32, left: f64, reset: i64) -> Limit {
        Limit {
            minutes,
            left,
            reset: Some(reset),
            label: String::new(),
        }
    }

    #[test]
    fn simple_sync_uses_one_action_and_manual_sources_are_deliberate() {
        let id = Provider::Gemini;
        let mut d = Dashboard {
            visible: true,
            web: true,
            detail: Some(id),
            ..Default::default()
        };
        d.reports[1][id as usize] = Some(Err(Failure::Missing));
        for (state, expected) in [
            (LinkState::Off, Choice::Connect(true)),
            (LinkState::Previous, Choice::Transfer),
            (LinkState::On, Choice::Extension),
            (LinkState::Watching { web: 1, profile: 15 }, Choice::Extension),
            (LinkState::Watching { web: 15, profile: 0 }, Choice::Sync),
        ] {
            d.connection = state;
            for (w, h) in [(456., 138.), (704., 338.)] {
                let mut hits = Vec::new();
                shot::take("simple-sync", w as u32, h as u32, |p| {
                    d.draw(p, rect(0., 0., w, h), &mut hits, &mut Brands::default());
                });
                assert_eq!(
                    hits.iter()
                        .filter(|hit| matches!(hit.action,Action::Quota(c) if c == expected))
                        .count(),
                    1
                );
                assert!(
                    !hits
                        .iter()
                        .any(|hit| matches!(hit.action, Action::Quota(Choice::Paste | Choice::Mode(_) | Choice::Import)))
                );
                assert!(hits.iter().all(|hit| hit.rect.x >= 0.
                    && hit.rect.y >= 0.
                    && hit.rect.x + hit.rect.w <= w + 0.01
                    && hit.rect.y + hit.rect.h <= h + 0.01));
            }
        }
        let (tx, _rx) = EventSender::new(Default::default());
        d.web = false;
        d.sync = true;
        d.managing = true;
        let mut hits = Vec::new();
        shot::take("sync-connection", 456, 138, |p| {
            d.draw(p, rect(0., 0., 456., 138.), &mut hits, &mut Brands::default());
        });
        assert!(!hits.iter().any(|h| matches!(h.action, Action::Quota(Choice::Mode(Mode::Shared)))));
        d.choose(Choice::Cancel, &tx);
        assert!(!d.sync && !d.managing && d.detail == Some(id));
        assert!(d.browser_needed(id));
        d.reports[0][id as usize] = Some(Ok(Snapshot::new(vec![sample(300, 45., now() + 200)])));
        assert!(!d.browser_needed(id));
        d.replace_manual(id, Some(Snapshot::new(vec![sample(300, 20., now() + 200)])));
        assert_eq!(d.automatic_slots(d.web), [true, true, true, false]);
        d.web = true;
        assert_eq!(d.automatic_slots(d.web), [true; 4]);
    }

    #[test]
    fn a_registered_browser_is_distinct_from_each_enabled_service_and_destination() {
        let mut d = Dashboard::default();
        let id = Provider::Gemini;
        assert!(d.browser_status(id).is_none());
        d.connection = LinkState::On;
        assert_eq!(d.browser_status(id).unwrap().matches("0/4").count(), 2);
        d.connection = LinkState::Watching {
            web: (1 << id as usize) | 1,
            profile: 1,
        };
        let status = d.browser_status(id).unwrap();
        assert!(status.contains(&format!("{}   2/4", tr("Connected"))));
        assert!(status.contains(&format!("{}   1/4", tr("Not connected"))));
        assert_eq!(d.browser_status(Provider::Codex).unwrap().matches(tr("Connected")).count(), 2);
    }

    #[test]
    fn reset_clock_shows_each_period_in_local_time_and_never_substitutes_sample_age() {
        use chrono::TimeZone;
        let at = Local.with_ymd_and_hms(2026, 12, 31, 23, 5, 0).earliest().unwrap().timestamp();
        let mut hourly = sample(300, 44., at + 600);
        let weekly = sample(10080, 15., at + 3600);
        assert_eq!(reset_stamp(&hourly, at), "23:15");
        assert_eq!(reset_stamp(&weekly, at), "01/01 00:05");
        assert_eq!(reset_stamp(&hourly, at + 600), "—");
        hourly.reset = None;
        assert_eq!(reset_stamp(&hourly, at), "—");
        hourly.reset = Some(i64::MAX);
        assert_eq!(reset_stamp(&hourly, at), "—");
    }

    #[test]
    fn preferred_window_matches_available_plan_and_never_revives_expired_data() {
        let mut d = Dashboard::default();
        let mut s = Snapshot {
            at: 100,
            limits: vec![sample(10080, 80., 1100)],
        };
        assert_eq!(d.preferred(&s, 120).unwrap().minutes, 10080);
        s.limits.push(sample(300, 0., 130));
        assert_eq!(d.preferred(&s, 120).unwrap().left, 0.);
        assert_eq!(d.preferred(&s, 130).unwrap().minutes, 10080);
        d.weekly = true;
        assert_eq!(d.preferred(&s, 120).unwrap().minutes, 10080);
        assert!(s.expired(&s.limits[0], 1000));
        assert_eq!(pct(0.1), "<1%");
        assert_eq!(pct(99.7), ">99%");
    }

    #[test]
    fn automatic_sources_are_explicit_and_late_results_cannot_cross_accounts() {
        let mut d = Dashboard {
            visible: true,
            ..Default::default()
        };
        let id = Provider::Gemini;
        let cfg = AiCfg {
            quota_linked: vec!["gemini".into()],
            quota_read_apps: vec!["Codex".into()],
            quota_app_profile: vec!["CLAUDE".into()],
            ..Default::default()
        };
        d.configure(&cfg);
        assert!(d.linked(id) && d.linked(Provider::Claude));
        assert_eq!(d.modes[Provider::Claude as usize].feed(false), Some(super::super::Feed::Profile));
        assert_eq!(d.modes[Provider::Claude as usize].feed(true), Some(super::super::Feed::Web));
        assert_eq!(d.modes[id as usize].feed(false), Some(super::super::Feed::Web));
        assert_eq!(d.modes[Provider::Codex as usize].feed(false), None);
        assert_eq!(d.modes[Provider::Codex as usize], Mode::Visible);
        let report = Report {
            provider: id,
            web: false,
            generation: d.source_generation[0],
            result: Ok(Snapshot::new(vec![sample(300, 98., now() + 90)])),
        };
        assert!(d.receive(&report));
        let (tx, _rx) = EventSender::new(Default::default());
        d.choose(Choice::Pin(id, 0), &tx);
        assert!(d.indicator().is_some());
        d.configure(&AiCfg::default());
        assert!(d.indicator().is_none() && d.get(id).is_none());
        assert!(!d.receive(&report));
        assert!(d.get(id).is_none());
    }

    #[test]
    fn refresh_skips_only_the_busy_and_cooling_services() {
        let (tx, _rx) = EventSender::new(Default::default());
        let mut d = Dashboard {
            visible: true, web: true,
            requested: [Some(Instant::now()); 2],
            source_generation: [next_generation(), next_generation()],
            ..Default::default()
        };
        d.open(&tx);
        d.pending[1][0] = true;
        d.forced[1][1] = Some(Instant::now());
        d.choose(Choice::Refresh, &tx);
        assert_eq!(d.pending[1], [true, false, true, true]);
        assert!(d.forced[1][0].is_none());
        assert!(!d.pending[0].contains(&true));
    }

    #[test]
    fn stale_web_quota_distinguishes_an_idle_browser_from_a_live_request() {
        let mut d = Dashboard { visible: true, web: true, connection: LinkState::On, ..Default::default() };
        let id = Provider::Codex;
        d.reports[1][0] = Some(Ok(Snapshot { at: now()-901, limits: vec![sample(300, 99., now()+60)] }));
        assert_eq!(d.status(id), tr("Check browser"));
        d.connection = LinkState::Watching { web: 2, profile: 1 };
        assert_eq!(d.status(id), tr("Enable in extension"));
        d.connection = LinkState::Watching { web: 1, profile: 0 };
        d.forced[1][0] = Some(Instant::now());
        assert_eq!(d.status(id), tr("Checking…"));
        d.reports[1][0] = Some(Err(Failure::SignIn));
        assert_eq!(d.status(id), tr("Sign in"));
    }

    #[test]
    fn a_recent_missing_local_source_is_refreshed_on_demand_even_without_a_web_sample() {
        let (tx, _rx) = EventSender::new(Default::default());
        let mut d = Dashboard {
            visible: true, detail: Some(Provider::Gemini),
            requested: [Some(Instant::now()); 2],
            source_generation: [next_generation(), next_generation()],
            ..Default::default()
        };
        d.open(&tx);
        d.reports[0][3] = Some(Err(Failure::Missing));
        d.choose(Choice::Refresh, &tx);
        assert_eq!(d.pending[1], [false, false, false, true]);
        assert!(d.forced[1][3].is_some());
    }

    #[test]
    fn updating_one_source_or_refreshing_its_details_only_requests_that_provider() {
        let (tx, _rx) = EventSender::new(Default::default());
        let mut d = Dashboard {
            visible: true,
            requested: [Some(Instant::now()); 2],
            source_generation: [next_generation(), next_generation()],
            detail: Some(Provider::Gemini),
            ..Default::default()
        };
        d.open(&tx);
        let previous = d.generation;
        d.pending[0][0] = true;
        let cfg = AiCfg {
            quota_linked: vec!["gemini".into()],
            ..Default::default()
        };
        d.reconfigure(&cfg, &tx);
        assert_ne!(d.generation, previous);
        let original = Report {
            provider: Provider::Codex,
            web: false,
            generation: previous,
            result: Err(Failure::SignIn),
        };
        assert!(d.receive(&original));
        assert!(!d.receive(&original));
        assert_eq!(d.pending[0], [false, false, false, true]);
        assert!(!d.wake(previous, &tx));
        d.pending[0].fill(false);
        d.choose(Choice::Refresh, &tx);
        assert_eq!(d.pending[0], [false, false, false, true]);
        d.pending[0].fill(false);
        d.choose(Choice::Refresh, &tx);
        assert!(!d.pending[0].contains(&true));
        d.close();
        d.reconfigure(&AiCfg::default(), &tx);
        assert!(d.timer.is_none());
    }

    #[test]
    fn closing_an_opted_in_app_pane_preserves_age_but_never_restarts_the_clock() {
        let id = Provider::Gemini;
        let mut d = Dashboard {
            visible: true,
            ..Default::default()
        };
        d.configure(&AiCfg {
            quota_read_apps: vec!["gemini".into()],
            ..Default::default()
        });
        let t = now() - 120;
        let mut report = Report {
            provider: id,
            web: false,
            generation: d.source_generation[0],
            result: Ok(Snapshot {
                at: t,
                limits: vec![sample(10080, 12., t + 3600)],
            }),
        };
        d.receive(&report);
        report.result = Err(Failure::Missing);
        d.receive(&report);
        let (snapshot, window) = d.reading(id, t + 145).unwrap();
        assert_eq!(snapshot.at, t);
        assert!(snapshot.expired(window, t + 900));
        assert!(d.source(id, true).is_none());
    }

    #[test]
    fn late_app_responses_cannot_overwrite_web_or_another_generation() {
        let mut d = Dashboard {
            visible: true,
            generation: 2,
            source_generation: [2, 0],
            ..Default::default()
        };
        let mut event = Report {
            provider: Provider::Claude,
            web: false,
            generation: 1,
            result: Err(Failure::Missing),
        };
        assert!(!d.receive(&event));
        event.generation = 2;
        assert!(d.receive(&event));
        d.web = true;
        // Keep the background App response in its own cache only.
        assert!(!d.receive(&event));
        assert!(d.get(Provider::Claude).is_none());
    }

    #[test]
    fn both_sources_refresh_from_one_timer_without_merging_unrelated_accounts() {
        let (tx, _rx) = EventSender::new(Default::default());
        let mut d = Dashboard {
            visible: true,
            ..Default::default()
        };
        // Supply all local inputs by independent test profiles. Never run a real CLI.
        d.modes.fill(Mode::Profile);
        d.modes[3] = Mode::Local;
        d.open(&tx);
        assert!(d.requested.iter().all(Option::is_some));
        let [app, web] = d.source_generation;
        assert_ne!(app, web);
        let id = Provider::Gemini;
        assert!(d.receive(&Report {
            provider: id,
            web: false,
            generation: app,
            result: Err(Failure::Missing)
        }));
        let incoming = Report {
            provider: id,
            web: true,
            generation: web,
            result: Ok(Snapshot::new(vec![sample(300, 42., now() + 120)])),
        };
        assert!(d.receive(&incoming));
        assert!(d.web_available(id));
        assert!(matches!(d.source(id, false), Some(Err(Failure::Missing))));
        assert!(d.linked(id));
        assert_eq!(d.reading(id, now()).unwrap().1.left, 42.);
        d.choose(Choice::Pin(id, 0), &tx);
        assert!(d.pins[0].web);
        d.reports[0][3] = Some(Ok(Snapshot::new(vec![sample(300, 70., now() + 600)])));
        assert!(!d.linked(id));
        assert_eq!(d.reading(id, now()).unwrap().1.left, 70.);
        assert_eq!(d.indicator().unwrap().badge.as_deref(), Some("GM 42%"));
        d.requested[1] = Some(Instant::now() - Duration::from_secs(31));
        assert!(d.wake(d.generation, &tx));
        assert_eq!(d.source_generation[0], app);
        assert_ne!(d.source_generation[1], web);
        assert!(!d.receive(&incoming));
        d.choose(Choice::Source(true), &tx);
        assert_eq!(d.reading(id, now()).unwrap().1.left, 42.);
        d.close();
    }

    #[test]
    fn open_dashboard_and_collapsed_pin_wake_at_the_reported_second() {
        for collapsed in [false, true] {
            let (tx, rx) = EventSender::new(Default::default());
            let mut d = Dashboard {
                visible: true,
                requested: [Some(Instant::now()); 2],
                source_generation: [next_generation(), next_generation()],
                ..Default::default()
            };
            let reset = now() + 2;
            d.reports[0][3] = Some(Ok(Snapshot::new(vec![sample(300, 42., reset)])));
            d.open(&tx);
            d.choose(Choice::Pin(Provider::Gemini, 0), &tx);
            assert!(d.indicator().is_some());
            assert!(d.pin_timer.is_none());
            if collapsed {
                d.collapse(&tx);
            }
            let expected = if collapsed { d.pin_generation } else { d.generation };
            let deadline = Instant::now() + Duration::from_secs(5);
            loop {
                let event = rx.recv_timeout(deadline.saturating_duration_since(Instant::now())).unwrap();
                if let AppEvent::AiQuotaTick(id) = event
                    && id == expected
                    && d.wake(id, &tx)
                    && now() >= reset
                {
                    break;
                }
            }
            assert!(d.indicator().is_none());
            // Gemini has no default local tool, so the refresh returns a
            // Missing report synchronously without contacting a service.
            assert!(rx.try_iter().any(|event| matches!(
                event,
                AppEvent::AiQuota(Report {
                    provider: Provider::Gemini,
                    web: false,
                    result: Err(Failure::Missing),
                    ..
                })
            )));
        }
    }

    #[test]
    fn reset_only_refreshes_the_due_provider_and_never_loops_on_a_stale_snapshot() {
        let (tx, rx) = EventSender::new(Default::default());
        let mut d = Dashboard::default();
        let at = now();
        let id = Provider::Gemini;
        d.reports[0][3] = Some(Ok(Snapshot {
            at: at - 20,
            limits: vec![sample(300, 23., at), sample(10080, 58., at + 200)],
        }));
        d.reports[1][3] = Some(Ok(Snapshot {
            at: at - 20,
            limits: vec![sample(300, 10., at + 60)],
        }));
        d.refresh_resets(&tx, at - 1);
        assert!(rx.try_recv().is_err());
        d.refresh_resets(&tx, at);
        assert!(matches!(
            rx.try_recv(),
            Ok(AppEvent::AiQuota(Report {
                provider: Provider::Gemini,
                web: false,
                ..
            }))
        ));
        assert_eq!(d.pending[0], [false, false, false, true]);
        assert_eq!(d.next_reset(id, false), Some(at + 200));
        assert_eq!(d.next_reset(id, true), Some(at + 60));
        d.pending[0].fill(false);
        d.refresh_resets(&tx, at + 1);
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn a_read_started_before_reset_is_retried_once_if_the_elapsed_window_is_still_missing() {
        let id = Provider::Gemini;
        let at = now();
        let snapshot = |t, limits| Ok(Snapshot { at: t, limits });
        let expired = || sample(300, 1., at);
        let weekly = || sample(10080, 42., at + 600);
        for (result, retry) in [
            (snapshot(at, vec![expired(), weekly()]), true),
            (snapshot(at, vec![weekly()]), true),
            (Err(Failure::Timeout), true),
            (snapshot(at, vec![sample(300, 96., at + 300), weekly()]), false),
        ] {
            let (tx, rx) = EventSender::new(Default::default());
            let mut d = Dashboard { visible: true, ..Default::default() };
            d.reports[0][3] = Some(snapshot(at - 40, vec![expired(), weekly()]));
            d.begin_read(id, false, at - 2);
            d.refresh_resets(&tx, at);
            assert!(rx.try_recv().is_err(), "must not overlap a pending read");
            let report = Report { provider: id, web: false, generation: 0, result };
            assert!(d.receive(&report));
            d.refresh_resets(&tx, at);
            assert_eq!(rx.try_iter().count(), if retry { 1 } else { 0 });
            assert!(d.receive(&report));
            d.refresh_resets(&tx, at + 1);
            assert!(rx.try_recv().is_err(), "a stale service cannot create a loop");
        }
    }

    #[test]
    fn reopening_does_not_lose_a_reset_read_started_by_a_pin() {
        let (tx, rx) = EventSender::new(Default::default());
        let id = Provider::Gemini;
        let mut d = Dashboard {
            visible: true,
            requested: [Some(Instant::now()); 2],
            source_generation: [next_generation(), next_generation()],
            ..Default::default()
        };
        d.reports[0][3] = Some(Ok(Snapshot::new(vec![sample(300, 4., now() + 60)])));
        d.choose(Choice::Pin(id, 0), &tx);
        assert!(d.wake(d.pin_generation, &tx));
        let AppEvent::AiQuota(mut report) = rx.try_recv().unwrap() else { panic!("expected a pin read") };
        assert_eq!(report.generation, d.source_generation[0]);
        // The rest of the app sources are also due. Use test browser
        // slots so no real CLI is invoked outside the pinned local source.
        d.modes[..3].fill(Mode::Profile);
        d.requested[0] = Some(Instant::now() - Duration::from_secs(91));
        d.open(&tx);
        assert!(d.pin_timer.is_none());
        assert_ne!(d.source_generation[0], report.generation);
        assert_eq!(d.carried[3], Some(report.generation));
        assert!(!rx.try_iter().any(|e| matches!(e, AppEvent::AiQuota(Report { provider: Provider::Gemini, web: false, .. }))));
        report.result = Ok(Snapshot::new(vec![sample(300, 99., now() + 1800)]));
        assert!(d.receive(&report));
        assert_eq!(d.indicator().unwrap().badge.as_deref(), Some("GM 99%"));
        assert!(!d.pending[0][3]);
    }

    #[test]
    fn switching_sources_reuses_recent_requests_and_stops_when_closed() {
        let mut d = Dashboard {
            visible: true,
            requested: [Some(Instant::now()); 2],
            source_generation: [1, 2],
            ..Default::default()
        };
        let (tx, _rx) = EventSender::new(Default::default());
        d.pending[0][0] = true;
        d.open(&tx);
        assert_eq!(d.generation, 1);
        d.choose(Choice::Source(true), &tx);
        assert_eq!(d.generation, 2);
        assert!(!d.wake(1, &tx));
        assert!(!d.receive(&Report {
            provider: Provider::Codex,
            web: false,
            generation: 1,
            result: Err(Failure::SignIn),
        }));
        assert!(d.get(Provider::Codex).is_none());
        d.choose(Choice::Source(false), &tx);
        assert_eq!(d.generation, 1);
        assert!(!d.pending[0][0]);
        assert!(matches!(d.get(Provider::Codex), Some(Err(Failure::SignIn))));
        d.choose(Choice::Apps, &tx);
        assert!(!d.wake(1, &tx));
        assert!(d.timer.is_none());
    }

    #[test]
    fn pin_follows_one_source_and_period_and_disappears_at_reset() {
        let mut d = Dashboard::default();
        let (tx, _rx) = EventSender::new(Default::default());
        let p = Provider::Codex;
        d.reports[0][0] = Some(Ok(Snapshot::new(vec![sample(300, 20., now() + 900)])));
        d.choose(Choice::Pin(p, 0), &tx);
        assert_eq!(d.indicator().unwrap().badge.as_deref(), Some("CX 20%"));
        d.reports[0][0] = Some(Ok(Snapshot::new(vec![sample(300, 20., now() - 1)])));
        assert!(d.indicator().is_none());
        d.reports[0][0] = Some(Err(Failure::Unavailable));
        d.choose(Choice::Unpin, &tx);
        assert!(d.pins.is_empty());
        assert!(d.pin_timer.is_none());
    }

    #[test]
    fn hover_restores_detail_and_filters_without_fetching_twice() {
        let (tx, _rx) = EventSender::new(Default::default());
        let mut d = Dashboard {
            visible: true,
            web: true,
            weekly: true,
            detail: Some(Provider::Antigravity),
            page: 1,
            requested: [Some(Instant::now()); 2],
            source_generation: [0, 55],
            ..Default::default()
        };
        d.open(&tx);
        d.close();
        assert!(d.is_visible() && d.timer.is_none());
        d.open(&tx);
        assert!(d.timer.is_some() && d.web && d.weekly);
        assert_eq!((d.detail, d.page, d.generation), (Some(Provider::Antigravity), 1, 55));
        d.choose(Choice::Back, &tx);
        assert!(d.detail.is_none() && d.web && d.weekly && d.is_visible());
        d.choose(Choice::Apps, &tx);
        d.open(&tx);
        assert!(!d.is_visible() && d.timer.is_none());
    }

    #[test]
    fn reading_an_app_requires_review_and_late_results_cannot_change_source() {
        let (tx, _rx) = EventSender::new(Default::default());
        let p = Provider::Gemini;
        let mut d = Dashboard {
            visible: true,
            detail: Some(p),
            import: Some(Import::Waiting(104)),
            requested: [Some(Instant::now()); 2],
            ..Default::default()
        };
        let event = Report {
            provider: p,
            web: false,
            generation: 104,
            result: Ok(Snapshot::new(vec![sample(300, 73., now() + 400)])),
        };
        assert!(d.receive(&event));
        assert!(d.get(p).is_none());
        d.choose(Choice::Cancel, &tx);
        assert!(!d.receive(&event));
        assert!(d.get(p).is_none());
        d.review(Some(Snapshot {
            at: now() - 100,
            limits: vec![sample(300, 1., now() + 400)],
        }));
        d.choose(Choice::Accept, &tx);
        assert!(d.get(p).is_none());
        d.review(event.result.clone().ok());
        d.choose(Choice::Accept, &tx);
        d.choose(Choice::Pin(p, 0), &tx);
        assert_eq!(d.indicator().unwrap().badge.as_deref(), Some("GM 73%"));
        assert!(d.pin_timer.is_some());
        assert!(d.wake(d.pin_generation, &tx));
        assert!(d.pin_timer.is_none());
        d.choose(Choice::Source(true), &tx);
        assert!(d.get(p).is_none());
        d.choose(Choice::Source(false), &tx);
        assert!(d.get(p).is_some());
        d.choose(Choice::Clear, &tx);
        assert!(d.get(p).is_none() && d.pins.is_empty());
        d.import = Some(Import::Waiting(104));
        d.choose(Choice::Source(true), &tx);
        assert!(!d.receive(&event));
        assert!(d.import.is_none());
    }

    #[test]
    fn compact_and_wide_views_keep_all_four_providers_clickable() {
        let mut d = Dashboard {
            visible: true,
            ..Default::default()
        };
        for id in PROVIDERS {
            d.reports[0][id as usize] = Some(Ok(Snapshot::new(vec![sample(10080, 88., now() + 300)])));
        }
        for (w, h) in [(456., 138.), (704., 338.)] {
            for layout in [QuotaLayout::Rings, QuotaLayout::Bars, QuotaLayout::Both] {
                d.configure(&AiCfg {
                    quota_layout: layout,
                    quota_appearance: QuotaAppearance::Dark,
                    ..AiCfg::default()
                });
                let mut hits = vec![];
                shot::take("quota-sizing", w as u32, h as u32, |p| {
                    d.draw(p, rect(0., 0., w, h), &mut hits, &mut Brands::default());
                });
                let views: Vec<_> = hits.iter().filter_map(|hit| match hit.action {
                    Action::Quota(Choice::Source(web)) => Some((web, hit.rect)),
                    _ => None,
                }).collect();
                assert_eq!(views.len(), 2);
                assert!(!views[0].0 && views[1].0);
                assert!(views[0].1.x + views[0].1.w <= views[1].1.x + 0.01);
                for (web, r) in views {
                    let hit = crate::ui::hit::hit_test(&hits, r.x + r.w / 2., r.y + r.h / 2.).unwrap();
                    assert!(matches!(hit.action, Action::Quota(Choice::Source(v)) if v == web));
                }
                let cards: Vec<_> = hits
                    .iter()
                    .filter(|hit| matches!(hit.action, Action::Quota(Choice::Details(_))))
                    .collect();
                assert_eq!(cards.len(), PROVIDERS.len());
                for (card, id) in cards.iter().zip(PROVIDERS) {
                    let r = card.rect;
                    assert_eq!(r.w == w, layout != QuotaLayout::Rings);
                    let hit = crate::ui::hit::hit_test(&hits, r.x + r.w / 2., r.y + r.h / 2.).unwrap();
                    assert!(matches!(hit.action,Action::Quota(Choice::Details(p)) if p == id));
                }
                for hit in hits {
                    assert!(hit.rect.x >= 0. && hit.rect.x + hit.rect.w <= w + 0.01);
                    assert!(hit.rect.y >= 0. && hit.rect.y + hit.rect.h <= h + 0.01);
                }
            }
        }
    }

    #[test]
    fn web_gemini_is_separate_and_card_pin_takes_precedence() {
        let (tx, _rx) = EventSender::new(Default::default());
        let mut d = Dashboard {
            visible: true,
            web: true,
            requested: [Some(Instant::now()); 2],
            ..Default::default()
        };
        d.reports[1][Provider::Gemini as usize] = Some(Ok(Snapshot::new(vec![sample(300, 75., now() + 120)])));
        let mut hits = Vec::new();
        shot::take("web-pin", 504, 198, |p| {
            d.draw(p, rect(0., 0., 504., 198.), &mut hits, &mut Brands::default());
        });
        let pin = hits
            .iter()
            .find(|h| matches!(h.action, Action::Quota(Choice::Pin(Provider::Gemini, 0))))
            .unwrap()
            .rect;
        let hit = crate::ui::hit::hit_test(&hits, pin.x + pin.w / 2., pin.y + pin.h / 2.).unwrap();
        assert!(matches!(hit.action, Action::Quota(Choice::Pin(Provider::Gemini, 0))));
        d.choose(Choice::Pin(Provider::Gemini, 0), &tx);
        assert_eq!(d.indicator().unwrap().badge.as_deref(), Some("GM 75%"));
        d.choose(Choice::Details(Provider::Gemini), &tx);
        d.choose(Choice::Source(false), &tx);
        assert_eq!(d.detail, Some(Provider::Gemini));
        assert!(d.get(Provider::Gemini).is_none() && d.get(Provider::Antigravity).is_none());
    }

    #[test]
    fn all_provider_rows_have_distinct_click_targets_and_no_launcher_hits() {
        let d = Dashboard {
            visible: true,
            ..Default::default()
        };
        let mut hits = Vec::new();
        let area = rect(0., 0., 504., 198.);
        shot::take("quota-empty", 504, 198, |p| {
            assert!(d.draw(p, area, &mut hits, &mut Brands::default()).is_none());
        });
        assert_eq!(
            hits.iter()
                .filter(|h| matches!(h.action, Action::Quota(Choice::Details(_))))
                .count(),
            PROVIDERS.len()
        );
        for hit in hits {
            assert!(matches!(hit.action, Action::Quota(_)));
            assert!(
                hit.rect.x >= 0.
                    && hit.rect.y >= 0.
                    && hit.rect.x + hit.rect.w <= area.w + 0.01
                    && hit.rect.y + hit.rect.h <= area.h + 0.01
            );
        }
    }

    #[test]
    #[ignore = "draws only synthetic quota examples for documentation"]
    fn picture_ai_quota() {
        let lang = crate::i18n::current();
        crate::i18n::apply("vi");
        let mut d = Dashboard {
            visible: true,
            ..Default::default()
        };
        let t = now();
        for (i, (left, delta)) in [(72., 8280), (14., 2520), (46., 185 * 60)].into_iter().enumerate() {
            let mut short = sample(300, left, t + delta);
            if i == 2 {
                short.label = "Gemini".into();
            }
            d.reports[0][i] = Some(Ok(Snapshot {
                at: t - 60 * (1 + 2 * i as i64),
                limits: vec![
                    short,
                    Limit {
                        label: if i == 2 { "Claude/GPT".into() } else { String::new() },
                        ..sample(10080, [31., 58., 76.][i], t + [135000, 275000, 358600][i])
                    },
                ],
            }));
        }
        d.reports[0][3] = Some(Ok(Snapshot::new(vec![sample(300, 87., t + 9250), sample(10080, 19., t + 98500)])));
        d.reports[1] = d.reports[0].clone();
        d.pins.push(Pin {
            provider: Provider::Codex,
            web: false,
            period: 300,
            group: String::new(),
        });
        let cfg = crate::config::Config::default();
        for (name, detail) in [
            ("quota", None),
            ("quota-both", None),
            ("quota-both-dark", None),
            ("quota-details", Some(Provider::Codex)),
            ("quota-web", None),
            ("sync-browser", Some(Provider::Claude)),
            ("sync-connected", Some(Provider::Claude)),
            ("sync-sources", Some(Provider::Gemini)),
            ("sync-options", Some(Provider::Gemini)),
            ("sync-setup", Some(Provider::Gemini)),
            ("sync-missing", Some(Provider::Gemini)),
            ("sync-shared", Some(Provider::Gemini)),
            ("quota-bars", None),
            ("quota-night", None),
            ("quota-dialog", Some(Provider::Gemini)),
            ("quota-preview", Some(Provider::Gemini)),
            ("quota-pins", None),
            ("quota-both-pins", None),
            ("quota-pins-detail", Some(Provider::Claude)),
            ("quota-history-week", Some(Provider::Codex)),
            ("quota-history-month", Some(Provider::Codex)),
            ("quota-history-night", Some(Provider::Codex)),
            ("quota-missing", None),
        ] {
            d.web = matches!(name, "quota-web" | "sync-browser" | "sync-connected");
            d.both = name.starts_with("quota-both");
            d.detail = detail;
            d.sync = matches!(name, "sync-browser" | "sync-connected" | "sync-options" | "sync-setup");
            d.managing = matches!(name, "sync-options" | "sync-connected");
            d.reports[0][3] = if matches!(name, "sync-sources" | "sync-missing" | "quota" | "quota-both" | "quota-bars") {
                Some(Err(Failure::Missing))
            } else {
                d.reports[1][3].clone()
            };
            d.connection = if matches!(name, "sync-connected" | "sync-sources") {
                LinkState::Watching { web: 15, profile: 0 }
            } else if name == "sync-setup" {
                LinkState::On
            } else {
                LinkState::Off
            };
            d.modes[Provider::Gemini as usize] = if name == "sync-shared" { Mode::Shared } else { Mode::Local };
            d.insights.close_chart();
            if name == "quota-pins" {
                for id in [Provider::Claude, Provider::Antigravity, Provider::Gemini] {
                    let limit = &d.reports[0][id as usize].as_ref().unwrap().as_ref().unwrap().limits[0];
                    d.pins.push(Pin { provider: id, web: false, period: limit.minutes, group: limit.label.clone() });
                }
                assert_eq!(d.indicator().unwrap().badge.as_deref(), Some("GPT 72% · CL 14% · AG 46% · GM 87%"));
            } else if name.starts_with("quota-history-") {
                d.insights.example_history(t);
                d.insights.select_range(if name == "quota-history-week" { 7 } else { 30 });
                d.insights.select_day(2);
            } else if name == "quota-missing" {
                d.pins.truncate(1);
            }
            let night = matches!(name, "quota-night" | "quota-both-dark" | "quota-history-night");
            let theme = &cfg.themes[if night { "aurora" } else { "mist" }];
            d.layout = if name == "quota-bars" {
                QuotaLayout::Bars
            } else {
                QuotaLayout::Rings
            };
            d.appearance = if night { QuotaAppearance::Auto } else { QuotaAppearance::Light };
            d.import = match name {
                "quota-dialog" => Some(Import::Start),
                "quota-preview" => Some(Import::Preview(Snapshot::new(vec![sample(10080, 63., t + 263100)]))),
                _ => None,
            };
            if name == "quota-missing" {
                for i in [1, 3] {
                    d.reports[0][i] = Some(Err(Failure::Missing));
                }
            }
            shot::tab_themed(name, PanelId::Ai, Some(theme), |p, area, hits| {
                d.draw(p, area, hits, &mut Brands::default());
            });
        }
        crate::i18n::set(lang);
    }
}
