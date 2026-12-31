//! Strict parser for the visible text of an app's Usage pane. Only typed
//! readings survive. Unknown totals, windows and directions fail closed.
use super::{Limit, Provider, Snapshot, bridge};
use chrono::{NaiveDate, NaiveTime};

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
    "weekly pool",
    "included weekly usage",
    "hạn mức supergrok hàng tuần",
    "hạn mức supergrok hằng tuần",
    "giới hạn supergrok hàng tuần",
    "giới hạn supergrok hằng tuần",
];

fn tail<'a>(line: &'a str, headings: &[&str]) -> Option<&'a str> {
    headings.iter().find_map(|heading| {
        let rest = line.strip_prefix(heading)?;
        if !rest.is_empty() && !rest.starts_with([' ', ':', '·', '•']) {
            return None;
        }
        let value = rest.trim_start_matches([' ', ':', '·', '•']);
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

fn digits(s: &str, length: std::ops::RangeInclusive<usize>) -> Option<u32> {
    if !length.contains(&s.len()) || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

// Durations rounded to just days or hours cannot identify a reset minute.
fn duration(mut rest: &str) -> Option<u32> {
    if rest.contains(':') {
        let (h, rest) = rest.split_once(':')?;
        let (m, s) = rest.split_once(':')?;
        let (h, m, s) = (digits(h, 1..=3)?, digits(m, 2..=2)?, digits(s, 2..=2)?);
        return (m < 60 && s < 60).then_some(h * 3600 + m * 60 + s);
    }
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
            "days" | "day" | "d" | "ngày" => 86400,
            "hours" | "hour" | "hr" | "hrs" | "h" | "giờ" => 3600,
            "minutes" | "minute" | "min" | "mins" | "m" | "phút" => 60,
            "seconds" | "second" | "sec" | "secs" | "s" | "giây" => 1,
            _ => return None,
        };
        if last <= unit || (last < u32::MAX && amount >= last / unit) {
            return None;
        }
        total = total.checked_add(amount.checked_mul(unit)?)?;
        last = unit;
        rest = rest[end..].trim_start();
    }
    (last <= 60 || (total == 0 && last != u32::MAX)).then_some(total)
}

// Never apply the PC's current offset to a clock from another service.
// The displayed timestamp must explicitly contain its own timezone.
fn with_zone(text: &str) -> Option<(&str, i64)> {
    for suffix in ["utc", "gmt", "z"] {
        if let Some(date) = text.strip_suffix(suffix) {
            return Some((date.trim_end(), 0));
        }
    }
    let index = text.rfind(['+', '-'])?;
    let (body, zone) = text.split_at(index);
    let sign = if zone.starts_with('-') { -1 } else { 1 };
    let offset = &zone[1..];
    let body = body.trim_end();
    let named = body.strip_suffix("utc").or_else(|| body.strip_suffix("gmt"));
    let (h, m) = if let Some((h, m)) = offset.split_once(':') {
        (digits(h, if named.is_some() { 1..=2 } else { 2..=2 })?, digits(m, 2..=2)?)
    } else if digits(offset, 4..=4).is_some() {
        (digits(&offset[..2], 2..=2)?, digits(&offset[2..], 2..=2)?)
    } else if named.is_some() {
        (digits(offset, 1..=2)?, 0)
    } else {
        return None;
    };
    if m >= 60 || h > 14 || h == 14 && m != 0 {
        return None;
    }
    Some((named.unwrap_or(body).trim_end(), sign * i64::from(3600 * h + 60 * m)))
}

fn absolute(text: &str, vietnamese: bool, at: i64) -> Option<i64> {
    let normalized;
    let text = if let Some((date, zone)) = text.strip_suffix(')').and_then(|body| body.rsplit_once(" (")) {
        if !zone.starts_with("utc") && !zone.starts_with("gmt") {
            return None;
        }
        normalized = format!("{date} {zone}");
        normalized.as_str()
    } else {
        text
    };
    let (body, offset) = with_zone(text)?;
    // "Today" and "tomorrow" belong to the displayed zone, which can
    // already be a different calendar day from either UTC or Windows.
    let relative = body
        .strip_prefix("today ")
        .map(|clock| (false, clock))
        .or_else(|| body.strip_prefix("tomorrow ").map(|clock| (true, clock)))
        .or_else(|| body.strip_prefix("hôm nay ").map(|clock| (false, clock)))
        .or_else(|| body.strip_prefix("ngày mai ").map(|clock| (true, clock)));
    let (date, clock) = if let Some((tomorrow, clock)) = relative {
        let today = chrono::DateTime::from_timestamp(at.checked_add(offset)?, 0)?.date_naive();
        let date = if tomorrow { today.succ_opt()? } else { today };
        (
            date,
            clock.strip_prefix("at ").or_else(|| clock.strip_prefix("lúc ")).unwrap_or(clock),
        )
    } else if body.contains('-') {
        let (date, clock) = body.split_once(['t', ' '])?;
        (NaiveDate::parse_from_str(date, "%Y-%m-%d").ok()?, clock)
    } else if vietnamese && body.contains('/') {
        let (date, clock) = body.strip_prefix("ngày ").unwrap_or(body).split_once(' ')?;
        let (date, clock) = if date.contains('/') {
            (date.trim_end_matches(','), clock.strip_prefix("lúc ").unwrap_or(clock))
        } else {
            (clock.strip_prefix("ngày ").unwrap_or(clock), date)
        };
        (NaiveDate::parse_from_str(date, "%d/%m/%Y").ok()?, clock)
    } else {
        let mut parts = body.splitn(4, ' ');
        let first = parts.next()?;
        let second = parts.next()?;
        let (month, day) = if digits(first, 1..=2).is_some() {
            (second, first)
        } else {
            (first, second.strip_suffix(',').unwrap_or(second))
        };
        let year = parts.next()?;
        let year = year.strip_suffix(',').unwrap_or(year);
        digits(year, 4..=4)?;
        let clock = parts.next()?;
        let date = NaiveDate::parse_from_str(&format!("{month} {day} {year}"), "%B %d %Y").ok()?;
        (date, clock.strip_prefix("at ").unwrap_or(clock))
    };
    let suffix = clock.strip_suffix("am").or_else(|| clock.strip_suffix("pm"));
    let (h, rest) = suffix.unwrap_or(clock).trim_end().split_once(':')?;
    let mut h = digits(h, 1..=2)?;
    if suffix.is_some() {
        if !(1..=12).contains(&h) {
            return None;
        }
        h = h % 12 + if clock.ends_with("pm") { 12 } else { 0 };
    }
    let (m, s) = rest.split_once(':').unwrap_or((rest, "00"));
    let seconds = if let Some((s, fraction)) = s.split_once('.') {
        digits(fraction, 1..=9)?;
        s
    } else {
        s
    };
    let time = NaiveTime::from_hms_opt(h, digits(m, 2..=2)?, digits(seconds, 2..=2)?)?;
    Some(date.and_time(time).and_utc().timestamp() - offset)
}

fn reset_text(line: &str) -> Option<&str> {
    [
        "resets",
        "reset",
        "next reset",
        "đặt lại",
        "làm mới",
        "sẽ đặt lại",
        "sẽ làm mới",
        "lần đặt lại tiếp theo",
    ]
    .iter()
    .find_map(|label| {
        line.strip_prefix(label)
            .filter(|rest| rest.is_empty() || rest.starts_with([':', ' ']))
    })
    .map(|rest| rest.trim_start_matches([':', ' ']))
}

fn countdown(line: &str, window: u32, at: i64) -> Option<i64> {
    if line.len() > 192 || line.contains('%') {
        return None;
    }
    let body = reset_text(line)?;
    let epoch = if let Some(value) = body.strip_prefix("in ").or_else(|| body.strip_prefix("sau ")) {
        let value = value.replace(", ", " ").replace(" and ", " ").replace(" và ", " ");
        let delay = duration(&value)?;
        if delay > window.saturating_mul(60) {
            return None;
        }
        return at.checked_add(i64::from(delay));
    } else {
        let value = ["at ", "on ", "vào lúc ", "vào ", "lúc "]
            .iter()
            .find_map(|p| body.strip_prefix(p))
            .unwrap_or(body);
        absolute(value, !line.starts_with("reset") && !line.starts_with("next reset"), at)?
    };
    // Preserve explicit elapsed resets. Dropping their timestamp would
    // make an old percentage look current on each refresh.
    (epoch > 0 && epoch <= super::latest_reset(at, window)).then_some(epoch)
}

fn split_reset(mut line: String, provider: Provider) -> [String; 2] {
    if line.len() <= 768 {
        let start = line.find('%').map_or(0, |percent| percent + 1);
        for (pos, c) in line[start..].char_indices() {
            if !matches!(c, ' ' | ',' | '·' | '•') {
                continue;
            }
            let offset = start + pos + c.len_utf8();
            if reset_text(&line[offset..]).is_some()
                && (start > 0 || heading(line[..offset].trim_end_matches([' ', ',', '·', '•']), provider, true).is_some())
            {
                let reset = line.split_off(offset);
                line.truncate(line.trim_end_matches([' ', ',', '·', '•']).len());
                return [line, reset];
            }
        }
    }
    [line, String::new()]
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
    let mut lines: Vec<_> = input
        .lines()
        .map(|line| {
            line.split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .to_lowercase()
                .replace(['‐', '‑', '‒', '–', '—'], "-")
        })
        .flat_map(|line| split_reset(line, provider))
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
    // A label and its duration may be separate accessibility nodes.
    // Never consume a percentage or a heading from the next row.
    for i in (1..lines.len()).rev() {
        if matches!(
            reset_text(&lines[i - 1]),
            Some("" | "in" | "at" | "on" | "sau" | "vào" | "vào lúc" | "lúc")
        ) && !lines[i].contains('%')
            && reset_text(&lines[i]).is_none()
        {
            let combined = format!("{} {}", lines[i - 1], lines[i]);
            if countdown(&combined, WEEK, at).is_some() {
                lines[i - 1] = combined;
                lines.remove(i);
            }
        }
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
            if reset_text(value).is_some() {
                if value.contains('%') {
                    return None;
                }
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
    fn reset_labels_and_explicit_offsets_work_for_each_service() {
        let now = 1_798_552_800; // 2026-12-29 14:00 UTC
        for (service, text, delta) in [
            (Provider::Codex, "5h: 83% left • Resets at 2026-12-29T16:30:00.000Z", 9000),
            (Provider::Claude, "Current session • Resets today at 4:30 PM (GMT)\n17% used", 9000),
            (Provider::Gemini, "5 giờ\nCòn lại 83%\nĐặt lại hôm nay lúc 23:30 (UTC+7)", 9000),
            (Provider::Codex, "5h\n83% left\nResets on 29 Dec 2026 at 16:30 UTC", 9000),
            (
                Provider::Claude,
                "Current session\nResets Dec 29, 2026 at 4:30 PM UTC\n17% used",
                9000,
            ),
            (
                Provider::Antigravity,
                "Gemini Models\n5h\n83% remaining\nReset: 2026-12-29 22:15 +05:45",
                9000,
            ),
            (
                Provider::Gemini,
                "5 giờ\nCòn lại 83%\nĐặt lại lúc 23:30 ngày 29/12/2026 GMT+7",
                9000,
            ),
            (
                Provider::Gemini,
                "5 giờ\nCòn lại 83%\nĐặt lại vào ngày 29/12/2026 lúc 23:30 UTC+07:00",
                9000,
            ),
            (
                Provider::Grok,
                "Weekly SuperGrok Limit\n17% of total Resets December 29, 2026 at 11:30 am UTC-5",
                9000,
            ),
            (Provider::Codex, "5h • 83% left · Next reset in 01:04:20", 3860),
            (Provider::Claude, "Current session\nResets in 33 seconds\n17% used", 33),
            (
                Provider::Claude,
                "Current session\nResets in\n2 hours and 30 minutes\n17% used",
                9000,
            ),
            (Provider::Gemini, "5 giờ\nCòn lại 83%\nĐặt lại sau\n2 giờ, 30 phút", 9000),
            (Provider::Gemini, "5 giờ\nCòn lại 83% · Sẽ đặt lại sau 1 giờ 4 phút 20 giây", 3860),
            (Provider::Grok, "Weekly pool: 17% used, resets in 1d3h5m7s", 97507),
        ] {
            let reading = parse(service, text, now).unwrap_or_else(|| panic!("{text}"));
            assert_eq!(reading.limits.len(), 1);
            assert_eq!(reading.limits[0].left, 83., "{text}");
            assert_eq!(reading.limits[0].reset, Some(now + delta), "{text}");
        }
    }

    #[test]
    fn invalid_ambiguous_and_out_of_window_dates_do_not_change_quotas() {
        let now = 1_798_552_800;
        for body in [
            "tomorrow at 9 AM",
            "14:30 UTC",
            "12/29/2026 14:30 UTC",
            "Dec 29, 2026 4:30 PM",
            "2026-12-29T15:00",
            "2026-12-29T15:00:00+14:01",
            "today at 4:30 PM",
            "tomorrow at 4:30 PM (PST)",
            "Dec 29, 26 4:30 PM GMT",
            "Dec 29, 2026 4:30 PM (UTC+14:30)",
            "2026-12-29T19:00:16Z",
            "2026-12-29 14:60 UTC",
            "2026-12-29 14:30 UTC+0:60",
            "2026-11-59T14:30Z",
            "in 4 hours",
            "in 4h 60m",
            "in 00:05",
            "in 00:65:00",
            "in 1m 60s",
        ] {
            let s = parse(Provider::Codex, &format!("5h\n83% left\nResets {body}"), now).unwrap();
            assert_eq!((s.limits[0].reset, s.limits[0].left), (None, 83.), "{body}");
        }
        assert!(parse(Provider::Codex, "5h\n83% left · Resets in 1h 0m 2% left", now).is_none());
        assert!(
            parse(
                Provider::Codex,
                "5h\n83% left\nResets in 1h 0m\nResets at 2026-12-29T16:30:00Z",
                now
            )
            .is_none()
        );
    }

    #[test]
    fn exact_elapsed_deadlines_expire_only_their_own_period() {
        let at = 1_798_552_800; // 2026-12-29 14:00 UTC
        let s = parse(
            Provider::Codex,
            "5h\n83% left\nResets at 2026-12-29T13:59:59Z\nWeekly\n20% used\nResets in 22m",
            at,
        )
        .unwrap();
        assert_eq!(s.limits[0].reset, Some(at - 1));
        assert!(s.expired(&s.limits[0], at));
        assert_eq!(s.limits[1].reset, Some(at + 1320));
        assert!(!s.expired(&s.limits[1], at));
        assert_eq!(countdown("resets at 2026-12-29t14:00:00z", SESSION, at), Some(at));
        for value in ["0s", "0m", "0h", "00:00:00"] {
            assert_eq!(countdown(&format!("resets in {value}"), SESSION, at), Some(at));
        }
    }

    #[test]
    fn relative_days_use_the_explicit_offset_across_midnight() {
        let at = 1_798_552_800; // Dec 29 14:00 UTC, Dec 30 01:00 at UTC+11
        assert_eq!(countdown("resets today at 02:30 utc+11", SESSION, at), Some(at + 5400));
        assert_eq!(countdown("đặt lại ngày mai lúc 00:30 gmt+7", SESSION, at), Some(at + 12600));
        assert_eq!(countdown("resets tomorrow at 2:30 am utc+11", SESSION, at), None);
        assert_eq!(countdown("resets tomorrow at 2:30 am utc+11", WEEK, at), Some(at + 91800));
    }

    #[test]
    fn app_grok_never_sums_subproducts() {
        let s = parse(
            Provider::Grok,
            "Weekly SuperGrok Limit\n10% of total Resets Monday, June 2 at 9:00\nChat\n2% of total\nAPI\n8% of total\nExtra Usage Credits\n40%",
            20,
        )
        .unwrap();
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
            "resets in 4294967295h 3m",
        ] {
            assert_eq!(countdown(value, 300, 10), None);
        }
    }
}
