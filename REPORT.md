# 7012-d1 report

Branch claude/7012-d1, head 930cdafe11bcc47842f4ce47575da794cbc255c3 = PR #7012 head b4a8d239805f5548360adc1bc2d03c48bc96e735 plus one commit. Not rebased (the PR's merge conflict with main is left to be resolved elsewhere).

Slot note: this run fired at 17:51 UTC (container up 17:51:37); SLOTS.md has E rows at 17:50:47 (7034-d1) and 17:51:17 (7012-d1). Took 7012-d1 because the container started after 17:51:17. If 7034-d1 has no report, it still needs a run.

## Per finding
1. Docs (low): module doc line 7 now names both refusals; line 31 says "file ID" on Windows; `InUse` doc reads "Another program, or one that can't be identified, has the library open."; `acquire` doc as suggested.
2. Unknown identity (low, thread ...iof): valid. Root cause: the refusal only looked for an entry whose file identity matched, so a lock held with `file: None` could never be recognised. New `own_lock` returns the matching entry's program or, when none matches, the token and program of every held lock of unknown identity; `refusal` then checks the owner note's token against those and returns `InThisProcess` with that program. A match by identity still wins. Doc notes the residual: on such systems a copied note in a copied folder could still be taken for ours. New test `tests_lock::a_lock_of_unknown_identity_is_told_by_its_note_s_token` (pure function, no globals); with the token fallback disabled it fails at tests_lock.rs:481 (InUse(None) instead of InThisProcess), passes with it.
3. UI tests (low): launch_library.rs (3 places) and switch_library.rs (3 places) now take the lock with `crate::tests_fixtures::lock_as_another_process`. `switching_to_a_locked_library_keeps_the_current_one_open` now checks "already open in someone else" so it proves the cross-process message. No production change, so no revert run; all six would have passed with an in-process lock before (that was the point of the finding).
4. Failed unlock (low, thread ...ioh): comments narrowed as asked (HELD doc, Drop doc, the comment at the release); no behaviour change.
5. Mutex across the system call (low, thread ...ioi): no change. It is what makes take/release/classify one step (the churn test depends on it); the wait only matters if a try_lock or unlock is slow on a network share, and then only for other opens/closes in the same process, which are rare, user-driven events.

## Checks
- cargo test -p lightcraft-catalog --lib tests_lock: 19 passed, 1 ignored (helper).
- cargo test -p lightcraft-ui-egui --lib tests::launch_library tests::switch_library: 50 passed.
- Revert run of the new catalog test: fails without the fix (see 2).
- cargo fmt --check (catalog, ui-egui): clean.
- cargo clippy -p lightcraft-catalog -p lightcraft-ui-egui --lib --tests -D warnings: catalog clean; ui-egui fails only on the 20 known drop_non_drop errors in test files this change does not touch (icon_button_tests.rs, tests_text_button.rs, date_picker/interaction_tests.rs, point_color_controls_tests.rs, history_sdk_action_tests.rs), so the lib test target of ui-egui was not linted past them.
- Not run: full ui-egui suite (memory), engine tests (engine not changed), wasm check (no wasm-relevant code changed: only private items made pub(crate) and docs), Windows/macOS.

## Thread replies
PRRT_kwDOU1ac_M7JIiof: Fixed: when no held lock matches the file's identity, a refusal whose owner note carries the token of one of this process's locks of unknown identity now reports InThisProcess with that lock's program; a test covers it and fails without the change.
PRRT_kwDOU1ac_M7JIioh: Narrowed the HELD and Drop comments to the successful-unlock case and said what a failed unlock leaves for a moment; no behaviour change.
PRRT_kwDOU1ac_M7JIioi: No change: the mutex is what makes taking, releasing and classifying one step, and a slow lock call only delays other library opens or closes in the same process, which are rare user actions.
REVIEW: Updated the module, acquire and InUse docs (both refusals, full file ID on Windows), and moved the six UI tests that stand in for another program to lock_as_another_process; the switch test now checks the other program's name.

## PR text
I could not read the PR's current title and body from here. If the body says a second open always names this process by its file, add: "Where the system can't tell a file's identity, the lock's owner note token decides instead."

## Follow-ups
- crates/engine/src/tests/opened_folder.rs:185 and :331, crates/engine/src/library.rs:2360: tests that stand in for "another program" still take the lock in this process, so they exercise InThisProcess, not another program's refusal (they only check LibraryInUse). The engine crate has no child-process lock helper yet.
