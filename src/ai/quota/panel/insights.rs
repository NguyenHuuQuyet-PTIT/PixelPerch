//! Local rollups, period-specific warnings and short animations. Raw
//! snapshots, credentials, page text and account identifiers are never logged.
use super::*;
use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};
use std::{io, path::Path};

const RETAIN: i32 = 30;
const CAP: usize = 128;
const MAX_FILE: u64 = 192 * 1024;
pub(crate) const FILE: &str = "quota-dashboard.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub(super) enum Source {
    App,
    Visible,
    Profile,
    Shared,
    Web,
}

fn source(web: bool, mode: Mode) -> Source {
    if web {
        return Source::Web;
    }
    match mode {
        Mode::Shared => Source::Shared,
        Mode::Profile => Source::Profile,
        Mode::Visible => Source::Visible,
        Mode::Local => Source::App,
    }
}

fn day(at: i64) -> i32 {
    DateTime::from_timestamp(at, 0).map_or(0, |t| t.with_timezone(&Local).num_days_from_ce())
}

fn day_label(n: i32) -> String {
    NaiveDate::from_num_days_from_ce_opt(n).map(|d| d.format("%d/%m").to_string()).unwrap_or_default()
}

#[derive(Clone, Serialize, Deserialize)]
struct Series {
    provider: Provider,
    source: Source,
    minutes: u32,
    label: String,
    at: i64,
    left: f64,
    reset: Option<i64>,
    warned: u8,
    // Highest observed usage of this exact window on each local date.
    days: Vec<(i32, f32)>,
}

#[derive(Default, Clone, Serialize, Deserialize)]
struct Data {
    pins: Vec<(Pin, Mode)>,
    series: Vec<Series>,
}

/// The portable file only carries pins and daily peaks. A reading, reset
/// deadline or alert state belongs to the account on the original PC.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Archive {
    pins: Vec<(Pin, Mode)>,
    series: Vec<History>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct History {
    provider: Provider,
    source: Source,
    minutes: u32,
    label: String,
    days: Vec<(i32, f32)>,
}

fn valid_window(provider: Provider, source: Source, minutes: u32, label: &str) -> bool {
    // Local tools can report windows that a browser cannot.
    if matches!(source, Source::App | Source::Visible) {
        match provider {
            Provider::Codex => return if minutes == 0 { matches!(label, "#1" | "#2") } else { label.is_empty() },
            Provider::Antigravity if minutes == 0 => return matches!(label, "Gemini" | "Claude/GPT"),
            _ => {}
        }
    }
    label.len() <= 64 && crate::ai::quota::bridge::valid(provider, &[
        Limit { minutes, label: label.into(), left: 0., reset: None },
    ])
}

impl Archive {
    pub(crate) fn collect(dir: &Path) -> io::Result<Self> {
        let file = dir.join(FILE);
        let invalid = || io::Error::new(io::ErrorKind::InvalidData, "invalid quota history");
        if file.metadata().is_ok_and(|m| m.len() > MAX_FILE) {
            return Err(invalid());
        }
        let data: Data = crate::kept::try_load(&file)?;
        let mut archive = Self {
            pins: data.pins,
            series: data.series.into_iter().map(|s| History {
                provider: s.provider, source: s.source, minutes: s.minutes, label: s.label, days: s.days,
            }).collect(),
        };
        if !archive.valid() {
            return Err(invalid());
        }
        // The AI tab can be switched off, so no regular pruning is guaranteed.
        let today = day(now());
        archive.series.retain_mut(|s| {
            s.days.retain(|&(d, _)| (today - RETAIN + 1..=today).contains(&d));
            !s.days.is_empty()
        });
        Ok(archive)
    }

