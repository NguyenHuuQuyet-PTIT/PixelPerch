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
    parse(&super::run(&exe, &["usage", "--json"], b"")?)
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

fn parse(output: &str) -> Result<Vec<Limit>, Failure> {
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
            let Some(limit) = window(label, bucket) else { continue };
            if let Some(other) = limits.iter_mut().find(|l| l.label == label && l.minutes == limit.minutes) {
                if limit.left < other.left {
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

fn window(label: &str, bucket: &Value) -> Option<Limit> {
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
        .map(|time| time.timestamp())
        .filter(|seconds| *seconds > 0); // Epoch zero means the window hasn't started.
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

    fn usage(groups: Value) -> Result<Vec<Limit>, Failure> {
        parse(
            &json!({
                "status": "SUCCESS",
                "usage": {"total_tokens": 0},
                "command": {"name": "usage", "data": {"groups": groups}}
            })
            .to_string(),
        )
    }

    #[test]
    #[ignore = "asks the installed Antigravity CLI for the signed-in account's limits"]
    fn live_antigravity_quota() {
        let limits = read().unwrap();
        assert!(!limits.is_empty());
        assert!(limits.iter().all(|limit| (0.0..=100.0).contains(&limit.left)));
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
        assert!(matches!(parse("not json"), Err(Failure::Unavailable)));
        assert!(matches!(
            parse(r#"{"status":"ERROR","error":"Please sign in"}"#),
            Err(Failure::SignIn)
        ));
    }
}
