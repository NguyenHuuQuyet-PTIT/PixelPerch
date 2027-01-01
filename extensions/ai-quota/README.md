# PixelPerch · AI quota

Optional Manifest V3 companion **1.8.0** for [PixelPerch AI](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest) **1.12.0** on Windows. Supports
ChatGPT / Codex, Claude, Antigravity and Gemini Apps.
The interface follows the browser language (Vietnamese or English).
[Hướng dẫn có ảnh](../../docs/AI-QUOTA.vi.md)

## Connect once

1. In PixelPerch open **AI → AI quota → Web → any service**. Choose
   **Connect and open guide** to register the local connection and open
   the guide and extension folder. If already registered but the site is
   disabled, choose **Open setup guide**.
2. At `chrome://extensions`, `edge://extensions` or `brave://extensions`
   enable Developer mode and select **Load unpacked**. Pick the folder with
   `manifest.json` inside `extensions\ai-quota` of the running copy.
   When upgrading in place, reload the extension if its version changed.
3. Sign into the sites you use in that browser profile. In the popup choose
   **Web**, then **Enable all four** or individual switches. Accept access
   for the chosen sites. Keep a normal browser window open.
4. The desktop checks both sources when the dashboard opens. If the browser connects later, the open dashboard or pinned Web quota requests any due readings immediately. You can leave PixelPerch running. Returning to
   a supported home or usage page in your active tab can also retry a missing
   or stale reading. If still missing, choose **Sync in browser** or **Sync** on a connected Web card to
   open the service in that profile. Sign in if needed and keep the
   usage panel visible in this new tab. The extension checks only this
   tab for this request, while active, for up to 90 seconds. You control
   the tab. The extension never clicks, navigates or closes it.
5. Open AI quota or pin a period for automatic readings. Opening the
   extension popup also checks enabled services that are due, once.
   There is no need to press **Refresh now** each time. Choose **Refresh**
   on one service in the app for a single-site check. A connected status means the
   extension is listening. The service still needs to display a supported
   percentage and period. Reset times appear when clearly identified.

## Automatic readings

**App** automatically prefers a fresh local reading. If one is unavailable, it can show a
labelled Web result for the browser account. No setup beyond the initial
site permission and sign-in is needed for supported pages. An open panel
or pin requests new data at the reported reset. An expired percentage stays
hidden until confirmed. **Connection → Allow app reading** is optional and
only checks a visible usage panel in the supported Windows app.

For a different account, load the companion in a second browser profile.
Sign in to the app account and choose **App profile** before enabling sites
there, then select **App profile** on the corresponding card. Both browser
sources reflect the limits shown on the web. Each destination accepts one
profile at a time. Disable all sites before switching destinations.

## What runs in the background

The extension uses **one temporary inactive tab per batch**. It visits
each enabled service that is due in turn and closes its tab when finished.
The tab can appear in the tab strip. The extension retries a temporarily
blocked close. Activating, selecting, moving, grouping or pinning that tab
stops the batch and leaves it with you. Existing tabs are never reused.
Explicitly opening a service link or choosing **Sync in browser** opens a
visible tab under your control.

After a successful read the normal cooldown is five minutes per service.
Manual refresh has a 30-second minimum. A reported reset can trigger an
earlier check. A temporary browser or connection failure can retry on a
new request after a minute. A sign-in redirect normally waits 15 minutes.
If Claude redirects Usage to its upgrade page, **Check plan** replaces
repeated automatic visits. Try **Refresh now** after checking your account
or navigate to Claude's Usage page in that profile.

Enabling a site, opening the popup, refreshing or checking a dashboard or pin may load the provider's
site with your browser session. Visits use the network and may appear in
history. Only structured limits or a status code go back to PixelPerch on
this PC. The extension neither extracts credentials nor sends prompts.
With the panel closed and nothing pinned, no new scheduled reads are
requested. Leaving the popup open only updates its local status display.
The extension can still retry on an active navigation to an
enabled service's home or usage view. It keeps no URLs and does not read
the landing tab. Work already started can finish. The native host waits locally
for signals while the extension is connected. Reconnection attempts do
not load AI sites.

If a service lacks clear English or Vietnamese labels or the page changed,
use **Connection → Open usage** to inspect the page. On either card,
**Connection → Import usage → Paste** lets you preview a reading.
App cards can also **Read app**. A managed browser can restrict extensions
or site access.

## Disconnect or switch copies

Turn off sites in each popup to revoke site access. Choose
**Web → service → Connection → Disconnect browser** in PixelPerch.
This removes the local registration and leaves the last readings on disk.
Remove the extension from the profile if desired. A script connection made
before 1.6.0 must be disconnected in the old folder using
`.\scripts\connect-quota.ps1 -Exe (Resolve-Path .\pixelperch.exe).Path -Disconnect`.
The current extension ID is `gjenobddmemaobobkeahbnbcnkiobhgd`.
See [Privacy](../../PRIVACY.md) for data retention and removal.

## Test

From the repository root run `node --test extensions/ai-quota/*.test.mjs`.
Tests use synthetic document fragments and browser events. No account is required.
