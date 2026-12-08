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
- All of these need administrator rights and say so before they start.

### Application

- No telemetry, accounts or analytics. No administrator rights required.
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

## What NEXORA does not do

Registry cleaning, driver downloads, disabling Defender or Windows Update,
stopping services, or anything that reads, injects into or modifies games.
