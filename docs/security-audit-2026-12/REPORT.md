# NEXORA security audit (Cloudflare security-audit-skill, run 1)

## 1. Run facts

- **Profile:** `quick`. This is a partial pass, not a claim that the codebase is exhausted.
- **Scope:** `src-tauri/src`, `src-tauri/core/src`, `src-tauri/capabilities`, `src-tauri/tauri.conf.json`, `src`, `scripts`, `.github/workflows`. The static website was out of scope.
- **Source ref:** `eb8753a2c09b8922fd1c6127ba00aa343fe0806d`, branch `release/2.9.0`, clean worktree.
- **Budget:** 14 agent invocations. 13 were spent: 5 hunters, 1 final coverage critic and 7 candidate verifiers.
- **Execution:** source-and-local-only, and in practice source only. No OS-enforced sandbox with the required controls (no network, empty environment, read-only target, scratch-only writes, resource limits) was available. The relevant code is also Windows-only, and the audit host is Linux. No target code was run by audit agents. This is why no record could reach `confirmed`.
- **Prior runs:** none. This is the first ledger.
- **Deviations, stated plainly:** the parent did reconnaissance directly instead of launching four reconnaissance agents. Hunters and verifiers read the attack-class blocks, method, schema and promotion procedure verbatim from the skill files rather than receiving them pasted into the prompt.
- **Deferred coverage (from the final critic):**
  - Deletion roots and tool paths derived from environment variables and HKCU (TEMP, ProgramData, ProgramFiles, Steam's SteamPath, Winapp2 variables, the MpCmdRun path).
  - The unsafe Win32 FFI layer (`MEMORY-SAFETY-AND-BINARY`).

  Both are recorded as `deferred` with reason `quick_profile_final_critic`.

## 2. Posture summary

The webview-to-Rust boundary is tight: id allowlists, scan-session-bound deletion, a strict CSP with no HTML or code sinks, and an https-only external opener. The update path enforced only a prefix check on a URL the page supplied.

The weakest area was the **elevated process acting on folders other local users can write to** (`C:\AMD`, `C:\NVIDIA`, `C:\Windows\Temp`, shared data folders). Several check-then-act deletion, move and restore paths were redirectable through junctions. Tool paths came from the environment.

All seven leads are `needs_validation`. Each needs a Windows host with two accounts, and some need NEXORA elevated. The owner applied source fixes for all seven after the audit ref (see section 6). Those fixes were not part of the audited ref and have not been independently re-audited.

## 3. Confirmed findings

None. No record could be demonstrated without a sandbox and a Windows host.

## 4. Confirmed finding details

Not applicable.

## 5. NEEDS VALIDATION

| Fingerprint | Trace (start → sink) | Exact blocker | Bounded local next step | Owner-observed check |
|---|---|---|---|---|
| nexora/background/auto-clean-runs-admin-rules-unattended-when-elevated | lib.rs setup → background.rs auto_clean_now (requires_admin admitted when elevated) → cleaner/mod.rs remove/rename | Depends on the deletion race; ACLs of C:\AMD and C:\NVIDIA | Two-account VM, elevated tray instance, aged stamp, oplock-timed junction swap | icacls on C:\AMD and C:\NVIDIA; whether unattended cleanup should ever run admin rules |
| nexora/cleaner/containment-root-canonicalized-at-clean-time | execute_cleaner → Fingerprint.root unresolved → verify_before_removal canonicalizes the root lazily → move/remove | Windows junction behaviour; folder ACLs | `#[cfg(windows)]` test that swaps the whole root for a junction | icacls and rename test on C:\AMD |
| nexora/cleaner/path-based-remove-after-check-race | execute_cleaner → verify_before_removal (no handle kept) → fs::remove_file/rename | Race win rate only measurable on Windows | Hook that swaps a subfolder between check and delete | n/a |
| nexora/platform/system_tool-path-from-SystemRoot-env | restart_as_admin → system_tool(SystemRoot env) → schtasks /RU SYSTEM /TR | Whether HKCU\Environment SystemRoot reaches a UAC-elevated process | Fake-root marker test in an offline VM | n/a |
| nexora/quarantine/restore-follows-reparse-in-original-path | restore_quarantine_record → leaf-only existence check → create_dir_all + rename | Needs an elevated restore of that item and the folder ACLs | Quarantine, then junction the parent, then restore elevated | n/a |
| nexora/storage/duplicates-recycle-no-final-path-containment | find_duplicates → plan (string checks) → SHFileOperationW | SHFileOperationW through junctions; ACLs of the shared folder | Junction swap of D:\Shared\a after the scan | n/a |
| nexora:update:install_update-trusts-webview-updateinfo | install_update(UpdateInfo from the page) → trusted_download prefix → download → launch_installer | Needs script or IPC access in the webview, which is not established under the CSP | Unit test of the %2e%2e form plus a loopback stub | DevTools invoke against an owner-controlled test repository |

These are leads, not confirmed vulnerabilities, and carry no severity.

## 6. Hardening notes and positive patterns

**Owner fixes applied after the audit ref** (commit 7d62daa and later on `release/2.9.0`; not independently verified by this run):

- Handle-based exact delete and rename: the file is opened with `FILE_FLAG_OPEN_REPARSE_POINT`, then the final path is checked against the scan-time resolved root and the link count must be 1, then `FILE_DISPOSITION_INFO` or `FILE_RENAME_INFO` is set on that same handle.
- The rule root resolved at scan time must match at clean time.
- Restore, duplicate recycle and clutter recycle refuse any path with a link anywhere in its parent chain.
- `install_update` uses the last update result that Rust itself fetched, a strict `<prefix><tag>/<file>` URL shape (no `%`, no `..`), version-to-tag binding and `is_newer`.
- `system_tool` and the protected roots come from `GetSystemWindowsDirectoryW`.
- Automatic cleanup never runs admin-only rules.
- `hard_floor` refuses `..`, `.` and trailing-dot or trailing-space path components.
- The release workflow passes ref names through `env`.

**Hardening that remains open (from the hunters):**

- Pin third-party GitHub Actions to commit SHAs.
- Add an Authenticode or signature check of the installer before a silent run, and keep the verified installer handle open until launch.
- Verify PresentMon on an opened, share-deny-write handle.
- Re-check process identity in throttle get and set; journal throttled processes so they can be restored after a crash.
- Restrict Game Mode journal replay to the same user's processes.
- Launch uninstallers de-elevated or limit them to HKLM entries.
- Set an explicit `plugins.shell.open` scope.
- Bind `UpdateInfo` fully server-side (done for install).
- Resolve 8.3 names before `hard_floor`.
- Reject `..` in Deep Uninstall `InstallLocation`.

**Positive patterns:**

- Allowlisted ids for every system-changing command.
- Scan-session-bound deletion with a 30-minute time limit.
- Strict CSP with `freezePrototype`.
- Release notes rendered as text only.
- `pull_request` CI with read-only tokens.
- PresentMon pinned by SHA-256.
- HKCU-only speed tweaks taken from a static table.
- The weekly task runs with `/RL LIMITED`.

## 6b. Owner follow-up on deferred units (2.9.1, not audited)

- Environment-derived roots: Program Files and ProgramData now come from `SHGetKnownFolderPath` (environment values can only add protected roots), the user temp rule requires TEMP to resolve inside the profile, Steam's HKCU path must be named like Steam and pass the hard floor, and MpCmdRun is located through the known Program Files folder.
- FFI layer: owner spot-check of `platform/foreground.rs` module enumeration (buffer counts clamped to allocations) and `platform/shell.rs` double-null `pFrom`. A full `MEMORY-SAFETY-AND-BINARY` pass remains open for a future run.

## 7. Coverage summary

| Status | Units |
|---|---|
| covered | 2 (IPC commands, webview rendering) |
| candidate | 3 (file deletion, update, background automation) |
| blocked | 0 |
| deferred | 2 (critic-added, quick profile) |

All 7 candidate fingerprints received an independent verifier decision (all `needs_validation`). The single final critic proposed 2 missing units and no reassignments. Under the quick profile these were deferred, so this run makes no clean-coverage claim.
