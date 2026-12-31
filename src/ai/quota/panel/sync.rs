//! One primary action in the normal flow. Manual import and source selection
//! remain available under options without quietly linking different accounts.
use super::*;
use crate::ai::quota::{Feed, listener};

pub(super) const MODES: [Mode; 4] = [Mode::Local, Mode::Visible, Mode::Shared, Mode::Profile];

impl Dashboard {
    pub(super) fn browser_needed(&self, id: Provider) -> bool {
        self.web || self.linked(id) || !self.get(id).is_some_and(|r| super::super::fresh(r, now()))
    }

    fn feed(&self, id: Provider) -> Feed {
        self.modes[id as usize].feed(self.web).unwrap_or(Feed::Web)
    }

    fn subscribed(&self, id: Provider) -> bool {
        let LinkState::Watching { web, profile } = self.connection else {
            return false;
        };
        let services = if self.feed(id) == Feed::Profile { profile } else { web };
        services & (1 << id as usize) != 0
    }

    pub(super) fn open_usage(&self, id: Provider, tx: &EventSender) {
        // Use the selected account's browser if available. Never put an
        // account identifier, auth token or arbitrary URL into the messages.
        if !listener::show_usage(id, self.feed(id)) {
            if self.feed(id) == Feed::Profile {
                // The system browser might be logged into a different account.
                Self::guide();
            } else {
                crate::controls::system::open(id.url());
            }
        }
        tx.send(AppEvent::CloseIsland);
    }

    pub(super) fn guide() {
        if let Ok(exe) = std::env::current_exe()
            && let Some(folder) = exe.parent()
        {
            let extension = folder.join("extensions").join("ai-quota");
            let guide = folder.join("docs").join("CONNECT-AI.html");
            if extension.is_dir() {
                crate::controls::system::open(&extension.to_string_lossy());
            }
            if guide.is_file() {
                crate::controls::system::open(&guide.to_string_lossy());
            }
        }
    }

    pub(super) fn empty_view(&self, p: &mut Painter, r: RectF, hits: &mut Vec<HitRegion>, id: Provider) {
        let (ink, soft, accent) = (p.theme.text, p.theme.subtext, p.theme.accent);
        let y = r.y + r.h * 0.5;
        let cx = r.x + r.w * 0.5;
        card(p, r, accent, false);
        let waiting = self.get(id).is_none() && self.pending[self.web as usize][id as usize] || self.connection == LinkState::Busy;
        let title = if waiting {
            tr("Checking…")
        } else {
            match self.get(id) {
                Some(Err(Failure::Missing)) | None => tr("No automatic reading yet"),
                _ => self.status(id),
            }
        };
        let line = |dy| rect(r.x + 8., y + dy, r.w - 16., 20.);
        text(p, line(-34.), title, fit(p, title, 13., 650, r.w - 18.), 650, ink, Align::Center);
        let (hint, action, label) = match self.connection {
            _ if waiting => (tr("New data appears here automatically."), Choice::Cancel, ""),
            _ if self.web_available(id) => (tr("App and Web stay separate."), Choice::Source(true), tr("View Web")),
            LinkState::Previous => (tr("Another copy is connected."), Choice::Transfer, tr("Move link here")),
            LinkState::Off => (
                tr("Only sites you enable can sync."),
                Choice::Connect(true),
                tr("Connect and open guide"),
            ),
            LinkState::Conflict => (tr("Disconnect the other copy first"), Choice::Extension, tr("Open setup guide")),
            LinkState::Failed => (tr("Settings error"), Choice::Usage(id), tr("Open usage")),
            _ if !self.subscribed(id) => (
                tr("Add the extension and enable this service."),
                Choice::Extension,
                tr("Open setup guide"),
            ),
            _ => (tr("Open the usage page to sign in and sync."), Choice::Sync, tr("Sync in browser")),
        };
        text(p, line(-14.), hint, fit(p, hint, 11.5, 450, r.w - 20.), 450, soft, Align::Center);
        if !waiting {
            button(p, hits, rect(cx - 100., y + 9., 200., 25.), label, action, true);
        }
    }