    pub(crate) fn valid(&self) -> bool {
        self.pins.len() <= PROVIDERS.len() && self.series.len() <= CAP
            && self.pins.iter().enumerate().all(|(i, (p, mode))| {
                valid_window(p.provider, source(p.web, *mode), p.period, &p.group)
                    && !self.pins[..i].iter().any(|(q, _)| q.provider == p.provider)
            })
            && self.series.iter().enumerate().all(|(i, s)| {
                valid_window(s.provider, s.source, s.minutes, &s.label)
                    && !self.series[..i].iter().any(|other| other.provider == s.provider
                        && other.source == s.source && other.minutes == s.minutes && other.label == s.label)
                    && s.days.len() <= RETAIN as usize
                    && s.days.iter().enumerate().all(|(j, &(d, value))| {
                        NaiveDate::from_num_days_from_ce_opt(d).is_some()
                            && (0.0..=100.).contains(&value)
                            && !s.days[..j].iter().any(|&(date, _)| date == d)
                    })
            })
    }

    pub(crate) fn put(&self, dir: &Path) -> io::Result<()> {
        if !self.valid() {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "invalid quota backup"));
        }
        let mut data = Data {
            pins: self.pins.clone(),
            series: self.series.iter().map(|s| Series {
                provider: s.provider, source: s.source, minutes: s.minutes, label: s.label.clone(),
                at: 0, left: 0., reset: None, warned: 0, days: s.days.clone(),
            }).collect(),
        };
        data.prune(now());
        crate::kept::save(&dir.join(FILE), &data)
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct Change {
    reset: bool,
    low: bool,
    dirty: bool,
}

impl Series {
    fn new(provider: Provider, source: Source, w: &Limit) -> Self {
        Self {
            provider,
            source,
            minutes: w.minutes,
            label: w.label.clone(),
            at: 0,
            left: w.left,
            reset: None,
            warned: 0,
            days: vec![],
        }
    }

    fn same(&self, provider: Provider, source: Source, w: &Limit) -> bool {
        self.provider == provider && self.source == source && self.minutes == w.minutes && self.label == w.label
    }

    fn accept(&mut self, at: i64, w: &Limit, pinned: bool) -> Change {
        if at < self.at || w.reset.is_some_and(|r| r <= at) || !(0.0..=100.).contains(&w.left) {
            return Change::default();
        }
        // A time correction before the deadline, a rounded countdown, or
        // a recovery of a few percent is not evidence of a reset.
        let reset = self.reset.is_some_and(|old| old <= at) && w.reset.is_some_and(|new| new > at);
        let prev = self.warned;
        if reset || (self.reset.is_none() && w.reset.is_none() && w.left > 20.) {
            self.warned = 0;
        }
        let level = match w.left {
            v if v <= 5. => 3,
            v if v <= 10. => 2,
            v if v <= 20. => 1,
            _ => 0,
        };
        // If the first sample crosses multiple thresholds, report the most
        // severe one once, even across launches or an outage.
        let low = pinned && level > self.warned;
        if low {
            self.warned = level;
        }
        let date = day(at);
        let usage = (100. - w.left) as f32;
        let mut dirty = prev != self.warned || self.left != w.left || reset || self.reset != w.reset && w.reset.is_some();
        if let Some((_, high)) = self.days.iter_mut().find(|(d, _)| *d == date) {
            dirty |= *high < usage;
            *high = high.max(usage);
        } else {
            self.days.push((date, usage));
            dirty = true;
        }
        self.at = at;
        self.left = w.left;
        self.reset = w.reset.or(self.reset);
        Change { reset, low, dirty }
    }
}

impl Data {
    fn prune(&mut self, at: i64) -> bool {
        let today = day(at);
        let mut changed = false;
        self.series.retain_mut(|s| {
            let n = s.days.len();
            s.days.retain(|&(d, value)| (today-RETAIN+1..=today).contains(&d) && (0.0..=100.).contains(&value));
            s.days.truncate(RETAIN as usize);
            let keep = s.label.len() <= 64 && !s.days.is_empty()
                && (0.0..=100.).contains(&s.left) && s.at <= at + 60;
            changed |= !keep || n != s.days.len();
            keep
        });
        self.series.truncate(CAP);
        self.pins.retain(|(pin, _)| pin.group.len() <= 64);
        self.pins.truncate(PROVIDERS.len());
        changed
    }
}

struct Tween {
    series: usize,
    since: Instant,
    from: f64,
    reset: bool,
}

