//! Strict parser for the visible text of an app's Usage pane. Only typed
//! readings survive. Unknown totals, windows and directions fail closed.
use super::{Limit, Provider, Snapshot, bridge};

const WEEK: u32 = 7 * 24 * 60;
const SESSION: u32 = 5 * 60;
const WEEKLY: &[&str] = &[
    "weekly usage limits",
    "weekly usage limit",
    "weekly limits",
    "weekly limit",
    "weekly usage",
    "weekly",
    "7-day limit",
    "7 days",
    "7 ngày",
    "hạn mức sử dụng hằng tuần",
    "hạn mức sử dụng hàng tuần",
    "giới hạn sử dụng hằng tuần",
    "giới hạn sử dụng hàng tuần",
    "hạn mức hằng tuần",
    "hạn mức hàng tuần",
    "giới hạn hàng tuần",
    "giới hạn hằng tuần",
    "hạn mức tuần",
    "hạn mức 7 ngày",
];
const SHORT: &[&str] = &[
    "5-hour usage limit",
    "5-hour limit",
    "5 hour limit",
    "5-hour usage",
    "5 hours",
    "5h",
    "hạn mức sử dụng trong 5 giờ",
    "giới hạn sử dụng trong 5 giờ",
    "hạn mức trong 5 giờ",
    "hạn mức 5 giờ",
    "giới hạn 5 giờ",
    "5 giờ",
];
const GROK: &[&str] = &[
    "weekly supergrok heavy limit",
    "weekly supergrok pro limit",
    "weekly supergrok lite limit",
    "weekly supergrok limit",
    "weekly grok limit",
    "hạn mức supergrok hàng tuần",
    "hạn mức supergrok hằng tuần",
    "giới hạn supergrok hàng tuần",
    "giới hạn supergrok hằng tuần",
];

fn tail<'a>(line: &'a str, headings: &[&str]) -> Option<&'a str> {
    headings.iter().find_map(|heading| {
        let rest = line.strip_prefix(heading)?;
        if !rest.is_empty() && !rest.starts_with([' ', ':', '·']) {
            return None;
        }
        let value = rest.trim_start_matches([' ', ':', '·']);
        (value.is_empty() || value.contains('%')).then_some(value)
    })
}

fn heading(line: &str, provider: Provider, current: bool) -> Option<(u32, &str)> {
    if provider == Provider::Grok {
        return tail(line, GROK).map(|s| (WEEK, s));
    }
    if let Some(rest) = tail(line, WEEKLY) {
        return Some((WEEK, rest));
    }
    let rest = tail(line, SHORT).or_else(|| match provider {
        Provider::Claude => tail(line, &["current session", "phiên hiện tại"]),
        Provider::Gemini if current => tail(
            line,
            &[
                "current usage",
                "mức sử dụng hiện tại",
                "lượng sử dụng hiện tại",
                "mức dùng hiện tại",
            ],
        ),
        _ => None,
    })?;
    Some((SESSION, rest))
}

fn direction(tag: &str, grok: bool) -> Option<bool> {
    match tag.trim_matches([' ', ':', '·']) {
        "used" | "đã dùng" | "đã sử dụng" => Some(true),
        "left" | "remaining" | "còn" | "còn lại" => Some(false),
        "of total" | "trên tổng số" | "tổng hạn mức" if grok => Some(true),
        _ => None,
    }
}

fn remaining(value: &str, grok: bool) -> Option<f64> {
    let value = if grok { value.split(" resets ").next()? } else { value };
    let (front, tag) = value.split_once('%')?;
    let n = front.find(|c: char| c.is_ascii_digit())?;
    let (prefix, digits) = front.split_at(n);
    let used = match (prefix.is_empty(), tag.is_empty()) {
        (false, true) => direction(prefix, grok)?,
        (true, false) => direction(tag, grok)?,
        _ => return None,
    };
    let digits = digits.trim().replace(',', ".");
    let (a, b) = digits.split_once('.').unwrap_or((&digits, ""));
    if a.len() > 3 || b.len() > 2 || digits.ends_with('.') || !a.bytes().chain(b.bytes()).all(|d| d.is_ascii_digit()) {
        return None;
    }
    let amount: f64 = digits.parse().ok()?;
    if !(0.0..=100.0).contains(&amount) {
        return None;
    }
    Some(if used { ((100. - amount) * 100.).round() / 100. } else { amount })
}

