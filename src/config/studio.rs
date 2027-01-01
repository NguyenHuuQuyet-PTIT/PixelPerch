//! Theme Studio. Shared files hold only a palette, a surface and the two
//! corner radii. Theme selection, the schedule and other settings stay local.

use super::{Backdrop, Config, ConfigError, Rgba, Theme};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Default, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Finish {
    #[default]
    Plain,
    Liquid,
    Aurora,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Studio {
    pub favorites: Vec<String>,
    pub schedule: bool,
    pub day: String,
    pub night: String,
    pub day_hour: u8,
    pub night_hour: u8,
    pub designs: BTreeMap<String, Design>,
}

impl Default for Studio {
    fn default() -> Self {
        Self {
            favorites: Vec::new(),
            schedule: false,
            day: "mist".into(),
            night: "aurora".into(),
            day_hour: 7,
            night_hour: 19,
            designs: BTreeMap::new(),
        }
    }
}

impl Studio {
    pub fn day_at(&self, hour: u8) -> bool {
        if self.day_hour < self.night_hour {
            (self.day_hour..self.night_hour).contains(&hour)
        } else {
            hour >= self.day_hour || hour < self.night_hour
        }
    }

    pub fn day_now(&self) -> bool {
        self.day_at(unsafe { windows::Win32::System::SystemInformation::GetLocalTime() }.wHour as u8)
    }

    pub fn slot(&self) -> &'static str {
        if self.day_now() { "day" } else { "night" }
    }
}

impl Config {
    pub fn schedule_enabled(&self) -> bool {
        self.studio.schedule
    }

    fn scheduled_theme(&self) -> Option<&str> {
        if !self.schedule_enabled() {
            return None;
        }
        let name = if self.studio.day_now() { &self.studio.day } else { &self.studio.night };
        self.themes.contains_key(name).then_some(name)
    }

    /// Check on the existing clock wakeup, without a worker or a disk read.
    pub fn scheduled_theme_changed(&self) -> bool {
        self.scheduled_theme().is_some_and(|name| name != self.theme)
    }

    pub(super) fn resolve_studio(&mut self) -> Result<(), ConfigError> {
        let error = |msg: &str| ConfigError { line: None, message: msg.into() };
        if self.studio.day_hour > 23 || self.studio.night_hour > 23 || self.studio.day_hour == self.studio.night_hour {
            return Err(error("studio.day_hour and night_hour must be different hours from 0 to 23"));
        }
        for (key, design) in &self.studio.designs {
            if !key.starts_with("studio-")
                || key.len() > 32
                || !key[7..].parse::<u32>().is_ok_and(|n| key == &format!("studio-{n}"))
                || self.themes.contains_key(key)
                || !design.valid()
            {
                return Err(error("invalid or duplicate Theme Studio design"));
            }
            self.themes.insert(key.to_string(), design.theme());
        }
        if let Some(name) = self.scheduled_theme() {
            self.theme = name.to_owned();
        }
        if let Some(design) = self.studio.designs.get(&self.theme) {
            self.island.radius_collapsed = f32::from(design.closed);
            self.island.radius_expanded = f32::from(design.open);
        }
        Ok(())
    }

    pub fn next_design_key(&self) -> String {
        // There must be a free key in this range even when hand-written
        // themes use these names.
        (1..=self.themes.len() + 1).map(|i| format!("studio-{i}")).find(|key| !self.themes.contains_key(key)).unwrap()
    }
}

impl Serialize for Rgba {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&format!("#{:02X}{:02X}{:02X}{:02X}", self.0, self.1, self.2, self.3))
    }
}

/// The same bounded schema is used for a local swatch and a .pptheme file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Design {
    version: u8,
    pub finish: Finish,
    pub tint: Rgba,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tint_mid: Option<Rgba>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tint_end: Option<Rgba>,
    pub accent: Rgba,
    pub text: Rgba,
    pub subtext: Rgba,
    pub closed: u8,
    pub open: u8,
}

pub const MAX_BYTES: usize = 4096;

