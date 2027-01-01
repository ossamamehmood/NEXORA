<p align="center">
  <img src="website/icon.svg" width="84" height="84" alt="NEXORA logo" />
</p>

<h1 align="center">NEXORA</h1>

<p align="center"><b>A cleaner PC. Nothing broken.</b><br/>
The free, open-source PC cleaner, optimizer, battery helper and reversible Game Mode for Windows 10 and 11.</p>

<p align="center">
  <a href="https://nexorabeta.vercel.app/download"><img alt="Download for Windows" src="https://img.shields.io/badge/Download%20for%20Windows-free-B04CFF?style=for-the-badge&logo=windows&logoColor=white" /></a>
  &nbsp;
  <a href="https://nexorabeta.vercel.app/#film"><img alt="Watch the film" src="https://img.shields.io/badge/%E2%96%B6%20Watch%20the%20film-1F1335?style=for-the-badge" /></a>
</p>

<p align="center">
  <a href="https://nexorabeta.vercel.app">Website</a> ·
  <a href="https://github.com/ossamamehmood/NEXORA/releases/latest">Releases</a> ·
  <a href="SECURITY.md">Safety model</a> ·
  <a href="CHANGELOG.md">Changelog</a>
</p>

<p align="center">
  <img alt="version 2.30.0" src="https://img.shields.io/badge/version-2.30.0-B04CFF?style=flat-square" />
  <img alt="Windows 10 and 11" src="https://img.shields.io/badge/Windows-10%20%7C%2011-0F766E?style=flat-square" />
  <img alt="MIT license" src="https://img.shields.io/badge/license-MIT-1F2937?style=flat-square" />
  <img alt="Rust and Tauri 2" src="https://img.shields.io/badge/Rust%20%2B%20Tauri%202-1F2937?style=flat-square" />
  <a href="https://github.com/ossamamehmood/NEXORA/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/ossamamehmood/NEXORA/actions/workflows/ci.yml/badge.svg" /></a>
</p>

<p align="center">
  <a href="https://nexorabeta.vercel.app/#film"><img src="assets/nexora-film-preview.webp" alt="NEXORA launch film: Smart Care, measured FPS, Deep Uninstall and weekly care. Click to watch the full film with sound." width="100%" /></a>
  <br/><sub><b>▶ <a href="https://nexorabeta.vercel.app/#film">Watch the full one-minute film with sound</a></b> · <a href="website/media/nexora-promo.mp4">Download the MP4</a></sub>
</p>

## What's new in 2.9

