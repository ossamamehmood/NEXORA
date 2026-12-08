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

### Game Mode

- Each change is journaled before it is applied and undone on exit, game close,
  app close or the next start after a crash.
- Processes are only restored when PID, name and start time all match.
- Realtime priority is never used; services are never stopped; nothing is closed
  automatically. Anti-cheat, security, audio, voice, overlay, input, GPU and
  launcher processes are excluded.

### Application

- No telemetry or network calls of its own. No administrator rights required.
- Strict Content Security Policy; no remote code, fonts or images.
- Windows tools run by full path with fixed arguments, never through a shell.
- Single instance only.

## What NEXORA does not do

Registry cleaning, driver downloads, disabling Defender or Windows Update,
stopping services, or anything that reads, injects into or modifies games.
