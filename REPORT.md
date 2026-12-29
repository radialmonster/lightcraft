# 6977-w5 (PR #6977, issue #5769): notSaved after a retry that landed

Branch claude/6977-w5, head 1b758b2d0, base d7c52dd6be850fb905f2c543521bb0bc5ea31310 (PR head; main not merged).

## Confirmed
The finding holds. New test an_import_says_not_saved_only_when_the_retry_after_it_failed_too fails on the PR head
(look_profiles.rs:3936: profile.import with prefs.json failing once answers notSaved although persist's retry wrote
prefs.json), and the MCP test a_batch_goes_on_past_an_import_whose_save_landed_on_the_retry fails on the PR head
(tests.rs:1539: stop_on_error stops the batch at a step that was saved).

## Root cause
- Symptom: preset.import / profile.import answer notSaved, and command_batch stops, though prefs.json was saved.
- Why: the command writes notSaved from its own save_prefs() result (preset_files.rs:116, lut_profiles.rs:755 on the PR head).
- Why is that stale: save_prefs() leaves a failed write pending (library.rs, prefs_error) and run_command calls persist()
  after every top-level command (lib.rs run_command), which retries the pending prefs.json write (library.rs persist_changes,
  "a prefs.json write that failed ... retried until it lands").
- The decision: two places own the save's outcome, the command (first attempt) and run_command/persist (last attempt), and
  the answer is made by the one that does not know the final outcome.
- Other symptoms of the same cause: the desktop import toast says "not saved" for a saved import (run.rs say_not_saved);
  the batch runners of lightcraft-cli also count it failed. All are fixed by the same change, since they read the result.
- Fix: one place. The commands call save_prefs_said_in_result() (save, then mark the command), and run_command, after
  persist(), writes notSaved from the library's pending prefs error (Library::prefs_unsaved). No second retry, no flag
  cleared by hand; the flag is consumed at depth 0 like not_saved_in_result.
- Simpler design considered: drop notSaved in run_command when prefs_error is gone. Rejected: other commands (map.*, trash,
  Edit In) put notSaved for other files (locations.json, the catalog) and would lose it.

## Neighbour list
- profile.import (lut_profiles.rs): changed, same pattern in this PR.
- preset.import (preset_files.rs): changed.
- mask.importEffects (mask_effect_files.rs): not affected, it fails with the save's error (`?`), no notSaved.
- dcp_profiles import_files: not affected, saves nothing itself (profile.import's save covers it).
- map.* / trash / emptyRecentlyDeleted / Edit In notSaved: not affected, other files, not prefs; untouched.
- run_command catalog NotSaved path (in_result / return Err): unchanged, runs before the new block.
- mcp result_not_saved / command_batch, lightcraft-cli run: covered, they read the result, unchanged code.
- desktop file.importProfiles / file.importPresets (run.rs say_not_saved): covered, they call session.execute at depth 0.
- Nested calls: none in the engine call these commands nested; the flag is taken at depth 0 only, as not_saved_in_result.
- Blocked prefs.json (unreadable at open): save_prefs sets prefs_error, the retry fails again, notSaved stays: covered.
- In-memory session without a library: save_prefs is a no-op, no notSaved, as before.
- wasm / Windows / macOS: no cfg-specific code touched; Session field and methods are target-independent (grep of
  prefs_not_saved_in_result / save_prefs_said_in_result / prefs_unsaved: only lib.rs, library.rs, the two commands, tests).

## Inputs whose result differs from the PR head
- Save fails, retry lands: no notSaved (the fix).
- Command's save succeeds but persist's GPS-ownership prefs save fails in the same command: now notSaved (prefs.json is
  then really behind). Imports make no catalog ops, so this does not occur in practice.

## Tests
- engine tests::look_profiles::an_import_says_not_saved_only_when_the_retry_after_it_failed_too: both commands, fail once
  (no notSaved, write landed), fail twice (command save and retry fail: notSaved), fail always (notSaved); a later command
  saves it. Fails without the fix.
- mcp tests::a_batch_goes_on_past_an_import_whose_save_landed_on_the_retry: real command_batch with stop_on_error: true,
  both commands, fail once (batch goes on, 2 results) and fail always (stops, 1 result, notSaved). Fails without the fix.
- Half-right versions considered: fixing only preset.import (the loop over both commands fails on profile.import); a
  second save inside the command (the fail-twice case fails: the write lands on persist's retry while the answer says
  notSaved). Reasoned against the test, not run.

## Checks
- cargo fmt --all: ran.
- cargo +stable clippy -p lightcraft-engine -p lightcraft-mcp --all-targets -D warnings with rustc 1.101.0: clean.
- Tests (RUST_TEST_THREADS=2): engine --lib look_profiles (100), dcp (41), preset (172, 1 ignored), lut (14); mcp --lib
  all (119, 1 ignored): all pass.
- cargo check -p lightcraft-engine --target wasm32-unknown-unknown (rustc 1.98.1, the image default): clean.
- Not run: clippy of the desktop app / ui-egui (no ui code changed), cargo xtask ci, ui-egui tests.

## Replies
- PRRT_kwDOU1ac_M7J6VRm (preset_files.rs:126): Fixed. The answer is now made in one place, when the command ends, after
  the retry of the preferences save that follows every command: a save that fails once and lands on that retry leaves no
  notSaved, and one that fails on the retry too still says so. profile.import had the same pattern and is fixed with it.
  Tests through the real commands and through command_batch with stop_on_error, failing once and always.

## PR text / docs
- docs/control-protocol.md: "add notSaved when the library's preferences can't be saved" now reads "add notSaved when the
  library's preferences are still unsaved as the command ends (after the save is retried once it has run)".
- PR body sentence to change, if it says notSaved is the save's error: "notSaved is set when the preferences are still
  unsaved after the retry that follows the command." What's New needs no change.

## New issues
None found.
