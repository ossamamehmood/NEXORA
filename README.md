<p align="center">
  <img src="website/icon.svg" width="84" height="84" alt="NEXORA logo" />
</p>

<h1 align="center">NEXORA</h1>

<p align="center"><b>A cleaner PC. Nothing broken.</b><br/>
A free, open-source PC cleaner, health check and reversible Game Mode for Windows 10 and 11.</p>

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
  <img alt="version 2.7.0" src="https://img.shields.io/badge/version-2.7.0-B04CFF?style=flat-square" />
  <img alt="Windows 10 and 11" src="https://img.shields.io/badge/Windows-10%20%7C%2011-0F766E?style=flat-square" />
  <img alt="MIT license" src="https://img.shields.io/badge/license-MIT-1F2937?style=flat-square" />
  <img alt="Rust and Tauri 2" src="https://img.shields.io/badge/Rust%20%2B%20Tauri%202-1F2937?style=flat-square" />
  <a href="https://github.com/ossamamehmood/NEXORA/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/ossamamehmood/NEXORA/actions/workflows/ci.yml/badge.svg" /></a>
</p>

<p align="center">
  <a href="https://nexorabeta.vercel.app/#film"><img src="assets/nexora-film-preview.webp" alt="NEXORA launch film: Smart Care, measured FPS, Deep Uninstall and weekly care. Click to watch the full film with sound." width="100%" /></a>
  <br/><sub><b>▶ <a href="https://nexorabeta.vercel.app/#film">Watch the full one-minute film with sound</a></b> · <a href="website/media/nexora-promo.mp4">Download the MP4</a></sub>
</p>

## What's new in 2.8

- **Speed tweaks with undo:** turn off animations and transparency, background Store apps and Game DVR, turn on Storage Sense, free space by turning off hibernation. Each one is a standard Windows setting with its own Undo.
- **Smart background throttling:** when your PC is maxed out, heavy background apps are slowed for a moment using Windows' own Efficiency mode, so the app in front of you stays smooth. Nothing is closed.
- **Your PC over time:** daily charts of free space, memory, boot time and startup apps, so you can see the difference.
- **Ultra-light tray:** closing the window closes the interface completely, leaving only a tiny background helper.

### 2.7

- **Safety audit:** a last check before every deletion keeps Windows' own folders, boot and paging files and profile folders off limits, whatever feature asks. Nothing is ever deleted for good without Windows asking.
- **Duplicates:** checked again byte for byte right before removal, and one copy of every file always stays.
- **Game Mode for any game,** including fullscreen games NEXORA has never seen, and it clears cached memory for the game.
- **Memory care on by default** (every 30 minutes), clearing idle and cached memory only when RAM gets busy.

### 2.6


- **Updates like any modern app:** one click downloads, verifies, installs quietly and restarts NEXORA.
- **Lives in the tray:** Game Mode starts by itself when you launch a game, optional memory care frees idle RAM on your schedule, and notifications tell you when scans finish.
- **Smarter Smart Care:** keeps running while you browse other pages, pauses other buttons so nothing clashes, learns real durations for better estimates and ends with a full report.
- **Silent deep disk cleanup** and Store app updates without opening other apps.

### 2.5

- **Deep disk cleanup.** Windows' own Disk Cleanup, system files included: update leftovers, Delivery Optimization files, crash dumps and more, often several GB. Full scan runs it for you.
- **Optimize drives** (TRIM or defrag) as part of Full scan.
- **Driver updates** from Windows Update only, with a restore point first, and **Microsoft Store app updates** next to your desktop app updates.

### 2.4

- **Measured FPS.** Record your game with Game Mode off, then on, and see the real difference in average FPS, 1% lows and hitches, measured with Microsoft's open-source PresentMon.
- **Restart as administrator.** One click for the tools that need it: Windows repairs, drive optimizing, restore points, system-wide startup apps and the FPS meter. Windows asks first.
- **Restore points** from Health, and **Weekly care**, an optional scan once a week at the time you pick.

See the [changelog](CHANGELOG.md) for everything.

<table>
  <tr>
    <td width="50%"><img src="website/media/screens/care.webp" alt="Smart Care results with cleanup, protection, performance, app updates and clutter" /><p align="center"><sub><b>Smart Care</b>: one scan, one button</sub></p></td>
    <td width="50%"><img src="website/media/screens/fps.webp" alt="Measured FPS comparing Game Mode off and on" /><p align="center"><sub><b>Measured FPS</b>: Game Mode off vs on</sub></p></td>
  </tr>
  <tr>
    <td width="50%"><img src="website/media/screens/deep-uninstall.webp" alt="Deep Uninstall listing leftover folders and registry keys to remove" /><p align="center"><sub><b>Deep Uninstall</b>: leftovers included</sub></p></td>
    <td width="50%"><img src="website/media/screens/cleaner.webp" alt="Cleanup showing every category and file before anything moves" /><p align="center"><sub><b>Cleanup</b>: see every file first</sub></p></td>
  </tr>
</table>

---

## Why NEXORA

Most PC cleaners ask you to trust one big button. NEXORA shows its work.

- **One scan, one button.** Smart Care checks junk, Windows Security, memory, app updates and old installers together. Nothing changes until you press Run, and you can stop at any time.
- **See every file before anything moves.** Scans are read-only. You review each category, its files and what happens after cleaning.
- **Undo anything for 14 days.** Cleaned files go to a quarantine you can restore from, and a restore never overwrites a newer file.
- **Game Mode that cleans up after itself.** Every tweak is journaled before it happens and undone when your game closes, when NEXORA closes, or on the next start after a crash.
- **Light on older PCs.** A native Rust core, a Lite interface for PCs with 8 GB of RAM or less, and nothing running in the background.
- **Proof, not promises.** The built-in FPS meter shows what Game Mode actually changes on your PC.
- **No account, no telemetry, no registry cleaning.**

