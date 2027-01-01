//! The colour and file dialogs run on a short-lived STA. Neither dialog
//! ever gets the contents of config.toml or the name of an arbitrary key.

use super::*;
use crate::config::studio::{Design, MAX_BYTES};
use std::io::Read;
use std::path::PathBuf;
use std::sync::mpsc;
use windows::Win32::Foundation::COLORREF;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize,
};
use windows::Win32::UI::Controls::Dialogs::{CC_FULLOPEN, CC_RGBINIT, CHOOSECOLORW, ChooseColorW};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FOS_FORCEFILESYSTEM, FOS_OVERWRITEPROMPT, FileOpenDialog, FileSaveDialog, IFileDialog, SIGDN_FILESYSPATH,
};

#[derive(Clone, Copy, Debug)]
pub(super) enum Part {
    Start,
    Centre,
    End,
    Accent,
    Text,
    Secondary,
}

impl Part {
    fn colour(self, d: &Design) -> Rgba {
        match self {
            Self::Start => d.tint,
            Self::Centre => d.tint_mid.unwrap_or_else(|| {
                let a = d.tint;
                let b = d.tint_end.unwrap_or(a);
                Rgba(a.0.midpoint(b.0), a.1.midpoint(b.1), a.2.midpoint(b.2), 255)
            }),
            Self::End => d.tint_end.unwrap_or(d.tint),
            Self::Accent => d.accent,
            Self::Text => d.text,
            Self::Secondary => d.subtext,
        }
    }

    fn set(self, d: &mut Design, c: Rgba) {
        match self {
            Self::Start => d.tint = translucent(c, d.tint.3),
            Self::Centre => {
                d.tint_mid = Some(c);
                d.tint_end.get_or_insert(translucent(d.tint, 255));
            }
            Self::End => d.tint_end = Some(c),
            Self::Accent => d.accent = c,
            Self::Text => d.text = c,
            Self::Secondary => d.subtext = c,
        }
    }
}

#[derive(Clone, Debug)]
pub(super) enum Action {
    Favorite(String),
    Part(Part),
    Duplicate,
    Import,
    Export,
    Use(&'static str),
    Hour(bool, i8),
}

pub(super) enum Reply {
    Cancel,
    Message(&'static str),
    Edited(String, Design, Part, Rgba),
    Import(Design),
}

fn pick_colour(hwnd: HWND, start: Rgba) -> Option<Rgba> {
    let mut palette = [COLORREF(0xFFFFFF); 16];
    let mut dlg = CHOOSECOLORW {
        lStructSize: size_of::<CHOOSECOLORW>() as u32,
        hwndOwner: hwnd,
        rgbResult: COLORREF(u32::from_le_bytes([start.0, start.1, start.2, 0])),
        lpCustColors: palette.as_mut_ptr(),
        Flags: CC_FULLOPEN | CC_RGBINIT,
        ..Default::default()
    };
    if !unsafe { ChooseColorW(&mut dlg) }.as_bool() {
        return None;
    }
    let [r, g, b, _] = dlg.rgbResult.0.to_le_bytes();
    Some(Rgba(r, g, b, 255))
}

fn pick_file(hwnd: HWND, save: bool) -> Result<PathBuf> {
    unsafe {
        let dialog: IFileDialog =
            CoCreateInstance(if save { &FileSaveDialog } else { &FileOpenDialog }, None, CLSCTX_INPROC_SERVER)?;
        let options = dialog.GetOptions()? | FOS_FORCEFILESYSTEM;
        dialog.SetOptions(if save { options | FOS_OVERWRITEPROMPT } else { options })?;
        dialog.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: w!("PixelPerch Theme"), pszSpec: w!("*.pptheme") }])?;
        dialog.SetDefaultExtension(w!("pptheme"))?;
        if save {
            dialog.SetFileName(w!("PixelPerch Theme"))?;
        }
        dialog.Show(Some(hwnd))?;
        let picked = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let value = picked.to_string();
        CoTaskMemFree(Some(picked.0 as *const _));
        Ok(PathBuf::from(value?))
    }
}

