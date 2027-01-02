# Privacy

## AI quota in this fork

The **AI → AI quota** dashboard checks local and connected Web sources.
The App view shows a labelled Web result if a fresh local result is missing. It
does not infer that the two accounts are the same. Local checks run
while the panel is visible (normally every 90 seconds) or for a session pin
(every three minutes while hidden). Codex and Antigravity can contact OpenAI
and Google through the tools already signed in on your PC. Claude Desktop
readings come from local usage history. The optional Claude Code status line
receives JSON and keeps only limit fields. The connection script backs up
existing settings alongside the original file. Keep these backups private.

**Allow app reading** is an opt-in fallback when a native reading is stale or
missing. It starts a short-lived Windows UI Automation helper to read static
labels from a visible, named usage panel in the selected desktop app. It
rejects ambiguous panels, editors and documents. It takes no screenshots.
The separate **Read app** and **Paste** commands show a one-off preview.
Manual App imports remain in memory until removed, replaced, you change the
source or the app exits. Readings expire at reset or after 15 minutes.

**Connect and open guide** registers a local native messaging host under the
current Windows user for Chrome, Edge and Brave. Installing PixelPerch alone
does not do this. **Move link here** can repoint all three registrations
from a recognized older portable copy after you select it. It leaves the
old files in place and does not install or change a browser extension. The optional extension requests access to each selected
origin separately or together if you enable all four. These origins are
`chatgpt.com`, `claude.ai`, `antigravity.google.com` and `gemini.google.com`.
Browser site permissions cover the whole origin. Automatic checks require
both the service switch and its permission. A previously granted permission
alone cannot activate a service. The extension
limits itself to supported usage or settings views, and rejects detected
chat areas and editors. It does not request cookie, password or history APIs.

The extension normally shares one temporary background tab per batch in a
normal browser window. It may select Settings or Usage there. The provider
receives a normal signed-in page visit and the browser may record it in
history. The extension visits due services in turn and tries to close its
temporary tab when finished. Taking over a temporary tab leaves it open.

For enabled Antigravity profiles with site access, the extension may also
open a small visible window if the inactive tab cannot display Usage.
Its service worker first asks the local host whether Windows allows it.
The host checks fullscreen and notification state. The new extension
loading page can ask the host to place its own window away from the pointer
without activating it. The browser supplies the parent window handle.
PixelPerch checks the browser process, window title and bounds locally.
It does not log the title or handle. The worker then opens Antigravity
Usage there. It tries to close the temporary tab after the check unless
you take it over. A successful window preference is stored locally.
This uses the existing permissions. Turn off Antigravity to stop these visits.

Reload the unpacked extension in each browser profile after an in-place
upgrade. Version **1.8.3** checks due services on connection and when a
normal window reopens. It schedules checks about ten minutes after each
successful read or earlier at a known reset. These visits can continue
with the dashboard closed, nothing pinned and even after the island exits.
The browser may delay alarms during sleep. Enabling a service starts a
check. An open dashboard, a pin or opening the extension popup can request
another reading after five minutes. Manual refresh has a 30-second minimum.
A reported reset can bypass both intervals.

Temporary site or delivery failures retry after one, five and fifteen
minutes, then pause. Sign-in or upgrade redirects stop scheduled reads
of the affected service. You can sign in, check your plan and retry.
Even with the panel closed, an active tab finishing a navigation to a
supported home or usage page may trigger a retry for a missing, failed,
expired or old reading. This works only for enabled services with site
permission. The navigation handler checks the URL in memory and keeps
only a provider ID. It does not read that tab's contents. The retry uses the same temporary tab or
window rules as a scheduled check. A landing page alone does not prove the user signed in.

Each enabled profile can keep a separate local PixelPerch process waiting
for events. The extension retries a lost local connection after 30 seconds,
doubling the delay up to 15 minutes. It loads no AI sites during these
attempts. Due checks resume on successful reconnection. Turn off all
services in each extension to stop checks, close the connection and revoke
site access. In-flight requests may finish.

Clicking **Sync in browser** opens a visible tab on the selected provider's
site. With a connected extension, only this new tab can be read for up to
90 seconds while active, on supported usage views. The extension leaves it
open and does not click anything in it. Without the connection, opening the
usage page just sends its public address to the Windows default browser.
The local setup guide loads no remote resources. Copying an extension page
address or folder path uses the clipboard only on request.

**Use Web** uses the same source for the
selected App card. **App profile** uses a separate signed-in browser profile.
Neither accesses a phone.

The extension stores enabled sites, destination, last status, timing,
retry counts and a fixed route index locally. It keeps the local connection
retry count and deadline in browser session memory. The native channel carries provider IDs, destination,
refresh, show-page and status signals, window availability and placement
requests, periods, fixed model labels, percentages and known
reset times. It never forwards page contents or authentication data. The
latest browser report or error code and Claude Code report are stored with
a timestamp in ordinary `data/quota-*.json` files next to the app. They
remain until replaced or deleted. Disconnecting does not erase the files.
**Review a page manually** checks the active tab on request. **Copy** can
put the report in system clipboard history or clipboard sync. Only **Paste**
reads the clipboard for this feature.

