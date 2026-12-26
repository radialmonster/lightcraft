Review of claude/5769-fix at 92018e7ae (one commit) for #5769, against upstream main c652b3c11

Verdict: CLEAN

What was checked
- Every caller of look_profiles::add: profile.import (cmd/lut_profiles.rs:681) and preset.import (cmd/preset_files.rs:75), plus the three dry-run test callers. Every caller of mask_effect_files::add_found: mask.importEffects (mask_effect_files.rs:499) and preset.import (preset_files.rs:113). Both now save once, after the whole batch. The conditions match the old ones: add saved when changed, add_found saved when not dry and not empty. A dry run still saves nothing.
- Nothing between the profile step and the single save returns early: preset_files.rs:75-118 has no `?`, and dcp_profiles::import_files in profile.import always returns Ok. Profiles can't be left changed in the session without a save attempt, and a failed attempt sets prefs_error, so persist retries it.
- On-disk state at each point of a reimport of a changed Look:
  - Crash after the new copy is written but before the save: prefs.json still names the old copy with the old settings, and that copy is untouched. The new file is unlisted.
  - Crash after the save but before remove_replaced: prefs name the new copy, and the old one is unlisted.
  - A save_prefs failure: the same as the first case.
  - prefs.json is written atomically (write_atomic). Before the fix, the first and third cases paired the old settings with the new table.
- Two imports in one session, the first save failing: the second import writes stem_3 (stem and stem_2 both still exist), replaces stem_2, and removes only stem_2 once it saves. No file the saved prefs name is ever removed.
- The same Look twice in one batch: last_of_each keeps one file per target, so each profile has at most one replaced entry.
- New copy names: ids are [a-z0-9-] only (well_formed, lut_profiles.rs:344), so stem_N can't belong to another id, including the Windows device-name stem `con_` (which becomes con__2). .cube and .dcp copies have other extensions. A case-insensitive file system is fine because stems are lowercase and existence is checked.
- Opening the library: register_all and library_copy (dcp_profiles.rs:75) relocate copies by file name, whatever it is, so stem_N copies survive a moved library. Nothing scans Profiles/ for unlisted files, so orphans are never shown as profiles.
- remove_luts still deletes the profile's current copy (library_file). There is no undo for imports. CLI, MCP and the control channel dispatch the same command ids. The web build has no Profiles dir, so dir is None and no copy is written. Nothing touches the GPU or HDR paths.

Findings
None.

Nits
1. Orphaned copies pile up. look_profiles.rs:352 and lut_profiles.rs:695: when the batch save fails, the replaced list is dropped. A later persist retry or another command's save then commits the new copy and leaves the old one unlisted. Each failed save that is never retried also leaves its new copy unlisted. Every leaked file also uses up one of the MAX_COPY_NAMES (1000) names for that id, so after many failed-save cycles a reimport of that profile fails with "no free file name". Root-cause fix: keep the pending replaced files on the Session and remove them after the next successful save_prefs. The author already lists this as a follow-up.
2. The test's last assertion is weak. tests/look_profiles.rs (new test, last assert): `!exists || reopened.file == now.file` also passes if a regression rewrote the copy in place. The earlier asserts in the test catch that case, so this is a strength nit only.
3. Pre-existing and not made worse: a hand-edited prefs.json where two profiles share one copy path. Reimporting one profile now removes the shared file once the save succeeds; before, it overwrote that file with the other profile's table.

Out-of-scope follow-ups
- A failed save drops the import's per-file rows. preset_files.rs:116 and lut_profiles.rs:694 on the branch, the same save on main: the command returns Err, so the user doesn't see which presets and profiles were imported. Returning the rows with a notSaved field would fix it. The author lists this too.

Checks run
- cargo fmt --check -p lightcraft-engine: clean.
- cargo clippy -p lightcraft-engine --all-targets -- -D warnings: clean.
- cargo test -p lightcraft-engine --lib at RUST_TEST_THREADS=2, with these filters:
  - look_profiles: 90 passed
  - preset: 162 passed, 1 ignored (pre-existing)
  - mask_effect: 32 passed
  - lut_profile: 4 passed
  - profile: 268 passed, 3 ignored
- Revert check: the base code, with only the new test added, fails at "the rest of the batch was imported". With the fix it passes.
- The new test's temp dir tags are unique (savepoint and savepointlib, per process), so it doesn't race at RUST_TEST_THREADS=2.
- Hygiene: no CRLF, no scratch files, no unrelated changes, no other vendors' names in the added lines or the commit message. The PR text in claude/report-5769 matches the diff.

Checks not run
- The full engine lib suite (only the filters above ran).
- Engine integration tests.
- cargo xtask wasm (no wasm32 target here; the change is native-file-only).
- xtask ci.
- Windows, macOS, FAT or exFAT runs.
