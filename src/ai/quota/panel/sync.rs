//! Automatic readings are the normal flow. The separate connection screen
//! exposes browser registration and opt-in access to visible app labels.
use super::*;
use crate::ai::quota::{Feed, listener};

impl Dashboard {
    pub(super) fn browser_needed(&self, id: Provider) -> bool {
        self.web || self.linked(id) || !self.get(id).is_some_and(|r| super::super::fresh(r, now()))
    }

    fn feed(&self, id: Provider) -> Feed {
        self.modes[id as usize].feed(self.web).unwrap_or(Feed::Web)
    }

    pub(super) fn subscribed(&self, id: Provider) -> bool {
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
                Some(Err(Failure::Missing)) | None if !matches!(self.connection, LinkState::On | LinkState::Watching { .. }) => tr("No automatic reading yet"),
                _ => self.status(id),
            }
        };
        let line = |dy| rect(r.x + 8., y + dy, r.w - 16., 20.);
        text(p, line(-34.), title, fit(p, title, 13., 650, r.w - 18.), 650, ink, Align::Center);
        let (hint, action, label) = match self.connection {
            _ if waiting => (tr("New data appears here automatically."), Choice::Cancel, ""),
            LinkState::Previous => (tr("Another copy is connected."), Choice::Transfer, tr("Move link here")),
            LinkState::Off => (
                tr("Only sites you enable can sync."),
                Choice::Connect(true),
                tr("Connect and open guide"),
            ),
            LinkState::Conflict => (tr("Disconnect the other copy first"), Choice::Extension, tr("Open setup guide")),
            LinkState::Failed => (tr("Settings error"), Choice::Usage(id), tr("Open usage")),
            LinkState::On => (
                tr("Open the browser profile with this service enabled in the extension."),
                Choice::Extension,
                tr("Open setup guide"),
            ),
            _ if self.subscribed(id) && matches!(self.get(id), Some(Err(Failure::Plan))) => (
                tr("Claude redirected to plans. Check Usage or try Refresh."),
                Choice::Usage(id),
                tr("Open usage"),
            ),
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
        let registered = matches!(self.connection, LinkState::On | LinkState::Watching { .. });
        let current = self.modes[id as usize];
        let previous = self.connection == LinkState::Previous;
        let (title, hint, label, action) = if self.connection == LinkState::Busy {
            (tr("Checking…"), tr("Only sites you enable can sync."), "", Choice::Cancel)
        } else if previous {
            (
                tr("Another copy is connected."),
                tr("Only sites you enable can sync."),
                tr("Move link here"),
                Choice::Transfer,
            )
        } else if self.managing && !self.web {
            // Access to on-screen labels is optional. Profile is offered
            // only if the user has actually connected a second profile.
            let separate = matches!(self.connection, LinkState::Watching{profile, ..} if profile & (1 << id as usize) !=0);
            if current != Mode::Local {
                let title = match current {
                    Mode::Profile => tr("App profile"),
                    Mode::Shared => tr("Use Web"),
                    _ => tr("Auto read app"),
                };
                (
                    title,
                    tr("App and Web stay separate."),
                    tr("Return to Auto"),
                    Choice::Mode(Mode::Local),
                )
            } else if separate {
                (
                    tr("Automatic sync"),
                    tr("Use a separate browser profile for a different account."),
                    tr("App profile"),
                    Choice::Mode(Mode::Profile),
                )
            } else {
                (
                    tr("Automatic sync"),
                    tr("Read a visible usage panel if local data is missing."),
                    tr("Allow app reading"),
                    Choice::Mode(Mode::Visible),
                )
            }
        } else if self.managing && self.web && registered {
            (
                tr("Automatic sync"),
                tr("Only sites you enable can sync."),
                tr("Disconnect browser"),
                Choice::Connect(false),
            )
        } else if self.subscribed(id) {
            (
                tr("Reading automatically"),
                tr("Keep your browser open for automatic updates."),
                tr("Open usage"),
                Choice::Usage(id),
            )
        } else {
            match self.connection {
                LinkState::Off => (
                    tr("Connect Chrome, Edge or Brave on this PC"),
                    tr("Only sites you enable can sync."),
                    tr("Connect and open guide"),
                    Choice::Connect(true),
                ),
                LinkState::Conflict => (
                    tr("Disconnect the other copy first"),
                    tr("Only sites you enable can sync."),
                    tr("Open setup guide"),
                    Choice::Extension,
                ),
                LinkState::Failed => (
                    tr("Settings error"),
                    tr("Only sites you enable can sync."),
                    tr("Open setup guide"),
                    Choice::Extension,
                ),
                _ => (
                    tr("Browser link ready"),
                    tr("Add the extension and enable this service."),
                    tr("Open setup guide"),
                    Choice::Extension,
                ),
            }
        };
        let title = if self.save_failed { tr("Settings error") } else { title };
        let status = if !compact && self.web { self.browser_status(id) } else { None };
        let y = cy
            - if compact {
                35.
            } else if status.is_some() {
                47.
            } else {
                40.
            };
        card(p, r, accent, false);
        let line = |dy| rect(r.x + 10., y + dy, r.w - 20., 20.);
        text(p, line(0.), title, fit(p, title, 13.5, 650, r.w - 22.), 650, ink, Align::Center);
        text(p, line(21.), hint, fit(p, hint, 11.5, 450, r.w - 22.), 450, soft, Align::Center);
        let row = y + if compact { 41. } else { 46. };
        if !label.is_empty() {
            let extra = self.managing && !previous;
            let width = if extra { 164. } else { 208. };
            button(
                p,
                hits,
                rect(cx - width * 0.5 - if extra { 66. } else { 0. }, row, width, 25.),
                label,
                action,
                !matches!(action, Choice::Connect(false)),
            );
            if extra {
                button(p, hits, rect(cx + 24., row, 124., 25.), tr("Import usage"), Choice::Import, false);
            }
        }
        if let Some(status) = status {
            text(
                p,
                rect(r.x + 10., row + 28., r.w - 20., 18.),
                &status,
                fit(p, &status, 10.5, 500, r.w - 22.),
                500,
                soft,
                Align::Center,
            );
        }
    }
}
