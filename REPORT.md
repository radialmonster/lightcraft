Reviewed: 1b758b2d063acb3bc2855cfe38e482ca476cf5d6
Verdict: CLEAN

Review of PR #6977, one commit 1b758b2d0 on d7c52dd6b (reviewed CLEAN in claude/report-6977-w1-review), answering
thread PRRT_kwDOU1ac_M7J6VRm (preset_files.rs:126: notSaved said although persist's retry saved prefs.json).

## Neighbour list (mine, before the author's report)
- Callers of the two commands: desktop run.rs:3428/3502 (toast reads notSaved at run.rs:3450), MCP command_batch,
  lightcraft-cli run/snapshot (read the result), web wire.rs tests (profile.import), engine tests.
- run_command end (lib.rs:1531-1561): the flag is taken after depth is decremented, beside not_saved_in_result; the
  catalog NotSaved path still runs first and can return Err (imports produce no catalog log, so unchanged).
- persist() (library.rs:1823): retries save_prefs whenever prefs_error is set, after persist_changes, even when the
  log could not be appended; so prefs_unsaved() after persist is the last attempt's outcome.
- save_prefs blocked prefs.json (library.rs:2110): sets prefs_error, retry fails again, notSaved stays (true).
- save_prefs_or_undo restores an earlier pending error: not used by these commands.
- Text of notSaved: before EngineError::Other(e).to_string(), Display is "{0}", now the same prefs_error string.
- Nested execution: no engine command runs these imports nested; a nested set flag would be consumed by the outer
  command at depth 0 (same rule as not_saved_in_result).
- In-memory session (no library): no prefs_error, no notSaved, as before.
Same as the author's list; nothing missing.

## Regression pass (this commit, against d7c52dd6b)
- Save fails, retry lands: notSaved gone (intended fix).
- Save fails, retry fails / blocked prefs.json: notSaved, same text (unchanged).
- Save ok: no notSaved, unless persist's own GPS-ownership prefs save in the same command fails (then prefs.json is
  really behind, so the answer is true).
- preset.import with nothing changed (and dry runs): no save, flag not set, as before.
- Command that errs after setting the flag: flag consumed at depth 0, result is the Err, as before.

## Root cause
The command made its answer from its first save attempt, while run_command's persist() makes the last attempt, so
the answer could be stale. The commit moves the answer to the place that knows the final outcome (run_command after
persist, from Library::prefs_error), for both commands through one helper, which removes the cause rather than
hiding it. The new flag mirrors the existing not_saved_in_result and is needed because other commands put notSaved
for other files (locations.json, catalog) which must not be dropped; I found no other path that reaches the stale answer.

## Findings
None.

## Notes
- The reply text and docs/control-protocol.md wording ("still unsaved as the command ends, after the save is
  retried once it has run") match the code.
- No CRLF, no scratch files, no vendor names in new prose.

## New issues
None.

## Checks
- Ran: cargo fmt --all --check (clean); RUST_TEST_THREADS=2 cargo test -p lightcraft-engine --lib look_profiles
  (100 passed); lightcraft-mcp --lib (119 passed, 1 ignored); cargo +stable clippy -p lightcraft-engine
  -p lightcraft-mcp --all-targets -D warnings with rustc 1.101.0 (clean).
- Reverted lut_profiles.rs and preset_files.rs to d7c52dd6b: an_import_says_not_saved_only_when_the_retry_after_it_
  failed_too fails (look_profiles.rs:3940).
- Not run: MCP test reverted, desktop/ui-egui clippy and tests (no UI code changed), wasm check, cargo xtask ci.
