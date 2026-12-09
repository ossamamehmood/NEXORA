# Needs validation (run 1)

All seven leads below are recorded in full in `findings.json`. That file has the trace, the evidence with eb8753a line numbers, the blockers and the validation plans. Each lead needs a Windows 10 or 11 host. Most also need two local accounts and NEXORA running elevated. No live systems are involved: every step uses dummy files in disposable VMs.

1. **nexora/cleaner/containment-root-canonicalized-at-clean-time**: the rule root is swapped for a junction between scan and clean. Local check: swap a test root for a junction to a folder holding a matching file, then clean.
2. **nexora/cleaner/path-based-remove-after-check-race**: the check and the delete are separate path lookups. Local check: inject a junction swap between `verify_before_removal` and the removal.
3. **nexora/quarantine/restore-follows-reparse-in-original-path**: restore follows a junction placed in the original folder path. Local check: junction the parent folder after quarantine, then restore elevated.
4. **nexora/storage/duplicates-recycle-no-final-path-containment**: a junction swap in a shared scanned folder before recycle. Local check: an elevated duplicate scan, a junction swap, then recycle.
5. **nexora/background/auto-clean-runs-admin-rules-unattended-when-elevated**: an elevated tray instance runs admin-only rules with no one present. Local check: elevated tray, aged auto-clean stamp, idle owner, oplock-timed swap. Owner check: icacls on C:\AMD and C:\NVIDIA.
6. **nexora/platform/system_tool-path-from-SystemRoot-env**: tool paths taken from the environment. Local check: does HKCU\Environment SystemRoot reach a UAC-elevated process?
7. **nexora:update:install_update-trusts-webview-updateinfo**: the update details are taken from the page. Local check: a unit test of the `%2e%2e` form and a loopback stub. Owner check: a DevTools invoke against an owner-controlled test repository.

The owner applied source fixes for all seven on `release/2.9.0` after eb8753a. Re-running these plans against the fixed build should show each one refused.
