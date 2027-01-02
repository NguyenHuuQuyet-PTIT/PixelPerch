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
    Plan,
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
        // A Claude upgrade redirect suspends automatic retries until the user
        // visits Usage or asks to retry. Keep the hint until the next reply.
        if self.at <= 0 || self.at > at + 60 || (!matches!(self.issue, Issue::Plan) && at.saturating_sub(self.at) >= 900) {
            return Failure::Missing;
        }
        match self.issue {
            Issue::Login => Failure::SignIn,
            Issue::Plan => Failure::Plan,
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
    #[serde(deserialize_with = "watch_list")]
    watch: Vec<Provider>,
    #[serde(default)]
    target: Feed,
    #[serde(default)]
    interactive: bool,
}

// A previous companion may still subscribe to one retired service. Discard
// only its short ID, never accept messages or create events for unknown IDs.
// Keep the original wire bound, and reject malformed or duplicate entries
// before filtering so they cannot hide in an otherwise valid subscription.
fn watch_list<'de, D: serde::Deserializer<'de>>(input: D) -> Result<Vec<Provider>, D::Error> {
    use serde::de::Error;
    let ids = Vec::<String>::deserialize(input)?;
    if !(1..=5).contains(&ids.len()) {
        return Err(D::Error::custom("invalid subscription size"));
    }
    let mut services = Vec::new();
    for (i, id) in ids.iter().enumerate() {
        if !(1..=32).contains(&id.len()) || !id.bytes().all(|b| b.is_ascii_lowercase()) || ids[..i].contains(id) {
            return Err(D::Error::custom("invalid subscription ID"));
        }
        if let Some(provider) = super::PROVIDERS.into_iter().find(|p| p.name().eq_ignore_ascii_case(id)) {
            services.push(provider);
        }
    }
    if services.is_empty() || ids.len() - services.len() > 1 {
        return Err(D::Error::custom("unsupported subscription"));
    }
    Ok(services)
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Request {
    Reading(Message),
    Failed(FailedRead),
    Subscribe(Subscription),
    UsageWindow(super::usage_window::Request),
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
        Request::Failed(m) if matches!(m.issue, Issue::Plan) && m.provider != Provider::Claude => None,
        // Serde also accepts positional arrays for a struct. Window requests
        // must be an object with exactly one allowlisted literal action.
        Request::UsageWindow(_) if body.iter().find(|b| !b.is_ascii_whitespace()) == Some(&b'{') => Some(msg),
        Request::Failed(_) | Request::Subscribe(_) => Some(msg),
        Request::Reading(m) if valid(m.provider, &m.limits) => Some(msg),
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

fn browser(origin: &str, args: &[String], mut output: impl Write) -> std::io::Result<()> {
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
        Some(Request::UsageWindow(w)) if origin == super::registration::ORIGIN => w.run(args),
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
#[serde(untagged)]
enum Window {
    Usage { used_percentage: f64, resets_at: Option<i64> },
    // A malformed optional window must not erase a valid sibling.
    Invalid(serde::de::IgnoredAny),
}

fn claude(input: impl Read) -> Option<Snapshot> {
    let mut data = Vec::new();
    input.take(MAX_STATUS + 1).read_to_end(&mut data).ok()?;
    if data.len() as u64 > MAX_STATUS {
        return None;
    }
    claude_snapshot(&data, super::now())
}

fn claude_snapshot(data: &[u8], at: i64) -> Option<Snapshot> {
    let w = serde_json::from_slice::<ClaudeStatus>(data).ok()?.rate_limits;
    let limits = [(300, w.five_hour), (10080, w.seven_day)]
        .into_iter()
        .filter_map(|(minutes, value)| {
            let Window::Usage {
                used_percentage,
                resets_at,
            } = value?
            else {
                return None;
            };
            if !(0.0..=100.0).contains(&used_percentage) {
                return None;
            }
            // Normalize only absolute Unix timestamps. Preserve an elapsed
            // deadline to prevent statusLine from refreshing stale usage.
            let reset = match resets_at {
                None => None,
                Some(t @ 1..=253_402_300_799) => Some(t),
                Some(t @ 1_000_000_000_000..=9_999_999_999_999) => Some(t / 1000),
                _ => return None,
            };
            if reset.is_some_and(|t| t > super::latest_reset(at, minutes)) {
                return None;
            }
            Some(Limit {
                minutes,
                label: String::new(),
                left: 100.0 - used_percentage,
                reset,
            })
        })
        .collect::<Vec<_>>();
    valid(Provider::Claude, &limits).then_some(Snapshot { at, limits })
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
            if kept::save(&file(Provider::Claude, false), &report).is_ok() {
                super::listener::claude_changed();
            }
            let summary = report
                .limits
                .iter()
                .filter(|w| !report.expired(w, super::now()))
                .map(|w| format!("{} {:.0}%", if w.minutes == 300 { "5h" } else { "7d" }, w.left))
                .collect::<Vec<_>>()
                .join("  ");
            if !summary.is_empty() {
                let _ = writeln!(std::io::stdout().lock(), "Claude  {summary}");
            }
        }
        return true;
    }
    if arg.starts_with("chrome-extension://") {
        if extension_origin(arg) {
            let _ = browser(arg, &args[2..], std::io::stdout().lock());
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
    fn usage_window_messages_never_name_a_window_or_supply_coordinates() {
        for good in [r#"{"antigravityWindow":"available"}"#, r#" {"antigravityWindow":"place"}"#] {
            assert!(matches!(read_message(&frame(good)[..]), Some(Request::UsageWindow(_))));
        }
        for bad in [
            r#"{"antigravityWindow":"show"}"#,
            r#"{"antigravityWindow":"place","hwnd":42}"#,
            r#"{"antigravityWindow":"place","x":10}"#,
            r#"{"antigravityWindow":"place","watch":["antigravity"]}"#,
            r#"{"antigravityWindow":"available","antigravityWindow":"place"}"#,
            r#"{"antigravityWindow":{"place":null}}"#,
            r#"["place"]"#,
        ] {
            assert!(read_message(&frame(bad)[..]).is_none(), "{bad}");
        }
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
    fn upgrade_redirect_remains_actionable_until_claude_replies_again() {
        let msg = r#"{"provider":"claude","target":"web","issue":"plan"}"#;
        assert!(matches!(read_message(&frame(msg)[..]), Some(Request::Failed(FailedRead { issue: Issue::Plan, .. }))));
        assert!(read_message(&frame(&msg.replace("claude","gemini"))[..]).is_none());
        let plan = IssueRecord { issue: Issue::Plan, at: 100 };
        assert_eq!(plan.failure(1800), Failure::Plan);
        assert_eq!(plan.failure(0), Failure::Missing);
    }

    #[test]
    fn subscriptions_are_bounded_unique_and_cannot_include_account_or_browser_data() {
        let watch = |s| matches!(read_message(&frame(s)[..]), Some(Request::Subscribe(_)));
        assert!(watch(r#"{"watch":["codex","claude","antigravity","gemini"]}"#));
        assert!(watch(r#"{"watch":["gemini"],"interactive":true}"#));
        assert!(!watch(r#"{"watch":["gemini"],"interactive":"https://example.com"}"#));
        for bad in [
            r#"{"watch":[]}"#,
            r#"{"watch":["claude","claude"]}"#,
            r#"{"watch":["codex","retired","retired"]}"#,
            r#"{"watch":["codex","other","retired"]}"#,
            r#"{"watch":["codex","claude","antigravity","gemini","retired","other"]}"#,
            r#"{"watch":["codex","https://example.com/"]}"#,
            r#"{"watch":["codex",{"id":"gemini"}]}"#,
            r#"{"watch":["codex",""]}"#,
            r#"{"watch":["codex","Claude"]}"#,
            r#"{"watch":["x"]}"#,
            r#"{"watch":["gemini"],"url":"https://example.com/"}"#,
            r#"{"watch":["claude"],"limits":[]}"#,
        ] {
            assert!(read_message(&frame(bad)[..]).is_none());
        }
    }

    #[test]
    fn an_older_companion_can_still_watch_supported_services_in_its_selected_profile() {
        let legacy = r#"{"watch":["codex","retired","claude","antigravity","gemini"],"target":"profile","interactive":true}"#;
        let Some(Request::Subscribe(s)) = read_message(&frame(legacy)[..]) else {
            panic!("expected subscription")
        };
        assert_eq!(s.watch, super::super::PROVIDERS);
        assert_eq!(s.target, Feed::Profile);
        assert!(s.interactive);
        let single = r#"{"watch":["retired","gemini"]}"#;
        assert!(matches!(read_message(&frame(single)[..]), Some(Request::Subscribe(s)) if s.watch == [Provider::Gemini] && s.target == Feed::Web));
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
        let body = r#"PixelPerch/Web/1 {"provider":"codex","at":200,"limits":[{"minutes":10080,"left":94.5}]}"#;
        assert_eq!(copied(Provider::Codex, body, 201).unwrap().at, 200);
        assert!(copied(Provider::Gemini, body, 201).is_none());
        assert!(copied(Provider::Codex, body, 261).is_none());
        assert!(copied(Provider::Codex, body, 100).is_none());
        assert!(copied(Provider::Codex, &body.replace("94.5", "101"), 201).is_none());
        assert!(copied(Provider::Codex, &body.replace("200", r#"200,"account":"unexpected""#), 201).is_none());
    }

    #[test]
    fn unknown_sources_cannot_publish_readings_or_errors() {
        for msg in [
            r#"{"provider":"retired","limits":[{"minutes":10080,"left":94.5}]}"#,
            r#"{"provider":"retired","target":"profile","issue":"login"}"#,
        ] {
            assert!(read_message(&frame(msg)[..]).is_none());
        }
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
        let s = claude_snapshot(payload, 1_893_455_000).unwrap();
        assert_eq!(s.limits[0].left, 86.5);
        assert_eq!(s.limits[0].reset, Some(1_893_456_000));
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

    #[test]
    fn claude_status_line_preserves_past_and_future_absolute_deadlines() {
        let at = 1_800_000_000;
        let payload = br#"{"rate_limits":{
            "five_hour":{"used_percentage":42.5,"resets_at":1799999999981},
            "seven_day":{"used_percentage":10,"resets_at":1800000321}
        }}"#;
        let s = claude_snapshot(payload, at).unwrap();
        assert_eq!(s.at, at);
        assert_eq!((s.limits[0].left, s.limits[0].reset), (57.5, Some(at - 1)));
        assert!(s.expired(&s.limits[0], at));
        assert_eq!((s.limits[1].left, s.limits[1].reset), (90., Some(at + 321)));
        assert!(!s.expired(&s.limits[1], at));
        assert!(s.expired(&s.limits[1], at + 321));
    }

    #[test]
    fn claude_bad_window_never_discards_or_fills_another_period() {
        use serde_json::json;
        let at = 1_800_000_000_i64;
        let good = json!({"used_percentage": 12.75, "resets_at": at * 1000 + 90559});
        for bad in [
            json!(null),
            json!("error"),
            json!([]),
            json!({}),
            json!({"used_percentage": 105}),
            json!({"used_percentage": -1}),
            json!({"used_percentage": "0"}),
            json!({"used_percentage": 50, "resets_at": "now"}),
            json!({"used_percentage": 50, "resets_at": 0}),
            json!({"used_percentage": 50, "resets_at": at * 1_000_000}),
            json!({"used_percentage": 50, "resets_at": at + 604816}),
        ] {
            for (short, week, minutes) in [(&good, &bad, 300), (&bad, &good, 10080)] {
                let payload = json!({"rate_limits":{"five_hour":short,"seven_day":week}});
                let s = claude_snapshot(payload.to_string().as_bytes(), at).unwrap();
                assert_eq!(s.limits.len(), 1);
                assert_eq!(
                    (s.limits[0].minutes, s.limits[0].left, s.limits[0].reset),
                    (minutes, 87.25, Some(at + 90))
                );
            }
        }
    }
}