    pub(super) fn sync_view(&self, p: &mut Painter, r: RectF, hits: &mut Vec<HitRegion>, id: Provider) {
        let (ink, soft, accent) = (p.theme.text, p.theme.subtext, p.theme.accent);
        let compact = r.h < 99.;
        let cx = r.x + r.w * 0.5;
        let cy = r.y + r.h * 0.5;
        let advanced = self.options.is_some();
        let registered = matches!(self.connection, LinkState::On | LinkState::Watching { .. });
        let active = self.subscribed(id);
        let source = self.options.filter(|_| !self.web).map(|i| MODES[i % MODES.len()]);
        let shared = tr("Use Web for this app only if the account and limits match.");
        let (title, hint, action) = if let Some(mode) = source {
            let (name, note) = match mode {
                Mode::Local => (tr("Default"), tr("Read from the installed app or CLI.")),
                Mode::Visible => (tr("Auto read app"), tr("Read a visible usage panel if local data is missing.")),
                Mode::Shared => (tr("Use Web"), shared),
                Mode::Profile => (tr("App profile"), tr("Use a separate browser profile for a different account.")),
            };
            (name, note, Some((tr("Use this source"), Choice::Mode(mode))))
        } else if advanced && registered {
            (
                tr("Automatic sync"),
                tr("Only sites you enable can sync."),
                Some((tr("Disconnect browser"), Choice::Connect(false))),
            )
        } else if active && !self.web && !self.linked(id) {
            (tr("Connected"), shared, Some((tr("Use Web"), Choice::Mode(Mode::Shared))))
        } else if active {
            let ready = self.get(id).is_some_and(|r| super::super::fresh(r, now()));
            if ready {
                (
                    tr("Reading automatically"),
                    tr("Keep your browser open for automatic updates."),
                    Some((tr("Open usage"), Choice::Usage(id))),
                )
            } else {
                (
                    tr("Connected"),
                    tr("Keep the usage page open while signing in."),
                    Some((tr("Open usage"), Choice::Usage(id))),
                )
            }
        } else {
            match self.connection {
                LinkState::Busy => (tr("Checking…"), tr("Only sites you enable can sync."), None),
                LinkState::Failed => (
                    tr("Settings error"),
                    tr("Connect Chrome, Edge or Brave on this PC"),
                    Some((tr("Open setup guide"), Choice::Extension)),
                ),
                LinkState::Conflict => (
                    tr("Disconnect the other copy first"),
                    tr("Only sites you enable can sync."),
                    Some((tr("Open setup guide"), Choice::Extension)),
                ),
                LinkState::Previous => (
                    tr("Another copy is connected."),
                    tr("Only sites you enable can sync."),
                    Some((tr("Move link here"), Choice::Transfer)),
                ),
                LinkState::Off => (
                    tr("Connect Chrome, Edge or Brave on this PC"),
                    tr("Only sites you enable can sync."),
                    Some((tr("Connect and open guide"), Choice::Connect(true))),
                ),
                _ => (
                    tr("Browser link ready"),
                    tr("Add the extension and enable this service."),
                    Some((tr("Open setup guide"), Choice::Extension)),
                ),
            }
        };
        let title = if self.save_failed { tr("Settings error") } else { title };
        let status = if advanced && !compact && self.web {
            self.browser_status(id)
        } else if active && !compact && !advanced {
            let LinkState::Watching { web, profile } = self.connection else {
                unreachable!()
            };
            let (name, count) = match self.feed(id) {
                Feed::Web => (tr("Web"), web.count_ones()),
                Feed::Profile => (tr("App profile"), profile.count_ones()),
            };
            Some(format!("{name}   ·   {count}/{}", PROVIDERS.len()))
        } else {
            None
        };
        let y = cy
            - if compact {
                35.
            } else if status.is_some() {
                47.
            } else {
                40.
            };
        card(p, r, accent, false);
        let mut title_area = rect(r.x + 12., y, r.w - 24., 21.);
        if let Some(i) = self.options.filter(|_| source.is_some()) {
            let title = format!("{} / {}    ·    {}", i + 1, MODES.len(), title);
            title_area = rect(cx - 125., y, 250., 21.);
            text(p, title_area, &title, fit(p, &title, 13., 650, 245.), 650, ink, Align::Center);
            for (x, s, next) in [(cx - 163., "‹", false), (cx + 131., "›", true)] {
                button(p, hits, rect(x, y, 32., 21.), s, Choice::Rotate(next), false);
            }
        } else {
            text(
                p,
                title_area,
                title,
                fit(p, title, 13.5, 650, title_area.w),
                650,
                ink,
                Align::Center,
            );
        }
        let line = rect(r.x + 9., y + 21., r.w - 18., 18.);
        text(p, line, hint, fit(p, hint, 11.5, 450, line.w), 450, soft, Align::Center);
        let row = y + if compact { 41. } else { 46. };
        let slot = |x, w| rect(x, row, w, 25.);
        if let Some((label, choice)) = action {
            let w = if advanced { 158. } else { 208. };
            let x = cx - w * 0.5 - if advanced { 66. } else { 0. };
            button(p, hits, slot(x, w), label, choice, !matches!(choice, Choice::Connect(false)));
        }
        if advanced {
            button(p, hits, slot(cx + 21., 124.), tr("Import usage"), Choice::Import, false);
        }
        if let Some(status) = status {
            let line = rect(r.x + 10., row + 28., r.w - 20., 18.);
            text(p, line, &status, fit(p, &status, 10.5, 500, line.w), 500, soft, Align::Center);
        }
    }
}
