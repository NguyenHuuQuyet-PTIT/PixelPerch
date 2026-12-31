//! Ask the installed Codex app server for its plan limits. Codex handles
//! sign-in. We never open its credentials or conversations.

use super::{Failure, Limit};
use crate::taskbar::jumplist::package_install_dir;
use serde_json::Value;
use std::env;
use std::path::{Component, Path, PathBuf, Prefix};

// One JSON message per line. Keep stdin open until the second answer:
// closing it after the write can cancel the request while it is in flight.
const REQUESTS: &str = concat!(
    r#"{"method":"initialize","id":1,"params":{"clientInfo":{"name":"pixelperch","title":"PixelPerch","version":""#,
    env!("CARGO_PKG_VERSION"),
    r#""},"capabilities":{}}}"#,
    "\n",
    r#"{"method":"initialized","params":{}}"#,
    "\n",
    r#"{"method":"account/rateLimits/read","id":2}"#,
    "\n",
);

pub(super) fn read() -> Result<Vec<Limit>, Failure> {
    let exe = executable().ok_or(Failure::Missing)?;
    let output = super::run_until(&exe, &["app-server"], REQUESTS.as_bytes(), |line| reply(line).is_some())?;
    parse(&output, super::now())
}

fn executable() -> Option<PathBuf> {
    if let Some(dir) = package_install_dir("OpenAI.Codex_2p2nqsd0c76g0") {
        let exe = dir.join(r"app\resources\codex.exe");
        if exe.is_file() {
            return Some(exe);
        }
    }
    env::split_paths(&env::var_os("PATH")?).find_map(|dir| cli(&dir))
}

fn cli(dir: &Path) -> Option<PathBuf> {
    // Ignore empty or relative PATH entries and network shares.
    if !dir.is_absolute()
        || !matches!(dir.components().next(),
        Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)))
    {
        return None;
    }
    let exe = dir.join("codex.exe");
    if exe.is_file() {
        return Some(exe);
    }
    // A global npm install puts a .cmd shim on PATH. Launch its native
    // executable directly so no command interpreter is involved.
    if !dir.join("codex.cmd").is_file() {
        return None;
    }
    let openai = dir.join(r"node_modules\@openai");
    let base = openai.join("codex");
    for (arch, cpu) in [("x64", "x86_64"), ("arm64", "aarch64")] {
        let package = format!("codex-win32-{arch}");
        let nested = base.join(r"node_modules\@openai").join(&package);
        for root in [nested, openai.join(package), base.clone()] {
            let vendor = root.join(format!(r"vendor\{cpu}-pc-windows-msvc"));
            for file in [r"bin\codex.exe", r"codex\codex.exe"] {
                let exe = vendor.join(file);
                if exe.is_file() {
                    return Some(exe);
                }
            }
        }
    }
    None
}

fn reply(line: &str) -> Option<Value> {
    let message: Value = serde_json::from_str(line).ok()?;
    // Notifications and requests from the server are not responses.
    if message.get("method").is_some() {
        return None;
    }
    match message["id"].as_u64()? {
        1 if !message["error"].is_null() => Some(message),
        2 => Some(message),
        _ => None,
    }
}

fn parse(output: &str, at: i64) -> Result<Vec<Limit>, Failure> {
    let message = output.lines().find_map(reply).ok_or(Failure::Unavailable)?;
    let error = &message["error"];
    if !error.is_null() {
        let text = error["message"].as_str().unwrap_or_default().to_ascii_lowercase();
        return Err(
            if text.contains("authentication required") || text.contains("unauthorized") || text.contains("401") {
                Failure::SignIn
            } else if error["code"] == -32601 || error["data"]["reason"] == "usageUnavailable" {
                Failure::Unsupported
            } else {
                Failure::Unavailable
            },
        );
    }
    let result = &message["result"];
    // The single-bucket view is for old servers. When a map is available,
    // never use the first entry: it may be a limit on one model.
    let plan = match &result["rateLimitsByLimitId"] {
        Value::Null => &result["rateLimits"],
        map => &map["codex"],
    };
    if !plan.is_object() || !(plan["limitId"].is_null() || plan["limitId"] == "codex") {
        return Err(Failure::Unsupported);
    }
    let mut limits = Vec::new();
    for (key, ordinal) in [("primary", "#1"), ("secondary", "#2")] {
        let window = &plan[key];
        let Some(used) = window["usedPercent"].as_f64().filter(|p| (0.0..=100.0).contains(p)) else {
            continue;
        };
        let minutes = match &window["windowDurationMins"] {
            Value::Null => 0,
            n => match n.as_u64().and_then(|v| u32::try_from(v).ok()) {
                Some(m) if m > 0 => m,
                _ => continue,
            },
        };
        let reset = match &window["resetsAt"] {
            Value::Null => None,
            n => match n.as_i64() {
                // The app server uses Unix seconds. Treat 13 digits as
                // milliseconds only when the result fits a declared period.
                // An elapsed reset must stay elapsed, even on a new read.
                Some(t @ 0..=253_402_300_799) => (minutes == 0 || t <= super::latest_reset(at, minutes)).then_some(t),
                Some(t @ 1_000_000_000_000..=9_999_999_999_999)
                    if minutes > 0 && (t / 1000).abs_diff(at) <= u64::from(minutes) * 60 + 15 =>
                {
                    Some(t / 1000)
                }
                _ => continue,
            },
        };
        let label = if minutes == 0 { ordinal.into() } else { String::new() };
        limits.push(Limit {
            label,
            minutes,
            left: 100.0 - used,
            reset,
        });
    }
    if limits.is_empty() { Err(Failure::Unsupported) } else { Ok(limits) }
}