impl Tween {
    fn alive(&self) -> bool {
        self.since.elapsed().as_millis() < if self.reset { 680 } else { 260 }
    }
    fn value(&self, to: f64) -> f64 {
        let x = (self.since.elapsed().as_secs_f64() / 0.26).min(1.);
        to + (self.from - to) * (1. - x).powi(3)
    }
}

#[derive(Default)]
pub(super) struct Insights {
    data: Data,
    saver: crate::kept::Saver,
    tx: Option<EventSender>,
    tweens: Vec<Tween>,
    days: u8,
    chart: usize,
    selected: u8,
    clearing: Option<(Provider, Source)>,
}

impl Drop for Insights {
    fn drop(&mut self) {
        let _ = self.saver.wait();
    }
}

impl Insights {
    pub(super) fn attach(&mut self, tx: &EventSender) -> Vec<(Pin, Mode)> {
        self.tx = Some(tx.clone());
        let path = crate::config::data_dir().join(FILE);
        if path.metadata().is_ok_and(|m| m.len() <= MAX_FILE) {
            self.data = crate::kept::try_load(&path).unwrap_or_default();
            if self.data.prune(now()) {
                self.save();
            }
        }
        self.data.pins.clone()
    }

    fn save(&mut self) {
        if self.tx.is_none() {
            return;
        }
        let copy = self.data.clone();
        if let Err(err) = self.saver.start(move || {
            crate::kept::save(&crate::config::data_dir().join(FILE), &copy)
        }) {
            crate::log::debug(&format!("quota history: {err}"));
        }
    }

    pub(super) fn save_pins(&mut self, pins: Vec<(Pin, Mode)>) {
        if self.data.pins != pins {
            self.data.pins = pins;
            self.save();
        }
    }

    pub(super) fn observe(&mut self, id: Provider, web: bool, mode: Mode, s: &Snapshot, pin: Option<&Pin>, open: bool) {
        let current = now();
        let source = source(web, mode);
        let mut dirty = self.data.prune(current);
        if dirty {
            self.tweens.clear();
        }
        self.tweens.retain(Tween::alive);
        for w in &s.limits {
            if s.expired(w, current) || w.label.len() > 64 || !(0.0..=100.).contains(&w.left) {
                continue;
            }
            let pinned = pin.is_some_and(|pin| pin.matches(w));
            let series = &mut self.data.series;
            let i = match series.iter().position(|entry| entry.same(id, source, w)) {
                Some(i) => i,
                None if series.len() < CAP => {
                    series.push(Series::new(id, source, w));
                    series.len() - 1
                }
                None => continue,
            };
            let entry = &mut series[i];
            // A restored series has no live value to animate from.
            let before = if entry.at == 0 { w.left } else { entry.left };
            let change = entry.accept(s.at, w, pinned);
            dirty |= change.dirty;
            if open && crate::motion::enabled() && (change.reset || before != entry.left) {
                self.tweens.retain(|t| t.series != i);
                self.tweens.push(Tween { series: i, since: Instant::now(), from: before, reset: change.reset });
            }
            if pinned && (change.reset || change.low) && let Some(tx) = &self.tx {
                let title = if change.reset { tr("Quota reset") } else { tr("Low quota") };
                let origin = match source {
                    Source::Profile => tr("Profile"),
                    Source::Web | Source::Shared => tr("Web"),
                    _ => tr("App"),
                };
                tx.send(AppEvent::QuotaAlert(
                    format!("{} · {title}", id.name()),
                    format!("{origin} · {} · {} {}", window(w), tr("Remaining"), pct(w.left)),
                ));
            }
        }
        if dirty {
            self.save();
        }
    }

    pub(super) fn rest(&mut self) {
        self.tweens.clear();
        self.clearing = None;
    }

    pub(super) fn moving(&self) -> bool {
        crate::motion::enabled() && self.tweens.iter().any(Tween::alive)
    }

    pub(super) fn toggle_chart(&mut self) {
        if self.days > 0 {
            self.close_chart();
        } else {
            self.days = 7;
        }
    }

    pub(super) fn select_range(&mut self, days: u8) {
        self.days = if days == 30 { 30 } else { 7 };
        self.selected = 0;
        self.clearing = None;
    }

