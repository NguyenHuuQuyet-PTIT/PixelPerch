//! Claude Desktop's local plan readings. This undocumented cache has no
//! reset times. A refresh must keep the sample's age, even after a restart.

use super::{Failure, Limit, Snapshot};
use serde_json::Value;
use std::fs::{self, File};
use std::io::{ErrorKind, Read};
use std::path::PathBuf;

const HISTORY: &str = "plan-usage-history.json";
const MAX_BYTES: u64 = 2 * 1024 * 1024;

fn locations() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(path) = std::env::var_os("APPDATA").map(PathBuf::from).filter(|p| p.is_absolute()) {
        roots.push(path.join("Claude"));
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).filter(|p| p.is_absolute()) {
        // MSIX redirects Roaming into its package. Only look one level down.
        for folder in ["Packages", "Claude-Data"] {
            let Ok(entries) = fs::read_dir(local.join(folder)) else {
                continue;
            };
            for entry in entries.flatten() {
                let mut path = entry.path();
                if folder == "Packages" {
                    let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
                    if !name.starts_with("claude_") && !name.starts_with("anthropicpbc.claude_") {
                        continue;
                    }
                    path.push(r"LocalCache\Roaming\Claude");
                }
                if entry.file_type().is_ok_and(|t| t.is_dir()) {
                    roots.push(path);
                }
            }
        }
    }
    roots
}

pub(super) fn read() -> Result<Snapshot, Failure> {
    let mut latest = Latest::default();
    let now = super::now();
    for root in locations() {
        for path in [root.join(HISTORY), root.join("appdata").join(HISTORY)] {
            match File::open(path) {
                Ok(file) => latest.include(file, now)?,
                Err(e) if e.kind() == ErrorKind::NotFound => continue,
                Err(_) => return Err(Failure::Unavailable),
            }
        }
    }
    latest.snapshot()
}

#[derive(Default)]
struct Latest {
    // Used only to reject mixed accounts, including across installations.
    org: Option<String>,
    millis: i64,
    limits: Vec<Limit>,
    bytes: u64,
}

impl Latest {
    fn include(&mut self, source: impl Read, now: i64) -> Result<(), Failure> {
        let mut data = Vec::new();
        source
            .take(MAX_BYTES - self.bytes + 1)
            .read_to_end(&mut data)
            .map_err(|_| Failure::Unavailable)?;
        self.bytes += data.len() as u64;
        if self.bytes > MAX_BYTES {
            return Err(Failure::Unsupported);
        }
        let history: Value = serde_json::from_slice(&data).map_err(|_| Failure::Unsupported)?;
        if history["version"] != 2 {
            return Err(Failure::Unsupported);
        }
        for sample in history["samples"].as_array().ok_or(Failure::Unsupported)? {
            let Some(t) = sample["t"].as_i64() else { continue };
            // A seconds timestamp, or a clock far ahead of ours, is not usable.
            if t < 1_000_000_000_000 || t / 1000 > now + 60 {
                continue;
            }
            let windows = [("fh", 300), ("sd", 10080)].map(|(key, minutes)| {
                let used = sample["u"][key].as_f64().filter(|p| (0.0..=100.0).contains(p))?;
                Some(Limit {
                    label: String::new(),
                    minutes,
                    left: 100.0 - used,
                    reset: None,
                })
            });
            if windows.iter().all(Option::is_none) {
                continue;
            }
            let org = match &sample["org"] {
                Value::Null => None,
                Value::String(s) => Some(s.as_str()),
                _ => return Err(Failure::Unsupported),
            };
            if self.millis == 0 {
                self.org = org.map(str::to_owned);
            } else if self.org.as_deref() != org {
                return Err(Failure::Unsupported);
            }
            if t > self.millis {
                // Never fill a missing window from an older sample.
                self.limits.clear();
                self.limits.extend(windows.into_iter().flatten());
                self.millis = t;
            }
        }
        Ok(())
    }

