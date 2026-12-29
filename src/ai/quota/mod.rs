//! Independent, on-demand sources. Never add together two views of a plan.

mod antigravity;
mod app_view;
pub mod bridge;
mod codex;
mod desktop;
mod panel;
mod process;
mod usage_text;

use crate::events::{AppEvent, EventSender};
pub use panel::{Choice, Dashboard};
use process::{run, run_until};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    Codex,
    Claude,
    Antigravity,
    Gemini,
    Grok,
}

const PROVIDERS: [Provider; 5] = [
    Provider::Codex,
    Provider::Claude,
    Provider::Antigravity,
    Provider::Gemini,
    Provider::Grok,
];

impl Provider {
    fn name(self) -> &'static str {
        match self {
            Self::Codex => "Codex",
            Self::Claude => "Claude",
            Self::Antigravity => "Antigravity",
            Self::Gemini => "Gemini",
            Self::Grok => "Grok",
        }
    }

    fn title(self) -> &'static str {
        if self == Self::Codex { "GPT · Codex" } else { self.name() }
    }

    fn url(self) -> &'static str {
        match self {
            Self::Codex => "https://chatgpt.com/settings/usage",
            Self::Claude => "https://claude.ai/settings/usage",
            Self::Antigravity => "https://antigravity.google.com/",
            Self::Gemini => "https://gemini.google.com/usage",
            Self::Grok => "https://grok.com/?_s=usage",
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

fn refresh(tx: &EventSender, web: bool, generation: u64, only: Option<Provider>) {
    let ids = PROVIDERS.into_iter().filter(move |&p| only.is_none_or(|one| p == one));
    if web {
        // These are tiny local snapshots. A single worker handles all five.
        let tx = tx.clone();
        crate::net::spawn("quota-web", move || {
            for provider in ids {
                let result = bridge::load(provider, true);
                tx.send(AppEvent::AiQuota(Report {
                    provider,
                    web,
                    generation,
                    result,
                }));
            }
        });
        return;
    }
    for provider in ids {
        // Gemini and Grok require a user action. Refresh never starts UI
        // Automation, polls the clipboard, or re-dates an existing import.
        let read: fn() -> Result<Snapshot, Failure> = match provider {
            Provider::Codex => || codex::read().map(Snapshot::new),
            Provider::Claude => claude,
            Provider::Antigravity => || antigravity::read().map(Snapshot::new),
            Provider::Gemini | Provider::Grok => {
                tx.send(AppEvent::AiQuota(Report {
                    provider,
                    web,
                    generation,
                    result: Err(Failure::Missing),
                }));
                continue;
            }
        };
        let tx = tx.clone();
        crate::net::spawn("ai-quota", move || {
            let result = read();
            tx.send(AppEvent::AiQuota(Report {
                provider,
                web,
                generation,
                result,
            }));
        });
    }
}
