//! Receive a typed report, or a subscription to refresh signals from Chromium.
//! Only typed, bounded quota fields are ever written to disk.

use super::{Failure, Feed, Limit, Provider, Snapshot};
use crate::{config, kept};
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::path::PathBuf;

const MAX_WEB: usize = 8192;
const MAX_STATUS: u64 = 256 * 1024;

fn file(p: Provider, web: bool) -> PathBuf {
    let source = if web { "web" } else { "app" };
    config::data_dir().join(format!("quota-{}-{source}.json", p.name().to_ascii_lowercase()))
}

fn browser_file(p: Provider, feed: Feed) -> PathBuf {
    match feed {
        Feed::Web => file(p, true),
        Feed::Profile => config::data_dir().join(format!("quota-{}-profile.json", p.name().to_ascii_lowercase())),
    }
}

pub(super) fn valid(provider: Provider, limits: &[Limit]) -> bool {
    (1..=16).contains(&limits.len())
        && limits.iter().enumerate().all(|(i, v)| {
            let label = v.label.as_str();
            (0.0..=100.0).contains(&v.left)
                && matches!(v.minutes, 300 | 10080)
                && (provider != Provider::Grok || v.minutes == 10080)
                && v.reset.is_none_or(|r| (1..=253_402_300_799).contains(&r))
                && (label.is_empty()
                    || (provider == Provider::Antigravity
                        && matches!(
                            label,
                            "Gemini" | "Claude" | "GPT" | "Gemini Pro" | "Gemini Flash" | "Claude/GPT" | "Claude + GPT"
                        )))
                && !limits[..i].iter().any(|w| w.label == label && w.minutes == v.minutes)
        })
}

pub(super) fn load(p: Provider, web: bool) -> Result<Snapshot, Failure> {
    load_at(p, file(p, web))
}

pub(super) fn browser_reading(p: Provider, feed: Feed) -> Result<Snapshot, Failure> {
    load_at(p, browser_file(p, feed))
}

