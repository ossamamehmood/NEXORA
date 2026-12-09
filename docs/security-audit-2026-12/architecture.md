# NEXORA architecture (security view), source ref eb8753a

**Product and principals.** NEXORA is a Windows 10/11 desktop cleaner and optimizer: Tauri 2 (Rust) with a React webview UI. Principals: (1) the interactive Windows user who runs NEXORA, normally as a standard (non-elevated) user; (2) the same user after "Restart as administrator", when the process holds an elevated token; (3) other local standard users or low-privilege processes that can write to shared, user-writable locations NEXORA reads or cleans (for example `C:\AMD`, `C:\NVIDIA`, `%ProgramData%` subfolders, `%TEMP%`, the Downloads folder, Steam's install folder); (4) remote content: GitHub release metadata and downloaded installers, `winget` output, file and app names shown in the UI. Protected resources: Windows system files and boot state, other users' and the user's personal files, the user's credentials (browser profiles, keys), registry, process integrity of other apps, and the integrity of NEXORA's own update and elevation path.

**Comparable baseline.** CCleaner, BleachBit, Wise Care 365 and PrivaZer delete files from the same kinds of locations, often while elevated. BleachBit has had symlink-following deletion bugs historically, so path-following during elevated deletion is the highest-value class for this target.

**Stack and build.** `src-tauri/src` (Tauri command layer, tray and background threads), `src-tauri/core` (`nexora-core`: cleaner, security validator, storage/quarantine, gaming, platform FFI, system tasks, updater). Frontend in `src/`. CI on GitHub Actions `windows-latest` (`.github/workflows/ci.yml`, `release.yml`); `scripts/` fetches PresentMon by pinned SHA-256. Most security-relevant code is `#[cfg(windows)]` and cannot run on this Linux host. No OS-enforced sandbox meeting the skill's controls is available here, so this run is source-only: no target code is executed by audit agents.

**Entry surfaces.**
1. Webview to Rust IPC: 86 `#[tauri::command]` handlers in `src-tauri/src/commands/mod.rs`, registered in `src-tauri/src/lib.rs`. Capabilities `src-tauri/capabilities/default.json` grant `core:default`, `shell:allow-open` and window controls. CSP in `src-tauri/tauri.conf.json` (`script-src 'self'`, `freezePrototype: true`). The UI picks rules, tasks, tweaks, Disk Cleanup handlers and Settings pages by id; some commands accept paths (analyze_directory, find_duplicates, recycle duplicates/clutter, exclusions, quarantine restore by record id, open folder).
2. Command-line arguments on relaunch (`platform/elevation.rs::parse_args`) and the single-instance callback in `lib.rs`.
3. Filesystem: every cleaned or scanned folder (built-in rules in `cleaner/rules.rs`, optional Winapp2 community rules in `cleaner/winapp2.rs`), Downloads (clutter), user-chosen folders (duplicates, analyzer), app install folders (Deep Uninstall leftovers in `system/leftovers.rs`), NEXORA's own data dir (`%LOCALAPPDATA%\NEXORA`: settings JSON, quarantine, journals, tweaks.json, battery.json, trends.json, stamps).
4. Network: `update.rs` fetches GitHub release JSON and the installer over HTTPS, checks SHA-256 against `SHA256SUMS.txt`, then runs the installer.
5. External tools started by full path: powercfg, dism, sfc, defrag, cleanmgr (via a one-off SYSTEM scheduled task in `system/diskcleanup.rs`), schtasks, winget, PresentMon, MpCmdRun, ipconfig, netsh, UsoClient.
6. Background threads (no IPC): memory care, background care (automatic cleanup, low disk, power change), smart throttle, Game Mode watcher.

**Key paths.** IPC command → `CleanerEngine::scan` → session stored → `execute_cleaner` → `clean_with_progress` → per-file re-validation (`security/validator.rs`: `hard_floor`, protected names/extensions, reparse-point checks) → move to quarantine or delete. Restore: `db.restore_quarantine_record` moves the quarantined file back to the recorded original path. Duplicates: re-hash then recycle. Update: `check_for_update` → `install_update(info)` with `UpdateInfo` coming back from the webview.

**Trust boundaries and strongest controls.**
- Webview → Rust: id allowlists, `require_local_dir`, session-bound file lists; capability file. Whether path-taking commands can reach outside intended scope is to be checked.
- Elevated NEXORA ↔ user-writable folders: per-file validation and hard floor; reparse-point handling at time of delete (TOCTOU risk).
- Network → installer execution: HTTPS + SHA-256 from the same release; whether `UpdateInfo` from the webview can redirect the download URL or the checksum source is to be checked.
- Background automation → user data: low-risk built-in rules only, idle/AC/no-game gating.

**Starting paths.** `src-tauri/src/commands/mod.rs`, `src-tauri/core/src/cleaner/mod.rs`, `src-tauri/core/src/security/validator.rs`, `src-tauri/core/src/storage/{db,duplicates,clutter}.rs`, `src-tauri/core/src/system/{leftovers,diskcleanup,maintenance,tweaks,battery,throttle}.rs`, `src-tauri/core/src/update.rs`, `src-tauri/core/src/platform/{elevation,shell,process}.rs`, `src-tauri/src/background.rs`, `.github/workflows/release.yml`.

**Prior runs.** None; no prior ledger exists.

**Companion selection.** DESKTOP-MOBILE-AND-LOCAL-IPC (Tauri native bridge, elevated helper behaviour, install/update path, local file TOCTOU), SUPPLY-CHAIN-AND-RELEASE (self-update and release workflow), CLIENT-SIDE (webview rendering untrusted names), DATA-ISOLATION-AND-LIFECYCLE (quarantine restore). Excluded: WEB-PROTOCOL-AND-AUTH (no server or auth), CLOUD-AND-DEPLOYMENT (no backend), AI-AND-LLM (no model surface), PROTOCOLS-RPC (no network protocol beyond HTTPS GET), MEMORY-SAFETY (small FFI surface covered inside IPC/platform units), RESOURCE-EXHAUSTION (single-user local app; self-impact only).
