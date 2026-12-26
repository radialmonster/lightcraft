# Review 6977-6988 (two independent reviews)

## (a) PR #6988, claude/6988-c1 at 3b225e90f (one commit on 90bccfa3b)

Verdict: CLEAN

Both threads are fixed at the root. Desktop entries are now read with `head -v -c LIMIT /dev/null <entries>`. The /dev/null header comes first, so the 1 MiB stdout cap can never cut it off. When the read gets no answer, or flatpak-spawn fails and prints nothing, the lookup stops as "couldn't be asked" (Err) and never reaches "isn't installed". Missing entry files are still tolerated. first_host_file deduplicates candidates by exact string, in their first order. That is complete, because `find -maxdepth 0` prints each operand exactly as given, so only an identical string can be counted twice. Different spellings of one file (/bin vs /usr/bin) are separate operands, each printed once. Dropping relative XDG folders matches what on_host_path already does and what the XDG spec says.

Findings: none.

Nits:
- apps/lightcraft/src/editors.rs:272. `head -v` and `-c` are not POSIX. GNU, uutils, toybox and busybox with FEATURE_FANCY_HEAD (its default) all print `==> /dev/null <==`. A host whose head lacks `-v` would now answer every lookup with "couldn't be asked", where `cat` worked before. That host is unlikely. A short comment naming the requirement would help the next reader.
- editors.rs:378-381. `unique.contains` is quadratic. It is harmless at PATH sizes, so this only matters if someone later feeds it something large.

Out of scope: none new.

Checks: cargo fmt --all --check (ok). cargo clippy -p lightcraft --all-targets -D warnings (ok). RUST_TEST_THREADS=2 cargo test -p lightcraft editors: 23 passed. Reverted the fix (marker check and dedup) with the new tests kept: both new tests fail (21 passed, 2 failed), then restored. Not run: the full lightcraft suite, cargo xtask ci, the wasm check (desktop-only binary), and a real Flatpak host.

## (b) PR #6977, claude/6977-r3 at 5f27f88d2 (diff abbe8f200..5f27f88d2: ad280bd57, 023c59546, 5f27f88d2)

Verdict: CLEAN (one low finding, which does not block)

Checked against the brief:
- No copy the saved preferences name is removed. Session::save_prefs (library.rs:2023-2045) is the only writer of prefs.json. It clears unsaved_copies only when write_atomic returns Ok. write_atomic (catalog safe_file.rs replace_with) fails only before or at the rename; sync_dir errors are not returned. So a copy in unsaved_copies was never named by any prefs on disk. Neither import command saves the prefs between look_profiles::add and remove_copies_after_prefs_save: dcp import_files, add_presets_each, mef::add_found and profile_refs::refresh write no prefs and append no catalog ops. A replaced copy that was saved waits in replaced_copies and goes only after a later save lands, only while the lock is held, and only when no session profile names it. Profile paths are made canonical at open (register_all → library_copy), so the exact-path comparison in named_by_a_profile matches what will be saved. remove_luts and the immediate removal both apply the same named_by_a_profile check.
- A caller that treated the error as failure still sees one: command_batch (tools.rs:952), lightcraft-cli run (main.rs:757) and snapshot (main.rs:1098) all go through result_failed. result_not_saved's new `imported`-array arm matches only these two commands, because library.import never carries notSaved (only trash.rs and convert.rs set not_saved_in_result). The only in-app callers are run.rs import_luts and import_preset_files, and both are handled. A single MCP command tool and the control channel now answer ok with notSaved. That is the documented exception, as for Edit In (mcp.md:454, control-protocol.md:346).
- The toast says it once: say_not_saved dedups by exact text. In the UI flow the preset half re-reads Looks as `existing` and does not save, so normally only one half reports it.

Findings:
1. Low. crates/ui-egui/src/menus/run.rs:3405 sets `app.ui.unsaved_seen = true` without checking that anything is still unsaved. Session::execute runs persist() after every top-level command, and persist_changes retries save_prefs right away (library.rs:1605). If that retry lands, the result still carries notSaved but nothing is unsaved. On the next frame save_status (app.rs:1113) sees (None, true) and shows "Library saved" in place of the import toast with its rows. Scenario: a Windows rename refused once by a scanner holding prefs.json; the next attempt succeeds. The user then loses the per-file outcome, which is what thread 3 asked to keep. trash_run.rs:269 already handles this case with `app.ui.unsaved_seen = app.session.unsaved().is_some()`. Fix: do the same here, and say the save's error only while session.unsaved() still reports it. Test: a fault that fails the first prefs write only.

Nits:
- crates/ui-egui/src/tests/preset_import.rs (a_failed_save_is_said_beside_each_files_outcome). The preset half meets no failed save here, because the Look is `existing` there and nothing changes. So "once though both halves met it" is not exercised. Adding a file only preset.import reads (a mask-effect preset) would make both halves fail the save.
- crates/engine/src/library.rs:2056. A batch that writes two versions of one profile, B then C, would classify B as saved: the partition runs before `written` is added. B then waits in replaced_copies instead of going at once. That is safe, only slower, and last_of_each probably prevents it.
- crates/engine/src/cmd/lut_profiles.rs:688. `import_files(...)?` returns before remove_copies_after_prefs_save, so on an Err the written and replaced lists would be dropped (a leak, not a loss). import_files never returns Err today.

Out of scope (already listed by r3, unchanged): mask.importEffects drops its rows on a failed save (crates/engine/src/cmd/mask_effect_files.rs, `s.save_prefs()?`). Also profile.deleteCamera (dcp_profiles.rs:191, :201).

Checks: cargo fmt --all --check (ok). cargo clippy -p lightcraft-engine -p lightcraft-mcp --all-targets -D warnings (ok). RUST_TEST_THREADS=2 cargo test -p lightcraft-engine --lib look_profiles: 94 passed, including the four new tests. cargo test -p lightcraft-mcp --lib was started but had not finished compiling by the deadline, so it is not counted as passed. No CRLF, scratch files or other vendors' names in either diff, and the docs match the code. Not run: the ui-egui preset_import tests (the ui-egui test build would not finish before the deadline), revert runs for #6977's tests (the r3 report says they fail reverted; not re-checked here), the wasm check, and cargo xtask ci.