- **2.30.0:** Dynamic Island grows up: a countdown timer (5, 10 or 25 minutes) that shows in the pill and beeps when done, a music progress bar, a charging badge, and tap to keep it open. Speak can now switch on Online speech recognition and microphone access for you and ask Windows for the English speech pack (switch in the Super Agent tab). The widget is clearer glass.
- **2.29.0:** Speak checks which Windows speech languages are installed and tells you exactly what is missing, with a Windows voice typing button as backup. Move the clock and island with arrow buttons in Customize, and while unlocked they float above other windows so you can grab them. The window stack is now a small 3D stack, and the widget is clearer, more see-through glass.
- **2.28.0:** The dock no longer turns white when you hover it. Put the dock left, middle or right, or stretch it edge to edge. The island shows your open windows as a small Alt+Tab style stack, plus RAM at a glance. Clock and island drag properly, the clock sits lower, and the agent widget is glass and starts centered under the clock.
- **2.27.3:** Speak now uses the speech recognizer built into Windows 10 and 11 first, which works on PCs where the older one has no voices installed. Clearer advice if a speech language or the privacy switch is missing.
- **2.27.2:** Speak works again (the command was too long for Windows). The desktop clock's white box is gone and its time follows your Windows 12/24 hour setting. The island has a Speak button and a glass agent button now sits next to the dock clock. Drag the island and clock anywhere from Customize, then lock them. Calmer glass hover on the dock.
- **2.27.1:** Island and desktop clock are on by default, and the Transparency slider now drives the dock, island and clock together. Hand-drawn Windows logo. The dock glass no longer turns black when Windows cannot copy the screen behind it.
- **2.27.0:** The island now opens when you point at it: music title with previous, play/pause and next, plus app shortcuts. The desktop clock is big thin glass numbers just below it. New built-in Task Manager with live CPU and memory, apps grouped together and a safe End task.
- **2.26.0:** A Dynamic Island at the top of the screen (time, charging, low battery, memory and agent results) and a glassy desktop clock. Both are off by default and switched on in Customize.
- **2.25.2:** Dock glass redone (no more black bar, glass hover on every button, glass search box), the official Windows logo plus a NEXORA N logo, a switch for Windows' glass Start menu and panels, and Speak now works even when Windows blocks free dictation (with a type box as backup).
- **2.25.1:** Fixes the Speak button error "InstalledRecognizers" on PCs where Windows speech could not be listed. It now picks the default recognizer itself.
- **2.25.0:** The Super Agent now does real Windows tasks offline: open any app, Settings page, folder or website, search the web, and write in a new Notepad. The widget has a Speak button instead of the Bin chip, and the buddy only talks when you press it.
- **2.24.9:** Store apps like WhatsApp now show on the dock, a new Start button (glass tile, logo or orb), Search in all four Windows forms with a glass box, a Task view button, icon size and clock options.
- **2.24.8:** The dock gets a real Windows logo Start button, a Search pill, the Windows taskbar's right-click menu, an overflow menu, and Edge when it is pinned.
- **2.24.7:** The NEXORA taskbar is now a floating glass dock, and your pinned apps keep the same order as on the Windows taskbar.
- **2.24.6:** The NEXORA taskbar now really looks like glass (it was turning into a solid black bar) and has a fine light edge.
- **2.24.5:** Fixes the crash while the NEXORA taskbar draws itself: text now goes through plain GDI and icons are checked before they are drawn.
- **2.24.4:** A fault inside the taskbar can no longer close NEXORA: only the bar stops, Windows' taskbar comes back, and the crash log says exactly where it failed.
- **2.24.3:** A crash log (`crash.log` in NEXORA's data folder) records why NEXORA stopped if it ever does.
- **2.24.2:** The NEXORA taskbar is now off until you turn it on in Customize, so the app starts exactly as before and your Windows taskbar is left alone.
- **2.24.1:** Fixes the crash when the new taskbar started. The bar is now drawn the same way the battery strip was, a message from Windows can no longer take NEXORA down, and if NEXORA ever stops in the first seconds with the bar on, the bar switches itself off next time so the app keeps working.
- **2.24.0:** NEXORA's own glass taskbar. It takes the place of the Windows taskbar while NEXORA runs, with your pinned apps, open windows, clock, laptop battery and wireless device batteries, and a Customize tab for transparency, blur and top or bottom. The Windows taskbar always comes back when you turn it off, quit NEXORA or even end it from Task Manager. Also lighter background device scans.
- **2.23.1:** The taskbar battery strip now lives inside the taskbar itself, so it slides away and back with an auto-hiding taskbar instead of being left on the desktop, and it comes back on its own if Explorer restarts. The odd "~" before some numbers is gone.
- **2.23.0:** The taskbar battery strip is now a native Windows window instead of a web page: plain icon plus percentage (headphones 30%, mouse 93%) drawn straight on the taskbar next to the tray, no box. It appears the moment NEXORA starts (it remembers the last readings), then updates every minute, and uses almost no memory or CPU. The extra tray icons are now off by default.
- **2.22.1:** The battery icons by the clock are back to a picture on top (headphones, mouse, keyboard, controller) with the charge as a big number underneath, drawn at double resolution so both stay sharp.
- **2.22.0:** A battery strip on the taskbar, right next to your clock: each wireless device's picture with its charge in large, colour-coded text (red at 15% or less, amber to 30%, blue while charging). It hides in games and full-screen apps and only exists while a device with a battery is connected. The tray icons are now a big number with a level bar so they can be read at tray size.
- **2.21.0:** Talk to your agent. Press Talk (on the desktop buddy or the Super Agent tab) and say "open file explorer", "lock the PC", "volume down" or "show my devices", or type it. Windows' own offline speech recognises it, the microphone is only open for a few seconds after you press the button, and it only does things from a fixed safe list (no shutdown, restart or closing programs).
- **2.20.0:** Battery icons by the clock: one small icon per wireless device (headphones, mouse, keyboard, controller) with its charge, coloured red at 15% or less. Logitech mice, keyboards and headsets are now read directly, including ones on a USB receiver, alongside Bluetooth devices and Xbox-style controllers. The desktop buddy can follow your pointer, dance, nap, take a ship ride and open more places (Calculator, Notepad, Screenshot, Windows pages).
- **2.19.0:** A Super Agent tab. Pick Nex or Mira, change their beanie or hair, tee, visor and skin, and watch them live in a cosy home scene. Click them on the desktop for shortcuts (Free RAM, Downloads, Desktop, Task Manager, Recycle Bin, NEXORA), let them talk out loud with Windows' offline voices, make them stay where you drop them, and turn the agent or widget off. The buddy and widget settings moved here. The faint box around the buddy while you drag is gone.
- **2.18.0:** A Devices tab. See the battery level of your Bluetooth headphones and Xbox controllers (as Windows reports it), get a low-battery alert, switch Bluetooth devices, cameras, USB drives and phones off and on, and eject USB drives safely. Keyboards, mice and system devices are never offered.
- **2.17.0:** 12 more reversible Windows tweaks (30 in all): hide the Widgets and Chat buttons, no suggestions in Settings or File Explorer, plain Start search, stop typing and handwriting data collection, no feedback pop-ups, don't track apps and files for Start, open Explorer on This PC, no snap pop-up, no shake to minimize, and pause Windows data-collection tasks.
- **2.16.0:** A new look for the buddy (beanie, headphones, holographic visor, tie-dye tee) and a smaller widget with a richer background. The buddy now flies like a superhero to the button you press and taps it with his hand, sweeps the desktop with a brush or scanner while a job runs, and has a spaceship. Double-click to drop him, right-click for a ship ride, poke him too much and he gets annoyed.
- **2.15.0:** A desktop buddy. Pick Nex (boy) or Mira (girl) in Settings and they live on your desktop behind your apps: they wander around, run to the widget button you press and stomp it, nap when it's quiet, and react when you drag, toss or shake them. They leave when Game Mode starts.
- **2.14.0:** A smaller, cuter widget and a fix for Nex not moving on PCs with Windows animations turned off.
- **2.13.0:** Nex now runs to the button you press and jumps on it, his eyes follow your cursor, he naps when it's quiet and does small tricks. The widget panel got a sharper look: ring gauges with tick marks, glass buttons with a slow orbit ring, a status pill and a faint HUD grid.
- **2.12.0:** A new look for the desktop widget: round Free RAM, Quick scan and Game Mode buttons, ring gauges, Recycle Bin and power plan chips, and Nex, a small animated assistant who reacts to everything. The widget now stays on the desktop behind your other windows, has a solid readable background, and closes itself while Game Mode is on.
- **2.11.0:** A small desktop widget appears in the top right corner when you close NEXORA to the tray: live CPU, memory and disk, Free RAM, a quick junk scan and clean, and a Game Mode switch. It exists only while on screen, and you can pin, lock or close it.
- **2.10.0:** 18 reversible Windows tweaks in groups (privacy, ads and suggestions, Explorer, gaming, speed), and "Copy my setup" to re-apply your tweaks after a fresh install.
- **2.9.2:** Delete all and Select all in History to free the restorable copies for good, Select all bars on every long list, Game Mode no longer mistakes chat apps like WhatsApp for a game, and the FPS meter shows its real error.
- **2.9.1:** faster scans, a broken shortcuts finder, a notice when an app whose cache is being cleaned is open, and safer system folder lookups.

- **Battery mode for laptops.** Unplug and Windows' own Energy Saver turns on by itself, then off again when you plug back in, even when NEXORA isn't running. On battery NEXORA goes quiet: no background cleanup or memory care, busy background apps are slowed sooner, long Full scan jobs wait for the charger, and you get a heads-up if you start a game.
- **Battery health.** Charge, time left, health as a percentage of the battery's original capacity, charge cycles, and practical tips that make it last longer. On a desktop the page simply says there's no battery.
- **Automatic cleanup.** Once a week (you pick), safe junk is cleaned in the background while you're away from the PC, plugged in and not gaming. It skips the cache of any app that's open, keeps restorable copies, and tells you how much it freed.
- **Low disk warning** when the Windows drive is nearly full.
- **Wider cleaning.** 44 built-in rules now, adding old AMD and NVIDIA driver installers (often several GB), Windows crash dumps and update logs, Microsoft Store app temp files, the new Teams, Opera and Opera GX, more browser shader caches, Steam logs and dumps, Battle.net, GOG and Ubisoft caches, VS Code leftovers, Zoom logs and the Java cache.
- **Time estimates you can trust.** Repairs and drive optimizing now report their own progress, and deep disk cleanup is tracked by the space it frees, so the countdown follows the real work. You always see time left, how far along the run is and how long it has taken. If something runs longer than usual, NEXORA says so instead of showing "a few seconds" forever.
- **Lighter on your PC.** Scans and cleanups run in Windows' background mode, so they only use spare disk and CPU time. Windows repairs and drive optimizing run at low priority.

<details>
<summary><b>Earlier releases</b></summary>

**2.8:** Speed tweaks with one-click Undo, smart background throttling with Windows Efficiency mode, "Your PC over time" charts, and an ultra-light tray that closes the interface completely.

**2.7:** A last safety check before every deletion, duplicates re-checked byte for byte with one copy always kept, Game Mode for any fullscreen game, and memory care on by default.

**2.6:** One-click updates that restart NEXORA, the system tray, start with Windows, memory care, notifications and silent deep disk cleanup.

**2.5:** Deep disk cleanup with Windows' own Disk Cleanup, Optimize drives, driver updates from Windows Update and Microsoft Store app updates.

**2.4:** Measured FPS with PresentMon, Restart as administrator, restore points and Weekly care.

See the [changelog](CHANGELOG.md) for everything.
</details>

<table>
  <tr>
    <td width="50%"><img src="website/media/screens/care.webp" alt="Smart Care results with cleanup, protection, performance, app updates and clutter" /><p align="center"><sub><b>Smart Care</b>: one scan, one button</sub></p></td>
    <td width="50%"><img src="website/media/screens/fps.webp" alt="Measured FPS comparing Game Mode off and on" /><p align="center"><sub><b>Measured FPS</b>: Game Mode off vs on</sub></p></td>
  </tr>
  <tr>
    <td width="50%"><img src="website/media/screens/battery.webp" alt="Battery page with charge, health, charge cycles and battery mode" /><p align="center"><sub><b>Battery</b>: health, cycles and battery mode</sub></p></td>
    <td width="50%"><img src="website/media/screens/trends.webp" alt="Your PC over time: free space, memory, boot time and startup apps" /><p align="center"><sub><b>Your PC over time</b>: proof it works</sub></p></td>
  </tr>
</table>

---

## Why NEXORA

Most PC cleaners ask you to trust one big button. NEXORA shows its work, and it's built to be the safest one on your PC.

- **One scan, one button.** Smart Care checks junk, Windows Security, memory, app updates and old installers together. Full scan adds Windows' own deep disk cleanup, drive optimizing, a virus scan and repairs. Nothing changes until you press Run, and you can stop at any time.
- **See every file before anything moves.** Scans are read-only. Every category says what it is and what happens after cleaning.
- **Undo almost everything.** Cleaned files stay restorable for 14 days, speed tweaks have an Undo button, Game Mode puts everything back when your game closes (even after a crash), and battery mode restores your old Energy Saver setting when you turn it off.
- **It can't break Windows.** A last check before every deletion refuses Windows' own folders, boot and paging files, program folders and profile folders, whatever feature asks. No registry cleaning, no services stopped, no driver of its own.
- **Light on any PC.** A native Rust core. In the tray the interface closes completely and the background helper checks a few numbers every 30 seconds. Heavy work only runs in Windows' background mode, while you're away, on mains power.
- **Proof, not promises.** Measured FPS shows what Game Mode really changes, and "Your PC over time" charts free space, memory, boot time and startup apps day by day.
- **Free and private.** No account, no ads, no upsell and no telemetry. MIT licensed.

## Features

| | |
|---|---|
| **Smart Care** | Smart scan (about 30 s) or Full scan, which adds a Defender virus scan, Windows' own deep disk cleanup, drive optimizing (TRIM/defrag), Windows health checks, the Recycle Bin, startup apps and Windows repair. Full scan asks for administrator rights when you press Scan. A live countdown follows each task's real progress and learns how long things take on your PC. |
| **Cleanup** | 44 built-in rules: Windows temp, update and setup leftovers, old AMD and NVIDIA driver installers, crash dumps, error reports and update logs, thumbnail cache, Microsoft Store app temp files, every Chrome, Edge, Brave, Vivaldi, Opera and Firefox profile, Discord, Slack, Teams, Zoom, VS Code, Java, Steam, Epic, Battle.net, GOG and Ubisoft caches, GPU shader caches (opt-in) and developer caches (opt-in). **Deep disk cleanup** runs Windows' own Disk Cleanup for system files. Plus 4,000+ optional community rules from [Winapp2](https://github.com/MoscaDotTo/Winapp2), never ticked for you. |
| **Automatic cleanup** | Every day to every month (weekly by default). Only low-risk rules, only while you're away, plugged in and not gaming, skipping any app that's open. Restorable copies, and a notification with what it freed. |
| **Protection** | Reads Microsoft Defender and any other antivirus from Windows Security and runs Defender's own quick or full scan. Never changes security settings. |
| **Performance** | Startup apps (switched the same way Task Manager does), **Windows tweaks** with Undo (speed, privacy, ads and suggestions, Explorer, gaming, disk; 30 in all) and a copyable setup, **smart background throttling** with Windows Efficiency mode, live processes and a power plan switcher. |
| **Battery** | Laptop battery charge, time left, health, charge cycles and tips. **Battery mode** turns on Windows Energy Saver when you unplug (or below 50, 30 or 20%) and keeps NEXORA quiet on battery. |
| **Game Mode** | Balanced, Performance and Maximum presets, started automatically for known games, anything in a game store's folder and any fullscreen 3D game. Streaming mode for OBS, Streamlabs and XSplit. **Measured FPS** records average FPS, 1% lows and hitches with Microsoft's PresentMon, Game Mode off vs on. A heads-up if you're gaming on battery. |
| **Applications** | Desktop app updates through `winget`, Microsoft Store app updates, driver updates from Windows Update only (restore point first), and **Deep Uninstall**: the app's own uninstaller, then leftovers matched by exact name, folders to the Recycle Bin and registry keys backed up first. |
| **My Clutter** | Old installers in Downloads, largest files and file types, and a SHA-256 duplicate finder that re-checks byte for byte before removing a copy and always keeps one. |
| **Health** | Measured checks with fixes: DNS, Recycle Bin, clipboard, idle memory, icon cache, Windows Update, DISM + SFC repair, stuck update downloads, drive optimizing, restore points, ARP, component cleanup and Winsock. |
| **History** | Totals, quarantine with restore, a log of every clean-up, and **Your PC over time** charts. |
| **In the background** | Tray icon, start with Windows, memory care, low disk warning, automatic cleanup, battery mode, Game Mode auto start and notifications. All optional, all light. |
| **Updates** | One click downloads from GitHub releases, checks the SHA-256, installs quietly and restarts NEXORA. |

## Game Mode in detail

| What changes | Balanced | Performance | Maximum |
|---|:-:|:-:|:-:|
| Fastest power plan already on the PC (only when plugged in) | ✓ | ✓ | ✓ |
| Game priority | Above normal | High | High |
| Background apps at Below normal priority | | ✓ | ✓ |
| Toast notifications paused | | ✓ | ✓ |
| Background apps in Windows Efficiency mode | | | ✓ |
| Unused memory released from idle apps | | | ✓ |

Never touched: Windows system processes, security software, anti-cheat (Vanguard, Easy Anti-Cheat, BattlEye, FACEIT and others), audio, voice chat, overlays and capture, mouse and RGB software, GPU tools and game launchers. NEXORA never stops services, never uses Realtime priority, never closes apps on its own and never reads or injects into games.

FPS gains depend on the PC. They're largest on machines with many background apps, limited RAM or a power-saving plan. Use **Measured FPS** to see your own numbers.

## Safety model

The full rules are in [SECURITY.md](SECURITY.md). In short:

1. The interface picks built-in rules, tasks, tweaks and Settings pages by id from fixed lists. It can't send folders, paths or commands of its own.
2. Cleaning only accepts files from the latest scan and re-checks each one right before removal (size, modified time, real folder after resolving links). A file that changed since the scan is kept.
3. A hard floor refuses Windows' own folders, boot and paging files, program folders and profile folders for every feature and every role.
4. Symlinks, junctions and OneDrive cloud-only files are never followed or downloaded. Browser logins, cookies, password vaults, mail archives, keys and virtual disks are blocked everywhere.
5. Two roles, Windows' own: a normal user cleans their own junk and changes their own settings; anything that changes Windows for everyone needs administrator rights, which only Windows can grant.
6. Unattended work (automatic cleanup, memory care, throttling) uses only low-risk actions and stops on battery, during games and while you're using the PC.

Every rule is covered by tests that run on Windows for every change, including integration tests for both roles, real junction and locked-file tests, and a full scan, clean and restore round trip.

## Download

Get the latest installer, MSI or portable zip from the [download page](https://nexorabeta.vercel.app/download) or [GitHub Releases](https://github.com/ossamamehmood/NEXORA/releases). Every release is built by GitHub Actions from this repository and ships with `SHA256SUMS.txt`.

Requirements: Windows 10 (1809+) or Windows 11, 64-bit. WebView2 is installed automatically if missing.

## Build from source

```powershell
npm ci
npm run fetch:tools           # PresentMon, hash-checked
npm run tauri dev                # run the desktop app
cd src-tauri; cargo test --workspace   # engine and safety tests
npm run tauri build              # MSI and setup.exe
```

See [docs/building.md](docs/building.md) for the full guide and [docs/architecture.md](docs/architecture.md) for how it fits together.

```text
src/                 React + TypeScript interface
src-tauri/src/       Tauri commands (thin layer)
src-tauri/core/      nexora-core: security, cleaner, gaming, platform, storage, system
website/             Static website and product film
tools/promo/         Launch film source: animation, score, narration and render script
scripts/             Fetches bundled tools (PresentMon) by pinned SHA-256
docs/                Architecture, build guide, competitive audit
```

## How NEXORA compares

We studied CCleaner, Wise Care 365, PrivaZer, Advanced SystemCare, Microsoft PC Manager, Razer Cortex and open-source projects such as BleachBit, Czkawka, WinUtil and Bulk Crap Uninstaller. The findings, including what we deliberately don't do, are in [docs/competitive-audit-2026.md](docs/competitive-audit-2026.md). NEXORA's code is its own; no GPL code is included.

## Contributing

Issues and pull requests are welcome. Please run `npm run typecheck`, `npm test` and `cargo clippy --workspace --all-targets -- -D warnings` before opening a PR, and add a test for any change to cleaning or Game Mode rules. Security reports go through the [private advisory form](https://github.com/ossamamehmood/NEXORA/security/advisories/new).

## Credits

Optional community cleaning rules come from [Winapp2](https://github.com/MoscaDotTo/Winapp2) (CC BY-SA 4.0). The Winapp2 handling was informed by [FluentCleaner](https://github.com/builtbybel/fluentcleaner) (MIT). Measured FPS uses Microsoft's [PresentMon](https://github.com/GameTechDev/PresentMon) (MIT). The launch film's narration is voiced with the open [Kokoro](https://github.com/hexgrad/kokoro) model (Apache-2.0). See [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

## License

[MIT](LICENSE) © 2026 [Ossama Mehmood](https://ossamamehmood.com) and contributors.
