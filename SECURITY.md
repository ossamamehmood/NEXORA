# Security policy

## Reporting a vulnerability

Please report vulnerabilities privately through GitHub's
[security advisory form](https://github.com/ossamamehmood/NEXORA/security/advisories/new),
not in a public issue. You'll get a reply within 7 days. Include the version,
Windows build and steps to reproduce.

## Supported versions

| Version | Supported |
|---|---|
| 2.x | Yes |
| 1.x | No. Please update. |

## Safety model

NEXORA is a system tool, so its first job is to never damage the system or your
files. The rules below are enforced in `src-tauri/core` and covered by tests that
run on Windows for every change.

### Cleaning

- The UI selects built-in rules by id. It can't supply folders or paths to clean.
- Cleaning only accepts files from the latest scan (valid for 30 minutes).
- Right before removal each file is re-verified: regular file, not a link,
  junction or cloud placeholder, unchanged size and modified time, still passing
  the validator, and its resolved parent still inside the rule's resolved root.
- Protected locations are derived from Windows (`%SystemRoot%`, `%ProgramFiles%`,
  `%ProgramData%`, known folders including redirected ones) on any drive.
- Personal folders, browser credentials and profiles, password vaults, mail
  archives, keys, VPN profiles, virtual disks, `.ssh` and `.git` are blocked.
- UNC paths, device paths, alternate data streams and `..` are refused.
- Files are quarantined by default; restore never overwrites an existing file.
- Cleaning can be stopped at any time. Files not yet processed are left untouched.

### Community rules (Winapp2)

- Off by default. When on, every community rule starts unticked and shows its
  source and any warning from the Winapp2 database.
- Only file entries are used. Registry entries are ignored.
- Paths are expanded from a fixed list of variables. Unknown variables,
  `%Documents%`, `%Pictures%` and similar, personal-folder segments outside
  AppData, and broad roots (a drive, the profile, AppData, Program Files,
  Windows) are dropped before a rule is built.
- Every file a community rule finds still passes the same validator,
  scan-session allowlist and pre-removal checks as built-in rules.

### Protection and clutter

- Protection only reads Windows Security status and starts `MpCmdRun.exe -Scan -ScanType 1`.
  It never turns protection off or edits security settings.
- Old installers are only listed from your Downloads folder and only move to the
  Recycle Bin after you tick them. Each file is re-checked (same file, same size)
  before it moves.

### Game Mode

- Each change is journaled before it is applied and undone on exit, game close,
  app close or the next start after a crash.
- Processes are only restored when PID, name and start time all match.
- Realtime priority is never used; services are never stopped; nothing is closed
  automatically. Anti-cheat, security, audio, voice, overlay, input, GPU and
  launcher processes are excluded.
- The only registry values Game Mode may change are two per-user Game Bar
  settings (`HKCU\Software\Microsoft\GameBar\AutoGameModeEnabled` and
  `HKCU\...\GameDVR\HistoricalCaptureEnabled`), each backed up first. Restore
  refuses any other key, even if the journal file was edited.
- NEXORA lowers its own priority while you play, and its window stops animating
  and refreshing when it's in the background.

### Windows repair tasks

- System file repair runs Microsoft's DISM RestoreHealth and `sfc /scannow`.
- "Fix stuck Windows Update downloads" only empties
  `%SystemRoot%\SoftwareDistribution\Download`, after stopping Windows Update,
  and starts it again afterwards. It refuses to run while an update is installing
  or a restart is pending, and never touches DataStore or catroot2.
- "Create a restore point" calls Windows' own `Checkpoint-Computer`. NEXORA
  never deletes restore points or changes System Protection settings.
- All of these need administrator rights. Without them, NEXORA stops before
  running anything and offers to restart with those rights.

### Application

- No telemetry, accounts or analytics. No administrator rights required.
- "Restart as administrator" asks Windows (UAC) to start a new copy with
  administrator rights, then closes the current copy, which first puts back
  anything Game Mode changed. Only a fixed list of page names and a process ID
  are passed on the command line, and NEXORA never elevates on its own.
- The only request NEXORA makes on its own is one call to GitHub's public
  releases API when it opens, to see if a newer version exists. It can be
  turned off in Settings.

### Updates

- Downloads are accepted only from
  `https://github.com/ossamamehmood/NEXORA/releases/download/`.
- The installer must match the SHA-256 in the same release's `SHA256SUMS.txt`;
  a mismatch deletes the file and nothing runs. Releases without checksums, and
  drafts or pre-releases, are never offered.
- The installer runs with its normal window. NEXORA closes first, which puts
  back anything Game Mode changed.

### Deep Uninstall

- Runs the app's own registered uninstaller (plain local `.exe` or an MSI
  product code only), then waits until Windows no longer lists the app.
