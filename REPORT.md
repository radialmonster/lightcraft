Review of merge 377eceaea on claude/5593-merge (PR #5593). Parents: cd95b7460 (PR head), ee3ec8a06 (main)

Verdict: CLEAN. The merge is correct. A few nits and one older issue are below.

Every hand-made resolution was checked against both parents (git show --remerge-diff):
- convert.rs edit_external (lines 583-628). Main's partial batch (notMade, #6116), stacked results (#5982) and notSaved are all kept. The PR's single undo step (merge_undo, which runs before the error return) and its top-level and per-copy warnings are kept too. When the first photo fails, the result is still the error: main's behaviour, and the error carries the PR's warnings text.
- edit_copy_inner. Main's durable publish_new and the PR's `exists: &taken` sit in one Disk (line 703). Placement checks disk.exists before publishing (place.rs 388-395), so the rule that a render never lands on a held path still applies under durable publishing. export_batch now returns the written path, as on main.
- #6158 (a render named by another spelling of its path). prove_match (862-887) only counts a respelled record as the copy when its stored hash is the render's, and checks its name by the render's own path. reused_copy keeps the file when it is the same file (is_same_file). Main's test passes for both "." and "sub/..".
- place.rs matches_export_name (188). It now uses the same split_file_name and numbered_name as the clash loop (once(1).chain(COPY_NUMBERS), which is the same range as main's 1..1_000_000), so Edit In's name check and export's numbering cannot drift apart.
- import commit.rs. staleContent now also applies to main's new indexes: prepared_hashes (712; operator precedence checked), fresh_replacement_targets (742) and existing_hashes (811). The PR's commit_batch inline copies are gone, and no index is left out. job.rs:1081 still filters it.
- menus/files.rs. The PR's notes (warnings and restored copies) are added to all of main's toast texts (editor failure, shortfall, unstacked, notSaved). A toast with notes lasts 15 s, longer than an error toast's 6 s, and toast_once_saved still matches the text shown.
- specs.rs and export.rs. Both sides' text is kept. The import spec has both staleContent and inaccessible, and the editExternal spec has the union of both result shapes.
- Tests. No #[test] from main is missing after the merge, and none of the PR's tests is missing. The only line removed from main's test files is the PR's own generalisation (holiday.tif becoming a loop over names). The tests that the PR side lacks were removed by main after the merge base, not by the merge.

Findings about the merge: none.

Nits (merge):
1. convert.rs:608. When a later photo fails, that photo's own warnings (a stale copy reloaded or left as it was) appear only inside notMade[0].error as "(also: ...)", not in the structured `warnings`. The app shows them only as part of the shortfall text. Nothing was lost compared with the PR head, which also carried them in the error text. Possible fix: return the failed photo's warnings with its error and add them to result.warnings.
2. The editExternal result now has both `warning` (the stacking failure, from main) and `warnings` (files left as they were, from the PR) on the same objects. It is documented, but easy to confuse. Renaming either one is a separate change.
3. commit.rs:712. Filtering staleContent out of prepared_hashes is new behaviour for copy and move imports, and neither side has a test for it. I checked it with a scratch test (copy and move with staleContent import the file as a new photo; without it, the file is still a duplicate), and it passes. Worth committing a test like it.

Older than the merge (from the PR side, not caused by the merge):
- "Edit In adds a copy onto the file that a trashed record names under another spelling", convert.rs:692-701 on the merge (the same `held` check exists on the PR head). `held` compares record paths as exact strings. Scenario: an edit copy's file is re-imported as dir/./x-Edit.tif or dir/sub/../x-Edit.tif and that record is trashed. The file is then deleted, the original is edited, and Edit In runs again. The render lands on dir/x-Edit.tif, and import (onDeleted: skip) adds it as a new photo. The trashed record still names the same file by the other spelling, with the old render's hash and size, so Restore would give two photos on one file and one of them stale. Empty Recently Deleted with files: "trash" counts the file as shared and keeps it, so no data is lost (checked). Fix: build `held` with the import's path normalisation (or same_file), so the render goes to x-Edit-2.tif. On main alone, import restored that record instead.

Merge-only cases tried (scratch tests in a throwaway worktree, not committed). All pass:
- Two photos where the second fails, and the first has an unreadable changed earlier copy: the result is Ok with 1 copy, notMade naming the failed photo, a top-level warnings array equal to the copy's warnings, stacked true, and exactly one undo step. A single edit.undo removes the copy made.
- Two photos where the second fails, and the first has a trashed edit copy: the copy is reused with restored and stacked both true, plus notMade, in one undo step. Undo puts the copy back in Recently Deleted.
- First photo fails: the result is the error and no undo step is added.
- A respelled trashed copy (#6158) in a partial batch: the copy handed over has its file, and notMade is listed.
- The same respelled copy after the original was edited: Edit In succeeds with a new copy (this is the older issue above).
- staleContent with mode copy and with mode move.
- UI: a partial batch with a restored copy. The toast names both the restored copy and why a photo got none, and it stays at least as long as an error toast.

Checks run:
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft-engine --all-targets -D warnings: clean.
- cargo clippy -p lightcraft-ui-egui --lib -D warnings: clean.
- cargo test -p lightcraft-engine --lib at RUST_TEST_THREADS=2: 4128 passed, 0 failed, 12 ignored. This count includes my 5 scratch tests. The run covers all the Edit In tests and import_does_not_take_a_file_for_a_copy_of_a_photo_with_a_stale_hash.
- cargo test -p lightcraft-ui-egui --lib filtered to edit_in and i18n: 62 passed, 0 failed (including 1 scratch test).

Not run: the wasm check, the full ui-egui suite, cargo xtask ci (layers, assets, parity), the mcp and cli e2e tests, Windows and macOS. Clippy on the ui-egui test targets was not run, so the known drop_non_drop failure there was not met. Revert runs do not apply, because the merge adds no fix of its own.