// Only a complete relative time with minute precision can be converted
// without guessing a calendar date, user's time zone, or reset frequency.
fn countdown(line: &str, window: u32, at: i64) -> Option<i64> {
    let mut rest = ["resets in ", "reset in ", "đặt lại sau ", "làm mới sau "]
        .iter()
        .find_map(|p| line.strip_prefix(p))?;
    let mut last = u32::MAX;
    let mut total: u32 = 0;
    while !rest.is_empty() {
        let n = rest.find(|c: char| !c.is_ascii_digit())?;
        let amount: u32 = rest[..n].parse().ok()?;
        rest = rest[n..].trim_start();
        let end = rest
            .find([' ', '0', '1', '2', '3', '4', '5', '6', '7', '8', '9'])
            .unwrap_or(rest.len());
        let unit = match &rest[..end] {
            "days" | "day" | "d" | "ngày" => 1440,
            "hours" | "hour" | "hr" | "hrs" | "h" | "giờ" => 60,
            "minutes" | "minute" | "min" | "mins" | "m" | "phút" => 1,
            _ => return None,
        };
        if last <= unit || (last < u32::MAX && amount >= last / unit) {
            return None;
        }
        total = total.checked_add(amount.checked_mul(unit)?)?;
        last = unit;
        rest = rest[end..].trim_start();
    }
    (last == 1 && (1..=window).contains(&total)).then(|| at + 60 * i64::from(total))
}

fn group(line: &str) -> Option<&'static str> {
    Some(match line {
        "gemini" | "gemini models" => "Gemini",
        "gemini pro" => "Gemini Pro",
        "gemini flash" => "Gemini Flash",
        "claude" => "Claude",
        "gpt" => "GPT",
        "claude/gpt" | "claude + gpt" | "claude and gpt models" | "claude & gpt" | "claude và gpt" => "Claude/GPT",
        _ => return None,
    })
}