- Leftovers must carry the app's exact name (ignoring case, punctuation and
  version numbers) in a known app location (Program Files, ProgramData,
  AppData) or the publisher's folder there. A recorded install folder with a
  different name is listed but not pre-selected.
- Generic names, publisher folders, links and junctions, and anything another
  installed app still uses are never offered.
- Folders go to the Recycle Bin. Registry keys under `Software` (one or two
  levels deep only) are exported to a `.reg` backup before deletion; if the
  backup fails, the key is kept.
- Strict Content Security Policy; no remote code, fonts or images.
- Windows tools run by full path with fixed arguments, never through a shell.
- Single instance only.

### Measured FPS

- Uses the unmodified PresentMon 2.6.0 console program (MIT) from
  GameTechDev/PresentMon, shipped as `tools\PresentMon.exe`. The build fetches it
  by a pinned URL and SHA-256, and NEXORA re-checks that hash before every run;
  any other file is refused.
- PresentMon reads Windows' own ETW frame events for one process ID. It does
  not inject into, read the memory of, or modify the game. It runs only while
  you measure, for at most 120 seconds, and only with administrator rights,
  as Windows requires.
- Results are saved locally in `%LOCALAPPDATA%\NEXORA\fps.json`.

### Weekly care

- Off by default. When turned on, NEXORA creates one Task Scheduler task,
  `NEXORA\Weekly care`, for the current user with limited rights. It runs
  `NEXORA.exe --care`, which opens Smart Care and starts a read-only scan.
  Nothing is cleaned without a click.
- Turning it off, or uninstalling NEXORA, deletes the task.

### Deep disk cleanup

- Uses Windows' own Disk Cleanup engine (`cleanmgr /sagerun`). NEXORA only sets
  the `StateFlags0921` value on cleanup handlers from a fixed list, runs Disk
  Cleanup, then deletes that value from every handler again, even if the run
  fails. Windows does all deleting.
- Windows.old (Previous Installations), reset files (ESD) and old driver
  packages are never ticked by default and carry a warning.

### Background, tray and updates

- Closing the window can keep NEXORA in the tray. Nothing new runs: the existing
  game watcher (every 4 s) and, if you turn it on, memory care. Memory care only
  asks idle apps of your own account to release unused memory (the same as
  "Free idle memory"), only when RAM is at least 70% used and no game runs.
- "Start with Windows" writes one value, `NEXORA`, under
  `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`. Uninstalling removes it.
- Deep disk cleanup runs `cleanmgr /sagerun` as a one-off SYSTEM task named
  `NEXORA\Disk cleanup` (no window on your desktop) and deletes the task when
  it finishes.
- Updates install with the release's own setup in silent update mode
  (`/S /UPDATE /R`) only after the SHA-256 check passes, into the folder the
  previous setup recorded, then restart NEXORA.

### Drivers and Store apps

- Driver updates come only from Windows Update's own API, for update IDs that
  must be GUIDs. Nothing installs unless picked, and a restore point is made
  first. NEXORA never downloads drivers from other websites and doesn't remove
  or roll back drivers.
- "Update Store apps" calls the Microsoft Store's documented update scan
  (`MDM_EnterpriseModernAppManagement_AppManagement01.UpdateScanMethod`) in the
  background. It needs administrator rights and never opens the Store.

## Safety audit (2.7.0)

Every path that deletes, moves or changes something was reviewed:

| Feature | Where it acts | How it's kept safe |
|---|---|---|
| Cleanup | Known cache, temp and log folders | Path allowlist per rule, re-checked right before removal (size, date, links, real parent folder), the last-line floor below, quarantine for 14 days by default |
| Duplicates, My Clutter | Folders you pick | Recycle Bin only, files must be from the last scan, SHA-256 re-check, one copy always kept, floor below |
| Deep Uninstall | Folders and registry keys named after the removed app | Only after its own uninstaller ran, exact-name matches, Recycle Bin, `.reg` backup first, never shared folders or Windows |
| Deep disk cleanup | Windows' own Disk Cleanup handlers | Windows does the deleting; fixed handler list; marks and task removed afterwards |
| Game Mode | Process priorities, power plan, a few per-user settings | Journal written first, undone when the game closes, on exit, or after a crash; Windows and security processes are never touched |
| Memory care | Memory of idle apps of your own account, Windows' standby cache | Nothing is closed; Windows pages data back in on demand |
| Repairs, drivers | DISM, SFC, defrag, Windows Update | Windows' own tools only, restore point before drivers |

**The last-line floor** (`security::hard_floor`) is checked right before any file
or folder is deleted or sent to the Recycle Bin, by every feature. It refuses
drive roots; `Windows\System32`, `SysWOW64`, `WinSxS`, `Boot`, `System`,
`servicing`, `assembly`, `Microsoft.NET`, `Fonts`, `INF`, `SystemApps`,
`SystemResources` and other core Windows folders; `bootmgr`, `pagefile.sys`,
`hiberfil.sys` and `swapfile.sys`; `System Volume Information`, `$Recycle.Bin`,
`EFI`, `Recovery` and Windows upgrade folders; the top of `Windows`,
`Program Files`, `ProgramData` and `Users`; and any user's profile or AppData
folder itself. Paths with wildcards, network shares and device paths are refused.

