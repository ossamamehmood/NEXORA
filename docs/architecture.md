# NEXORA architecture

```text
┌──────────────────────────── NEXORA.exe (Tauri 2) ────────────────────────────┐
│  WebView2 UI (React 18 + TypeScript, strict CSP, self-hosted fonts)          │
│      src/features/*  ── typed calls (src/services/api.ts) ──┐                │
│                                                             ▼                │
│  src-tauri/src/commands   thin layer: validate input, run slow work off the  │
│                           UI thread, record history                          │
│                                                             │                │
│  src-tauri/core  (nexora-core crate, no UI dependency)      ▼                │
│    security/   path rules, file flags (links, cloud placeholders)            │
│    cleaner/    built-in rules, scan sessions, verified clean, quarantine     │
│    gaming/     presets, recovery journal, watcher, game detection            │
│    platform/   audited Win32 wrappers: priority, EcoQoS, working set,        │
│                power plans, toasts, Recycle Bin, clipboard, shell open       │
│    storage/    atomic JSON store, disk analyzer, duplicate finder            │
│    system/     startup, installed apps, winget updates, diagnostics,         │
│                maintenance tasks                                             │
│    monitoring/ CPU, memory, processes, process identity                      │
└──────────────────────────────────────────────────────────────────────────────┘
```

## Why a separate core crate

Everything that can change the system lives in `nexora-core`. It has no Tauri
dependency, so every safety rule is unit-tested on Linux during development and
on real Windows runners in CI (`cargo test --workspace`). Windows-only behaviour
(junctions, locked files, real `%SystemRoot%`) has `#[cfg(windows)]` tests.

## Cleaning flow

1. `scan_cleaner(rule_ids)` runs the built-in rules read-only and stores a
   `ScanSession`: every candidate path with its size, modified time and rule root.
2. The UI shows categories, the largest files and the after-effect of each rule.
3. `execute_cleaner(scan_id, rule_ids, file_paths, use_quarantine)` only accepts
   paths from that session. Each file is re-checked (`verify_before_removal`):
   regular file, not a link or cloud placeholder, same size and mtime, validator
   still passes, and its canonical parent is still inside the canonical rule root.
4. Files move to `%LOCALAPPDATA%\NEXORA\Quarantine\<batch>` with a `manifest.json`;
   records are saved atomically. Restore never overwrites an existing file.

## Game Mode flow

1. Detect the game (profiles, then launcher library folders).
2. For each change: write the intent to `gaming_recovery.json` (atomic), then apply.
3. On disable, game exit (watcher thread, 4 s), app exit (`RunEvent::Exit`) or the
   next start after a crash, undo in reverse. Processes are restored only when PID,
   name and start time match.

## Data on disk

| Path | Contents |
|---|---|
| `%LOCALAPPDATA%\NEXORA\data\nexora_store.json` (+ `.bak`) | settings, history, quarantine records, exclusions |
| `%LOCALAPPDATA%\NEXORA\Quarantine\` | quarantined files and per-batch manifests |
| `%LOCALAPPDATA%\NEXORA\gaming_recovery.json` | exists only while Game Mode is on |
| `%LOCALAPPDATA%\NEXORA\game_profiles.json` | your custom game profiles |