    pub(super) fn next_chart(&mut self) {
        self.chart = self.chart.wrapping_add(1);
        self.selected = 0;
        self.clearing = None;
    }

    pub(super) fn select_day(&mut self, day: u8) {
        self.selected = day.min(self.days.saturating_sub(1));
        self.clearing = None;
    }

    pub(super) fn clear_history(&mut self, id: Provider, source: Source) {
        if self.days == 0 {
            return;
        }
        // The App view can switch between Web and a live local reading
        // while this chart is open. Confirm only the original deletion.
        if self.clearing != Some((id, source)) {
            self.clearing = Some((id, source));
            return;
        }
        self.close_chart();
        self.tweens.clear();
        self.data.series.retain(|s| s.provider != id || s.source != source);
        self.save();
    }

    pub(super) fn close_chart(&mut self) {
        self.days = 0;
        self.selected = 0;
        self.chart = 0;
        self.clearing = None;
    }
}

impl Dashboard {
    pub(super) fn channel(&self, id: Provider) -> Source {
        source(self.web || self.web_available(id), self.modes[id as usize])
    }

    fn tween(&self, id: Provider, limit: &Limit) -> Option<&Tween> {
        if !crate::motion::enabled() || !self.web && self.imported[id as usize].is_some() {
            return None;
        }
        self.insights.tweens.iter().find(|t| t.alive()
            && self.insights.data.series.get(t.series).is_some_and(|s| s.same(id, self.channel(id), limit)))
    }

    pub(super) fn animated(&self, id: Provider, w: &Limit) -> f64 {
        self.tween(id, w).map_or(w.left, |t| t.value(w.left))
    }

    pub(super) fn glow(&self, p: &mut Painter, area: RectF, id: Provider, w: &Limit, color: Rgba) {
        if let Some(t) = self.tween(id, w).filter(|t| t.reset) {
            let progress = (t.since.elapsed().as_secs_f32() / 0.68).min(1.);
            let pulse = (progress * std::f32::consts::PI).sin().max(0.);
            let radius = if area.h < 48. { 8. } else { 13. };
            p.round_rect(area.inset(1.), radius, tint(color, (31. * pulse) as u8));
            p.round_rect_stroke(area.inset(1.), radius, 1.75, tint(color, (210. * pulse) as u8));
        }
    }

    pub(super) fn chart_open(&self) -> bool {
        self.insights.days > 0
    }

