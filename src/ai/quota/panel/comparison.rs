//! An exact-period comparison. A missing window stays blank even when another
//! period is present. The pin uses the original index of the displayed group.
use super::*;

fn period(s: &Snapshot, minutes: u32, at: i64) -> Option<(usize, &Limit)> {
    s.limits
        .iter()
        .enumerate()
        .filter(|(_, w)| w.minutes == minutes && !s.expired(w, at))
        .min_by(|(_, a), (_, b)| a.left.total_cmp(&b.left))
}

impl Dashboard {
    pub(super) fn comparison(&self, p: &mut Painter, r: RectF, hits: &mut Vec<HitRegion>, brands: &mut Brands) {
        let (ink, soft) = (p.theme.text, p.theme.subtext);
        let at = now();
        let compact = r.h < 135.;
        let gap = if compact { 1. } else { 3. };
        let head = if compact { 15. } else { 20. };
        let step = (r.h - head + gap) / PROVIDERS.len() as f32;
        let who = (r.w * 0.235).clamp(104., 150.);
        let cell = (r.w - who) * 0.5;
        let when = (cell * 0.365).clamp(63., 89.);
        let clock = cell - 26. - when;
        let header = |p: &mut Painter, x: f32, width: f32, label: &str, align| {
            text(
                p,
                rect(x, r.y - 1., width, head),
                label,
                fit(p, label, 10.5, 600, width),
                600,
                soft,
                align,
            );
        };
        header(p, r.x + 10., who - 15., tr("Remaining"), Align::Left);
        for (j, period) in [tr("5 h"), tr("7 d")].into_iter().enumerate() {
            let x = r.x + who + j as f32 * cell;
            header(p, x + 4., clock - 4., period, Align::Center);
            let glyph = x + clock + (when - 56.) / 2.;
            p.icon('\u{E916}', rect(glyph, r.y - 1., 12., head), 9.5, soft);
            header(p, glyph + 14., 45., tr("Reset"), Align::Left);
        }
        for (i, provider) in PROVIDERS.into_iter().enumerate() {
            let row = rect(r.x, r.y + head + i as f32 * step, r.w, step - gap);
            let y = row.y;
            let h = row.h;
            let cy = y + h * 0.5;
            let snapshot = self.get(provider).and_then(|v| v.as_ref().ok());
            let windows = [300, 10080].map(|minutes| snapshot.and_then(|s| period(s, minutes, at)));
            let pinned = windows.iter().flatten().any(|(_, w)| self.is_pinned(provider, w));
            let paint = color(provider, 100., ink.0 < 128);
            hit(hits, row, Choice::Details(provider));
            let lifted = raised_card(p, row, paint, pinned);
            let cy = cy + lifted.y - row.y;
            let logo = (h - 3.).clamp(12., 18.);
            brands.draw(p, brand(provider), rect(row.x + 16. - logo * 0.5, cy - logo * 0.5, logo, logo));
            let label = if self.linked(provider) {
                format!("{} · {}", provider.name(), self.badge(provider))
            } else {
                provider.title().to_owned()
            };
            text(
                p,
                rect(row.x + 30., y, who - 33., h),
                &label,
                fit(p, &label, 12., 650, who - 33.),
                650,
                ink,
                Align::Left,
            );
            if windows.iter().all(Option::is_none) {
                let label = if snapshot.is_some_and(|s| s.limits.iter().any(|w| !s.expired(w, at))) {
                    tr("Open usage")
                } else {
                    self.status(provider)
                };
                text(p, rect(row.x + who, y, cell * 2., h), label, 11., 500, soft, Align::Center);
                p.icon('\u{E76C}', rect(r.x + r.w - 26., y, 24., h), 10., soft);
                continue;
            }
            for (j, window) in windows.into_iter().enumerate() {
                let x = row.x + who + j as f32 * cell;
                if j == 1 {
                    p.round_rect(rect(x - 0.5, cy - h * 0.29, 1., h * 0.58), 0.5, tint(ink, 29));
                }
                let Some((index, limit)) = window else {
                    text(p, rect(x, y, cell, h), "—", 12., 500, soft, Align::Center);
                    continue;
                };
                let hue = color(provider, limit.left, ink.0 < 128);
                self.glow(p, rect(x, lifted.y, cell, h), provider, limit, hue);
                let animated = self.animated(provider, limit);
                let pin = rect(x + cell - 25., y, 24., h);
                let bar = rect(x + 6., cy - 2.5, clock - 47., 5.);
                if limit.label.is_empty() {
                    meter(p, bar, hue, animated);
                } else {
                    // Group names can differ across periods on Antigravity.
                    let caption = if h >= 23. { cy - 11. } else { y };
                    let size = fit(p, &limit.label, 10., 600, bar.w + 3.);
                    text(
                        p,
                        rect(bar.x, caption, bar.w + 3., if h >= 23. { 12. } else { h }),
                        &limit.label,
                        size,
                        600,
                        soft,
                        Align::Center,
                    );
                    if h >= 23. {
                        meter(p, RectF { y: cy + 4., h: 3.5, ..bar }, hue, animated);
                    }
                }
                let selected = self.is_pinned(provider, limit);
                let percent = pct(animated);
                text(
                    p,
                    rect(x + clock - 40., y, 39., h),
                    &percent,
                    fit(p, &percent, 12., 700, 38.),
                    700,
                    hue,
                    Align::Center,
                );
                let reset = reset_stamp(limit, at);
                text(
                    p,
                    rect(x + clock, y, when, h),
                    &reset,
                    fit(p, &reset, 11., 550, when - 2.),
                    550,
                    soft,
                    Align::Center,
                );
                if selected && h >= 19. {
                    p.circle(pin.x + pin.w / 2., cy, 9., tint(hue, 32));
                }
                pin_icon(p, pin, hue, selected);
                hit(hits, pin, Choice::Pin(provider, index));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::painter::shot;

    #[test]
    fn comparison_pins_exact_fresh_group_and_never_promotes_weekly_to_session() {
        let t = now();
        let mut d = Dashboard {
            visible: true,
            web: true,
            ..Default::default()
        };
        let (tx, _) = EventSender::new(Default::default());
        d.choose(Choice::Period(0), &tx);
        let sample = |minutes, left, label: &str, delta| Limit {
            minutes,
            left,
            label: label.into(),
            reset: Some(t + delta),
        };
        d.reports[1][Provider::Gemini as usize] = Some(Ok(Snapshot::new(vec![sample(10080, 63., "", 300)])));
        d.reports[1][Provider::Antigravity as usize] = Some(Ok(Snapshot::new(vec![
            sample(300, 0., "Old", -1),
            sample(10080, 0., "", 300),
            sample(300, 17., "Gemini", 300),
            sample(300, 9., "Claude/GPT", 300),
        ])));
        let mut hits = vec![];
        shot::take("quota-comparison", 504, 198, |p| {
            d.draw(p, rect(0., 0., 504., 198.), &mut hits, &mut Brands::default());
        });
        let mut pins = vec![];
        for hit in &hits {
            if let Action::Quota(Choice::Pin(provider, index)) = hit.action {
                let r = hit.rect;
                let actual = crate::ui::hit::hit_test(&hits, r.x + r.w / 2., r.y + r.h / 2.).unwrap();
                assert!(matches!(actual.action, Action::Quota(Choice::Pin(p,i)) if p == provider && i == index));
                pins.push((provider, index));
            }
        }
        assert_eq!(pins, [(Provider::Antigravity, 3), (Provider::Antigravity, 1), (Provider::Gemini, 0)]);
        d.choose(Choice::Pin(Provider::Antigravity, 1), &tx);
        assert_eq!(d.indicator().unwrap().badge.as_deref(), Some("AG 0%"));
        d.choose(Choice::Details(Provider::Gemini), &tx);
        d.choose(Choice::Back, &tx);
        assert!(d.both);
        d.choose(Choice::Period(10080), &tx);
        assert!(d.weekly && !d.both);
    }
}
