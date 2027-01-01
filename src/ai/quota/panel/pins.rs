//! One stable period per provider. Collapsing replaces the open dashboard
//! subscription with one cancellable wait shared by all pinned sources.
use super::*;
use crate::ai::quota::listener::{self, Wake};

impl Pin {
    pub(super) fn matches(&self, limit: &Limit) -> bool {
        self.period == limit.minutes && self.group == limit.label
    }
}

impl Dashboard {
    pub(crate) fn restore(&mut self, tx: &EventSender) {
        let saved = self.insights.attach(tx);
        if saved.is_empty() {
            return;
        }
        // A pin saved for an app profile must never silently start the local
        // tool after the configuration changes while PixelPerch is closed.
        let cfg = match std::fs::read_to_string(crate::config::config_path()) {
            Ok(s) => match crate::config::parse(&s) {
                Ok(cfg) => cfg.ai,
                Err(_) => return,
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => AiCfg::default(),
            Err(_) => return,
        };
        self.configure(&cfg);
        for (pin, mode) in saved {
            if (pin.web || mode == self.modes[pin.provider as usize])
                && !self.pins.iter().any(|other| pin.provider == other.provider)
            {
                self.pins.push(pin);
            }
        }
        if let Some(pin) = self.pins.first() {
            self.visible = true;
            self.web = pin.web;
            self.weekly = pin.period == 10080;
            self.source_generation = [next_generation(), next_generation()];
            self.watch_pin(tx);
            self.read_pins(tx);
        }
    }

    pub(super) fn manual_pin(&self, pin: &Pin) -> bool {
        !pin.web && self.imported[pin.provider as usize].is_some()
    }

    pub(super) fn save_pins(&mut self) {
        // An explicit clipboard import is scoped to this session.
        let saved = self.pins.iter().filter(|pin| !self.manual_pin(pin))
            .map(|pin| (pin.clone(), self.modes[pin.provider as usize])).collect();
        self.insights.save_pins(saved);
    }

    pub(super) fn pins_changed(&mut self, tx: &EventSender) {
        self.save_pins();
        if self.timer.is_none() {
            self.watch_pin(tx);
        }
    }

    pub(super) fn toggle_pin(&mut self, provider: Provider, index: usize, tx: &EventSender) {
        let Some(Ok(s)) = self.get(provider) else { return };
        let Some(w) = s.limits.get(index) else { return };
        let pin = Pin {
            provider,
            web: self.web || self.web_available(provider),
            period: w.minutes,
            group: w.label.clone(),
        };
        let remove = self.pins.contains(&pin);
        if !remove && s.expired(w, now()) {
            return;
        }
        self.pins.retain(|other| other.provider != provider);
        self.pin_read[provider as usize] = None;
        if !remove {
            self.pins.push(pin);
            self.pins.sort_unstable_by_key(|pin| pin.provider as usize);
        }
        self.pins_changed(tx);
    }

    fn local_interval() -> u64 {
        if crate::motion::saving() { 300 } else { 180 }
    }

    fn read_pins(&mut self, tx: &EventSender) {
        let at = now();
        let mut enabled = [[false; PROVIDERS.len()]; 2];
        for index in 0..self.pins.len() {
            let pin = &self.pins[index];
            let (provider, web) = (pin.provider, pin.web);
            let i = provider as usize;
            if self.manual_pin(pin)
                || self.pending[web as usize][i] && at.abs_diff(self.reset_seen[web as usize][i]) < 60
            {
                continue;
            }
            // The browser may reconnect or a second pin may reset early.
            // Neither should relaunch a CLI that has just returned.
            if self.modes[i].feed(web).is_none()
                && self.pin_read[i].is_some_and(|last| last.elapsed().as_secs() < Self::local_interval())
                && !self.next_reset(provider, web).is_some_and(|t| t <= at)
            {
                continue;
            }
            self.pin_read[i] = Some(Instant::now());
            self.begin_read(provider, web, at);
            enabled[web as usize][i] = true;
        }
        // All Web pins in a profile share a single short-lived worker.
        for (slot, services) in enabled.into_iter().enumerate() {
            refresh(tx, slot == 1, self.source_generation[slot], services, self.modes, false);
        }
    }

    pub(super) fn wake_pins(&mut self, tx: &EventSender) {
        self.pin_timer = None;
        if self.pins.iter().all(|pin| self.manual_pin(pin)) {
            if self.pins.len() > 1 && self.indicator().is_some() {
                self.watch_pin(tx);
            }
            return;
        }
        self.read_pins(tx);
        self.watch_pin(tx);
    }

    pub(super) fn watch_pin(&mut self, tx: &EventSender) {
        self.pin_timer = None;
        if self.pins.is_empty() {
            return;
        }
        let sources: Vec<_> = self.pins.iter().filter(|pin| !self.manual_pin(pin)).map(|pin| {
            (pin.provider, self.modes[pin.provider as usize].feed(pin.web))
        }).collect();
        let mut interval = 900;
        for &(provider, feed) in &sources {
            let seconds = if feed.is_some() {
                Self::interval(true)
            } else {
                let elapsed = self.pin_read[provider as usize].map_or(0, |t| t.elapsed().as_secs());
                Self::local_interval().saturating_sub(elapsed).max(1)
            };
            interval = interval.min(seconds);
        }
        let feeds: Vec<_> = self.pins.iter().map(|pin| (pin.provider, pin.web)).collect();
        let (stop, wait) = listener::pin_clock(&sources);
        self.pin_timer = Some(stop);
        self.arm_reset();
        let tx = tx.clone();
        let generation = next_generation();
        self.pin_generation = generation;
        crate::net::spawn("quota-pin", move || {
            let deadline = Instant::now() + Duration::from_secs(interval);
            loop {
                match wait.wait(deadline.saturating_duration_since(Instant::now())) {
                    Wake::Cancel => return,
                    Wake::Claude => Self::read_claude(&tx, generation),
                    Wake::Changed(provider, feed) => {
                        if let Some(&(_, web)) = feeds.iter().find(|(id, _)| *id == provider) {
                            let result = super::super::bridge::browser_reading(provider, feed);
                            tx.send(AppEvent::AiQuota(Report { provider, web, generation, result }));
                        }
                    }
                    Wake::Tick => {
                        tx.send(AppEvent::AiQuotaTick(generation));
                        return;
                    }
                }
            }
        });
    }

    pub fn indicator(&self) -> Option<StripIndicator> {
        if self.pins.is_empty() {
            return None;
        }
        let at = now();
        let mut label = String::new();
        let mut worst: Option<(Provider, f64)> = None;
        for pin in &self.pins {
            let value = self.source(pin.provider, pin.web).and_then(|s| s.as_ref().ok())
                .and_then(|snapshot| snapshot.limits.iter().find(|w| pin.matches(w) && !snapshot.expired(w, at)))
                .map(|limit| limit.left);
            if let Some(left) = value && worst.is_none_or(|(_, old)| left < old) {
                worst = Some((pin.provider, left));
            }
            let code = match pin.provider {
                Provider::Codex if self.pins.len() > 1 => "GPT",
                Provider::Codex => "CX",
                Provider::Claude => "CL",
                Provider::Antigravity => "AG",
                Provider::Gemini => "GM",
            };
            if !label.is_empty() {
                label.push_str(" · ");
            }
            label.push_str(code);
            label.push(' ');
            label.push_str(&value.map(pct).unwrap_or_else(|| "—".into()));
        }
        let (provider, left) = worst?;
        Some(StripIndicator {
            glyph: '\u{E718}',
            color: color(provider, left, false),
            badge: Some(label),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn independent_pins_keep_real_windows_and_share_a_single_clock() {
        let (tx, _) = EventSender::new(Default::default());
        let mut d = Dashboard { visible: true, ..Default::default() };
        for id in PROVIDERS {
            let w = Limit { minutes: 300, reset: Some(now() + 600), left: 55., label: String::new() };
            d.reports[0][id as usize] = Some(Ok(Snapshot::new(vec![w.clone(), Limit { minutes: 10080, left: 8., ..w }])));
            d.choose(Choice::Pin(id, 0), &tx);
        }
        assert_eq!(d.indicator().unwrap().badge.unwrap(), "GPT 55% · CL 55% · AG 55% · GM 55%");
        d.choose(Choice::Pin(Provider::Claude, 1), &tx);
        assert_eq!(d.pins.len(), 4);
        d.reports[0][Provider::Codex as usize] = Some(Err(Failure::Unavailable));
        assert_eq!(d.indicator().unwrap().badge.unwrap(), "GPT — · CL 8% · AG 55% · GM 55%");
        d.choose(Choice::UnpinProvider(Provider::Codex), &tx);
        d.choose(Choice::Pin(Provider::Claude, 1), &tx);
        assert_eq!(d.indicator().unwrap().badge.unwrap(), "AG 55% · GM 55%");
        assert!(d.pin_timer.is_some() && d.timer.is_none());
        let old = d.pin_generation;
        d.choose(Choice::Unpin, &tx);
        assert!(d.indicator().is_none() && d.pin_timer.is_none());
        assert!(!d.wake(old, &tx));
    }
}