impl Design {
    pub fn current(cfg: &Config) -> Self {
        let t = cfg.active_theme();
        let mut tint = t.tint;
        tint.3 = tint.3.max(51);
        Self {
            version: 1,
            finish: t.finish,
            tint,
            tint_mid: t.tint_mid,
            tint_end: t.tint_end,
            accent: t.accent,
            text: t.text,
            subtext: t.subtext,
            closed: cfg.island.radius_collapsed.round().clamp(4., 22.) as u8,
            open: cfg.island.radius_expanded.round().clamp(12., 40.) as u8,
        }
    }

    pub fn theme(&self) -> Theme {
        Theme {
            finish: self.finish,
            backdrop: if self.tint.3 == 255 { Backdrop::Solid } else { Backdrop::Glass },
            tint: self.tint,
            tint_mid: self.tint_mid,
            tint_end: self.tint_end,
            text: self.text,
            subtext: self.subtext,
            accent: self.accent,
            chosen: true,
        }
    }

    pub fn valid(&self) -> bool {
        self.version == 1
            && (4..=22).contains(&self.closed)
            && (12..=40).contains(&self.open)
            && self.tint.3 >= 51
            && self.text.3 > 0
            && self.subtext.3 > 0
            && self.accent.3 > 0
            && (self.tint_mid.is_none() || self.tint_end.is_some())
            && (self.finish != Finish::Aurora || self.tint_mid.is_some())
    }

    pub fn decode(bytes: &[u8]) -> Option<Self> {
        if bytes.len() > MAX_BYTES {
            return None;
        }
        serde_json::from_slice::<Self>(bytes).ok().filter(Self::valid)
    }

    pub fn as_value(&self) -> Option<String> {
        if !self.valid() {
            return None;
        }
        let value = toml::Value::try_from(self).ok()?;
        Some(value.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::parse;

    #[test]
    fn scheduled_hours_cross_midnight_and_follow_local_time() {
        let mut c = Studio::default();
        assert!(!c.day_at(6) && c.day_at(7) && c.day_at(18) && !c.day_at(19));
        c.day_hour = 22;
        c.night_hour = 6;
        assert!(c.day_at(22) && c.day_at(5) && !c.day_at(6) && !c.day_at(21));
        let mut cfg = parse("theme = 'forest'\n[studio]\nschedule = true\nday = 'mist'\nnight = 'black'").unwrap();
        assert!(matches!(cfg.theme.as_str(), "mist" | "black"));
        cfg.theme = "forest".into();
        assert!(cfg.scheduled_theme_changed());
        assert!(!parse("").unwrap().scheduled_theme_changed());
        for invalid in ["day_hour = 24", "night_hour = 7"] {
            assert!(parse(&format!("[studio]\n{invalid}")).is_err());
        }
    }

    #[test]
    fn all_palettes_round_trip_through_file_and_inline_table() {
        let mut c = Config::default();
        for name in c.themes.keys() {
            c.theme = name.clone();
            let d = Design::current(&c);
            let bytes = serde_json::to_vec_pretty(&d).unwrap();
            assert_eq!(Design::decode(&bytes), Some(d.clone()), "{name}");
            let text = format!("theme='studio-1'\n[studio.designs]\nstudio-1={}", d.as_value().unwrap());
            let cfg = parse(&text).unwrap();
            assert_eq!(&cfg.studio.designs["studio-1"], &d);
            assert_eq!(cfg.active_theme(), &d.theme());
            assert_eq!(cfg.next_design_key(), "studio-2");
        }
    }

    #[test]
    fn malformed_theme_files_and_unrelated_settings_are_rejected() {
        let d = Design::current(&Config::default());
        for (field, value) in [
            ("version", serde_json::json!(2)),
            ("closed", serde_json::json!(0)),
            ("open", serde_json::json!(250)),
            ("tint", serde_json::json!("#00000000")),
            ("text", serde_json::json!("file:///x")),
            ("general", serde_json::json!({"updates":false})),
            ("finish", serde_json::json!("script")),
        ] {
            let mut data = serde_json::to_value(&d).unwrap();
            data[field] = value;
            assert!(Design::decode(&serde_json::to_vec(&data).unwrap()).is_none());
        }
        assert!(Design::decode(&[0; MAX_BYTES + 1]).is_none());
        assert!(Design::decode(b"{}").is_none());
    }
}
