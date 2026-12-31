//! Antigravity's model groups, as reported by Google's own agy usage command.
//! Gemini here is the Antigravity quota, separate from the Gemini chat app.

use super::{Failure, Limit};
use serde_json::Value;
use std::env;
use std::path::{Component, Path, PathBuf, Prefix};

pub(super) fn read() -> Result<Vec<Limit>, Failure> {
    let exe = executable().ok_or(Failure::Missing)?;
    // Before 1.5.22 "usage" was not a command. Never pass it as a prompt.
    if !supports_usage(&super::run(&exe, &["--version"], b"")?) {
        return Err(Failure::Unsupported);
    }
    let output = super::run(&exe, &["usage", "--json"], b"")?;
    parse(&output, super::now())
}

fn supports_usage(version: &str) -> bool {
    let mut parts = version.trim().trim_start_matches('v').split('.');
    let mut next = || parts.next()?.parse::<u32>().ok();
    match (next(), next(), next()) {
        (Some(a), Some(b), Some(c)) => (a, b, c) >= (1, 5, 22) && parts.next().is_none(),
        _ => false,
    }
}

// Skip relative PATH entries, including empty ones, and network shares.
fn local(path: &Path) -> bool {
    path.is_absolute()
        && matches!(path.components().next(), Some(Component::Prefix(p))
            if matches!(p.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)))
}

fn executable() -> Option<PathBuf> {
    let installed = [
        ("LOCALAPPDATA", r"agy\bin"),
        ("USERPROFILE", r".gemini\bin"),
        ("USERPROFILE", r".local\bin"),
        ("LOCALAPPDATA", r"Programs\Antigravity\resources\bin"),
        ("ProgramFiles", r"Antigravity\resources\bin"),
    ];
    let path = env::var_os("PATH").unwrap_or_default();
    installed
        .into_iter()
        .filter_map(|(key, dir)| Some(PathBuf::from(env::var_os(key)?).join(dir)))
        .chain(env::split_paths(&path))
        .filter(|dir| local(dir))
        .map(|dir| dir.join("agy.exe"))
        .find(|exe| exe.is_file())
}

fn parse(output: &str, at: i64) -> Result<Vec<Limit>, Failure> {
    let data: Value = serde_json::from_str(output).map_err(|_| Failure::Unavailable)?;
    if data["status"] != "SUCCESS" {
        let error = data["error"].as_str().unwrap_or_default().to_ascii_lowercase();
        return Err(if error.contains("sign in") || error.contains("authentication failed") {
            Failure::SignIn
        } else if error.contains("api key") || error.contains("no quota summary") {
            Failure::Unsupported
        } else {
            Failure::Unavailable
        });
    }
    let command = &data["command"];
    if command["name"] != "usage" {
        return Err(Failure::Unsupported);
    }
    let groups = command["data"]["groups"].as_array().ok_or(Failure::Unsupported)?;
    let mut limits = Vec::<Limit>::new();
    for group in groups {
        // Never pass through descriptions, account names or arbitrary CLI text.
        let label = match group["name"].as_str() {
            Some("Gemini Models" | "Gemini") => "Gemini",
            Some("Claude and GPT models" | "Claude and GPT Models") => "Claude/GPT",
            _ => continue,
        };
        let Some(buckets) = group["buckets"].as_array() else {
            continue;
        };
        for bucket in buckets {
            let Some(limit) = window(label, bucket, at) else { continue };
            if let Some(other) = limits.iter_mut().find(|l| l.label == label && l.minutes == limit.minutes) {
                // Some responses contain both sides of a reset. Compare
                // percentages only among readings with the same freshness.
                let expired = |v: &Limit| v.reset.is_some_and(|r| r <= at);
                if (expired(&limit), limit.left) < (expired(other), other.left) {
                    *other = limit;
                }
            } else {
                limits.push(limit);
            }
        }
    }
    if limits.is_empty() {
        return Err(Failure::Unsupported);
    }
    limits.sort_by_key(|l| (l.label != "Gemini", l.minutes));
    Ok(limits)
}

