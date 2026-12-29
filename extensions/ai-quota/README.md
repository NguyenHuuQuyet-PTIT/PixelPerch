# PixelPerch AI quota for Chrome, Edge and Brave

This optional extension sends one reviewed reading to the Windows build of
PixelPerch with AI quota support. It has no background service, persistent site
access, cookie access or network requests.

## Connect on Windows

1. Keep this folder in a stable location. In `chrome://extensions`,
   `edge://extensions` or `brave://extensions`, turn on Developer mode, select
   **Load unpacked**, choose the folder containing this manifest and copy its ID.
2. For a setup without registration, use **Copy**, then choose **Web → provider
   → Paste** in the dashboard and confirm the preview within a minute.
   Clipboard history or Windows sync may keep this copy.
3. For direct sending, open PowerShell beside the executable. Run this with your
   extension ID and absolute path to this build's executable.

   ```powershell
   .\scripts\connect-quota.ps1 -ExtensionId '<ID>' -Exe 'C:\Apps\PixelPerch\pixelperch.exe'
   ```

   This registers `com.pixelperch.quota` for the current Windows user and
   allows only the specified extension ID. Use `-WhatIf` to preview changes.
   Before moving the app or changing IDs, run the same script with
   `-Exe 'C:\Apps\PixelPerch\pixelperch.exe' -Disconnect`.

## Update a limit

Open [ChatGPT Settings → Usage](https://chatgpt.com/settings/usage),
[Codex usage](https://chatgpt.com/codex/settings/usage),
[Claude usage](https://claude.ai/settings/usage), **Settings → Usage**
on [Antigravity Web](https://antigravity.google.com/),
[Gemini Apps usage limits](https://gemini.google.com/usage), or
**Settings → Usage** on [Grok](https://grok.com/). Refresh the page,
check the active account and click the toolbar icon. Compare the preview with
the page. Select **Copy** or **Send to PixelPerch** within one minute.
Close the popup to cancel. Repeat to refresh.

The extension reads rendered text in a visible usage panel. It sends only a
provider, a 5-hour or 7-day window, percent remaining, an optional reset time
and a fixed model group label where available. The latest Web reading replaces
the previous one for that provider. No account identifier is sent. A reset
based on a visible countdown is approximate.

English and Vietnamese labels are supported. A changed layout, hidden usage
dialog, unsupported route, conflicting values or an unlabeled percentage may
prevent a reading. An unreadable limit stays unknown. Antigravity model groups
refer to Antigravity's own allowance.

Gemini Apps uses a separate Web reading. From the
[Gemini home page](https://gemini.google.com/app), you can also use
**Settings → Usage limits** as described in [Google's instructions](https://support.google.com/gemini/answer/16275805).
Keep that panel visible. The extension skips conversation URLs and ignores
AI credits. Only labelled usage or remaining percentages count. When Gemini
calls its five-hour window **Current usage**, the panel must also identify
the five-hour period or show the weekly limit. A mobile account balance,
API quota, or an Antigravity model group cannot fill in for Gemini Apps.

Grok uses the [weekly plan total](https://grok.com/help/usage-and-limits/how-do-i-check-my-usage).
It ignores product breakdowns, individual credit balances and unlabelled
percentages. ChatGPT and Codex can have [a shared allowance](https://help.openai.com/en/articles/20001625-understanding-chatgpt-and-codex-shared-usage-limits).
Both settings routes update one Web card. The App reading stays separate.

Run the synthetic tests from the repository root with Node.js 22.8 or later.

```powershell
node --test --test-isolation=none extensions/ai-quota/read.test.mjs
```
