//! The AI launcher stays the default. Only the quota view starts workers.
use super::{Failure, Limit, PROVIDERS, Provider, Report, Snapshot, next_generation, now, refresh};
use crate::config::Rgba;
use crate::events::{AppEvent, EventSender};
use crate::i18n::{tr, trf};
use crate::layout::RectF;
use crate::panels::StripIndicator;
use crate::ui::brand::{Brand, Brands};
use crate::ui::hit::{Action, HitRegion};
use crate::ui::painter::{Align, Painter, TextStyle};
use chrono::{DateTime, Local};
use std::sync::mpsc;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Choice {
    Apps,
    Quota,
    Source(bool),
    Period(u32),
    Refresh,
    Details(Provider),
    Back,
    Usage(Provider),
    Pin(Provider, usize),
    Unpin,
    Page,
}

#[derive(Clone, Debug, PartialEq)]
struct Pin {
    web: bool,
    provider: Provider,
    period: u32,
    group: String,
}

#[derive(Default)]
pub struct Dashboard {
    visible: bool,
    web: bool,
    weekly: bool,
    detail: Option<Provider>,
    page: usize,
    pin: Option<Pin>,
    reports: [[Option<Result<Snapshot, Failure>>; 3]; 2],
    generation: u64,
    // Dropping the sender interrupts the wait on close or source switch.
    timer: Option<mpsc::Sender<()>>,
    pin_timer: Option<mpsc::Sender<()>>,
    pin_generation: u64,
    requested: [Option<Instant>; 2],
    pending: [[bool; 3]; 2],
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
        return if light { Rgba(184, 65, 25, 255) } else { Rgba(255, 170, 126, 255) };
    }
    match (provider, light) {
        (Provider::Codex, false) => Rgba(130, 239, 197, 255),
        (Provider::Claude, false) => Rgba(255, 183, 136, 255),
        (Provider::Antigravity, false) => Rgba(160, 172, 255, 255),
        (Provider::Codex, true) => Rgba(0, 122, 88, 255),
        (Provider::Claude, true) => Rgba(178, 80, 42, 255),
        (Provider::Antigravity, true) => Rgba(69, 73, 189, 255),
    }
}

