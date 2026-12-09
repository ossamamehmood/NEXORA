# NEXORA Competitive and Open-Source Audit (December 2026)

This audit drove the NEXORA 2.0 feature set. For each product we note what users like, where it falls short, and what NEXORA does about it. For open-source projects we also note the license, because the license decides what NEXORA may reuse.

## 1. Commercial and freeware competitors

| Product | What people use it for | Where it falls short | NEXORA 2.0 answer |
|---|---|---|---|
| **CCleaner 7** (Gen Digital) | Custom Clean, Performance Optimizer ("sleep" apps), Driver and Software Updater, clipboard and Recycle Bin cleaning | Best features are paid. Upsell banners. Past supply-chain incident (2017). Registry cleaner still shipped | Every feature free. Reversible **App Efficiency** instead of disabling services. **App Updates** through Microsoft's own `winget`. Clipboard and Recycle Bin cleaning. No registry cleaner, on purpose |
| **Microsoft PC Manager** | PC Boost (temp files + memory), health check, deep cleanup, startup, process list | Memory "boost" calls `EmptyWorkingSet` on everything, which causes paging stutter. Nudges toward Edge and Bing. Little visibility into what gets deleted | Every file shown before removal. RAM trim only touches **idle background** apps and is never the default. No browser or search nudges |
| **Razer Cortex** | Auto game boost on launch, auto restore after, FPS overlay, launcher | Needs a Razer account for parts of it. Heavy (launcher, deals, rewards). Stops services, which can break things | Auto boost and auto restore with **no account, no services stopped**. Only priority, Efficiency mode, power plan and notification changes, all journaled and undone automatically |
| **IObit Advanced SystemCare / Wise Care 365 / Glary Utilities** | One-click "fix everything", registry cleaning, game boosters | Scareware-style scores, bundled offers, aggressive registry and service tweaks that are hard to undo | Honest numbers only. No invented health score. Every system change is reversible or clearly labelled as one-way |
| **Process Lasso** (Bitsum) | ProBalance priority tuning, CPU affinity, power profile switching | Paid Pro tier, expert-level UI | Same core idea (background apps lowered while a game runs) behind one preset switch |

## 2. Open-source projects we studied

| Project | License | What we learned | Reuse decision |
|---|---|---|---|
| **BleachBit** + CleanerML | GPL-3.0+ (cleaner definitions too) | Data-driven cleaner catalogue, per-app cache locations, SQLite vacuuming | **Ideas only.** Copying code or CleanerML files would force NEXORA to GPL. Our rules are written from scratch from public app documentation |
| **Czkawka** (`czkawka_core`) | MIT (core); Krokiet GUI GPL-3.0 | Size grouping, then partial hash, then full hash for duplicates; empty-folder and big-file scanners | Algorithm already mirrored in NEXORA's duplicate finder (our own code). MIT would allow reuse with attribution |
| **WinUtil** (Chris Titus Tech) | MIT | `winget` as the software source of truth; tweaks written as small, named, undoable units | Adopted the `winget` approach for **App Updates**. No code copied |
| **Bulk Crap Uninstaller** | Apache-2.0 | Thorough app detection, running each app's own uninstaller, leftover scanning | NEXORA runs the app's **official uninstaller** only. Leftover deletion is out of scope because it is the riskiest part |
| **hellzerg Optimizer** | GPL-3.0 | Large catalogue of privacy and service tweaks | Ideas only. Many of its tweaks disable Defender or services, which conflicts with NEXORA's safety rules |
| **FluentCleaner** (builtbybel) | MIT | WinUI 3 cleaner built on Winapp2: a shared core that parses Winapp2.ini, expands path variables and wires in Windows Disk Cleanup handlers | Followed the same idea in Rust: NEXORA parses the bundled Winapp2.ini at runtime. Written from scratch, credited in THIRD-PARTY-NOTICES |
| **Winapp2** (MoscaDotTo) | CC BY-SA 4.0 | Community database of 4,000+ app cleaning entries | **Bundled unmodified** as optional community rules, off by default, with extra safety filters on top. License file ships next to it |
| **privacy.sexy** | AGPL-3.0 | Every tweak paired with a revert script | Adopted the principle: no change without a recorded way back. No code copied |

## 3. Gaps no competitor fills well (NEXORA 2.0 targets)

1. **Proof before deletion.** Deletion is only possible for files returned by the current scan. Size and modified time are checked again right before removal.
2. **Crash-proof undo.** Game Mode writes a recovery journal before changing anything. If NEXORA or Windows crashes, the next launch restores the original state, and only for the same process (PID, name and start time must all match).
3. **Low-end first.** A Lite interface (no blur, no animation), and a Maximum game preset suggested automatically on PCs with 8 GB of RAM or less, or 4 CPU threads or fewer.
4. **No accounts, no telemetry, no background service.** Nothing runs when the window is closed.
5. **Plain language.** Each finding says what it is, what removing it does, and whether it can be undone.

## 3b. Second pass for NEXORA 2.9 (December 2026)

Re-checked against CCleaner 7 (Health Check, Performance Optimizer, Driver Updater, Cloud Drive Cleaner), BleachBit 5 (new cleaners, cookie manager in beta), Wise Care 365 (System Slimming, privacy eraser, registry cleaner and defrag) and PrivaZer (deep traces in the MFT, USN journal and free space).

| Gap we found | What 2.9 does |
|---|---|
| Paid cleaners clean on a schedule automatically | **Automatic cleanup**, free: low-risk rules only, while you're away, on mains power, skipping open apps |
| Wise Care's "System Slimming" and others clear old driver and installer leftovers | Rules for old AMD and NVIDIA driver installers, crash dumps, Store app temp files; Windows' own Disk Cleanup already handles Windows.old and update leftovers |
| Laptop users get nothing from most cleaners | **Battery mode** with Windows Energy Saver, battery health and cycles, game-on-battery warning, quiet background work on battery |
| Long jobs show a spinner or a fake bar | Live progress from DISM, SFC and Optimize drives, Disk Cleanup tracked by freed space, honest "taking longer than usual" |
| Cleaners compete with your work for the disk | All heavy work in Windows' background mode |

Still deliberately left out: registry cleaning and registry "defrag", free-space and MFT wiping (heavy SSD writes for privacy gains most users don't need), and third-party driver downloads.

## 4. Things NEXORA deliberately does not do

- Registry "cleaning". The gains are unmeasurable and the risk is real.
- Disabling Windows Defender, Windows Update, or system services.
- Realtime process priority. It can freeze input and audio.
- Driver downloads from third-party sources.
- Touching anti-cheat, audio, or GPU driver processes during Game Mode.

## Sources

- CCleaner version history: https://www.ccleaner.com/ccleaner/version-history
- CCleaner features: https://www.ccleaner.com/ccleaner
- Microsoft PC Manager overview (PCWorld): https://www.pcworld.com/article/3288680/dont-sleep-on-microsofts-free-pc-cleanup-tool.html
- Razer Cortex Booster: https://www.razer.com/cortex/booster
- BleachBit CleanerML license: https://github.com/bleachbit/cleanerml
- Czkawka: https://github.com/qarmin/czkawka
- WinUtil license: https://sourceforge.net/mirror/winutil/profile/
- Bulk Crap Uninstaller: https://www.techradar.com/pro/bulk-crap-uninstaller-review
- hellzerg Optimizer: https://alternativeto.net/software/optimizer/about
- privacy.sexy: https://dev.co/security/open-source/privacy-sexy