fn load_at(p: Provider, path: PathBuf) -> Result<Snapshot, Failure> {
    let size = path.metadata().map_err(|_| Failure::Missing)?.len();
    if size > 16 * 1024 {
        return Err(Failure::Unsupported);
    }
    let buf = kept::read(&path).map_err(|_| Failure::Unavailable)?;
    let report: Snapshot = match serde_json::from_slice(&buf) {
        Ok(s) => s,
        Err(_) => {
            let state: IssueRecord = serde_json::from_slice(&buf).map_err(|_| Failure::Unsupported)?;
            return Err(state.failure(super::now()));
        }
    };
    if report.at <= 0 || !valid(p, &report.limits) {
        return Err(Failure::Unsupported);
    }
    Ok(report)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Message {
    provider: Provider,
    limits: Vec<Limit>,
    #[serde(default)]
    target: Feed,
}

// No free-form error strings, document content, user IDs or URLs. Replace a
// previous account's reading as soon as the browser reports a failed read.
#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Issue {
    Login,
    Unreadable,
    Error,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct IssueRecord {
    issue: Issue,
    at: i64,
}

impl IssueRecord {
    fn failure(&self, at: i64) -> Failure {
        if self.at <= 0 || self.at > at + 60 || at.saturating_sub(self.at) >= 900 {
            return Failure::Missing;
        }
        match self.issue {
            Issue::Login => Failure::SignIn,
            Issue::Unreadable => Failure::Unsupported,
            Issue::Error => Failure::Unavailable,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FailedRead {
    provider: Provider,
    target: Feed,
    issue: Issue,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Subscription {
    watch: Vec<Provider>,
    #[serde(default)]
    target: Feed,
    #[serde(default)]
    interactive: bool,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Request {
    Reading(Message),
    Failed(FailedRead),
    Subscribe(Subscription),
}

fn read_message(mut input: impl Read) -> Option<Request> {
    let mut bytes = [0u8; 4];
    input.read_exact(&mut bytes).ok()?;
    let length = u32::from_le_bytes(bytes) as usize;
    if !(1..=MAX_WEB).contains(&length) {
        return None;
    }
    let mut body = vec![0; length];
    input.read_exact(&mut body).ok()?;
    let msg: Request = serde_json::from_slice(&body).ok()?;
    match &msg {
        Request::Failed(_) => Some(msg),
        Request::Reading(m) if valid(m.provider, &m.limits) => Some(msg),
        Request::Subscribe(s)
            if (1..=super::PROVIDERS.len()).contains(&s.watch.len())
                && s.watch.iter().enumerate().all(|(i, id)| !s.watch[..i].contains(id)) =>
        {
            Some(msg)
        }
        _ => None,
    }
}

pub(super) fn save_web(provider: Provider, s: &Snapshot) -> bool {
    valid(provider, &s.limits) && s.at.abs_diff(super::now()) <= 60 && kept::save(&file(provider, true), s).is_ok()
}

/// An optional alternative to registering a native host. The popup copies
/// only the typed reading and its time. Do not re-date or relabel that data.
pub(super) fn copied(provider: Provider, text: &str, at: i64) -> Option<Snapshot> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct ClipboardReading {
        provider: Provider,
        at: i64,
        limits: Vec<Limit>,
    }
    if text.len() > MAX_WEB {
        return None;
    }
    let m: ClipboardReading = serde_json::from_str(text.trim().strip_prefix("PixelPerch/Web/1 ")?).ok()?;
    if provider != m.provider || m.at > at + 5 || m.at.abs_diff(at) > 60 || !valid(provider, &m.limits) {
        return None;
    }
    Some(Snapshot {
        at: m.at,
        limits: m.limits,
    })
}

pub(super) fn reply(output: &mut impl Write, value: serde_json::Value) -> std::io::Result<()> {
    let response = serde_json::to_vec(&value)?;
    output.write_all(&(response.len() as u32).to_le_bytes())?;
    output.write_all(&response)?;
    output.flush()
}

fn store_browser(provider: Provider, feed: Feed, value: &impl Serialize) -> bool {
    if kept::save(&browser_file(provider, feed), value).is_err() {
        return false;
    }
    super::listener::changed(provider, feed);
    true
}

fn browser(origin: &str, mut output: impl Write) -> std::io::Result<()> {
    let request = read_message(std::io::stdin().lock());
    let ok = match request {
        Some(Request::Reading(msg)) if msg.target == Feed::Web || origin == super::registration::ORIGIN => {
            store_browser(msg.provider, msg.target, &Snapshot::new(msg.limits))
        }
        Some(Request::Failed(msg)) if origin == super::registration::ORIGIN => store_browser(
            msg.provider,
            msg.target,
            &IssueRecord {
                issue: msg.issue,
                at: super::now(),
            },
        ),
        Some(Request::Subscribe(s)) if origin == super::registration::ORIGIN => {
            return super::listener::watch(&s.watch, s.target, s.interactive, &mut output);
        }
        _ => false,
    };
    reply(&mut output, serde_json::json!({ "ok": ok }))
}

#[derive(Deserialize)]
struct ClaudeStatus {
    rate_limits: ClaudeLimits,
}
#[derive(Deserialize)]
struct ClaudeLimits {
    five_hour: Option<Window>,
    seven_day: Option<Window>,
}
#[derive(Deserialize)]
struct Window {
    used_percentage: f64,
    resets_at: Option<i64>,
}

fn claude(input: impl Read) -> Option<Snapshot> {
    let mut data = Vec::new();
    input.take(MAX_STATUS + 1).read_to_end(&mut data).ok()?;
    if data.len() as u64 > MAX_STATUS {
        return None;
    }
    let w = serde_json::from_slice::<ClaudeStatus>(&data).ok()?.rate_limits;
    let limits = [(300, w.five_hour), (10080, w.seven_day)]
        .into_iter()
        .filter_map(|(minutes, value)| {
            let window = value?;
            Some(Limit {
                minutes,
                label: String::new(),
                left: 100.0 - window.used_percentage,
                reset: window.resets_at,
            })
        })
        .collect::<Vec<_>>();
    valid(Provider::Claude, &limits).then(|| Snapshot::new(limits))
}

fn extension_origin(arg: &str) -> bool {
    arg.strip_prefix("chrome-extension://")
        .and_then(|s| s.strip_suffix('/'))
        .is_some_and(|id| id.len() == 32 && id.bytes().all(|b| (b'a'..=b'p').contains(&b)))
}

pub fn handle(args: &[String]) -> bool {
    let Some(arg) = args.get(1) else { return false };
    if arg == super::app_view::ARG {
        if let [_, _, name] = args
            && let Some(report) = super::app_view::handle(name)
        {
            let _ = serde_json::to_writer(std::io::stdout().lock(), &report);
        }
        return true;
    }
    if arg == "--claude-quota" {
        if let Some(report) = claude(std::io::stdin().lock()) {
            let _ = kept::save(&file(Provider::Claude, false), &report);
            let summary = report
                .limits
                .iter()
                .filter(|w| !report.expired(w, super::now()))
                .map(|w| format!("{} {:.0}%", if w.minutes == 300 { "5h" } else { "7d" }, w.left))
                .collect::<Vec<_>>()
                .join("  ");
            let _ = writeln!(std::io::stdout().lock(), "Claude  {summary}");
        }
        return true;
    }
    if arg.starts_with("chrome-extension://") {
        if extension_origin(arg) {
            let _ = browser(arg, std::io::stdout().lock());
        }
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    fn frame(s: &str) -> Vec<u8> {
        [(s.len() as u32).to_le_bytes().as_slice(), s.as_bytes()].concat()
    }

    #[test]
    fn failures_are_typed_temporary_and_never_include_browser_content() {
        let msg = r#"{"provider":"gemini","target":"profile","issue":"login"}"#;
        assert!(matches!(
            read_message(&frame(msg)[..]),
            Some(Request::Failed(FailedRead { issue: Issue::Login, .. }))
        ));
        for bad in [
            msg.replace("login", "whatever"),
            msg.replace("profile", "bad"),
            msg.replace("}", r#","url":"private"}"#),
        ] {
            assert!(read_message(&frame(&bad)[..]).is_none());
        }
        let login = IssueRecord {
            issue: Issue::Login,
            at: 100,
        };
        assert_eq!(login.failure(150), Failure::SignIn);
        assert_eq!(login.failure(1000), Failure::Missing);
        assert_eq!(login.failure(0), Failure::Missing);
    }

    #[test]
    fn subscriptions_are_bounded_unique_and_cannot_include_account_or_browser_data() {
        let watch = |s| matches!(read_message(&frame(s)[..]), Some(Request::Subscribe(_)));
        assert!(watch(r#"{"watch":["codex","claude","antigravity","gemini","grok"]}"#));
        assert!(watch(r#"{"watch":["gemini"],"interactive":true}"#));
        assert!(!watch(r#"{"watch":["gemini"],"interactive":"https://example.com"}"#));
        for bad in [
            r#"{"watch":[]}"#,
            r#"{"watch":["grok","grok"]}"#,
            r#"{"watch":["x"]}"#,
            r#"{"watch":["gemini"],"url":"https://example.com/"}"#,
            r#"{"watch":["claude"],"limits":[]}"#,
        ] {
            assert!(read_message(&frame(bad)[..]).is_none());
        }
    }

    #[test]
    fn browser_protocol_checks_origin_length_source_and_duplicate_windows() {
        assert!(extension_origin("chrome-extension://abcdefghijklmnopabcdefghijklmnop/"));
        assert!(!extension_origin("chrome-extension://abc/"));
        assert!(!extension_origin("chrome-extension://abcdefghijklmnopabcdefghijklmnop/anything"));
        let msg = r#"{"provider":"antigravity","limits":[{"label":"Gemini","minutes":10080,"left":0}]}"#;
        assert!(matches!(read_message(&frame(msg)[..]), Some(Request::Reading(m)) if m.limits[0].left == 0.0));
        assert!(read_message(&frame(msg)[..10]).is_none());
        assert!(read_message(&[255, 255, 255, 255][..]).is_none());
        for bad in [
            msg.replace("Gemini", "arbitrary label"),
            msg.replace("10080", "60"),
            msg.replace(":0", ":101"),
            msg.replace("antigravity", "codex"),
            msg.replace("]}", r#",{"label":"Gemini","minutes":10080,"left":7}]}"#),
            msg.replace("]}", r#"],"account":"unknown"}"#),
        ] {
            assert!(read_message(&frame(&bad)[..]).is_none());
        }
    }

    #[test]
    fn copied_web_limits_expire_and_cannot_change_accounts_or_services() {
        let body = r#"PixelPerch/Web/1 {"provider":"grok","at":200,"limits":[{"minutes":10080,"left":94.5}]}"#;
        assert_eq!(copied(Provider::Grok, body, 201).unwrap().at, 200);
        assert!(copied(Provider::Gemini, body, 201).is_none());
        assert!(copied(Provider::Grok, body, 261).is_none());
        assert!(copied(Provider::Grok, body, 100).is_none());
        assert!(copied(Provider::Grok, &body.replace("94.5", "101"), 201).is_none());
        assert!(copied(Provider::Grok, &body.replace("200", r#"200,"account":"unexpected""#), 201).is_none());
    }

    #[test]
    fn grok_accepts_the_weekly_total_only() {
        let msg = r#"{"provider":"grok","limits":[{"minutes":10080,"left":94.5}]}"#;
        assert!(matches!(read_message(&frame(msg)[..]), Some(Request::Reading(m)) if m.provider == Provider::Grok));
        assert!(read_message(&frame(&msg.replace("10080", "300"))[..]).is_none());
        assert!(read_message(&frame(&msg.replace(r#""left":94.5"#, r#""left":94.5,"label":"Chat""#))[..]).is_none());
    }

    #[test]
    fn accepts_only_unlabelled_gemini_app_windows() {
        let msg = r#"{"provider":"gemini","limits":[{"minutes":300,"left":22},{"minutes":10080,"left":90}]}"#;
        assert!(matches!(read_message(&frame(msg)[..]), Some(Request::Reading(m)) if m.provider == Provider::Gemini));
        assert!(read_message(&frame(&msg.replace(r#""left":22"#, r#""left":22,"label":"Gemini""#))[..]).is_none());
    }

    #[test]
    fn claude_keeps_only_valid_subscription_fields() {
        let payload = br#"{"cwd":"discarded","rate_limits":{"five_hour":{"used_percentage":13.5,"resets_at":1893456000},"seven_day":{"used_percentage":100}}}"#;
        let s = claude(&payload[..]).unwrap();
        assert_eq!(s.limits[0].left, 86.5);
        assert_eq!(s.limits[1].left, 0.0);
        assert!(!serde_json::to_string(&s).unwrap().contains("discarded"));
        for invalid in [
            r#"{}"#,
            r#"{"rate_limits":{"five_hour":{"used_percentage":112}}}"#,
            r#"{"rate_limits":{"seven_day":null}}"#,
        ] {
            assert!(claude(invalid.as_bytes()).is_none());
        }
    }
}