The local data file quota-dashboard.json holds saved pins, period labels,
alert state, last values, reset times and up to 30 local days of observed
usage peaks per provider, source and period. Records are pruned on use.
They are not separated by account within a source. You can clear a source
from its history view. Optional temperature readings are processed locally.
When enabled, the monitor can read hardware driver values and existing
local sensor publications (HWiNFO shared memory or WMI). On compatible
systems it checks the board model and ACPI table locally to identify an
ASUS CPU sensor, or reads graphics temperature through Intel PMT. These
read-only checks require no online hardware lookup. PixelPerch does not
install a sensor driver or upload temperature samples.
Exported .pptheme files contain design values without usage data.

See the [connection and removal guide](docs/AI-QUOTA.vi.md).

The following upstream privacy information also applies to the shared features.
The fork checks its own GitHub release feed when updates are enabled.

**In short:** PixelPerch has no account, no advertising and no tracking. Its
maker, Rover1218, receives nothing about you. What the app keeps stays on your
PC.

## What the app uses on your PC

| What | What for | Kept |
|---|---|---|
| What you copy | the clipboard history | at most 200 items unless you choose another number, until you delete them |
| Your notifications, if Windows gives it access | to show them in the island | not saved |
| Which app is in front and which run behind it | screen time: names of apps and minutes | 14 days, or up to 2 years if you choose so in Settings, Tabs (on a PC used on less than three days in four weeks: as many days of use), until you delete it |
| Wi-Fi networks nearby, when you open their list | to show and join them. Windows counts this as your location and asks you first | not saved |
| What plays on your PC | the music tab, and the dock's own Start if you use it | not saved |
| Your Windows account's name and picture, and the address of a Microsoft account | to show them in the dock's own Start, if you use it | not saved |
| Your desktop's picture | for the colours of the "Wallpaper" theme, and at the top of the dock's own Start | not saved |
| Notes and reminders you write | to show them and remind you | until you delete them; reminders until a week after their time |
| The link of each calendar you follow | to show its events | until you remove it, always encrypted for your Windows account; the events are not saved |
| Files you put on the shelf | to drag them out again | only where they are, not the files |
| Screenshots you take, wallpapers you pick | to show and use them | until you delete them |
| The last things you opened from Search, and from the dock's own Start and Search if you use them | to offer them again | the last 10 of each |

All of it is in the app's own data folder on your PC, and so are your settings,
with the place you typed for the weather.

In the copy from the Microsoft Store, text that is kept (clipboard, notes,
reminders, screen time, the shelf, Search and the count of days) is encrypted for your Windows
account. Copies from password managers are left out unless you switch them on.
In the copy from GitHub, copies from password managers are encrypted, and you
can leave them out. Pictures and settings are ordinary files in both.

A backup (**Settings, Data & about, Export**) is a file you save yourself, where
you like. It holds your settings file (including custom comments), notes, tasks,
reminders, AI pins and up to 30 days of daily usage peaks. AI session data,
browser permissions and reset times are excluded. The backup is unencrypted.
Anyone who has the file can read its contents. After a restore,
what you had before stays in the data folder, under `before-restore`, for the
last five restores.

## What goes online

| Service | When | What it gets |
|---|---|---|
| [Open-Meteo](https://open-meteo.com) | in the Widgets tab, once you typed a place | that place |
| [Wallhaven](https://wallhaven.cc), [Picsum](https://picsum.photos), [Bing](https://www.bing.com) | in the Wallpapers tab, and once a day with "Daily" on | the section you look at |
| [LRCLIB](https://lrclib.net) | while music plays, with "Synced lyrics" on (off at first) | the song's title and artist |
| Your calendar's service (Google Calendar, Outlook, Todoist) | every half hour, once you pasted a calendar's link in Settings | a request for that calendar, by its link |
| Google | only when you pick "Search the web for …", in your browser | the words you typed |
| GitHub | only the copy from GitHub: every hour, with "Look for updates" on | a request for the newest version |

As with any website, these services see your internet address, and their own
privacy rules apply. Nothing is sold or given to anyone else.

Microsoft runs the Store and has
[its own privacy statement](https://privacy.microsoft.com/privacystatement). It
shows the maker of an app totals, such as how often it was installed or crashed,
but not who you are.

## What you can do

- Switch off any tab in **Settings, Tabs**. Screen time and notifications stop
  with theirs; the clipboard history has its own switch in Settings. What screen
  time has counted until then stays until you delete it, whatever its age: empty it
  with the bin in its tab first.
- Take back the access to notifications in Windows' Settings, under Privacy &
  security, Notifications.
- Delete single entries or everything in each tab, or delete the data folder.
- Uninstalling the copy from the Store deletes its data, screenshots too: copy
  the ones you want to keep first. The one from GitHub asks whether to.

## Questions

[Open an issue](https://github.com/Rover1218/PixelPerch/issues). Don't put
anything private in it: everyone can read it.
