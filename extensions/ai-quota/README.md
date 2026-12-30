# PixelPerch · AI quota

Optional Manifest V3 companion for [PixelPerch AI](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest) 1.7.0 on Windows. Supports
ChatGPT / Codex, Claude, Antigravity, Gemini Apps and the Grok weekly total.
The interface follows the browser language (Vietnamese or English).
[Hướng dẫn có ảnh](../../docs/AI-QUOTA.vi.md)

## Connect once

1. In PixelPerch open **AI → AI quota → Web → any service → Sync → Connect**.
   Choose **Extension folder**.
2. At `chrome://extensions`, `edge://extensions` or `brave://extensions`
   enable Developer mode and select **Load unpacked**. Pick the folder with
   `manifest.json`. Use the extension that came with the running copy.
3. Sign into the sites you use in that browser profile. In the popup choose
   **Web**, then **Enable all five** or individual switches. Accept access
   for the chosen sites. Keep a normal browser window open.
4. Open AI quota or pin a period. Fresh readings arrive automatically. Use
   **Refresh** on a service for a single-site request. No paste is needed
   when the site exposes supported, directional percentages.

Use **App → service → Sync → Use Web** if the app uses the exact same account
and limits. For a different account, load the companion in a second profile,
choose **App profile** before enabling sites there, then set that service in
PixelPerch to **App profile**. Disable all sites before switching destinations.
Only one profile at a time can connect per destination.

The extension uses temporary background tabs and the signed-in pages'
visible English or Vietnamese usage labels. Visits can appear in browser
history. Taking over a temporary tab suspends its read. The extension neither
extracts credentials nor sends prompts. Closed and unpinned panels do not
schedule new reads. A read in progress may finish. After an upgrade, reload
the unpacked extension. If prompted, grant the optional site permissions
again. A changed site, missing number, sign-in prompt, unsupported plan or
managed browser policy can prevent a reading.

## Disconnect or switch copies

Turn off sites in the popup, then choose **Sync → Disconnect** in PixelPerch.
Remove the extension from the profile if desired. A script connection made
before 1.6.0 must be disconnected in the old folder using
`.\scripts\connect-quota.ps1 -Exe (Resolve-Path .\pixelperch.exe).Path -Disconnect`.
The current extension ID is `gjenobddmemaobobkeahbnbcnkiobhgd`.
See [Privacy](../../PRIVACY.md) for data retention and removal.

## Test

From the repository root run `node --test extensions/ai-quota/*.test.mjs`.
Tests use synthetic document fragments and browser events. No account is required.
