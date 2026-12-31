//! Windows' accent colour as the island's accent (`general.windows_accent`).
//!
//! Off by default. When it is on, a theme that doesn't say which accent it
//! wants (the built-in glass and light, and your own themes without an
//! `accent` line) gets Windows' colour. A theme that does say wins.
//!
//! Windows' colour is read from `UISettings` and kept here, like the
//! wallpaper's colours: `parse` only looks at what is kept. The app updates
//! it when Windows says the colours changed.

use std::collections::BTreeSet;
use std::sync::Mutex;

use super::{ACCENT, Config, Rgba, WALLPAPER_THEME};

/// What Windows' accent was when we last looked.
static WINDOWS: Mutex<Option<Rgba>> = Mutex::new(None);

/// Keeps `now` for every config read from now on; whether it is new.
pub fn set(now: Option<Rgba>) -> bool {
    let mut kept = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    let new = *kept != now;
    *kept = now;
    new
}

/// Windows' accent colour as it is now (`None` where this PC can't say).
pub fn read() -> Option<Rgba> {
    use windows::UI::ViewManagement::{UIColorType, UISettings};
    let c = UISettings::new().ok()?.GetColorValue(UIColorType::Accent).ok()?;
    Some(Rgba(c.R, c.G, c.B, 0xFF))
}

/// What is kept, looking once if nothing is yet.
fn kept() -> Option<Rgba> {
    let mut kept = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    if kept.is_none() {
        *kept = read();
    }
    *kept
}

/// Which themes the config file names, and which of those give an `accent`.
pub fn named_in(text: &str) -> (BTreeSet<String>, BTreeSet<String>) {
    let table: toml::Table = toml::from_str(text).unwrap_or_default();
    let Some(themes) = table.get("themes").and_then(|t| t.as_table()) else { return Default::default() };
    let all = themes.keys().cloned().collect();
    let with_accent = themes.iter().filter(|(_, t)| t.get("accent").is_some()).map(|(n, _)| n.clone()).collect();
    (all, with_accent)
}

/// Gives the themes that don't choose an accent Windows' colour, adjusted so
/// it reads on their background.
pub fn apply(cfg: &mut Config, text: &str) {
    if !cfg.general.windows_accent {
        return;
    }
    let Some(windows) = kept() else { return };
    let (own, own_accent) = named_in(text);
    for (name, theme) in cfg.themes.iter_mut() {
        // The wallpaper's accent comes from the picture. A built-in theme that
        // has its own accent isn't the default cyan, so it is left alone too.
        let chooses = own_accent.contains(name) || name == WALLPAPER_THEME || (!own.contains(name) && theme.accent != ACCENT);
        if !chooses {
            theme.accent = readable_on(windows, theme.tint);
        }
    }
}

/// How bright a colour looks to the eye, 0 (black) to 1 (white).
fn luminance(c: Rgba) -> f32 {
    0.2126 * linear(c.0) + 0.7152 * linear(c.1) + 0.0722 * linear(c.2)
}

fn linear(v: u8) -> f32 {
    let v = f32::from(v) / 255.0;
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

/// `a` moved `t` (0 to 1) of the way to `b`.
fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let m = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Rgba(m(a.0, b.0), m(a.1, b.1), m(a.2, b.2), 0xFF)
}

/// The least brightness an accent needs for the dark ink drawn on it (badges,
/// the update pill, a switch's knob) to read: a contrast of about 3 to 1.
const MIN_FOR_INK: f32 = 0.136;
/// The contrast words in the accent need against the island.
const TEXT_CONTRAST: f32 = 4.5;

/// `accent`, made lighter or darker until it reads on `bg` (the theme's
/// tint) and still carries dark ink: a very dark accent on dark glass, or a
/// very light one on the light theme, would vanish. The hue stays.
pub fn readable_on(accent: Rgba, bg: Rgba) -> Rgba {
    let bg_l = luminance(bg);
    let (lo, hi) = if bg_l < 0.4 {
        ((TEXT_CONTRAST * (bg_l + 0.05) - 0.05).max(MIN_FOR_INK), 1.0)
    } else {
        (MIN_FOR_INK, ((bg_l + 0.05) / TEXT_CONTRAST - 0.05).max(MIN_FOR_INK))
    };
    let white = Rgba(0xFF, 0xFF, 0xFF, 0xFF);
    let black = Rgba(0, 0, 0, 0xFF);
    let l = luminance(accent);
    let (toward, ok): (Rgba, fn(f32, f32, f32) -> bool) = if l < lo {
        (white, |now, lo, _| now >= lo)
    } else if l > hi {
        (black, |now, _, hi| now <= hi)
    } else {
        return Rgba(accent.0, accent.1, accent.2, 0xFF);
    };
    (1..=50).map(|i| mix(accent, toward, i as f32 / 50.0)).find(|c| ok(luminance(*c), lo, hi)).unwrap_or(toward)
}