fn dialog(hwnd: HWND, task: Action, key: String, d: Design) -> Reply {
    let invalid = Reply::Message(k!("Invalid theme"));
    let failed = Reply::Message(k!("Could not save theme"));
    if let Action::Part(part) = task {
        return match pick_colour(hwnd, part.colour(&d)) {
            Some(colour) => Reply::Edited(key, d, part, colour),
            None => Reply::Cancel,
        };
    }
    let save = matches!(task, Action::Export);
    let Ok(path) = pick_file(hwnd, save) else { return Reply::Cancel };
    if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("pptheme")) {
        return invalid;
    }
    if save {
        if !d.valid() {
            return invalid;
        }
        let Ok(bytes) = serde_json::to_vec_pretty(&d) else { return failed };
        return if std::fs::write(path, bytes).is_ok() { Reply::Message(k!("Theme exported")) } else { failed };
    }
    let Ok(file) = std::fs::File::open(path) else { return invalid };
    let mut bytes = Vec::new();
    if file.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes).is_err() {
        return invalid;
    }
    Design::decode(&bytes).map(Reply::Import).unwrap_or(invalid)
}

fn next_hour(start: u8, other: u8, step: i8) -> u8 {
    let next = |h: u8| (h as i8 + step).rem_euclid(24) as u8;
    let hour = next(start);
    if hour == other { next(hour) } else { hour }
}

impl Win {
    pub(super) fn studio_selection(&self) -> (&'static str, &'static str) {
        let studio = &self.view.cfg.studio;
        if studio.schedule { ("studio", studio.slot()) } else { ("", "theme") }
    }

    fn save_design(&mut self, d: Design, duplicate: bool) {
        let cfg = &self.view.cfg;
        let id =
            if duplicate || !cfg.studio.designs.contains_key(&cfg.theme) { cfg.next_design_key() } else { cfg.theme.clone() };
        let Some(value) = d.as_value() else {
            self.view.studio_notice = Some(k!("Invalid theme"));
            return;
        };
        let (table, key) = self.studio_selection();
        let select = toml_string(&id);
        match crate::settings::edit::save_entries(&[("studio.designs", &id, &value), (table, key, &select)]) {
            Ok(cfg) => {
                self.view.cfg = cfg;
                self.view.unsaved = None;
                self.view.theme_group = ThemeGroup::All;
                self.view.theme_page = None;
                self.view.studio_notice = Some(k!("Theme saved"));
            }
            Err(e) => self.view.unsaved = Some(why_unsaved(&e)),
        }
    }

    /// A personal copy has its own opacity and radii. Editing a preset still
    /// uses the pre-existing global sliders.
    pub(super) fn studio_slide(&mut self, key: &str, value: f32) -> bool {
        let cfg = &self.view.cfg;
        let Some(mut design) = cfg.studio.designs.get(&cfg.theme).cloned() else { return false };
        match key {
            "opacity" => design.tint.3 = (value * 2.55).round() as u8,
            "radius_collapsed" => design.closed = value as u8,
            "radius_expanded" => design.open = value as u8,
            _ => return false,
        }
        self.save_design(design, false);
        true
    }

    pub(super) fn on_studio(&mut self, action: Action) {
        if self.studio_job.is_some() {
            return;
        }
        self.view.studio_notice = None;
        let cfg = &self.view.cfg;
        let studio = &cfg.studio;
        match action {
            Action::Favorite(key) => {
                let mut list = studio.favorites.clone();
                if list.contains(&key) {
                    list.retain(|k| k != &key);
                } else {
                    list.push(key);
                }
                self.write("studio", "favorites", &toml_array(&list));
                self.view.theme_page = Some(0);
            }
            Action::Hour(day, step) => {
                let (key, at, other) = if day {
                    ("day_hour", studio.day_hour, studio.night_hour)
                } else {
                    ("night_hour", studio.night_hour, studio.day_hour)
                };
                self.write("studio", key, &next_hour(at, other, step).to_string());
            }
            Action::Use(slot) => self.write("studio", slot, &toml_string(&cfg.theme)),
            Action::Duplicate => self.save_design(Design::current(cfg), true),
            Action::Import | Action::Export | Action::Part(_) => {
                let design = Design::current(cfg);
                let current = cfg.theme.clone();
                let owner = self.hwnd.0 as isize;
                let (tx, rx) = mpsc::channel();
                let started = std::thread::Builder::new().name("theme-dialog".into()).spawn(move || {
                    let hwnd = HWND(owner as *mut _);
                    if unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_err() {
                        return;
                    }
                    let reply = dialog(hwnd, action, current, design);
                    unsafe { CoUninitialize() };
                    let _ = tx.send(reply);
                });
                if started.is_ok() {
                    self.studio_job = Some(rx);
                    self.view.studio_notice = Some(k!("Choose a colour or file in Windows"));
                    unsafe { SetTimer(Some(self.hwnd), TIMER_STUDIO, CHECK_MS, None) };
                } else {
                    self.view.studio_notice = Some(k!("Could not save theme"));
                }
            }
        }
    }