pub(super) fn parse(provider: Provider, input: &str, at: i64) -> Option<Snapshot> {
    if input.len() > 32768 || input.contains('\0') {
        return None;
    }
    let lines: Vec<_> = input
        .lines()
        .map(|line| {
            line.split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .to_lowercase()
                .replace(['‐', '‑', '‒', '–', '—'], "-")
        })
        .filter(|s| !s.is_empty())
        .take_while(|s| {
            ![
                "extra usage",
                "credits",
                "usage credits",
                "mobile credits",
                "ai credits",
                "điểm ai",
                "tín dụng",
                "code review",
            ]
            .iter()
            .any(|prefix| s.starts_with(prefix))
        })
        .collect();
    if lines.len() > 256 {
        return None;
    }
    let current = lines
        .iter()
        .any(|s| tail(s, WEEKLY).is_some() || s.contains("5-hour window") || s.contains("trong 5 giờ"));
    let mut limits = Vec::new();
    let mut label = "";
    let mut i = 0;
    while i < lines.len() {
        let line = &lines[i];
        i += 1;
        let Some((minutes, inline)) = heading(line, provider, current) else {
            if provider == Provider::Antigravity {
                label = group(line).unwrap_or("");
            }
            continue;
        };
        let grok = provider == Provider::Grok;
        let mut left = if inline.is_empty() { None } else { Some(remaining(inline, grok)?) };
        let mut reset = None;
        let end = (i + 6).min(lines.len());
        while i < end {
            let value = lines[i].as_str();
            if heading(value, provider, current).is_some() {
                break;
            }
            if provider == Provider::Claude && matches!(value, "all models" | "tất cả mô hình" | "tất cả các mô hình") {
                i += 1;
                continue;
            }
            if value.starts_with("reset") || value.starts_with("đặt lại ") || value.starts_with("làm mới ") {
                if let Some(r) = countdown(value, minutes, at) {
                    if reset.is_some_and(|prior| r != prior) {
                        return None;
                    }
                    reset = Some(r);
                }
                i += 1;
                continue;
            }
            if !value.contains('%') && direction(value, grok).is_none() {
                break;
            }
            let amount = remaining(value, grok).or_else(|| {
                let next = lines.get(i + 1)?;
                let amount = remaining(&format!("{value} {next}"), grok)?;
                i += 1;
                Some(amount)
            })?;
            if left.is_some_and(|prior| amount != prior) {
                return None;
            }
            left = Some(amount);
            i += 1;
        }
        if let Some(left) = left {
            limits.push(Limit {
                minutes,
                label: label.to_string(),
                left,
                reset,
            });
        }
    }
    if provider == Provider::Antigravity && limits.iter().any(|v| v.label.is_empty()) {
        return None;
    }
    bridge::valid(provider, &limits).then_some(Snapshot { at, limits })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_samples_keep_only_real_windows_including_zero() {
        let limits = parse(
            Provider::Gemini,
            "Usage limits\nCurrent usage\n33% used\nResets in 2h 20m\nWeekly limit\n90%\nremaining\nAI credits\n50% left",
            200,
        )
        .unwrap()
        .limits;
        assert_eq!((limits[0].minutes, limits[0].left, limits[0].reset), (300, 67., Some(8600)));
        assert_eq!((limits[1].minutes, limits[1].left), (10080, 90.));
        let s = parse(
            Provider::Claude,
            "Phiên hiện tại\nĐã sử dụng 31,2%\nĐặt lại sau 1 giờ 05 phút\nGiới hạn hằng tuần\nTất cả mô hình\nCòn lại 0%",
            10,
        )
        .unwrap();
        assert_eq!((s.limits[0].left, s.limits[0].reset, s.limits[1].left), (68.8, Some(3910), 0.));
        let s = parse(Provider::Codex, "5‑hour usage limit: 80% left\nWeekly limit\n65% used", 12).unwrap();
        assert_eq!((s.limits[0].left, s.limits[1].left), (80., 35.));
        let s = parse(
            Provider::Antigravity,
            "Gemini Models\n5h\n12% remaining\nClaude and GPT models\nWeekly\n2% remaining",
            40,
        )
        .unwrap();
        assert_eq!(s.limits[1].label, "Claude/GPT");
    }

    #[test]
    fn app_grok_never_sums_subproducts() {
        let s = parse(Provider::Grok, "Weekly SuperGrok Limit\n10% of total Resets Monday, June 2 at 9:00\nChat\n2% of total\nAPI\n8% of total\nExtra Usage Credits\n40%", 20).unwrap();
        assert_eq!(s.limits.len(), 1);
        assert_eq!((s.limits[0].minutes, s.limits[0].left, s.limits[0].reset), (WEEK, 90., None));
        assert!(parse(Provider::Grok, "Weekly limit\n60% used", 20).is_none());
        assert!(parse(Provider::Grok, "Weekly SuperGrok Limit\nChat\n2% of total", 20).is_none());
    }

    #[test]
    fn rejects_unlabelled_ambiguous_and_untrusted_input() {
        for text in [
            "90% left",
            "5h\n1e1% left",
            "5h\n101% left",
            "weekly\n-1% used",
            "5h\n43%",
            "5h\n65% used left",
            "5h\n8% used\n90% remaining",
            "weekly\n12% left\nweekly\n31% used",
            "AI credits\nWeekly\n45% used",
            "Current usage\n52% used",
        ] {
            assert!(parse(Provider::Gemini, text, 10).is_none(), "{text}");
        }
        assert!(parse(Provider::Gemini, &format!("{}5h\n70% used", " ".repeat(33000)), 10).is_none());
        for value in [
            "Resets Monday",
            "resets in 4h",
            "resets in 1h 91m",
            "resets in 0m",
            "resets in 4294967295h 3m",
        ] {
            assert_eq!(countdown(value, 300, 10), None);
        }
    }
}