fn problem(p: Provider, web: bool, e: Failure) -> &'static str {
    match e {
        Failure::Missing if web => tr("Send from browser"),
        Failure::Missing if p == Provider::Claude => tr("Connect Claude Code"),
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
    pub fn open(&mut self, tx: &EventSender) {
        if self.visible {
            self.start(tx, false);
        }
    }
    pub fn close(&mut self) {
        self.timer = None;
    }
    pub fn tick(&self) -> Option<u32> {
        self.visible.then_some(10_000)
    }

    fn start(&mut self, tx: &EventSender, manual: bool) {
        // Cache across brief hover exits. A manual click has a shorter cooldown.
        let interval = if self.web { 10 } else { 90 };
        let source = self.web as usize;
        let age = self.requested[source].map(|t| t.elapsed().as_secs()).unwrap_or(interval);
        if age >= interval || (manual && age >= 5 && !self.pending[source].contains(&true)) {
            self.generation = next_generation();
            self.source_generation[source] = self.generation;
            self.requested[source] = Some(Instant::now());
            self.pending[source] = [true; 3];
            refresh(tx, self.web, self.generation, None);
        } else if self.timer.is_some() {
            return;
        } else {
            self.generation = self.source_generation[source];
        }
        let (stop, wait) = mpsc::channel();
        self.timer = Some(stop);
        let tx = tx.clone();
        let generation = self.generation;
        let first = interval
            .saturating_sub(self.requested[source].map(|t| t.elapsed().as_secs()).unwrap_or(0))
            .max(1);
        crate::net::spawn("quota-watch", move || {
            if wait.recv_timeout(Duration::from_secs(first)) == Err(mpsc::RecvTimeoutError::Timeout) {
                tx.send(AppEvent::AiQuotaTick(generation));
            }
        });
    }
    pub fn wake(&mut self, id: u64, tx: &EventSender) -> bool {
        if self.timer.is_some() && self.generation == id {
            self.close();
            self.start(tx, false);
            return true;
        }
        if let Some(pin) = self.pin.as_ref()
            && self.pin_generation == id
            && (self.timer.is_none() || self.web != pin.web)
        {
            refresh(tx, pin.web, id, Some(pin.provider));
        }
        false
    }
    pub fn receive(&mut self, r: &Report) -> bool {
        let pinned = self.pin.as_ref().is_some_and(|p| p.provider == r.provider && p.web == r.web);
        if self.pin_timer.is_some() && pinned && r.generation == self.pin_generation {
            // The open view has its own, more frequent refresh.
            if self.timer.is_some() && self.web == r.web {
                return false;
            }
        } else if self.source_generation[r.web as usize] != r.generation {
            return false;
        } else {
            self.pending[r.web as usize][r.provider as usize] = false;
        }
        self.reports[r.web as usize][r.provider as usize] = Some(r.result.clone());
        (self.visible && self.web == r.web) || pinned
    }

    pub fn choose(&mut self, c: Choice, tx: &EventSender) {
        match c {
            Choice::Apps => {
                self.close();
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
            }
            Choice::Source(_) => {}
            Choice::Refresh => {
                self.start(tx, true);
            }
            Choice::Details(p) => {
                self.detail = Some(p);
                self.page = 0;
            }
            Choice::Back => self.detail = None,
            Choice::Period(m) => self.weekly = m == 10080,
            Choice::Page => self.page += 1,
            Choice::Usage(provider) => {
                crate::controls::system::open(provider.url());
                tx.send(AppEvent::CloseIsland);
            }
            Choice::Unpin => {
                self.pin = None;
                self.pin_timer = None;
            }
            Choice::Pin(provider, i) => {
                if let Some(Ok(s)) = self.get(provider)
                    && let Some(w) = s.limits.get(i)
                {
                    let pin = Pin {
                        provider,
                        web: self.web,
                        period: w.minutes,
                        group: w.label.clone(),
                    };
                    self.pin = (self.pin.as_ref() != Some(&pin)).then_some(pin);
                    self.watch_pin(tx);
                }
            }
        }
    }
    fn watch_pin(&mut self, tx: &EventSender) {
        self.pin_timer = None;
        let Some(pin) = self.pin.as_ref() else { return };
        let web = pin.web;
        let (stop, wait) = mpsc::channel();
        self.pin_timer = Some(stop);
        let tx = tx.clone();
        let generation = next_generation();
        self.pin_generation = generation;
        crate::net::spawn("quota-pin", move || {
            while wait.recv_timeout(Duration::from_secs(if web { 30 } else { 180 })) == Err(mpsc::RecvTimeoutError::Timeout) {
                tx.send(AppEvent::AiQuotaTick(generation));
            }
        });
    }

    fn get(&self, p: Provider) -> Option<&Result<Snapshot, Failure>> {
        self.reports[self.web as usize][p as usize].as_ref()
    }
    pub fn indicator(&self) -> Option<StripIndicator> {
        let pin = self.pin.as_ref()?;
        let s = self.reports[pin.web as usize][pin.provider as usize].as_ref()?.as_ref().ok()?;
        let w = s.limits.iter().find(|w| w.minutes == pin.period && w.label == pin.group)?;
        if s.expired(w, now()) {
            return None;
        }
        let code = match pin.provider {
            Provider::Codex => "CX",
            Provider::Claude => "CL",
            Provider::Antigravity => "AG",
        };
        Some(StripIndicator {
            glyph: '\u{E718}',
            color: color(pin.provider, w.left, false),
            badge: Some(format!("{code} {}", pct(w.left))),
        })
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

    pub fn draw(&self, p: &mut Painter, area: RectF, hits: &mut Vec<HitRegion>, brands: &mut Brands) -> Option<RectF> {
        let (x, y, width) = (area.x, area.y, area.w);
        let k = (width / 504.0).min(1.0);
        let btn = |offset: f32, w: f32| rect(x + offset * k, y, w * k, 25.0);
        button(p, hits, btn(0., 75.), tr("Assistants"), Choice::Apps, !self.visible);
        button(p, hits, btn(78., 87.), tr("AI quota"), Choice::Quota, self.visible);
        let body = rect(x, y + 31., width, area.h - 31.);
        if !self.visible {
            if let Some(pin) = self.pin.as_ref() {
                let source = if pin.web { tr("Web") } else { tr("App") };
                let s = format!("{} · {} · {}   ×", tr("Pinned"), pin.provider.name(), source);
                button(p, hits, rect(x + width - 216. * k, y, 216. * k, 25.), &s, Choice::Unpin, false);
            }
            return Some(body);
        }
        let shift = width - 504.0 * k;
        let right = |offset: f32, w: f32| rect(x + shift + offset * k, y, w * k, 25.0);
        button(p, hits, right(176., 72.), tr("App"), Choice::Source(false), !self.web);
        button(p, hits, right(251., 38.), tr("Web"), Choice::Source(true), self.web);
        if self.detail.is_none() {
            button(p, hits, right(299., 54.), tr("5 h"), Choice::Period(300), !self.weekly);
            button(p, hits, right(356., 54.), tr("7 d"), Choice::Period(10080), self.weekly);
        } else {
            button(p, hits, right(299., 111.), tr("Back"), Choice::Back, false);
        }
        let refresh = right(424., 80.);
        let busy = self.pending[self.web as usize].contains(&true);
        button(
            p,
            hits,
            refresh,
            if busy { tr("Checking…") } else { tr("Refresh") },
            Choice::Refresh,
            false,
        );
        if let Some(provider) = self.detail {
            self.details(p, body, hits, provider);
        } else {
            let h = body.h / 3.;
            for (i, provider) in PROVIDERS.into_iter().enumerate() {
                let r = rect(x, body.y + i as f32 * h, width, h - 3.);
                self.summary(p, r, hits, brands, provider);
            }
        }
        None
    }

    fn summary(&self, p: &mut Painter, r: RectF, hits: &mut Vec<HitRegion>, brands: &mut Brands, provider: Provider) {
        let (ink, soft) = (p.theme.text, p.theme.subtext);
        let (x, mid) = (r.x, r.y + r.h * 0.5);
        p.round_rect(r, 13., tint(ink, 15));
        let brand = match provider {
            Provider::Codex => Brand::Codex,
            Provider::Claude => Brand::Claude,
            Provider::Antigravity => Brand::Antigravity,
        };
        brands.draw(p, brand, rect(x + 10., mid - 13., 26., 26.));
        let start = (r.w * 0.36).min(183.);
        let name_rect = rect(x + 46., mid - 18., start - 49., 19.);
        let subtitle = rect(x + 46., mid + 2., start - 49., 15.);
        text(p, name_rect, provider.name(), 14., 650, ink, Align::Left);
        let report = self.get(provider);
        let t = now();
        let source = if self.web { tr("Web") } else { tr("App") };
        let line = match report {
            Some(Ok(s)) => format!("{} · {}", source, stamp(s.at, t.saturating_sub(s.at) > 86_400)),
            _ => source.to_owned(),
        };
        text(p, subtitle, &line, 11., 400, soft, Align::Left);
        let display = rect(x + start, r.y, r.w - start - 29., r.h);
        if let Some(Ok(s)) = report
            && let Some(w) = self.preferred(s, t)
        {
            draw_limit(p, display, provider, s, w, t, false);
        } else {
            let status = match report {
                Some(Err(e)) => problem(provider, self.web, *e),
                Some(Ok(_)) => tr("No data"),
                None => tr("Checking…"),
            };
            text(p, display, status, 12., 500, soft, Align::Right);
        }
        p.icon('\u{E76C}', rect(x + r.w - 26., r.y, 22., r.h), 11., soft);
        hit(hits, r, Choice::Details(provider));
    }

    fn details(&self, p: &mut Painter, r: RectF, hits: &mut Vec<HitRegion>, provider: Provider) {
        let (ink, soft) = (p.theme.text, p.theme.subtext);
        let (x, y) = (r.x, r.y);
        text(p, rect(x + 5., y, r.w * 0.36, 27.), provider.name(), 15., 650, ink, Align::Left);
        let usage = rect(x + r.w - 115., y + 1., 115., 25.);
        button(p, hits, usage, tr("Open usage"), Choice::Usage(provider), false);
        let s = match self.get(provider) {
            Some(Ok(s)) => s,
            other => {
                let message = match other {
                    Some(Err(e)) => problem(provider, self.web, *e),
                    _ => tr("Checking…"),
                };
                text(p, rect(x, y + 32., r.w, r.h - 32.), message, 14., 500, soft, Align::Center);
                return;
            }
        };
        let pages = s.limits.len().div_ceil(3).max(1);
        let page = self.page % pages;
        let more = if pages > 1 { 62. } else { 0. };
        let time = format!("{} · {}", tr("Updated"), stamp(s.at, false));
        text(
            p,
            rect(x + r.w * 0.3, y, r.w * 0.7 - 122. - more, 27.),
            &time,
            11.5,
            400,
            soft,
            Align::Right,
        );
        if pages > 1 {
            button(
                p,
                hits,
                rect(usage.x - more, y + 1., more - 4., 25.),
                &format!("{}/{} ›", page + 1, pages),
                Choice::Page,
                false,
            );
        }
        let count = (s.limits.len() - page * 3).clamp(1, 3);
        let h = (r.h - 31.) / count as f32;
        for (j, w) in s.limits.iter().skip(page * 3).take(3).enumerate() {
            let row = rect(x, y + 31. + j as f32 * h, r.w, h - 3.);
            p.round_rect(row, 10., tint(ink, 15));
            let start = (r.w * 0.31).min(152.);
            let countdown = w.reset.filter(|_| !s.expired(w, now()) && row.h >= 54.);
            let center = row.y + row.h / 2.;
            text(
                p,
                rect(x + 10., center - if countdown.is_some() { 18. } else { 10. }, start - 15., 20.),
                &window(w),
                13.,
                600,
                ink,
                Align::Left,
            );
            if let Some(reset) = countdown {
                text(
                    p,
                    rect(x + 10., center + 2., start - 15., 16.),
                    &soon(reset - now()),
                    11.5,
                    450,
                    soft,
                    Align::Left,
                );
            }
            draw_limit(p, rect(x + start, row.y, r.w - start - 39., row.h), provider, s, w, now(), true);
            let pin = rect(x + r.w - 35., row.y, 32., row.h);
            p.light_as(pin, 8.);
            let pinned = self
                .pin
                .as_ref()
                .is_some_and(|v| v.web == self.web && v.provider == provider && v.period == w.minutes && v.group == w.label);
            p.icon(
                if pinned { '\u{E840}' } else { '\u{E718}' },
                pin,
                13.,
                if pinned { p.theme.accent } else { soft },
            );
            hit(hits, pin, Choice::Pin(provider, j + page * 3));
        }
    }
}

fn draw_limit(p: &mut Painter, r: RectF, provider: Provider, s: &Snapshot, w: &Limit, t: i64, detail: bool) {
    let (ink, soft) = (p.theme.text, p.theme.subtext);
    let mid = r.y + r.h * 0.5;
    let old = s.expired(w, t);
    let paint = color(provider, w.left, ink.0 < 128);
    let width = r.w - 75.;
    let count = (width / 6.).clamp(8., 32.) as usize;
    let step = width / count as f32;
    for i in 0..count {
        let mark = rect(r.x + step * i as f32, mid - 13., step * 0.57, 10.);
        p.round_rect(mark, 1.8, tint(ink, 49));
        let fill = ((w.left as f32 / 100.) * count as f32 - i as f32).clamp(0., 1.);
        if !old && fill > 0. {
            p.round_rect(RectF { w: mark.w * fill, ..mark }, 1.7, paint);
        }
    }
    let desc = if old {
        tr("Out of date").to_string()
    } else if detail {
        format!(
            "{} · {}",
            tr("Reset"),
            w.reset.map(|v| stamp(v, true)).unwrap_or_else(|| "—".into())
        )
    } else if let Some(reset) = w.reset {
        format!("{}  ·  {}", window(w), soon(reset - t))
    } else {
        window(w)
    };
    text(p, rect(r.x, mid + 1., width + 4., 16.), &desc, 11., 450, soft, Align::Left);
    let value = if old { "—".into() } else { pct(w.left) };
    let label = rect(r.x + r.w - 69., mid - 20., 69., 24.);
    text(
        p,
        label,
        &value,
        19.,
        700,
        if !old && w.left <= 20. { paint } else { ink },
        Align::Right,
    );
    text(
        p,
        rect(label.x, mid + 3., label.w, 15.),
        tr("Remaining"),
        10.5,
        450,
        soft,
        Align::Right,
    );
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
        assert!(d.pin.is_none());
        assert!(d.pin_timer.is_none());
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
            3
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
                limits: vec![short, sample(10080, 31., t + 135000)],
            }));
        }
        for (name, detail) in [("quota", None), ("quota-details", Some(Provider::Codex))] {
            d.detail = detail;
            shot::tab_as(name, PanelId::Ai, |p, area, hits| {
                d.draw(p, area, hits, &mut Brands::default());
            });
        }
        crate::i18n::set(lang);
    }
}
