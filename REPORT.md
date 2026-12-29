Reviewed: 549f0f662397c8b5e64208b0144532251ec0e32c
Verdict: CLEAN

review-6885-w6: only 549f0f66 (on 0d46e08b), against the two findings of report-6885-w5-review, and 50945a62 + 0d46e08b + 549f0f66 together against the maintainer's notes J8AzN (forced update) and J8AzI (inspect).

## Root cause
Finding 1's cause was that the catalogue's step was written as a diff of the staged photo ("replace History" plus a whole-record rewrite to flip the word), not as the one change it is. 549f0f66 removes that cause: it emits Op::PushHistory, which truncates at the cursor, trims to the limit and has its own undo inverse, and it sets the word only where History is empty, so photos with History get no RemovePhoto/AddPhoto. Finding 2's cause was that "this row wasn't kept" stood in for "this row gave the catalogue's settings". gave_settings is now set exactly where settings are written (new record, untouched reset, packet merge that changed develop, mapped text Ok), so it is the real predicate and not a guard at one caller.

## Neighbour list (mine)
no_one_made_catalog_settings (one caller, apply_prepared). Op::PushHistory apply, inverse and trim (catalog lib.rs:1253; it matches the staged mirror's truncate, push and trim_history). The word-repair RemovePhoto+AddPhoto (lightroom_catalog.rs:2111, now only for History-less records). Repeated rows through `planned`. Readers of settings_by: import keep/count, sidecar lc:edited, Clear History, Duplicate, inspect. Clear History (develop.rs:2211). Undo and redo through merge_undo. The journal format guard: a PushHistory carrying by_no_one has the same format-37 handling SetHistory had at w5. Default re-import over a forced photo. Web: no render or wire change.

## Regression pass (behaviour that differs from w5 / 79b8db65)
- Forced update over History: one pushed step instead of SetHistory of the whole list; a top catalogue step is stacked on, not overwritten in place (none when its settings are equal). Intended (finding 1).
- A row that gives nothing (no settings, unreadable text, no packet change): the word and History stay untouched. Person (a lens chosen by hand) stays Person, Unknown stays Unknown, and new records still get the word. Intended (finding 2).
- Clear History of nobody's settings over a History: one "Cleared History" step marked by_no_one instead of an empty History; with no History it is empty, as before. Intended.
- The log for a forced update no longer grows with History length (the author's figures: 5942 vs 5943 bytes for 2 vs 60 steps).

## Findings
None blocking. Both w5 findings are settled at their cause.

## Reply texts
J8AzN: true of the code. One step is pushed, or none when equal; undo restores History, cursor and settings; a row without usable settings leaves the person's settings theirs; Clear History keeps the settings the catalogue's; the log holds one step per photo. J8AzI: true (unchanged since w5). The doc paragraph and the proposed PR sentence match the code.

## Notes
- gave_settings misses one reset. packet_on_import_look (lightroom_catalog.rs:2252) can move a photo that is not edited_here back to its import look; if the packet's values then equal that look, merged.develop is false and gave_settings stays false. The only effect is that an older record (settings_by Unknown) stays Unknown after a forced update; main has no word at all, so this is no worse than main. Setting gave_settings when that reset happens would close it. A mapped Ok arm with an empty partial and a failed at_text_defaults would stamp unchanged settings, but that is theoretical.
- The author's New issue (two rows of one photo, the later one unreadable) was decided as non-blocking in the brief; agreed.
- The step label "Lightroom catalog" matches the SetDevelop label already on main, so it is not new prose.

## New issues
None outside the notes.

## Checks
Ran: cargo fmt --all --check: clean. rustup update stable, then cargo +stable clippy (rustc 1.101.0) -p lightcraft-engine --all-targets -D warnings: clean. lightcraft-engine lib tests filtered lightroom_catalog/history/inspect at RUST_TEST_THREADS=2: 243 passed. The engine files were reverted to 0d46e08b with the new tests kept: a_forced_update_logs_one_step_whatever_the_history and a_forced_row_without_settings_leaves_the_persons fail; undoing_a_forced_update_gives_back_the_persons_history_step passes, as the author said (it guards the new Clear History rule).
Not run: lightcraft-catalog tests (no catalog file changed in 549f0f66), ui-egui/desktop clippy (no UI file changed), wasm check, full suites, cargo xtask ci.