## Features

| | |
|---|---|
| **Smart Care** | Smart scan (about 30 s) or Full scan, which adds a Defender virus scan, deep disk cleanup, drive optimizing (TRIM/defrag), Windows health checks, the Recycle Bin, startup apps and optional Windows repair. Tick what to run, see how long it will take, watch live progress, stop whenever you like. |
| **Cleanup** | **Deep disk cleanup** runs Windows' own Disk Cleanup for system files (Windows Update cleanup, Delivery Optimization, crash dumps, upgrade leftovers; Windows.old only if you tick it). Plus 27 built-in rules: Windows temp and update leftovers, thumbnail cache, crash dumps and error reports, every Chrome, Edge, Brave, Vivaldi and Firefox profile cache, Discord, Slack, Teams, VS Code, Steam and Epic web caches, GPU shader caches (opt-in) and developer caches (opt-in). Plus 4,000+ optional community rules from [Winapp2](https://github.com/MoscaDotTo/Winapp2), never ticked for you. |
| **Protection** | Reads Microsoft Defender and any other antivirus from Windows Security, and runs Defender's own quick or full virus scan, with a time estimate from your last scan. Never changes security settings. |
| **Performance** | Startup apps switched on or off the same way Task Manager does it, a power plan switcher, and live processes (protected Windows processes can't be ended). |
| **Game Mode** | Balanced, Performance and Maximum presets. Pauses Game Bar background recording, makes sure Windows Game Mode is on, and NEXORA itself drops to low priority while you play. Picks up your game even if you start it later. Streaming mode raises OBS, Streamlabs and XSplit and keeps the game at Above normal so the encoder never starves. Auto start for 36 known games and anything in Steam, Epic, Xbox, GOG, Riot, EA, Ubisoft, Rockstar or Battle.net folders. **Measured FPS** records your real average FPS, 1% lows and hitches with Microsoft's PresentMon, with Game Mode off and on, so you see the actual difference on your PC. |
| **Applications** | Desktop app updates through Microsoft's `winget`, Microsoft Store app updates, driver updates from Windows Update only (picked by you, restore point first), and **Deep Uninstall**: the app's own uninstaller, then the folders and registry keys it left behind, matched by exact name, with folders sent to the Recycle Bin and registry keys backed up to a `.reg` file first. |
| **My Clutter** | Old installers in Downloads, largest files and file types in any folder, and a SHA-256 duplicate finder. Everything you tick goes to the Recycle Bin, and one copy of every file is always kept. |
| **Health** | Measured checks with recommendations, plus fixes with a time estimate on each: flush DNS, empty Recycle Bin, clear clipboard, free idle memory, refresh icon cache, check for Windows updates, repair Windows system files (DISM + SFC), fix stuck Windows Update downloads, optimize drives (TRIM/defrag), create a restore point, ARP, component cleanup and Winsock (labelled when they need admin or a restart). Tools that need administrator rights offer a one-click **Restart as administrator**. |
| **History** | Totals, quarantine with restore and delete, and a log of every clean-up. |
| **Weekly care** | Optional and off by default. Windows Task Scheduler opens NEXORA once a week and starts a Smart scan; nothing is cleaned until you review it. No NEXORA process runs in between. |
| **Updates** | Checks NEXORA's GitHub releases when it opens and shows an Update button in the title bar. The installer is downloaded from GitHub releases only and checked against the published SHA-256 before it runs. |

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

1. The interface picks built-in rules by id. It can't send folders or paths to clean.
2. Cleaning only accepts files from the latest scan, and re-checks each one right before removal (size, modified time, real folder after resolving links).
3. System, program and personal locations are worked out from Windows itself, on any drive.
4. Symlinks, junctions and OneDrive cloud-only files are never followed or downloaded.
5. Browser logins, cookies, password vaults, mail archives, keys and virtual disks are blocked everywhere.
6. Community rules are off by default, never pre-selected, can't target personal folders or whole drives, and ignore registry entries.

These rules are covered by Rust tests that run on Windows for every change, including real junction, locked-file and `%SystemRoot%` tests.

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

We studied CCleaner, Microsoft PC Manager, Razer Cortex and open-source projects such as BleachBit, Czkawka, WinUtil and Bulk Crap Uninstaller. The findings, including what we deliberately don't do, are in [docs/competitive-audit-2026.md](docs/competitive-audit-2026.md). NEXORA's code is its own; no GPL code is included.

## Contributing

Issues and pull requests are welcome. Please run `npm run typecheck`, `npm test` and `cargo clippy --workspace --all-targets -- -D warnings` before opening a PR, and add a test for any change to cleaning or Game Mode rules. Security reports go through the [private advisory form](https://github.com/ossamamehmood/NEXORA/security/advisories/new).

## Credits

Optional community cleaning rules come from [Winapp2](https://github.com/MoscaDotTo/Winapp2) (CC BY-SA 4.0). The Winapp2 handling was informed by [FluentCleaner](https://github.com/builtbybel/fluentcleaner) (MIT). Measured FPS uses Microsoft's [PresentMon](https://github.com/GameTechDev/PresentMon) (MIT). The launch film's narration is voiced with the open [Kokoro](https://github.com/hexgrad/kokoro) model (Apache-2.0). See [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

## License

[MIT](LICENSE) © 2026 [Ossama Mehmood](https://ossamamehmood.com) and contributors.