fn window(label: &str, bucket: &Value, at: i64) -> Option<Limit> {
    // A 5h window may still say 100% when a spent weekly quota disables it.
    if bucket["disabled"] == true || !bucket["remaining_amount"].is_null() {
        return None;
    }
    let minutes = match bucket.get("window") {
        Some(v) if v == "5h" => 300,
        Some(v) if v == "weekly" => 10080,
        None => 0,
        _ => return None,
    };
    let fraction = bucket["remaining_fraction"].as_f64()?;
    // agy 1.6.4 sometimes reports just over one full weekly allowance.
    if !(0.0..=1.01).contains(&fraction) {
        return None;
    }
    let reset = bucket["reset_time"]
        .as_str()
        .and_then(|time| chrono::DateTime::parse_from_rfc3339(time).ok())
        .filter(|time| time.offset().local_minus_utc().unsigned_abs() <= 14 * 3600)
        .map(|time| time.timestamp())
        // Epoch zero means the window hasn't started. Keep real past
        // deadlines so the dashboard can mark those buckets expired.
        .filter(|&seconds| seconds > 0 && (minutes == 0 || seconds <= super::latest_reset(at, minutes)));
    Some(Limit {
        label: label.into(),
        minutes,
        left: fraction.min(1.0) * 100.0,
        reset,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    const NOW: i64 = 1_893_452_400; // 2029-12-31 23:00 UTC

    fn usage(groups: Value) -> Result<Vec<Limit>, Failure> {
        parse(
            &json!({
                "status": "SUCCESS",
                "usage": {"total_tokens": 0},
                "command": {"name": "usage", "data": {"groups": groups}}
            })
            .to_string(),
            NOW,
        )
    }

    #[test]
    #[ignore = "asks the installed Antigravity CLI for the signed-in account's limits"]
    fn live_antigravity_quota() {
        let limits = read().unwrap();
        assert!(!limits.is_empty());
        assert!(limits.iter().all(|limit| (0.0..=100.0).contains(&limit.left)));
        let at = super::super::now();
        let upcoming = limits.iter().filter(|limit| limit.reset.is_some_and(|t| t > at)).count();
        println!("Antigravity windows {} with future reset {upcoming}", limits.len());
        assert!(limits.iter().any(|limit| limit.reset.is_none_or(|t| t > at)));
    }

    #[test]
    fn only_cli_versions_with_a_usage_command_are_asked_for_quota() {
        assert!(!supports_usage("1.5.21"));
        assert!(!supports_usage("1.5.22-rc1"));
        assert!(!supports_usage("unknown"));
        assert!(supports_usage("1.5.22\r\n"));
        assert!(supports_usage("1.6.4"));
    }

    #[test]
    fn a_path_entry_cannot_pick_up_a_cli_in_the_working_folder_or_on_a_share() {
        for name in ["", ".", "bin", r"C:relative", r"\bin", r"\\server\share\bin"] {
            assert!(!local(Path::new(name)));
        }
        assert!(local(Path::new(r"D:\Programs\agy\bin")));
    }

    #[test]
    fn each_group_keeps_its_own_percent_left_and_reset() {
        let limits = usage(json!([
            {"name":"Gemini Models", "buckets":[
                {"window":"weekly", "remaining_fraction":0.875, "reset_time":"2030-01-01T00:00:00Z"},
                {"window":"5h", "remaining_fraction":0.25}
            ]},
            {"name":"Claude and GPT models", "buckets":[
                {"window":"weekly", "remaining_fraction":0},
                {"window":"5h", "disabled":true, "remaining_fraction":1}
            ]}
        ]))
        .unwrap();
        assert_eq!(limits.len(), 3);
        assert_eq!(limits[0].label, "Gemini");
        assert_eq!((limits[0].minutes, limits[0].left, limits[0].reset), (300, 25.0, None));
        assert_eq!(
            (limits[1].minutes, limits[1].left, limits[1].reset),
            (10080, 87.5, Some(1893456000))
        );
        assert_eq!(limits[2].label, "Claude/GPT");
        assert_eq!((limits[2].minutes, limits[2].left), (10080, 0.0));
    }

    #[test]
    fn an_unused_week_can_have_neither_a_reset_nor_a_five_hour_limit() {
        let limits = usage(json!([{"name":"Gemini Models", "buckets":[
            {"window":"weekly", "remaining_fraction":1.005, "reset_time":"1970-01-01T00:00:00Z"}
        ]}]))
        .unwrap();
        assert_eq!(limits.len(), 1);
        assert_eq!((limits[0].minutes, limits[0].left, limits[0].reset), (10080, 100.0, None));
    }

    #[test]
    fn duplicate_windows_keep_the_lower_reading_with_its_own_deadline() {
        let limits = usage(json!([{"name":"Gemini Models", "buckets":[
            {"window":"5h", "remaining_fraction":0.75, "reset_time":"2030-01-01T00:00:00Z"},
            {"window":"5h", "remaining_fraction":0.5, "reset_time":"2030-01-01T01:00:00Z"}
        ]}]))
        .unwrap();
        assert_eq!(limits.len(), 1);
        assert_eq!((limits[0].left, limits[0].reset), (50.0, Some(1893459600)));
    }

    #[test]
    fn old_bucket_never_masks_a_lower_priority_current_reading() {
        let limits = usage(json!([{"name":"Gemini Models", "buckets":[
            {"window":"5h", "remaining_fraction":0, "reset_time":"2029-12-31T23:00:00Z"},
            {"window":"5h", "remaining_fraction":0.75, "reset_time":"2030-01-01T07:00:00.125+07:00"},
            {"window":"5h", "remaining_fraction":0.01, "reset_time":"2029-12-31T22:59:59Z"}
        ]}]))
        .unwrap();
        assert_eq!(limits.len(), 1);
        assert_eq!((limits[0].left, limits[0].reset), (75.0, Some(NOW + 3600)));
    }

    #[test]
    fn a_full_week_reported_by_a_slightly_faster_server_keeps_its_exact_reset() {
        let limits = usage(json!([{"name":"Gemini Models", "buckets":[
            {"window":"weekly", "remaining_fraction":1.0, "reset_time":"2030-01-07T23:00:02Z"}
        ]}]))
        .unwrap();
        assert_eq!(limits[0].reset, Some(NOW + 604_802));
    }

    #[test]
    fn invalid_or_out_of_window_resets_never_become_a_clock() {
        for time in [
            "2030-02-30T03:00:00Z",
            "2030-01-01T02:30:00",
            "2030-01-01T04:00:16Z",
            "2030-01-01T15:00:00+15:00",
        ] {
            let limits = usage(json!([{"name":"Gemini", "buckets":[
                {"window":"5h", "remaining_fraction":0.5, "reset_time":time}
            ]}]))
            .unwrap();
            assert_eq!((limits[0].left, limits[0].reset), (50., None), "{time}");
        }
    }

    #[test]
    fn counts_and_invalid_or_unrelated_data_are_never_shown_as_percentages() {
        let result = usage(json!([
            {"name":"Unknown", "buckets":[{"remaining_fraction":1}]},
            {"name":"Gemini Models", "buckets":[
                {"window":"5h","remaining_amount":50},
                {"window":"weekly","remaining_fraction":"0.25"},
                {"window":"weekly","remaining_fraction":67},
                {"window":"weekly","remaining_fraction":-0.1},
                {"window":"weekly","disabled":true,"remaining_fraction":0.75}
            ]}
        ]));
        assert!(matches!(result, Err(Failure::Unsupported)));
        assert!(matches!(parse("not json", NOW), Err(Failure::Unavailable)));
        assert!(matches!(
            parse(r#"{"status":"ERROR","error":"Please sign in"}"#, NOW),
            Err(Failure::SignIn)
        ));
    }
}