    pub(super) fn receive_studio(&mut self) {
        let reply = match self.studio_job.as_ref().map(|job| job.try_recv()) {
            Some(Err(mpsc::TryRecvError::Empty)) => return,
            Some(Ok(reply)) => reply,
            _ => Reply::Cancel,
        };
        unsafe {
            let _ = KillTimer(Some(self.hwnd), TIMER_STUDIO);
        }
        self.studio_job = None;
        self.view.studio_notice = None;
        self.view.ptr = Pointer::default();
        match reply {
            Reply::Cancel => {}
            Reply::Message(message) => self.view.studio_notice = Some(message),
            Reply::Import(design) => {
                self.save_design(design, true);
                if self.view.unsaved.is_none() {
                    self.view.studio_notice = Some(k!("Theme imported"));
                }
            }
            Reply::Edited(before, mut design, part, color) => {
                if self.view.cfg.theme == before && Design::current(&self.view.cfg) == design {
                    part.set(&mut design, color);
                    self.save_design(design, false);
                } else {
                    self.view.studio_notice = Some(k!("The theme changed. Try again."));
                }
            }
        }
        self.redraw();
    }
}

fn centred(p: &mut Painter, r: RectF, s: &str, color: Rgba, size: f32) {
    p.text(s, r, &TextStyle { align: Align::Center, color, size, weight: 600, ..TextStyle::default() });
}

fn button(p: &mut Painter, ptr: &Pointer, r: RectF, label: &str, selected: bool) {
    let look = ptr.look(r);
    let accent = p.theme.accent;
    p.round_rect(r, 7., lit(if selected { 16 } else { 10 }, look));
    if selected {
        p.round_rect(r, 7., translucent(accent, 30));
    }
    p.round_rect_stroke(r, 7., 1., if selected || look != Look::Idle { translucent(accent, 145) } else { faint(16) });
    centred(p, r, label, ink(), 12.);
}

impl View {
    pub(super) fn draw_studio(&self, p: &mut Painter, r: RectF, hits: &mut Vec<(RectF, Hit)>) {
        let x = r.x + INSET;
        let w = r.w - 2. * INSET;
        let design = Design::current(&self.cfg);
        let t = design.theme();
        let preview = RectF { x, y: r.y + 58., w, h: 39. };
        theme_fill(p, preview, 12., &t, t.tint.3);
        p.round_rect_stroke(preview, 12., 1., translucent(t.text, 32));
        wave(p, x + 13., preview.y + 19., 0.7, t.accent);
        p.text(
            &theme_name(&self.cfg.theme),
            RectF { x: x + 49., w: w * 0.42 - 51., ..preview },
            &TextStyle { color: t.text, size: 13., weight: 600, ..TextStyle::default() },
        );
        let info = self
            .studio_notice
            .map(tr)
            .map(str::to_owned)
            .unwrap_or_else(|| format!("{:.0}%   ·   {} / {} px", t.opacity(), design.closed, design.open));
        p.text(
            &info,
            RectF { x: x + w * 0.42, w: w * 0.58 - 13., ..preview },
            &TextStyle { color: t.subtext, size: 11.5, align: Align::Right, ..TextStyle::default() },
        );
        let parts = [
            (Part::Start, tr("Start colour")),
            (Part::Centre, tr("Middle")),
            (Part::End, tr("End colour")),
            (Part::Accent, tr("Accent")),
            (Part::Text, tr("Main text")),
            (Part::Secondary, tr("Secondary")),
        ];
        let gap = 6.;
        let width = (w + gap) / parts.len() as f32;
        for (i, (part, label)) in parts.into_iter().enumerate() {
            let c = part.colour(&design);
            let area = RectF { x: x + i as f32 * width, y: r.y + 107., w: width - gap, h: 60. };
            let look = self.ptr.look(area);
            p.round_rect(area, 8., lit(9, look));
            let swatch = RectF { x: area.x + 5., y: area.y + 5., w: area.w - 10., h: 27. };
            p.round_rect(swatch, 5., translucent(c, 255));
            p.round_rect_stroke(swatch, 5., 1., faint(35));
            if look != Look::Idle {
                p.round_rect_stroke(area, 8., 1., p.theme.accent);
                centred(
                    p,
                    RectF { y: area.y + 32., h: 26., ..area },
                    &format!("#{:02X}{:02X}{:02X}", c.0, c.1, c.2),
                    ink(),
                    10.5,
                );
            } else {
                centred(p, RectF { y: area.y + 32., h: 26., ..area }, label, ink(), 11.);
            }
            hits.push((area, Hit::Studio(Action::Part(part))));
        }
        let width = (w + gap) / 3.;
        let actions =
            [(tr("New copy"), Action::Duplicate), (tr("Import theme"), Action::Import), (tr("Export theme"), Action::Export)];
        for (i, (label, action)) in actions.into_iter().enumerate() {
            let b = RectF { x: x + width * i as f32, y: r.y + 178., w: width - gap, h: 32. };
            button(p, &self.ptr, b, label, i == 0);
            hits.push((b, Hit::Studio(action)));
        }
    }