    pub(super) fn chart(&self, p: &mut Painter, area: RectF, hits: &mut Vec<HitRegion>, id: Provider) {
        let ins = &self.insights;
        let (ink, soft) = (p.theme.text, p.theme.subtext);
        let hue = color(id, 100., ink.0 < 128);
        card(p, area, hue, false);
        let items = || ins.data.series.iter().filter(|s| s.provider == id && s.source == self.channel(id));
        let count = items().count();
        let Some(series) = items().nth(ins.chart % count.max(1)) else {
            text(p, area, tr("No history for this source yet"), 12., 550, soft, Align::Center);
            return;
        };
        let compact = area.h < 108.;
        let (x, y) = (area.x + 10., area.y + if compact { 3. } else { 7. });
        let right = area.x + area.w - 10.;
        let slot = |x, w| rect(x, y, w, 21.);
        let title = window(&Limit { minutes: series.minutes, label: series.label.clone(), reset: None, left: 0. });
        let days = ins.days;
        let mut next = title;
        if count > 1 {
            next.push_str(&format!("  {}/{} ›", ins.chart % count + 1, count));
        }
        let group = (area.w * 0.32).min(163.);
        button(p, hits, slot(x, group), &next, Choice::HistoryNext, false);
        button(p, hits, slot(right - 205., 49.), tr("7 d"), Choice::HistoryDays(7), days == 7);
        button(p, hits, slot(right - 152., 56.), tr("30 d"), Choice::HistoryDays(30), days == 30);
        let confirming = ins.clearing == Some((id, self.channel(id)));
        let clear = if confirming { tr("Confirm clear") } else { tr("Clear history") };
        button(p, hits, slot(right - 92., 92.), clear, Choice::ClearHistory, confirming);

        let day = day(now());
        let selected = day - i32::from(ins.selected);
        let high = |date| series.days.iter().find_map(|&(d, v)| (d == date).then_some(v));
        let caption = format!("{} · {}  {}", tr("Daily peak used"), day_label(selected),
            high(selected).map_or_else(|| "—".into(), |v| pct(f64::from(v))));
        let footer = area.y + area.h - if compact { 17. } else { 22. };
        text(p, rect(x, footer, right-x, 16.), &caption, 11., 600, ink, Align::Center);
        let chart = rect(x, y + 24., right-x, footer - y - 27.);
        let step = chart.w / f32::from(days);
        let w = (step * 0.62).clamp(2., 28.);
        let bottom = chart.y + chart.h;
        p.round_rect(rect(x, bottom - 1., chart.w, 1.), 0.5, tint(soft, 42));
        if !compact {
            p.round_rect(rect(x, chart.y + chart.h / 2., chart.w, 1.), 0.5, tint(soft, 22));
        }
        for i in 0..days {
            let ago = days - i - 1;
            let date = day - i32::from(ago);
            let column = rect(x + step * f32::from(i), chart.y, step, chart.h);
            let cx = column.x + step / 2.;
            if ago == ins.selected {
                p.round_rect(column.inset(1.), 5., tint(hue, 22));
            }
            if let Some(usage) = high(date) {
                let height = (chart.h * usage / 100.).clamp(2., chart.h.max(2.));
                let ink = color(id, 100. - f64::from(usage), p.theme.text.0 < 128);
                p.round_rect(rect(cx - w/2., bottom - height, w, height), (height/2.).min(4.),
                    tint(ink, if ago == ins.selected { 255 } else { 180 }));
            } else {
                p.circle(cx, bottom - 2., 1.25, tint(soft, 84));
            }
            hit(hits, column, Choice::HistoryDay(ago));
            p.light_as(column, 5.);
        }
    }
}

