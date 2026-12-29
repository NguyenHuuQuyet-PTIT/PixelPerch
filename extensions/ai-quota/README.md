# PixelPerch AI quota for Chrome, Edge and Brave

This optional extension sends one reviewed reading to the Windows build of
PixelPerch with AI quota support. It has no background service, persistent site
access, cookie access or network requests.

## Connect on Windows

1. Keep this folder in a stable location. In `chrome://extensions`,
   `edge://extensions` or `brave://extensions`, turn on Developer mode, select
   **Load unpacked**, choose the folder containing this manifest and copy its ID.
2. In PowerShell at the repository root, run the following with your actual
   extension ID and absolute path to this build's executable.

   ```powershell
   .\scripts\connect-quota.ps1 -ExtensionId '<ID>' -Exe 'C:\Apps\PixelPerch\pixelperch.exe'
   ```

   This registers `com.pixelperch.quota` for the current Windows user and
   allows only the specified extension ID. Use `-WhatIf` to preview changes.
   Before moving the app or changing IDs, run the same script with
   `-Exe 'C:\Apps\PixelPerch\pixelperch.exe' -Disconnect`.

## Update a limit

Open [Codex usage](https://chatgpt.com/codex/settings/usage),
[Claude usage](https://claude.ai/settings/usage), or the **Settings → Usage**
panel on [Antigravity Web](https://antigravity.google.com/). Refresh the page,
check the active account and click the toolbar icon. Compare the preview with
the page. Select **Send to PixelPerch** within one minute to update the Web
reading. Close the popup to cancel. Repeat to refresh.

The extension reads rendered text in a visible usage panel. It sends only a
provider, a 5-hour or 7-day window, percent remaining, an optional reset time
and a fixed model group label where available. The latest Web reading replaces
the previous one for that provider. No account identifier is sent. A reset
based on a visible countdown is approximate.

English and Vietnamese labels are supported. A changed layout, hidden usage
dialog, unsupported route, conflicting values or an unlabeled percentage may
prevent a reading. An unreadable limit stays unknown. Antigravity model groups
refer to Antigravity's own allowance. No separate Gemini chat limit is inferred.

Run the synthetic tests from the repository root with Node.js 22.8 or later.

```powershell
node --test --test-isolation=none extensions/ai-quota/read.test.mjs
```