#[cfg(test)]
mod tests {
    use super::*;
    const NOW: i64 = 1_899_999_000;

    #[test]
    #[ignore = "asks the installed Codex client for the signed-in account's limits"]
    fn live_codex_quota() {
        let windows = read().unwrap();
        assert!(!windows.is_empty());
        assert!(windows.iter().all(|w| (0.0..=100.0).contains(&w.left)));
        let at = super::super::now();
        let upcoming = windows.iter().filter(|limit| limit.reset.is_some_and(|t| t > at)).count();
        println!("Codex windows {} with future reset {upcoming}", windows.len());
        assert!(windows.iter().any(|limit| limit.reset.is_none_or(|t| t > at)));
    }

    #[test]
    fn never_searches_the_working_directory_or_a_unc_share() {
        for dir in ["", ".", "bin", r"C:tools", r"\\host\share"] {
            assert!(cli(Path::new(dir)).is_none());
        }
    }

    #[test]
    fn the_only_request_after_initialization_reads_the_limits() {
        let messages: Vec<Value> = REQUESTS.lines().map(|s| serde_json::from_str(s).unwrap()).collect();
        assert!(REQUESTS.ends_with('\n'));
        assert_eq!(messages.len(), 3);
        assert_eq!(messages[0]["method"], "initialize");
        assert_eq!(messages[1]["method"], "initialized");
        assert_eq!(messages[2]["method"], "account/rateLimits/read");
        assert_eq!(messages[2]["id"], 2);
    }

    #[test]
    fn waits_for_our_answer_and_keeps_the_two_windows_separate() {
        let output = r#"{"id":1,"result":{}}
{"method":"account/rateLimits/updated","params":{}}
{"method":"server/request","id":2}
{"id":2,"result":{"rateLimitsByLimitId":{"other":{"primary":{"usedPercent":99}},"codex":{"primary":{"usedPercent":17.5,"windowDurationMins":300,"resetsAt":1900000000},"secondary":{"usedPercent":100,"windowDurationMins":10080}}}}}"#;
        let limits = parse(output, NOW).unwrap();
        assert_eq!(limits.len(), 2);
        assert_eq!((limits[0].left, limits[0].minutes, limits[0].reset), (82.5, 300, Some(1900000000)));
        assert_eq!((limits[1].left, limits[1].minutes, limits[1].reset), (0.0, 10080, None));
    }

    #[test]
    fn an_older_server_can_leave_out_the_duration() {
        let limits = parse(r#"{"id":2,"result":{"rateLimits":{"primary":{"usedPercent":0}}}}"#, NOW).unwrap();
        assert_eq!((limits[0].left, limits[0].minutes, limits[0].reset), (100.0, 0, None));
    }

    #[test]
    fn keeps_a_current_week_when_the_first_window_has_already_reset() {
        let snapshot = super::super::Snapshot {
            at: NOW,
            limits: parse(
                &serde_json::json!({"id":2,"result":{"rateLimits":{
                    "primary":{"usedPercent":75,"windowDurationMins":300,"resetsAt":1899999000},
                    "secondary":{"usedPercent":27,"windowDurationMins":10080,"resetsAt":1_900_000_000_999_i64}
                }}})
                .to_string(),
                NOW,
            )
            .unwrap(),
        };
        assert!(snapshot.expired(&snapshot.limits[0], NOW));
        assert_eq!(snapshot.limits[1].reset, Some(1_900_000_000));
        assert!(!snapshot.expired(&snapshot.limits[1], NOW));
    }

    #[test]
    fn never_displays_a_deadline_beyond_the_declared_window() {
        let output = serde_json::json!({"id":2,"result":{"rateLimits":{
            "primary":{"usedPercent":23,"windowDurationMins":300,"resetsAt":253_402_300_799_i64},
            "secondary":{"usedPercent":17,"windowDurationMins":10080,"resetsAt":1_909_999_000_000_i64}
        }}});
        let limits = parse(&output.to_string(), NOW).unwrap();
        assert_eq!(limits.len(), 1);
        assert_eq!((limits[0].left, limits[0].reset), (77., None));
    }

    #[test]
    fn neither_a_model_limit_nor_invalid_data_is_a_plan_reading() {
        for snapshot in [
            r#"{"limitId":"codex_other","primary":{"usedPercent":23}}"#,
            r#"{"primary":{"usedPercent":-1},"secondary":{"usedPercent":101}}"#,
            r#"{"primary":{"usedPercent":10,"resetsAt":1900000000000}}"#,
            r#"{"primary":{"usedPercent":"12"}}"#,
        ] {
            let output = format!(r#"{{"id":2,"result":{{"rateLimits":{snapshot}}}}}"#);
            assert!(matches!(parse(&output, NOW), Err(Failure::Unsupported)));
        }
    }

    #[test]
    fn missing_login_is_different_from_no_reply() {
        let error = r#"{"id":2,"error":{"code":-32600,"message":"chatgpt authentication required to read rate limits"}}"#;
        assert!(matches!(parse(error, NOW), Err(Failure::SignIn)));
        assert!(matches!(parse(r#"{"id":1,"result":{}}"#, NOW), Err(Failure::Unavailable)));
    }
}