Recycle Bin moves use `FOF_WANTNUKEWARNING`, so Windows asks before anything
too large for the Recycle Bin would be deleted permanently.

NEXORA has no kernel driver, installs no service and never edits boot
configuration, drivers' files, Windows Update settings, Defender settings or
system-wide registry policies, so it has no way to cause a blue screen.

## Speed tweaks, throttling and trends (2.8.0)

- **Speed tweaks** only write documented per-user values under `HKEY_CURRENT_USER`: `Software\Microsoft\Windows\CurrentVersion\Explorer\VisualEffects\VisualFXSetting`, `Control Panel\Desktop\WindowMetrics\MinAnimate`, `Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\TaskbarAnimations`, `...\Themes\Personalize\EnableTransparency`, `...\BackgroundAccessApplications\GlobalUserDisabled`, `System\GameConfigStore\GameDVR_Enabled`, `...\GameDVR\AppCaptureEnabled` and `...\StorageSense\Parameters\StoragePolicy\01`. No policies and nothing under `HKEY_LOCAL_MACHINE` (a test enforces this). The previous value is saved to `tweaks.json` before writing, and Undo restores it exactly (or deletes the value if it didn't exist). Hibernation uses Windows' own `powercfg /hibernate off|on` and needs administrator rights.
- **Smart throttling** never terminates or suspends anything. It only lowers priority to Below normal and turns on Windows' Efficiency mode (EcoQoS), for at most four processes owned by the signed-in user, and never for the foreground app or its child processes, protected or system processes, anything under `C:\Windows`, or capture, call and music apps. The original priority is saved and restored when the load drops, after 120 seconds, when the app comes to the foreground, when throttling is turned off, and when NEXORA quits. Before restoring, NEXORA checks the process start time so a reused process id is never touched.
- **Trends** are stored only on your PC (`trends.json`, 180 days) and never sent anywhere.
- **Ultra-light tray** destroys the WebView window when closed and rebuilds it from the same configuration when reopened; background features run in Rust only.

## Roles, battery mode and automatic cleanup (2.9.0)

- **Roles.** NEXORA has no accounts; its two roles are Windows' own. As a normal user it cleans your own junk and changes per-user settings. Tasks that change Windows for everyone (`clean_component_store`, `create_restore_point`, `flush_arp`, `optimize_drives`, `repair_system_files`, `reset_update_downloads`, `reset_winsock`, the hibernation tweak, Disk Cleanup, driver installs) need administrator rights and refuse cleanly without them. NEXORA never elevates itself: "Restart as administrator" asks Windows, which shows its own prompt. `src-tauri/core/tests/roles_and_permissions.rs` pins the exact admin-only set and every allowlist.
- **Allowlists.** The page can only name maintenance tasks, tweaks, Disk Cleanup items, cleaning rules and Windows Settings pages (`display`, `batterysaver`, `powersleep`) from fixed lists. Unknown ids are refused before anything runs.
- **Battery mode** runs `powercfg /setdcvalueindex SCHEME_CURRENT SUB_ENERGYSAVER ESBATTTHRESHOLD <n>` and `powercfg /setactive SCHEME_CURRENT` by full path. The previous value is saved to `battery.json` first and restored when battery mode is turned off. It does nothing on a PC without a battery. Battery health comes from `powercfg /batteryreport /xml`, written to a temporary file that is deleted right after reading.
- **Automatic cleanup** uses only built-in rules that are low risk and ticked by default (never community rules, developer caches or GPU shader caches), applies every cleaning safeguard, keeps restorable copies when Quarantine is on, runs only after 5 minutes without input, on mains power, with no game running and nothing else in progress, and skips a rule while the app that owns its cache is open.
- **Background mode.** Heavy disk work runs with `THREAD_MODE_BACKGROUND_BEGIN`, so Windows gives it only spare CPU, disk and memory time.

## Security audit (December 2026)

NEXORA 2.9.0 was audited with [Cloudflare's security-audit skill](https://github.com/cloudflare/security-audit-skill) (quick profile, source only). The full report, findings and coverage ledger are in [docs/security-audit-2026-12](docs/security-audit-2026-12/REPORT.md). The webview bridge and the UI rendering held up. Seven leads about the elevated app acting on shared, writable folders, update download links and tool paths were fixed before release. The remaining hardening items and the two areas the quick pass deferred are listed in the report.

## What NEXORA does not do

Registry cleaning, driver downloads, disabling Defender or Windows Update,
stopping services, or anything that reads, injects into or modifies games.