    pub(super) fn draw_schedule(&self, p: &mut Painter, r: RectF, hits: &mut Vec<(RectF, Hit)>) {
        let s = &self.cfg.studio;
        let on = s.schedule;
        let right = r.x + r.w - INSET;
        widgets::switch_at(p, right, r.y + 29., self.slid("studio", "schedule", on), self.ptr.look(RectF { h: 53., ..r }));
        hits.push((RectF { h: 53., ..r }, Hit::Toggle("studio", "schedule", !on)));
        let width = (r.w - 2. * INSET - 12.) / 2.;
        let day_now = on && s.day_now();
        for (day, key, at, name) in [(true, "day", s.day_hour, &s.day), (false, "night", s.night_hour, &s.night)] {
            let active = on && day_now == day;
            let area = RectF { x: r.x + INSET + if day { 0. } else { width + 12. }, y: r.y + 58., w: width, h: 103. };
            let t = self.cfg.themes.get(name).unwrap_or_else(|| self.cfg.active_theme());
            theme_fill(p, area, 11., t, 255);
            p.round_rect_stroke(area, 11., if active { 2. } else { 1. }, if active { p.theme.accent } else { faint(24) });
            p.icon(
                if day { '\u{E706}' } else { '\u{E708}' },
                RectF { x: area.x + 9., y: area.y + 9., w: 18., h: 22. },
                13.,
                t.text,
            );
            p.text(
                if day { tr("Daytime") } else { tr("Nighttime") },
                RectF { x: area.x + 30., y: area.y + 9., w: width - 129., h: 22. },
                &TextStyle { color: t.text, weight: 600, size: 12., ..TextStyle::default() },
            );
            let cx = area.x + width - 53.;
            centred(p, RectF { x: cx - 26., y: area.y + 6., w: 52., h: 28. }, &format!("{at:02}:00"), t.text, 13.);
            for step in [-1, 1] {
                let arrow = RectF { x: cx + 32. * step as f32 - 11., y: area.y + 7., w: 22., h: 26. };
                p.round_rect(arrow, 6., translucent(t.text, if self.ptr.look(arrow) != Look::Idle { 55 } else { 23 }));
                p.icon(if step < 0 { '\u{E76B}' } else { '\u{E76C}' }, arrow, 10., t.text);
                hits.push((arrow, Hit::Studio(Action::Hour(day, step))));
            }
            centred(p, RectF { y: area.y + 33., h: 22., ..area }, &theme_name(name), t.subtext, 12.);
            let b = RectF { x: area.x + 9., y: area.y + 61., h: 32., w: width - 18. };
            p.round_rect(b, 7., translucent(t.text, if self.ptr.look(b) != Look::Idle { 57 } else { 28 }));
            centred(p, b, if day { tr("Assign to day") } else { tr("Assign to night") }, t.text, 12.);
            hits.push((b, Hit::Studio(Action::Use(key))));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adjusting_the_hour_wraps_and_skips_the_other_boundary() {
        assert_eq!(next_hour(0, 19, -1), 23);
        assert_eq!(next_hour(23, 0, 1), 1);
        assert_eq!(next_hour(20, 19, -1), 18);
    }

    #[test]
    fn middle_stop_adds_an_endpoint_and_colour_edits_keep_opacity() {
        let c = Config::default();
        let mut design = Design::current(&c);
        let tint = design.tint;
        Part::Centre.set(&mut design, WHITE);
        assert!(design.valid());
        assert_eq!(design.tint_end, Some(translucent(tint, 255)));
        Part::Start.set(&mut design, WHITE);
        assert_eq!(design.tint.3, tint.3);
        assert_eq!(c.active_theme().tint, tint);
    }
}
