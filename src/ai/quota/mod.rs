//! Independent, on-demand sources. Never add together two views of a plan.

mod antigravity;
mod app_view;
pub mod bridge;
mod codex;
mod desktop;
pub(crate) mod listener;
mod panel;
mod process;
pub(crate) mod registration;
mod usage_text;
mod usage_window;

use crate::events::{AppEvent, EventSender};
pub use panel::{Choice, Dashboard};
pub(crate) use panel::insights::{Archive as QuotaBackup, FILE as QUOTA_FILE};
use process::{run, run_until};
pub use registration::LinkState;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    Codex,
    Claude,
    Antigravity,
    Gemini,
}

const PROVIDERS: [Provider; 4] = [
    Provider::Codex,
    Provider::Claude,
    Provider::Antigravity,
    Provider::Gemini,
];

impl Provider {
    fn name(self) -> &'static str {
        match self {
            Self::Codex => "Codex",
            Self::Claude => "Claude",
            Self::Antigravity => "Antigravity",
            Self::Gemini => "Gemini",
        }
    }

    fn title(self) -> &'static str {
        if self == Self::Codex { "GPT · Codex" } else { self.name() }
    }

    fn url(self) -> &'static str {
        match self {
            Self::Codex => "https://chatgpt.com/#settings/Usage",
            Self::Claude => "https://claude.ai/settings/usage",
            Self::Antigravity => "https://antigravity.google.com/",
            Self::Gemini => "https://gemini.google.com/usage",
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Limit {
    #[serde(default)]
    label: String,
    minutes: u32,
    left: f64,
    reset: Option<i64>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    at: i64,
    limits: Vec<Limit>,
}

impl Snapshot {
    fn new(limits: Vec<Limit>) -> Self {
        Self { at: now(), limits }
    }

    fn expired(&self, window: &Limit, time: i64) -> bool {
        self.at > time + 60 || time.saturating_sub(self.at) >= 900 || window.reset.is_some_and(|r| r <= time)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Failure {
    Missing,
    SignIn,
    Unavailable,
    Timeout,
    Unsupported,
    BrowserSync,
    Plan,
}

/// Each browser profile may serve one slot. An app profile is for people
/// signed into a different account in their desktop or mobile app.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Feed {
    #[default]
    Web,
    Profile,
}

/// Visible panes, shared accounts and separate app profiles are opt-in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub enum Mode {
    #[default]
    Local,
    Visible,
    Shared,
    Profile,
}

type Modes = [Mode; PROVIDERS.len()];

impl Mode {
    fn configured(cfg: &crate::config::AiCfg) -> Modes {
        PROVIDERS.map(|p| {
            let matches = |name: &String| name.eq_ignore_ascii_case(p.name());
            if cfg.quota_app_profile.iter().any(matches) {
                Self::Profile
            } else if cfg.quota_linked.iter().any(matches) {
                Self::Shared
            } else if cfg.quota_read_apps.iter().any(matches) {
                Self::Visible
            } else {
                Self::Local
            }
        })
    }

    fn feed(self, web: bool) -> Option<Feed> {
        match (web, self) {
            (true, _) | (false, Mode::Shared) => Some(Feed::Web),
            (false, Mode::Profile) => Some(Feed::Profile),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Report {
    provider: Provider,
    web: bool,
    generation: u64,
    result: Result<Snapshot, Failure>,
}

// Do not deliver an older request into a new instance after a config reload.
fn next_generation() -> u64 {
    static ID: AtomicU64 = AtomicU64::new(1);
    ID.fetch_add(1, Ordering::Relaxed)
}

fn claude() -> Result<Snapshot, Failure> {
    let status = bridge::load(Provider::Claude, false);
    match status {
        // Explicitly configured Claude Code takes precedence, never fill its
        // missing windows from another potentially unrelated app account.
        Err(Failure::Missing) => desktop::read(),
        other => other,
    }
}

fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

// A provider's clock may be a few seconds ahead of Windows. In particular
// agy can report an unused week ending exactly one week from server time.
// Allow skew only when validating the upper bound. Never shift the actual
// reset or keep an expired percentage visible for a grace period.
fn latest_reset(at: i64, minutes: u32) -> i64 {
    at.saturating_add(i64::from(minutes) * 60 + 15)
}

fn local(provider: Provider, mode: Mode) -> Result<Snapshot, Failure> {
    let native = match provider {
        Provider::Codex => codex::read().map(Snapshot::new),
        Provider::Claude => claude(),
        Provider::Antigravity => antigravity::read().map(Snapshot::new),
        Provider::Gemini => Err(Failure::Missing),
    };
    // A stale or absent native reading may be replaced by one complete, named
    // Usage pane. Never fill in individual windows from a second account.
    if mode == Mode::Visible
        && !fresh(&native, now())
        && let Ok(visible) = app_view::read(provider)
    {
        return Ok(visible);
    }
    native
}

fn fresh(result: &Result<Snapshot, Failure>, time: i64) -> bool {
    result.as_ref().is_ok_and(|s| s.limits.iter().any(|w| !s.expired(w, time)))
}

fn browser_due(value: &Result<Snapshot, Failure>, time: i64, manual: bool) -> bool {
    manual || value.as_ref().map_or(true, |s| {
        s.limits.is_empty() || time.saturating_sub(s.at) >= 300 || s.limits.iter().any(|w| s.expired(w, time))
    })
}

fn web_reading(provider: Provider, feed: Feed, manual: bool) -> Result<Snapshot, Failure> {
    let value = bridge::browser_reading(provider, feed);
    // Signal even if there is a stale snapshot. The extension owns the retry
    // interval and can collect the page with no user gesture on reconnect.
    if browser_due(&value, now(), manual) && listener::request(provider, feed, manual) && matches!(value, Err(Failure::Missing)) {
        return Err(Failure::BrowserSync);
    }
    value
}

fn refresh(tx: &EventSender, web: bool, generation: u64, enabled: [bool; PROVIDERS.len()], modes: Modes, manual: bool) {
    let selected = move |p: Provider| enabled[p as usize];
    let browser = move |p: Provider| modes[p as usize].feed(web).is_some();
    if PROVIDERS.into_iter().any(|p| selected(p) && browser(p)) {
        let tx = tx.clone();
        crate::net::spawn("quota-web", move || {
            for provider in PROVIDERS.into_iter().filter(|&p| selected(p) && browser(p)) {
                let result = web_reading(provider, modes[provider as usize].feed(web).unwrap(), manual);
                tx.send(AppEvent::AiQuota(Report {
                    provider,
                    web,
                    generation,
                    result,
                }));
            }
        });
    }
    for provider in PROVIDERS.into_iter().filter(|&p| selected(p) && !browser(p)) {
        let mode = modes[provider as usize];
        if mode == Mode::Local && provider == Provider::Gemini {
            // No default local tool. Avoid launching an idle worker on
            // every refresh before the user selects a source.
            tx.send(AppEvent::AiQuota(Report {
                provider,
                web,
                generation,
                result: Err(Failure::Missing),
            }));
            continue;
        }
        let tx = tx.clone();
        crate::net::spawn("ai-quota", move || {
            let result = local(provider, mode);
            tx.send(AppEvent::AiQuota(Report {
                provider,
                web,
                generation,
                result,
            }));
        });
    }
}

#[cfg(test)]
mod scheduling {
    use super::*;

    #[test]
    fn stale_or_missing_data_requests_the_browser_without_a_manual_refresh() {
        let active = |at, reset| Ok(Snapshot { at, limits: vec![Limit {
            label: String::new(), minutes: 300, left: 35., reset
        }] });
        assert!(browser_due(&Err(Failure::Missing), 2000, false));
        assert!(browser_due(&Err(Failure::Unavailable), 2000, false));
        assert!(browser_due(&active(1000, None), 2000, false));
        assert!(browser_due(&active(1700, None), 2000, false));
        assert!(browser_due(&active(1990, Some(2000)), 2000, false));
        assert!(!browser_due(&active(1990, Some(2001)), 2000, false));
        assert!(browser_due(&active(1990, Some(2001)), 2000, true));
    }
}