#[cfg(test)]
mod tests {
    use super::super::INK;
    use super::*;
    use crate::config::parse;

    fn contrast(a: Rgba, b: Rgba) -> f32 {
        let (x, y) = (luminance(a) + 0.05, luminance(b) + 0.05);
        x.max(y) / x.min(y)
    }

    /// The kept colour is shared by the whole test run.
    static LOCK: Mutex<()> = Mutex::new(());

    const DARK: Rgba = Rgba(0x1C, 0x1C, 0x1E, 0xB8);
    const LIGHT: Rgba = Rgba(0xF2, 0xF2, 0xF7, 0xB3);

    #[test]
    fn gallery_text_keeps_contrast_on_light_and_dark_desktops() {
        let cfg = crate::config::Config::default();
        for key in crate::config::GALLERY {
            let t = &cfg.themes[key];
            for desktop in [Rgba(0, 0, 0, 255), Rgba(255, 255, 255, 255)] {
                for step in 0..=10 {
                    let end = t.tint_end.unwrap_or(t.tint);
                    let tint = match t.tint_mid {
                        Some(mid) if step <= 5 => mix(t.tint, mid, step as f32 / 5.),
                        Some(mid) => mix(mid, end, (step - 5) as f32 / 5.),
                        None => mix(t.tint, end, step as f32 / 10.),
                    };
                    let bg = mix(desktop, tint, f32::from(t.tint.3) / 255.);
                    assert!(contrast(t.text, bg) >= 7.0, "{key} text at {step}");
                    assert!(contrast(t.subtext, bg) >= 4.5, "{key} secondary text at {step}");
                    assert!(contrast(t.accent, bg) >= 3.0, "{key} controls at {step}");
                }
            }
        }
    }

    /// Oklab distances track visible differences more closely than RGB.
    fn oklab(c: Rgba) -> [f32; 3] {
        let (r, g, b) = (linear(c.0), linear(c.1), linear(c.2));
        let l = (0.41222 * r + 0.53633 * g + 0.05145 * b).cbrt();
        let m = (0.2119 * r + 0.6807 * g + 0.1074 * b).cbrt();
        let s = (0.0883 * r + 0.2817 * g + 0.63 * b).cbrt();
        [
            0.21045 * l + 0.79362 * m - 0.00407 * s,
            1.977998 * l - 2.428592 * m + 0.450594 * s,
            0.025904 * l + 0.782772 * m - 0.808676 * s,
        ]
    }

    #[test]
    fn preset_islands_are_visually_distinct() {
        let cfg = crate::config::Config::default();
        // Wallpaper can legitimately match any preset, including Glass
        // while waiting for the first picture.
        let presets: Vec<_> = cfg.themes.iter().filter(|(key, _)| key.as_str() != WALLPAPER_THEME).collect();
        let squared = |a, b| oklab(a).into_iter().zip(oklab(b)).map(|(x, y)| (x - y).powi(2)).sum::<f32>();
        for (i, &(left, a)) in presets.iter().enumerate() {
            if let Some(mid) = a.tint_mid {
                let linear_mid = mix(a.tint, a.tint_end.expect("third stop"), 0.5);
                assert!(squared(mid, linear_mid).sqrt() >= 0.10, "{left} should have a distinct centre");
            }
            for &(right, b) in &presets[..i] {
                // Equal weight to each edge. A smaller contribution from
                // the accent and translucency distinguishes glass finishes.
                let start = squared(a.tint, b.tint);
                let end = squared(a.tint_end.unwrap_or(a.tint), b.tint_end.unwrap_or(b.tint));
                let opacity = f32::from(a.tint.3.abs_diff(b.tint.3)) / 1500.0;
                let score = (0.5 * (start + end) + 0.12 * squared(a.accent, b.accent) + opacity.powi(2)).sqrt();
                assert!(score >= 0.06, "{left} and {right} are too similar ({score:.4})");
            }
        }
    }

    #[test]
    fn a_colour_that_already_reads_is_left_alone() {
        assert_eq!(readable_on(Rgba(0x4C, 0xC2, 0xFF, 0xFF), DARK), Rgba(0x4C, 0xC2, 0xFF, 0xFF));
    }

