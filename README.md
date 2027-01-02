# PixelPerch AI for Windows

[**Download for Intel or AMD x64**](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-Setup.exe) · [**Windows ARM64**](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-Setup-arm64.exe) · [**Latest release**](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest)

Prefer a portable copy? Download the [x64 ZIP](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-portable-x64.zip) or [ARM64 ZIP](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-portable-arm64.zip).

Open **AI → AI quota** for ChatGPT / Codex, Claude, Antigravity and Gemini Apps.
Hover away and return to resume the same detail view. Pin a limit
to the collapsed island. Choose **← Overview** to see all four providers,
or **Assistants** to use the original launcher.

Choose **Both** to compare the 5-hour and weekly allowances side by side.
Each period shows the remaining percentage and its next reset in local time.
Later dates include the day and month. A dash means the reading or reset
time is unavailable. Only a reported zero is shown as **0%**. Pin either
period, or open a service for its countdown and last update time.

### New in 1.12.3

Reload the optional browser companion **1.8.3** once after upgrading.
When Antigravity cannot display Usage in an inactive tab, the companion
can retry automatically in a small window near a corner of the screen.
The window can be visible. It opens without requesting focus and closes
after the check unless you take control of it.

During long sessions PixelPerch checks its own private working set when
idle. It releases unused caches first. If a later sample is still high,
it can ask Windows to reclaim resident pages. This does not impose a RAM
cap or reduce icon resolution.

### Island and settings

Pin one period per service to see up to four limits at once on the closed
island. Alerts cover 20%, 10%, 5% remaining and confirmed resets. History
shows each day's highest observed usage over the past 7 or 30 days.
A gap means there was no reading. History stays local unless you export a backup.

Open **Settings → Appearance** to edit a palette in Theme Studio, share a
.pptheme file, star favourites or schedule a day and night theme.
**General** includes motion, optional scroll bars, fullscreen and battery
policies and optional temperature warnings. CPU, GPU or battery values are
only available when a supported sensor reports them.

Enable **Temperature alerts** under **General** to see separate readings and
adjust warning thresholds (CPU 90°C, GPU 85°C, battery 45°C by default).
The polling interval is 10–120 seconds, normally 30 seconds, even in game
mode. Another warning needs a reading at least 5°C below the threshold
first. Fullscreen banners use the system tray when the island is hidden
and are subject to Windows notification settings. A missing reading does
not mean the device is cool. This is an informational monitor.

No separate monitoring app is required. For battery temperature PixelPerch
can query the Windows battery driver and the WMI `BatteryTemperature` class.
A driver may report charge and power without reporting temperature.
An optional tool only helps if it can expose an actual battery sensor.

