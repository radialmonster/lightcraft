# 6977-r3 report

Branch claude/6977-r3, head 5f27f88d2, one commit on 023c59546 (claude/6977-r2, no rebase). Settles the three open threads of PR #6977 (threads/6977.md).

## Root causes
- Thread 3 (rows lost on a failed save): profile.import and preset.import ended with `s.save_prefs()?`. Their batch was already in the session, but the `?` threw away the rows for every file. In the app, the first failing save also brought up the app's own "saved in memory but not written to disk" notice (save_status, crates/ui-egui/src/app.rs:1096). It replaced the import toast, so even a toast that carried the rows would not have stayed up.
- Thread 1 remark (names used up): r2 kept every replaced copy until a save landed. That included copies written during the same run of failed saves, which no saved preferences ever named. Each further change while saves failed left one more copy on disk and took one of write_copy's 1,000 names.

## What changed
- crates/engine/src/cmd/lut_profiles.rs and preset_files.rs: a failed save adds `notSaved` (the save's error) to the normal result instead of failing the command. The rows (imported, failed, skipped, lookProfiles, effects) stay in the result.
- crates/mcp/src/lib.rs (result_failed): a result with `imported` and `notSaved` counts as a failed step, so `command_batch`, `lightcraft-cli run` and snapshot still stop there or exit non-zero, as they did when the import returned an error. The tools.rs description is updated to match.
- crates/ui-egui/src/menus/run.rs: say_not_saved adds the save's error to the import toast's problems, once even when both halves of the import hit it. It sets ui.unsaved_seen, the same way Edit In does (menus/files.rs:311), so the app's notice does not replace the toast.
- crates/engine/src/library.rs: Library.unsaved_copies lists the copies written since the last save that landed (look_profiles::add reports them in Added.written). remove_copies_after_prefs_save(written, replaced) removes a replaced copy from that list right away, unless a profile still names it. The other replaced copies wait in replaced_copies, as in r2. A successful save clears the list. This leaves at most two copies per profile during failed saves: the saved one and the newest.
- Docs: control-protocol.md, mcp.md (twice), xmp-interop.md and whats-new.md.

## Tests (each fails without the change; run reverted)
- engine tests::look_profiles::copies_imported_while_saves_fail_never_pile_up (new; runs through profile.import and preset.import). Saved copy A, then versions B and C imported while prefs.json is blocked. Both results carry `notSaved`; A is unchanged; B is gone; the Profiles folder holds two files. Prefs are then unblocked and Session::persist() runs (the automatic retry that commands and the frame loop use). After it, prefs.json names C, A is gone, and the reopened library has C. Two revert runs. With only the immediate removal turned off (partition always false), it fails at "the copy no save named goes once a newer version replaces it". With all production engine changes reverted, it fails earlier, on the import's Err.
- engine a_failed_prefs_save_keeps_the_batch_going_and_the_saved_copy_with_its_settings (extended): preset.import with a changed Look, a preset and a damaged .lcpreset while saves fail. It asserts `notSaved`, the profile in lookProfiles, the preset in imported and the damaged file in failed. Fails reverted (Err).
- engine a_replaced_copy_goes_with_the_next_save_after_a_failed_one (extended) and a_failed_prefs_save_still_resolves_the_presets_naming_a_profile (updated from is_err to `notSaved`): both fail reverted.
- mcp an_import_whose_preferences_were_not_saved_is_a_failed_step (new): rows alone are not a failure; with `notSaved` they are. This is a plain predicate test; I did not run it reverted.
- ui-egui tests::preset_import::a_failed_save_is_said_beside_each_files_outcome (new): the library is on disk with prefs.json blocked, and the app imports a good .cube, a broken .cube and a Look XMP. The toast names the profile and the broken file and shows the save's error once. With the run.rs change reverted it fails: the toast is only the app's "1 change saved in memory but not written to disk…".

## Checks
Ran: cargo fmt --all --check (ok); cargo clippy -D warnings --all-targets for lightcraft-engine and lightcraft-mcp (ok); cargo clippy -D warnings on the lightcraft-ui-egui library (ok); RUST_TEST_THREADS=2 cargo test -p lightcraft-engine --lib with filters look_profiles, lut_profiles and preset (253 passed); cargo test -p lightcraft-mcp --lib (115 passed); cargo test -p lightcraft-ui-egui --lib tests::preset_import (9 passed); and the revert runs above.
Not clean: cargo clippy --all-targets on lightcraft-ui-egui fails with "drop of a closure" errors from rustc 1.98.1, only in test files this branch does not touch (icon_button_tests.rs, tests_text_button.rs, point_color_controls_tests.rs, history_sdk_action_tests.rs, date_picker/interaction_tests.rs). None are in changed files.
Not run: the wasm check (target not installed); cargo xtask ci --quick; the full engine, ui-egui and CLI suites; cargo xtask parity (no tracker ids changed).

## Follow-ups (out of scope)
- mask.importEffects (crates/engine/src/cmd/mask_effect_files.rs, import_effects, `s.save_prefs()?`) still drops its rows when the save fails. Scenario: block prefs.json, import an effects folder with one damaged file. The effects are added, but the answer is only the save's error.
- The new copy of a profile imported while saves fail is left in Profiles/ if the library is closed before any save lands. It is harmless, and r2 already noted it.
- From r2, unchanged: profile.deleteCamera (crates/engine/src/cmd/dcp_profiles.rs:191, :201), and the exact path comparison in named_by_a_profile (crates/engine/src/cmd/lut_profiles.rs).

## Replies to the three threads
Thread PRRT_kwDOU1ac_M7JCZxj (preset_files.rs, replaced copies after a failed save), including the follow-up about names running out:
Fixed earlier in this PR: the list of replaced copies belongs to the open library now, so a failed save no longer drops it. This push also covers names running out. A copy written while saves are failing was never named by any saved preferences, so when a newer version replaces it, it is removed at once. During a run of failed saves each profile therefore has two copies: the one the saved preferences name and the newest. The new test, through both import commands, starts with saved copy A and imports B, then C, while saves fail. It checks that A is untouched, that B is gone and that the folder holds two files. Then the automatic retry (Session::persist, which commands and the frame loop run) saves the preferences: they name C, A is removed, and the library reopens with C.

Thread PRRT_kwDOU1ac_M7JCZxl (look_profiles.rs, a copy two profiles name):
Fixed earlier in this PR, with no change in this push. A copy that any profile in the session still names is never removed, after a reimport's save or when a profile is deleted. A test has two profiles name one copy: reimporting one and deleting one both keep it, and deleting the last removes it.

Thread PRRT_kwDOU1ac_M7JDhDV (preset_files.rs, per-file results lost on a failed save):
Fixed. When the preferences can't be saved, profile.import and preset.import now return their rows as usual and add the save's error as `notSaved`. Batch runners (command_batch, lightcraft-cli run) still count that step as failed. The import toast shows the save's error beside each file's outcome, and the app's own "not written to disk" notice no longer replaces it. The forced-save-failure test now imports a changed Look, a preset and a damaged file, and asserts the profile, the preset, the damaged file in failed, and `notSaved`. A UI test checks the toast.

## PR body (corrected, whole)
Title: Profile import: save once after the batch, keep a Look's old copy until a save names the new one

A profile import saved the preferences inside its profile step and stopped when that save failed. The presets, effects and camera profiles of the same batch were never added. It also overwrote a reimported Look's library copy before the save: if the save failed and the app was closed, the Look reopened with its old settings and the new file's colour table.

Each import command now saves the preferences once, after its whole batch. When the save fails, the batch is still added. profile.import and preset.import return their rows for each file with the save's error as `notSaved`. Batch runners still count that step as failed, and the import toast shows the error beside each file's outcome.

A Look whose file changed gets its copy in a new file. The old copy stays with the open library until a save of the preferences succeeds, whichever command or automatic retry makes it. It is then removed unless a profile still names it (the preferences may name one copy for two profiles). A copy written while saves are failing was never named by saved preferences, so it is removed as soon as a newer version replaces it. Repeated changes during failed saves therefore don't pile up copies or use up their names. A library opened without its lock keeps the old copy, because another process may have it open and save preferences that still name it. So does a library closed before a save succeeds. Deleting an imported Look or LUT profile no longer removes a copy another profile still uses.

Tests:
- A failed save keeps the batch going and returns each file's row with `notSaved`.
- A replaced copy goes with the next save that succeeds.
- Copies imported while saves fail never pile up, through both import commands and the automatic retry.
- A copy two profiles name stays until neither does.
- A library opened unlocked keeps a replaced copy.
- A failed import step counts as failed in batch runners.
- The import toast shows the save's error beside each file.

Each fails without the change.

Checks run: fmt; clippy -D warnings --all-targets for lightcraft-engine and lightcraft-mcp and on the lightcraft-ui-egui library; the profile and preset engine tests, the MCP lib tests and the ui-egui preset import tests. Not run: the wasm check and the full suites.

Fixes #5769