    #[test]
    fn a_very_dark_accent_is_lightened_on_dark_glass() {
        let navy = Rgba(0x00, 0x18, 0x40, 0xFF);
        let out = readable_on(navy, DARK);
        assert!(contrast(out, DARK) >= TEXT_CONTRAST - 0.05, "{out:?}");
        // Still bluish.
        assert!(out.2 > out.0);
    }

    #[test]
    fn a_very_light_accent_is_darkened_on_the_light_theme() {
        let yellow = Rgba(0xFF, 0xF2, 0x7A, 0xFF);
        let out = readable_on(yellow, LIGHT);
        assert!(contrast(out, LIGHT) >= TEXT_CONTRAST - 0.05, "{out:?}");
        // The dark ink drawn on the accent still reads.
        assert!(contrast(out, INK) >= 2.9, "{out:?}");
    }

    #[test]
    fn a_black_accent_gets_light_enough_for_ink_on_the_light_theme() {
        let out = readable_on(Rgba(0, 0, 0, 0xFF), LIGHT);
        assert!(contrast(out, INK) >= 2.9 && contrast(out, LIGHT) >= 4.0, "{out:?}");
    }

    #[test]
    fn every_extreme_reads_on_every_built_in_background() {
        let backgrounds = [DARK, LIGHT, Rgba(0, 0, 0, 0xFF), Rgba(0x2B, 0x2B, 0x2E, 0xFF), Rgba(0x0B, 0x25, 0x3B, 0xB8)];
        for bg in backgrounds {
            for c in [Rgba(0, 0, 0, 0xFF), Rgba(0xFF, 0xFF, 0xFF, 0xFF), Rgba(0xFF, 0xFF, 0, 0xFF), Rgba(0, 0, 0xA0, 0xFF), Rgba(0x80, 0x80, 0x80, 0xFF)] {
                let out = readable_on(c, bg);
                assert!(contrast(out, bg) >= 3.9, "{c:?} on {bg:?} gave {out:?}");
            }
        }
    }

    #[test]
    fn windows_colour_goes_to_themes_that_do_not_choose_one() {
        let _held = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let win = Rgba(0xD8, 0x3B, 0x01, 0xFF);
        set(Some(win));
        let text = "[general]\nwindows_accent = true\n[themes.mine]\ntint = \"#101010\"\n[themes.picked]\naccent = \"#112233\"\n";
        let cfg = parse(text).unwrap();
        let accent = |n: &str| cfg.themes[n].accent;
        // The ones that don't choose follow Windows (made readable on their tint).
        for n in ["glass", "light", "mine"] {
            assert_eq!(accent(n), readable_on(win, cfg.themes[n].tint), "{n}");
        }
        // A theme's own colour wins, in the file or built in.
        assert_eq!(accent("picked"), Rgba(0x11, 0x22, 0x33, 0xFF));
        for n in ["ocean", "forest", "sunset", "rose", "violet", "mono"] {
            assert_ne!(accent(n), readable_on(win, cfg.themes[n].tint), "{n}");
        }
        // Off, nothing changes.
        let off = parse("[themes.mine]\ntint = \"#101010\"\n").unwrap();
        assert_eq!(off.themes["mine"].accent, ACCENT);
        assert_eq!(off.themes["glass"].accent, ACCENT);
        // It follows a change made in Windows.
        assert!(set(Some(Rgba(0, 0x78, 0xD4, 0xFF))));
        assert!(!set(Some(Rgba(0, 0x78, 0xD4, 0xFF))));
        let cfg = parse(text).unwrap();
        assert_eq!(cfg.themes["glass"].accent, readable_on(Rgba(0, 0x78, 0xD4, 0xFF), cfg.themes["glass"].tint));
    }

    #[test]
    fn the_wallpaper_theme_keeps_the_pictures_colour() {
        let _held = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        set(Some(Rgba(0xD8, 0x3B, 0x01, 0xFF)));
        let cfg = parse("[general]\nwindows_accent = true\n").unwrap();
        assert_ne!(cfg.themes[WALLPAPER_THEME].accent, readable_on(Rgba(0xD8, 0x3B, 0x01, 0xFF), cfg.themes[WALLPAPER_THEME].tint));
    }

    /// Reads this PC's accent: it must be an opaque colour.
    #[test]
    #[ignore = "asks Windows for its accent colour"]
    fn this_pc_has_an_accent() {
        let c = read().expect("Windows says its accent");
        assert_eq!(c.3, 0xFF);
    }
}