    fn snapshot(self) -> Result<Snapshot, Failure> {
        if self.bytes == 0 {
            Err(Failure::Missing)
        } else if self.limits.is_empty() {
            Err(Failure::Unsupported)
        } else {
            Ok(Snapshot {
                at: self.millis / 1000,
                limits: self.limits,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const NOW: i64 = 1_800_000_000;

    fn parse(data: &str) -> Result<Snapshot, Failure> {
        let mut latest = Latest::default();
        latest.include(data.as_bytes(), NOW)?;
        latest.snapshot()
    }

    #[test]
    fn uses_the_newest_valid_sample_without_reset_times_or_identity() {
        let data = r#"{"version":2,"samples":[
            {"t":1799998800100,"org":"private","u":{"fh":33.5,"sd":100}},
            {"t":1799998800000,"org":"private","u":{"fh":12}},
            {"t":1799998900000,"org":"private","u":{"fh":-1,"sd":101}},
            {"t":1900000000000,"org":"private","u":{"fh":0}}
        ]}"#;
        let report = parse(data).unwrap();
        assert_eq!(report.at, 1799998800);
        assert_eq!(report.limits.len(), 2);
        assert_eq!((report.limits[0].minutes, report.limits[0].left), (300, 66.5));
        assert_eq!((report.limits[1].minutes, report.limits[1].left), (10080, 0.0));
        assert!(report.limits.iter().all(|w| w.reset.is_none() && report.expired(w, NOW)));
        assert!(!serde_json::to_string(&report).unwrap().contains("private"));
    }

    #[test]
    fn millisecond_order_is_preserved_without_inventing_reset_times() {
        // Two samples in one second are distinct. A seconds or microseconds
        // timestamp cannot replace the latest genuine millisecond sample.
        let data = r#"{"version":2,"samples":[
            {"t":1799999999999,"u":{"fh":30}},
            {"t":1799999999001,"u":{"fh":50,"sd":50}},
            {"t":1800000000,"u":{"fh":99}},
            {"t":1800000000000000,"u":{"fh":100}}
        ]}"#;
        let report = parse(data).unwrap();
        assert_eq!(report.at, NOW - 1);
        assert_eq!(report.limits.len(), 1);
        assert_eq!((report.limits[0].left, report.limits[0].reset), (70., None));
        assert!(!report.expired(&report.limits[0], NOW + 898));
        assert!(report.expired(&report.limits[0], NOW + 899));
    }

    #[test]
    fn a_missing_window_stays_missing() {
        let data = r#"{"version":2,"samples":[{"t":1799999900000,"u":{"fh":22}},{"t":1800000000000,"u":{"sd":0}}]}"#;
        let report = parse(data).unwrap();
        assert_eq!(report.limits.len(), 1);
        assert_eq!((report.limits[0].minutes, report.limits[0].left), (10080, 100.0));
    }

    #[test]
    fn rejects_ambiguous_accounts_even_in_different_files() {
        let mut latest = Latest::default();
        let a = r#"{"version":2,"samples":[{"t":1799999900000,"org":"one","u":{"fh":10}}]}"#;
        let b = r#"{"version":2,"samples":[{"t":1799999800000,"org":"two","u":{"sd":20}}]}"#;
        latest.include(a.as_bytes(), NOW).unwrap();
        assert_eq!(latest.include(b.as_bytes(), NOW), Err(Failure::Unsupported));
    }

    #[test]
    fn skips_invalid_formats_and_bounds_the_total_read() {
        assert!(matches!(Latest::default().snapshot(), Err(Failure::Missing)));
        for bad in [
            r#"{"version":1,"samples":[{"t":1799999900000,"u":{"fh":10}}]}"#,
            r#"{"version":2,"samples":[{"t":1799999900,"u":{"fh":10}}]}"#,
            r#"{"version":2,"samples":[{"t":1799999900000,"u":{"fh":"0"}}]}"#,
            r#"{"version":2,"samples":[]}"#,
        ] {
            assert!(matches!(parse(bad), Err(Failure::Unsupported)));
        }
        let mut latest = Latest::default();
        assert_eq!(latest.include(std::io::repeat(b' '), NOW), Err(Failure::Unsupported));
        assert_eq!(latest.bytes, MAX_BYTES + 1);
    }
}