PixelPerch can read local HWiNFO Sensors shared memory, supported ASUS
temperature queries, Windows battery and graphics drivers, and compatible
LibreHardwareMonitor or OpenHardwareMonitor WMI sensors. If using
[HWiNFO](https://www.hwinfo.com/download/), enable **Shared Memory Support**
in its general settings and keep Sensors running. PixelPerch neither installs
nor launches these tools. Generic ACPI thermal zones are never used as CPU
readings. Some laptops expose no independent GPU or battery temperature.

Two fallback sources can work with HWiNFO closed.

- **CPU (EC)** uses the embedded controller on the ASUS UX3405MA only when
  the firmware maps that thermal zone to its CPU field. This value may differ
  from the package or the hottest core.
- **GPU (PMT)** shows the graphics die maximum from a matching Intel Meteor
  Lake PMT layout and driver. See the [Intel field definitions](https://github.com/intel/Intel-PMT/blob/main/xml/MTL/0/mtl_aggregator.xml).
  This is an integrated GPU reading.

Missing readings never trigger alerts. The monitor leaves all fan and
firmware settings unchanged.

### Task Manager

Search and sort while CPU, RAM, GPU, NPU, disk and network graphs continue
to update once per second. Each visit starts a new graph. A dash means a
reading is unavailable. Small working sets use KB or bytes. Network speed
combines incoming and outgoing bytes on active physical interfaces.

### Connect a browser in PixelPerch AI 1.12.3

1. Choose **Web → a service → Connect and open guide**. This registers the
   local connection and opens the guide and extension folder. If already
   registered, choose **Open setup guide**. If all three browsers are linked
   to the same recognized older portable copy, choose **Move link here**
   to switch to the new folder. Load the new extension from this folder.
2. Load the bundled extension **1.8.3** in Chrome, Edge or Brave. After an
   in-place update, reload the unpacked extension once in each profile.
   Choose **Web**, sign in to the services you want, enable their switches
   and grant site access. Keep a normal window of that profile open.
3. Choose **App** or **Web** to switch views. Both refresh automatically.
   Returning to a supported home or usage page after sign-in can trigger
   a retry even with the dashboard closed. If the reading is missing,
   choose **Sync in browser** or **Sync** on a connected Web card. Sign in
   and display usage in the tab that opens. For up to 90 seconds the
   extension checks that tab while it is active. It never clicks or closes
   this tab.

The extension checks due services on connection, about every ten minutes
after successful readings and at reported resets, even with the dashboard
closed and nothing pinned. The browser may delay checks during sleep. The
dashboard, a pin or opening the extension popup can request a new reading
after five minutes. Services normally share one temporary inactive tab.
Antigravity can use the small Usage window described above. The extension
remembers when that works. PixelPerch checks for fullscreen activity,
games and presentations before allowing the window. Disable Antigravity
in the extension to stop automatic visits for this service.

Temporary failures retry after one, five and fifteen minutes, then pause.
If prompted, sign in or check your plan and return to the usage page.
A connected site may still lack a clear percentage in English or
Vietnamese. Choose **Connection → Open usage** to check the site or
**Connection → Import usage → Paste** to review a reading manually.

**App** automatically prefers fresh local readings from Codex, Antigravity, Claude Desktop
or the optional Claude Code connector. If unavailable it can show the whole
Web result with a **Web** label. Check the account in your browser. A Web
reading belongs to that profile and may differ from your app account.
**Connection** has optional controls for a visible Windows usage panel
or a separately connected app profile. At a reported reset the open dashboard
or a pin requests fresh data. An expired allowance disappears until confirmed.

**[Hướng dẫn tiếng Việt](docs/AI-QUOTA.vi.md)** · [Browser extension](extensions/ai-quota/README.md) · [Privacy](PRIVACY.md)

![Quota dashboard with illustrative readings](docs/pictures/ai-quota.png)

<details>
<summary>111 themes and three quota layouts</summary>

Choose **Settings → Appearance → New** to preview 15 new three-colour gradients,
eight light and seven dark. Try Rainbow, Meteor or Laser.
Filter by light or dark, pick a separate quota palette, and switch
between rings, bars and a two-period table. New installations start with Mist.

![Both periods with sample data](docs/pictures/ai-quota-both.png)
![Bar layout with sample data](docs/pictures/ai-quota-bars.png)
![Automatic palette with the Aurora theme](docs/pictures/ai-quota-night.png)
![First page of the theme gallery](docs/pictures/ai-themes.png)
![Browsing new themes](docs/pictures/ai-themes-dark.png)

</details>

<details>
<summary>Pinning and Web sources</summary>

![Automatic Web fallback for Gemini](docs/pictures/ai-sync-sources.png)
![Connect your browser](docs/pictures/ai-sync-browser.png)
![Active Web and App profile connections, sample data](docs/pictures/ai-sync-connected.png)
![Pinning an individual window, sample data](docs/pictures/ai-quota-details.png)
![Web view with all four providers, sample data](docs/pictures/ai-quota-web.png)

</details>

This fork has its own Windows setup folder, Start shortcut and signed update
feed. Exit the upstream app before opening this copy. Only one instance runs
at a time. The fork leaves an existing notification registration in place,
which can prevent Windows notifications from reaching this copy.
The installers are not Authenticode signed.

## Build from source

Build on Windows x64 with Rust MSVC, the Windows SDK and Python 3.

```powershell
cargo build --release --locked
python scripts/package-ai.py
```

Extract `dist/PixelPerch-portable-x64.zip` to its own writable folder.
Exit any running copy first. The portable configuration uses Vietnamese
and leaves updates and startup at sign-in disabled.

---

## Features from [PixelPerch by Rover1218](https://github.com/Rover1218/PixelPerch)

The following guide covers features inherited from the original project.
Download buttons here point to the latest **PixelPerch AI** build.
The original Microsoft Store edition has its own update channel and does
not include this fork’s quota dashboard.

<div align="center">

<img src="package/content/Assets/logo.png" width="88" alt="PixelPerch's logo">

# PixelPerch

**A Dynamic Island, a glass dock, and its own Start, Search and Alt+Tab for Windows 11 and 10.<br>One 3 MB file, written in Rust.**

[![Latest release](https://img.shields.io/github/v/release/NguyenHuuQuyet-PTIT/PixelPerch)](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest)
[![Stars](https://img.shields.io/github/stars/Rover1218/PixelPerch?style=flat&color=EAB308)](https://github.com/Rover1218/PixelPerch/stargazers)
[![Licence: MIT](https://img.shields.io/badge/licence-MIT-blue)](LICENSE)
![Windows 11 and 10, x64 and ARM64](https://img.shields.io/badge/Windows-11%20%7C%2010%20%C2%B7%20x64%20%7C%20ARM64-0078D4)
[![Discord](https://img.shields.io/badge/Discord-join%20us-5865F2?logo=discord&logoColor=white)](https://discord.gg/wv94T8DtTW)
[![CodeRabbit reviews](https://img.shields.io/coderabbit/prs/github/Rover1218/PixelPerch?label=CodeRabbit%20reviews&color=FF570A)](https://www.coderabbit.ai)

### [⬇ PixelPerch AI x64](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-Setup.exe) · [ARM64](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-Setup-arm64.exe) · [What's new](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest)

![Start opens from the dock, Search finds an app as it is typed, live windows glide past with Alt+Tab, and the island opens with music and a reminder](docs/pictures/film.webp)

</div>

PixelPerch sits at the top of your screen as a small pill with the time. Point
at it and it opens: music, search, clipboard history, notes, reminders, quick
settings and more. Switch on the rest if you like it, one by one: a glass dock
in the place of the taskbar, and a Start, a Search and an Alt+Tab of its own.

- **Light.** One file of 3 MB. With the island, the dock, Start, Search and
  Alt+Tab all on, Task Manager shows about 50 to 70 MB of memory, and next to
  no processor time while you don't use it.
- **Private.** No account and no tracking. What it keeps stays in one folder on
  your PC.
- **Out of the way.** It hides for games and fullscreen videos, and shrinks to
  a thin line over maximised windows. It can also hide completely until you
  point at it, which is good for OLED screens.
- **Yours to undo.** Everything beyond the island is off at first. Each part has
  a switch, and turned off it gives you Windows' own back.

<table>
<tr>
<td width="50%"><img src="docs/pictures/start.png" alt="Start: the time over your wallpaper, the song that plays, your pins, and what you opened last"></td>
<td width="50%"><img src="docs/pictures/dock-search.png" alt="Search: a bar in the middle of the screen that grows with what it finds"><br><img src="docs/pictures/alt-tab.png" alt="Alt+Tab: live windows glide past, the chosen one large in the middle"></td>
</tr>
</table>

New in 1.4.2: **[Start, Search and Alt+Tab](#its-own-start-search-and-alttab)**. All three are off until you switch them on.

<a href="https://discord.gg/wv94T8DtTW"><img src="docs/pictures/discord.png" alt="Join our Discord: get help, show your desktop, and build PixelPerch with us"></a>

> For the current Windows builds and release notes, see the [latest PixelPerch AI release](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest).

## Contents

[Install](#install) · [The island](#the-island) · [The dock](#the-dock) ·
[File preview](#file-preview) · [Updates](#updates) · [Uninstall](#uninstall) ·
[What goes online](#what-goes-online) · [Your data](#your-data) ·
[Questions](#questions) · [Build it yourself](#build-it-yourself) · [Contributing](#contributing) ·
[Licence](#licence)

## Install

Choose the installer or portable ZIP for your processor. Exit other copies
before starting PixelPerch AI. Windows 10 requires version 2004 or later.

| Windows 10 or 11 | Installer | Portable |
|---|---|---|
| Intel or AMD x64 | [PixelPerch-Setup.exe](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-Setup.exe) | [PixelPerch-portable-x64.zip](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-portable-x64.zip) |
| ARM64 (Snapdragon) | [PixelPerch-Setup-arm64.exe](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-Setup-arm64.exe) | [PixelPerch-portable-arm64.zip](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-portable-arm64.zip) |

<details>
<summary><b>What is different on Windows 10 and ARM64?</b></summary>

- **Windows 10** draws no blur behind windows like ours, so the glass is a
  see-through tint, and Settings has a plain background. The fonts and icons are
  Windows 10's own. The dock is the newest part there.
- **ARM64** is the same app, built for ARM processors. It updates itself with
  ARM's own file.
- Not sure which version you have? Press Win+R and type `winver`; the processor
  is in Windows Settings, System, About.

</details>

### With the setup file

1. Download the installer for your processor from the table above.
2. Open it. Windows may display a warning because the installer is not
   Authenticode signed.
3. Choose a folder if you want another one, and click **Install**.
4. Windows asks for permission once. Say **Yes** if you want notifications in
   the island. With **No**, everything else still works, and you can allow it
   later in the Notifications tab.

That's all. PixelPerch starts right away, and again each time you sign in. You
can switch that off in Settings.

**Türkçe anlatım (video, 4,5 dakika):** [Ebrar Bigeç, kurulumdan kaldırmaya kadar PixelPerch'i gösteriyor](https://www.youtube.com/watch?v=YzYTLvBZ9Z8).
A guide in Turkish by Ebrar Bigeç: installing it, the island, the dock, themes and removing it.

<img src="docs/pictures/setup.png" width="520" alt="The setup window">

<details>
<summary><b>What is that one permission for?</b></summary>

Windows lets an app read notifications only if the app belongs to a *package*,
and takes a package only if it trusts the certificate that signed it.
PixelPerch carries a tiny package with its own certificate. Adding the
certificate to this PC's "Trusted People" needs an administrator's Yes. The key
behind the certificate signed this one package and was then destroyed, so
nothing else can be signed with it. Uninstalling takes both away again.

</details>

On PCs with **Smart App Control** switched on, Windows may block the setup
altogether, as it does with most small unsigned apps.

### Portable, without installing

Extract the whole ZIP from the table above into a new writable folder,
then open `pixelperch.exe` inside. Keep the companion files with the app.
Settings stay in `data` alongside it. The portable copy starts with
automatic update checks disabled.

## The island

Point at the pill to open it. Right-click PixelPerch's icon near the clock for
Settings. Every tab can be switched on or off there. PixelPerch speaks 14
languages: English, Deutsch, Español, Français, हिन्दी, 日本語, 한국어, Português
(Brasil), Русский, Türkçe, Tiếng Việt, 简体中文, 繁體中文 and עברית. It follows
Windows, or pick one in **Settings, General**.

| | |
|---|---|
| **Music**: whatever plays on your PC, with a seek bar, volume and, if you like, synced lyrics, on the closed island too, where they can stay over maximised windows. When several apps have something playing, dots switch between them.<br>![Music](docs/pictures/music.png) | **Search** (Alt+Space): apps, settings and files. Windows' own tools such as Device Manager are found too, and an open app comes to the front. Paste a path, and Enter opens that file or folder. With nothing typed, the last 10 things you opened.<br>![Search](docs/pictures/search.png) |
| **AI**: ChatGPT, Claude, Gemini and others, one click away in your browser. Drag the tiles into your own order.<br>![AI](docs/pictures/ai.png) | **Calendar**: the month, and reminders. Write "call mum 6pm", and the island tells you then.<br>![Calendar](docs/pictures/calendar.png) |
| **Notes**: write something down. It is saved by itself.<br>![Notes](docs/pictures/notes.png) | **File shelf**: drop files on the island, go to another folder or app, and drag them out again.<br>![File shelf](docs/pictures/shelf.png) |
| **Widgets**: weather, your drives and a timer.<br>![Widgets](docs/pictures/widgets.png) | **Wallpapers**: sections such as Calm, Nature and Space, cut to your screen. "Daily" brings a new one every day.<br>![Wallpapers](docs/pictures/wallpapers.png) |
| **Tools**: screenshots, and files into other formats.<br>![Tools](docs/pictures/tools.png) | **Task Manager**: what your PC is doing (the NPU too, if it has one), and an ✕ to end an app.<br>![Task Manager](docs/pictures/taskmgr.png) |
| **Screen time**: how long you used each app, today, in the last 7 days, and by month and year if you keep it longer than 2 weeks.<br>![Screen time](docs/pictures/screentime.png) | **Clipboard**: what you copied, to paste, pin, search or drag out.<br>![Clipboard](docs/pictures/clipboard.png) |
| **Notifications**: the same ones as in Windows' notification centre. A small count on the closed island says how many are new; click one to open its app, or swipe it aside. A button turns Windows' Do Not Disturb on and off; while it is on, nothing pops up.<br>![Notifications](docs/pictures/notifications.png) | **Quick Controls**: volume, brightness, Wi-Fi, Bluetooth, night light and more.<br>![Quick Controls](docs/pictures/controls.png) |

**Todo**: tasks to tick off. Write "pay rent friday" and it gets that day; overdue ones turn red, and done ones fold away under "3 done".

<img src="docs/pictures/todo.png" width="480" alt="Todo">

**Popups**: volume, brightness, microphone, Caps Lock, Bluetooth devices,
reminders and new notifications show in the island for a moment. A Wi-Fi
network joined or left, and a Bluetooth device going away, can too: both are
off at first, in **Settings, Popups**.

**Colours**: in **Settings, Appearance** there are several sets. "Wallpaper"
takes its colour from your desktop picture and changes with it. **Windows accent
colour** uses the one you picked in Windows, and **Opacity** sets how much of
what is behind shows through the island and the dock.

**When nothing is playing**, the closed island can show a clock, a thin line, an
empty pill, or nothing at all until you point at it (**Hidden**, good for OLED
screens). That is in **Settings** too.

**The closed clock** can be up to 150% bigger (**Settings, Appearance**), and show
the weekday, the date or only the time (**Settings, General**). It can also stay
while an app is in fullscreen.

**Opening it**: point at the island, or click it if you prefer; a key can open
it from any app too. With two screens it can stay on the main one, on the other
one, or follow the mouse.

**Drives** in Widgets open in File Explorer with a click.

*The pictures are drawn by the app itself with made-up content.*

### Keys

| Key | What it does |
|---|---|
| Alt+Space | Search. Enter opens, Ctrl+Enter shows the file's folder, Ctrl+Backspace deletes a word, Esc closes |
| Ctrl+Print Screen | Screenshot: drag over an area or click a window; Enter takes the whole screen, Esc nothing |
| Ctrl+Shift+Space, or Alt+` | Opens and closes the island. Off at first: **Settings, Behaviour**, "Open island key" |
| Space on a file in Explorer | Preview |
| Win+1 to Win+9 | The dock's apps, while the dock is on |
| Windows key, Win+S | The dock's own Start and Search, once you choose them |
| Alt+Tab | PixelPerch's own, once you choose it: arrows move, Delete closes the window, Esc leaves everything as it was |

Search and screenshots can have other keys, or none, in Settings. Alt+Space
normally opens a window's menu; that comes back when you pick another key.

### Reminders

Type what and when into the box in the Calendar tab, and press Enter. While you
type, the line above says what was understood.

| You write | You are told |
|---|---|
| call mum 6pm | today at 18:00, or on the day you picked in the calendar |
| dentist tomorrow 9:30 | tomorrow at 9:30 |
| report friday 10am | next Friday at 10:00 |
| tea in 5 min | five minutes from now |
| 明天下午3点开会 · 明日15時に会議 · 내일 오후 3시 회의 | tomorrow at 15:00 ("meeting") |
| yarın saat 3'te toplantı | the same, when PixelPerch is in Turkish |

Times can be written in English, Chinese, Japanese and Korean, and in Turkish when
that is PixelPerch's language.

Days with a reminder have a dot. If the island is hidden at that time, for
example behind a game, you hear the sound and see the reminder afterwards. If
the PC was off, you see it at the next start.

### Your calendars

The Calendar tab can show the events of Google Calendar, Outlook or Todoist
too, each calendar with a colour of its own. In **Settings, Calendar**, pick
where your calendar is, follow the three steps to copy its secret link, and
press **Paste link**: PixelPerch checks it at once and says how many events it
found. There is no sign-in, and PixelPerch only reads the calendar, every half
hour. Ten minutes before an event, the island says so; that can be switched
off on the same page.

### The file shelf

Hold the files over the pill until it opens, and drop them on "Keep on the
shelf". They stay where they are; the shelf only remembers them. The switch at
the top says what dragging out does:

- **Copy**: like copy and paste. The original stays, and the file stays on the
  shelf for the next place.
- **Move**: like cut and paste. The file goes to the new folder and leaves the
  shelf.

### Convert files

Open the Tools tab and choose files, or drag files onto the island and drop them
on "Convert". The new file goes next
to the original, which is never changed or overwritten.

| From | Into |
| --- | --- |
| Pictures | PNG, JPG, TIFF, BMP, or one PDF of several |
| Sound | MP3, M4A, WAV, FLAC |
| Video | MP4, a smaller MP4, or just the sound |
| PDF | Word, text, a picture of each page |
| Word, RTF, ODT, text | PDF, Word, text, RTF, pictures |
| Excel, ODS, CSV | PDF, Excel, CSV (a file for each sheet) |
| PowerPoint, ODP | PDF, PowerPoint, pictures |

Documents need Microsoft Office or LibreOffice (free) on the PC. Pictures,
sound, video and PDF pages need nothing. Everything happens on your PC. Files
with a password, and videos Windows can't play, can't be converted.

### Quick Controls

A click on a tile switches it. The **›** opens a page inside the island: Wi-Fi
networks, Bluetooth devices, accessibility, projecting and casting. Scroll over
the tiles for the second page. What your PC doesn't have, such as Wi-Fi on a
desktop with a cable, is grey and comes last. On the sound page, each app has a
volume and a mute button of its own.

## The dock

![The dock](docs/pictures/dock.png)

Off at first. Switch it on in **Settings, Taskbar**, and it takes the place of
Windows' taskbar:

- your pinned apps, running apps, and live previews of their windows
- a button for each browser profile
- with several screens: all apps on each dock, or only the ones open there
- tray icons (on the main screen or on every one), battery, microphone, and a
  clock if you want one
- unread notifications counted on the apps
- the Recycle Bin, if you want it: click to open, drop files on it to delete them
- at the bottom, top, left or right, on one screen or all
- hanging from the edge like the island, or floating
- hidden while a window is maximised, always, or never; an app that flashes for
  attention brings it out for a few seconds, or it stays out until you have seen
  an app's notification (**Stay visible on notifications**)

In **Settings, Taskbar**, **Icons by the clock** lists every app's tray icon.
Ticked ones stay on the dock, and the others go under **^**.

With **Tray icons** set to **Main screen**, only the date and time follow
the apps on other docks. Choose **Every screen** for all system controls.

### Its own Start, Search and Alt+Tab

All three are off at first, and Windows' own stay until you choose these.

| | |
|---|---|
| **Start** (Settings, Taskbar, **Start opens**): your desktop's picture with the time, the song that plays, pinned apps on tiles in their own colours, what you installed lately, all apps by letter, and what you opened last. Typing searches.<br>![Start](docs/pictures/start.png) | **Power and account**: the round buttons grow into Lock, Sleep, Hibernate, Shut down and Restart, and into your account with **Sign out**. The Windows key opens this Start too.<br>![The power buttons in Start](docs/pictures/start-power.png) |
| **Search** (Settings, Taskbar, **Search opens**): a bar in the middle of the screen that grows with what it finds, for apps, files and settings. It keeps its own history (the last 10 things, with **Clear** and an × on each), and Win+S opens it too.<br>![Search on the dock](docs/pictures/dock-search.png) | **Alt+Tab** (Settings, General, **Alt+Tab shows**): your windows glide past as live pictures, the chosen one large in the middle.<br>![Alt+Tab](docs/pictures/alt-tab.png) |

Right-click PixelPerch's tray icon to switch between the Windows taskbar
and PixelPerch's dock.

Drag apps to reorder them. Drop a file on an app to open it there.
Right-click the Start button for Windows' quick links menu (as Win+X), and an
app for its Jump List (recent items and tasks), plus **End task** when it is on in Windows' settings. To get
Windows' own taskbar back, right-click the dock or PixelPerch's tray icon.
Right-clicking the dock also gives Windows' Task Manager, Settings, Pause
notch, Restart and Quit,
so the tray icon can be switched off in **Settings, General** while the dock
is on; with the dock off the icon stays, since it is then the way to Settings
and Quit. If PixelPerch
ever stops unexpectedly, Windows' taskbar comes back by itself.

## File preview

Select a file in Explorer or on the desktop and press **Space**. The arrow keys
go on to the next file; Space or Esc closes it. Pictures and text always work;
other files, such as PDF and Office ones, work when Windows has a preview for
them. A folder lists what it holds: click an item to look at it, double-click to
open it.

## Updates

PixelPerch AI checks the [latest GitHub release](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest) for your
processor every hour when automatic checks are on. If a newer signed
update is ready, click **Update** in the island to install it and keep
your settings. Use **Settings → Data & about** to check now or
**Settings → General** to change automatic checks.

## Uninstall

Open **Windows Settings → Apps → Installed apps → PixelPerch AI → Uninstall**.
You can keep your settings and history or delete them too.

## What goes online

PixelPerch has no account of its own. Optional quota integrations use the
accounts you’ve signed in to with each service.

| Service | When | What it gets |
|---|---|---|
| GitHub | on a manual check or every hour when automatic checks are enabled | the request for the latest update for your processor |
| OpenAI and Google | when checking signed-in Codex or Antigravity limits | a usage request from the installed tool |
| AI sites you enable | scheduled checks, reported resets, retries, setup, manual sync or requests from the popup, dashboard or a pin | a normal browser visit to sign in or read available limits |
| Open-Meteo | in the Widgets tab, once you typed a place | that place |
| Wallhaven, Picsum, Bing | in the Wallpapers tab, and once a day with "Daily" on | the section you look at |
| LRCLIB | while music plays, with "Synced lyrics" on (off at first) | the song's title and artist |
| Your calendar's service (Google Calendar, Outlook, Todoist) | every half hour, once you pasted its link in Settings, Calendar | a request for that calendar, by its link |
| Google | only when you pick "Search the web for …" | the words you typed |

As with any website, these services see your internet address. Browser visits
can appear in history. While the browser profile stays open, the extension
can keep checking enabled sites even after you exit the island. Turn off
services in each extension popup to stop checks and revoke site access.
Choose **Web → a service → Connection → Disconnect browser** to remove
the local connection. See [Privacy](PRIVACY.md).

## Your data

**Settings, Data & about, Export** saves settings, notes, tasks, reminders,
AI pins and up to 30 days of AI usage peaks in one file. **Restore** replaces
pins and history when included. Older backups leave local AI history intact.
PixelPerch then starts again. What you had before stays in `data\before-restore`.
Clipboard history, screen time and calendar links aren't in the file. If you keep
screen time for longer now than the backup says, that stays. Keep the file safe:
anyone who has it can read the notes in it.

Everything is in the `data` folder next to `pixelperch.exe`. Unless you chose
another folder, the installer uses `%LOCALAPPDATA%\Programs\PixelPerch AI\data`.

| What | Where |
|---|---|
| Settings | `config.toml` |
| Clipboard history (at most 200 items; pictures at most 200 MB) | `clipboard\` |
| Screenshots, until you delete them | `screenshots\` |
| Wallpapers you picked, and a copy of your own one | `wallpapers\` |
| The last things opened from Search | `search.json`, and `dock-search.json` for the dock's own Start and Search |
| Notes | `notes.json` |
| Reminders, until a week after their time | `reminders.json` |
| The links of the calendars you follow, always encrypted (their events are not kept) | `calendars.json` |
| Where the files on the shelf are, not the files themselves | `shelf.json` |
| How long each app was in front and in the background, for two weeks unless you choose longer (up to 2 years) | `screentime.json`, and `screentime-older.json` for all but the last two weeks |

Copies from password managers are encrypted, so only your Windows account can
read them. You can also leave them out, in Settings. The copy from the Store
leaves them out at first, and encrypts everything in this table except settings
and pictures.

**Screen time** never leaves your PC. It counts only names of apps and minutes,
not what you do in them. "Background" is how long an app ran behind another one,
also in the tray, while you were at the PC; it counts for apps you have opened in
the last two weeks, and isn't part of the total. "12% less" compares the time per
day with that of the week, month or year before, once that one was counted from its
start. One that isn't over is compared without today, with as many days of the one
before. Days without use count there, but not in the average beside it. Screen time
is kept for 2 weeks; if you want to look further back, choose 3 months, 1 year or 2
years in **Settings, Tabs**. To stop it, switch the tab off there. What was counted
then stays until you delete it: the bin in the tab does that, so use it first.

## Questions

**I see every notification twice.** Windows still shows its own banner. Turn
off "Show notification banners" in Windows Settings, System, Notifications.

**A song doesn't show up.** The app that plays it must appear in Windows' own
media controls. Browsers, Spotify and most players do.

**"Set up" in the Notifications tab does nothing.** That was a fault of the
portable copy up to 1.3.0. Update, then click **Set up** once more.

**Does it work on Windows 10 or ARM?** Yes, since 1.4.0: see [Install](#install).

**Something is wrong.**
[Open an issue](https://github.com/Rover1218/PixelPerch/issues) and say what
you did, what happened, and your Windows version.

## Build it yourself

You need [Rust](https://rustup.rs) with the Visual Studio C++ build tools.

```powershell
git clone https://github.com/NguyenHuuQuyet-PTIT/PixelPerch
cd PixelPerch
cargo test
cargo build --release
```

`target\release\pixelperch.exe` is the app. Renamed to `PixelPerch-Setup.exe`
it is the setup. How the code is put together and how releases are made is in
[CLAUDE.md](CLAUDE.md), for people as well as for coding agents.

## Contributing

Want to help? Thank you! Come and talk to us on [Discord](https://discord.gg/wv94T8DtTW), about PixelPerch and
new projects too. No plugins, and please ask before you build a new tab: we'll
usually say no. Here is how it works:

1. Pick an [open issue](https://github.com/Rover1218/PixelPerch/issues), or
   open one first if yours isn't there.
2. Open a pull request that names it (`Fixes #123`).
   [CodeRabbit](https://www.coderabbit.ai), an AI reviewer that is free for open
   source, comments on it first. It can be wrong, so say so if you disagree.
   Then a person checks it, tests it and merges it if all is well.
3. **Keep it small: one fix or one feature per pull request**, not 10 or 15
   issues together. Small ones are checked and merged much sooner.
4. Fill in the pull request template and follow
   [CONTRIBUTING.md](CONTRIBUTING.md).

## Licence

[MIT](LICENSE). The logos in `res/brands` belong to their owners and are only
used to point to their services; see
[res/brands/LICENSE.txt](res/brands/LICENSE.txt). PixelPerch has nothing to do
with Microsoft, Apple or any of the services it links to.