#[cfg(test)]
impl Insights {
    // Only used by the ignored screenshot test. No clocks, browser profiles
    // or saved readings are touched to manufacture the demonstration dates.
    pub(super) fn example_history(&mut self, at: i64) {
        let samples = [
            37., 42., 61., 78., 90., 64., 55., 40., 22., 50.,
            70., 65., 82., 60., 44., 39., 73., 63., 81., 62.,
            47., 56., 65., 47., 61., 82., 54., 71., 38., 28.,
        ];
        let today = day(at);
        self.data.series = [300, 10080].map(|minutes| Series {
            provider: Provider::Codex, source: Source::App, minutes,
            label: String::new(), at, left: 72., reset: None, warned: 0,
            days: samples.iter().enumerate().map(|(i, &percent)| (today - 29 + i as i32, percent)).collect(),
        }).to_vec();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::painter::shot;

    fn value(left: f64, deadline: Option<i64>) -> Limit {
        Limit { minutes: 300, label: String::new(), left, reset: deadline }
    }

    #[test]
    fn warnings_observe_the_actual_boundary_and_survive_a_restart() {
        let at = now();
        let reset = at + 200;
        let window = |left| value(left, Some(reset));
        let mut s = Series::new(Provider::Claude, Source::Web, &window(70.));
        for (i, (left, expected)) in [
            (70., false), (20., true), (15., false), (21., false), (19., false),
            (10., true), (10., false), (5., true), (0., false)
        ].into_iter().enumerate() {
            let change = s.accept(at + i as i64, &window(left), true);
            assert_eq!(change.low, expected);
            assert!(!change.reset);
        }
        let bytes = serde_json::to_vec(&s).unwrap();
        let mut s: Series = serde_json::from_slice(&bytes).unwrap();
        assert!(!s.accept(reset - 1, &window(1.), true).low);
        assert_eq!(s.accept(reset, &window(20.), true), Change::default());
        // The provider has reported a new period, without a fabricated 100%.
        let next = value(81., Some(reset + 18_000));
        assert!(s.accept(reset + 1, &next, true).reset);
        assert!(!s.accept(reset + 2, &next, true).reset);
        assert!(s.accept(reset + 3, &value(4., next.reset), true).low);
        assert_eq!(s.warned, 3);
        assert_eq!(s.accept(at, &window(95.), true), Change::default());
        assert_eq!(s.left, 4.);
    }

    #[test]
    fn partial_resets_and_a_floating_deadline_do_not_generate_phantom_notifications() {
        let at = now();
        let w = value(80., Some(at + 200));
        let mut s = Series::new(Provider::Codex, Source::App, &w);
        s.accept(at, &w, false);
        assert!(!s.accept(at + 20, &value(5., Some(at + 220)), false).low);
        assert!(!s.accept(at + 205, &value(95., Some(at + 220)), true).reset);
        assert!(!s.accept(at + 220, &value(83., None), true).reset);
        assert!(s.accept(at + 225, &value(65., Some(at + 300)), true).reset);
        assert!(!s.accept(at + 226, &value(65., Some(at + 301)), true).reset);
    }

    #[test]
    fn thirty_days_of_peaks_preserve_missing_dates_and_do_not_mix_sources() {
        let at = now();
        let mut d = Data::default();
        let mut s = Series::new(Provider::Codex, Source::App, &value(80., None));
        s.accept(at - 50 * 86400, &value(1., None), false);
        s.accept(at - 2 * 86400, &value(20., None), false);
        s.accept(at, &value(75., None), false);
        s.accept(at, &value(30., None), false);
        s.accept(at, &value(85., None), false);
        d.series.push(s);
        assert!(d.prune(at));
        let s = &d.series[0];
        assert_eq!(s.days.len(), 2);
        assert_eq!(s.days[1], (day(at), 70.));
        assert!(!s.same(Provider::Codex, Source::Web, &value(80., None)));
        assert!(!s.same(Provider::Claude, Source::App, &value(80., None)));
        assert!(!s.same(Provider::Codex, Source::App, &Limit { minutes:10080, ..value(80., None) }));
        assert!(d.prune(at + 35 * 86400));
        assert!(d.series.is_empty());
    }

    #[test]
    fn motion_stops_after_a_short_transition_and_never_runs_on_a_collapsed_update() {
        let mut ins = Insights::default();
        let observe = |ins: &mut Insights, left, open| {
            ins.observe(Provider::Gemini, true, Mode::Local, &Snapshot::new(vec![value(left, None)]), None, open);
        };
        observe(&mut ins, 60., true);
        observe(&mut ins, 40., false);
        assert!(ins.tweens.is_empty());
        observe(&mut ins, 15., true);
        if crate::motion::enabled() {
            let tween = ins.tweens.last_mut().unwrap();
            assert!((15.0..=40.).contains(&tween.value(15.)));
            tween.since -= Duration::from_secs(2);
            assert_eq!(tween.value(15.), 15.);
            assert!(!ins.moving());
        }
        ins.rest();
        assert!(ins.tweens.is_empty());
    }

    #[test]
    fn pinning_an_already_low_web_fallback_checks_the_selected_period_immediately() {
        let (tx, _) = EventSender::new(Default::default());
        let id = Provider::Gemini;
        let mut d = Dashboard { visible: true, ..Default::default() };
        d.receive(&Report { provider: id, web: false, generation: 0, result: Err(Failure::Missing) });
        let report = Report {
            provider: id, web: true, generation: 0,
            result: Ok(Snapshot::new(vec![value(4., None), Limit { minutes: 10080, ..value(9., None) }])),
        };
        d.receive(&report);
        assert!(d.insights.data.series.iter().all(|s| s.warned == 0));
        d.choose(Choice::Pin(id, 1), &tx);
        assert_eq!(d.insights.data.series[0].warned, 0);
        assert_eq!(d.insights.data.series[1].warned, 2);
        assert!(!d.pending[1].contains(&true));
        d.choose(Choice::Unpin, &tx);
        assert!(!d.insights.data.series[1].accept(now(), &Limit { minutes: 10080, ..value(9., None) }, true).low);
    }

    #[test]
    fn a_web_clear_confirmation_never_deletes_a_newly_available_local_source() {
        let (tx, _) = EventSender::new(Default::default());
        let id = Provider::Codex;
        let mut d = Dashboard { visible: true, detail: Some(id), ..Default::default() };
        let report = |web, result| Report { provider: id, web, generation: 0, result };
        d.receive(&report(false, Err(Failure::Missing)));
        d.receive(&report(true, Ok(Snapshot::new(vec![value(55., None)]))));
        d.choose(Choice::History, &tx);
        d.choose(Choice::ClearHistory, &tx);
        assert!(d.insights.clearing == Some((id, Source::Web)));
        d.receive(&report(false, Ok(Snapshot::new(vec![value(45., None)]))));
        d.choose(Choice::ClearHistory, &tx);
        assert_eq!(d.insights.data.series.len(), 2);
        assert!(d.insights.clearing == Some((id, Source::App)));
        d.collapse(&tx);
        assert!(d.insights.clearing.is_none());
        assert!(d.chart_open());
        d.choose(Choice::ClearHistory, &tx);
        d.choose(Choice::ClearHistory, &tx);
        assert_eq!(d.insights.data.series.len(), 1);
        assert!(d.insights.data.series[0].source == Source::Web);
    }

    #[test]
    fn both_chart_ranges_draw_inside_the_smallest_panel_and_keep_every_day_clickable() {
        let (tx, _) = EventSender::new(Default::default());
        let id = Provider::Gemini;
        let mut d = Dashboard { visible:true, web:true, detail:Some(id), ..Default::default() };
        let report = Report {
            provider:id, web:true, generation:0,
            result: Ok(Snapshot::new(vec![value(15., None), Limit { minutes:10080, ..value(79., None) }])),
        };
        d.receive(&report);
        // The browser can be closed or signed out. History must still open
        // with gaps for days when no authorized readings were available.
        d.reports[1][id as usize] = Some(Err(Failure::Missing));
        for (width, height) in [(456., 138.), (704., 338.)] {
            d.insights.close_chart();
            let mut hits = Vec::new();
            shot::take("quota-history-offline", width as u32, height as u32, |p| {
                d.draw(p, rect(0., 0., width, height), &mut hits, &mut Brands::default());
            });
            let history = hits.iter().find(|hit| matches!(hit.action, Action::Quota(Choice::History))).unwrap().rect;
            let target = crate::ui::hit::hit_test(&hits, history.x + history.w/2., history.y + history.h/2.).unwrap();
            assert!(matches!(target.action, Action::Quota(Choice::History)));
            d.choose(Choice::History, &tx);
            for days in [7, 30] {
                d.choose(Choice::HistoryDays(days), &tx);
                let mut hits = Vec::new();
                shot::take("quota-history", width as u32, height as u32, |p| {
                    d.draw(p, rect(0., 0., width, height), &mut hits, &mut Brands::default());
                });
                let mut columns = 0;
                for h in &hits {
                    let r = h.rect;
                    assert!(r.x >= 0. && r.y >= 0. && r.x + r.w <= width + 0.01 && r.y + r.h <= height + 0.01);
                    if let Action::Quota(Choice::HistoryDay(day)) = h.action {
                        let target = crate::ui::hit::hit_test(&hits, r.x + r.w * 0.5, r.y + r.h * 0.5).unwrap();
                        assert!(matches!(target.action, Action::Quota(Choice::HistoryDay(id)) if day == id));
                        columns += 1;
                    }
                }
                assert_eq!(columns, days);
            }
        }
        d.choose(Choice::ClearHistory, &tx);
        assert_eq!(d.insights.data.series.len(), 2);
        d.choose(Choice::HistoryNext, &tx);
        d.choose(Choice::ClearHistory, &tx);
        assert_eq!(d.insights.data.series.len(), 2);
        d.insights.data.series.push(Series::new(id, Source::App, &value(30., None)));
        d.choose(Choice::ClearHistory, &tx);
        assert_eq!(d.insights.data.series.len(), 1);
        assert!(d.insights.data.series[0].source == Source::App);
    }
}
