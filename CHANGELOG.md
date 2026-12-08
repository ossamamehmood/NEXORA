# Changelog

All notable changes to the NEXORA system suite are documented in this file.

## [2.0.0] - 2026-12-08

A ground-up rebuild focused on safety, gaming performance and low-end PCs.

### Added
- **Game Mode v2.** Balanced, Performance and Maximum presets: existing high-performance power plan (on AC only), game priority, background apps at Below normal, Windows Efficiency mode, paused toasts and idle-app memory release. Every change is journaled first and undone on game exit, app exit or after a crash. Auto start when a known game launches.
- **Game detection** for 36 games by name plus anything launched from Steam, Epic, Xbox, GOG, Riot, EA, Ubisoft, Rockstar and Battle.net library folders.
- **App updates** through winget, one app or all at once.
- **Official uninstaller** launch for installed apps.
- **Duplicates to Recycle Bin**: undoable, only files from the last scan, and one copy of every file is always kept.
- **Maintenance**: empty Recycle Bin, clear clipboard, free idle memory; honest health checks (every drive, pending restart, startup load, Recycle Bin, battery).
- **Startup apps** from all-users Run keys, 32-bit Run keys and the Startup folder.
- **Lite interface** for low-end PCs, reduce motion, light and system themes, command palette (Ctrl+K).
- New cleaning rules: every browser profile for Chrome, Edge, Brave, Vivaldi and Chromium, every Firefox profile, Slack, Teams classic, VS Code, NuGet, Yarn, GPU shader caches (opt-in), legacy INetCache, system error reports, DISM logs.
- New website with a code-rendered product film, Security, Privacy and Terms pages.

### Changed
- Engine split into the `nexora-core` crate, tested on Windows in CI with clippy `-D warnings`.
- Cleaning now only accepts files from the current scan and re-verifies each file right before removal.
- Protected paths are derived from Windows itself and work on any system drive.
- User temp files younger than 24 hours are kept; Windows Update downloads younger than 10 days are kept.
- Settings and quarantine records are written atomically with a backup copy.
- Single instance; strict Content Security Policy; fonts bundled locally.

### Fixed
- A failed quarantine restore no longer loses the record, and restores never overwrite newer files.
- Game Mode crash recovery could change the priority of an unrelated process that reused a PID.
- Duplicate finder no longer follows symlinked files or downloads OneDrive cloud-only files.
- Firefox cache scanning covered only the first profile.
- Ending a process now checks the process name, so a reused PID is never affected.

### Removed
- "Reset Windows Update cache" task (deleting the folder during an update could corrupt it).
- Placeholder diagnostics that always reported "Optimal" without measuring.
- Beta feedback screen (feedback now goes to GitHub issues).

## [1.0.0] - 2026-11-24

### Added
- **Core Hybrid Engine:** Complete integration between Tauri 2, Rust native backend, and React 19/TypeScript.
- **Security Validation:** Multi-level path validator blocking system files, boot records, user personal files, and path traversal exploits.
- **Smart Cleaner:** Pre-validated scanners for temporary files, Windows temp, thumbnail caches, and Chromium/Edge caches.
- **Quarantine Vault:** Operation journaling and 14-day quarantine rollback mechanism.
- **Startup Manager:** Non-destructive startup entry toggling via Windows `StartupApproved\Run` binary flags.
- **System Diagnostics & Telemetry:** Real-time CPU, RAM, and drive storage gauges without artificial memory paging gimmicks.
- **Duplicate Finder:** Cryptographic SHA-256 duplicate file detection.
- **Disk Analyzer:** Folder hierarchy breakdown and top largest file identification.
- **Brand System:** Modern dark and light themes using Inter typography and Electric Mint / Indigo gradients.
- **Official Website:** Multi-page responsive product documentation and download portal.
