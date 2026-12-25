# #5593 refreshed against main

Branch claude/5593-merge, head 377eceaea5ccbea39fc59471ed799f2795aad15d: one merge commit, first parent cd95b7460 (PR head, fix/issue-4252), second parent ee3ec8a06 (storytold main). Nothing rebased, no other commits.

## Conflicts (9: the 8 expected plus ui-egui tests/masking.rs)

- convert.rs edit_external: kept main's #6116 partial batch (notMade, copies made are the result, notSaved) and the PR's single undo step and result `warnings`. merge_undo now runs before the first-photo error returns. Only the first photo's failure is an error now, and it keeps that photo's warnings in its message.
- convert.rs edit_copy: kept the PR's held-path placement, stale-hash retries and proof by name. The Disk now also has main's durable `publish_new`, and `out` comes from export_batch's result as on main. Copies get main's `stacked`/`warning` through stacked_result, also on the reuse path (reused_copy now returns whether it stacked).
- convert.rs #6158: main keeps the render when the matched record names that file by another spelling. In prove_match, that record is reused only when its stored hash is the render's and the render's own name passes the Edit In name check. reused_copy compares by same_file, not by string, before removing the render. Without this, main's test external_edit_again_keeps_the_render_a_restored_copy_names_by_another_spelling fails (checked by reverting).
- convert.rs spec text: main's result shape plus the PR's restored?, warnings? and their explanation.
- library/specs.rs: main's `inaccessible?` plus the PR's `staleContent?`.
- export.rs: both re-exports (matches_export_name, PublishNew).
- export/place.rs: kept main's rewritten placement loop. Its clash names and the PR's matches_export_name now share one numbered_name and COPY_NUMBERS, built on main's split_file_name. The PR's old split disagreed with main for a leading-dot name (`.x` -> `.x-2` on main, `-2.x` in the PR).
- import/commit.rs: main moved the inline indexes into fresh_replacement_targets and existing_hashes. Both now leave out stale_content photos, as the PR's inline code did.
- tests/import.rs, tests/xmp.rs (2 hunks), ui-egui tests/masking.rs: both sides only added tests, so all of them are kept. Against main, the diff touches the same 12 files as the PR, and the test additions have the same line counts.
- ui-egui menus/files.rs: kept main's notMade/notSaved problems, the unstacked texts, toast_error and toast_once_saved. The PR's notes (warned and restored copies) are added to every one of those texts. A toast with notes stays EDIT_IN_WARNING_SECONDS (15 s), including error toasts, which last 6 s without notes.

## Silent-breakage checks where git merged cleanly

- Content look-up: main added prepared_hashes, a library-wide owner index that the duplicate look-up consults before existing_hashes. It now also skips stale_content photos. job.rs by_hash kept the PR's filter. revalidate_add (new on main) ignores stale_content, but only the catalog-migration import calls it, never library.import. scan.rs library_hashes is preview only.
- Export naming vs the name check: covered above. file_name_for is still how prepare names the file (prepare.rs:319).
- Callers: the signature changes (is_edit_copy_name, stack_on_top -> bool, both helpers in commit.rs) have no other callers. Every ImportOptions literal on main compiles.
- crates/ui-egui/locales: identical to upstream main (empty diff).

## What the PR text must change

I could not read the PR body itself: there was no API access to storytold. These notes are based on the code and the AutoCraft status summary in the data branch.
- Batch failure: after main's #6116, a later photo's failure no longer makes Edit In an error. The result lists the copies made, `notMade` names the rest, and the `warnings` of the copies made are in the result. A message that carries warnings ("(also: ...)") is now only the first photo's own error. Main already covers that part of the PR's part 3 another way. The merge dropped the PR's batch-level with_warnings call, which could no longer have warnings to add.
- Result shape: also name main's `stacked`, `warning` (one string, for an unstacked copy), `notMade` and `notSaved` next to `restored` and `warnings`.
- "A match by the render's own path proves nothing / is never reused" now has one exception (#6158): a record that names the render's file by another spelling is reused when its stored hash is the render's. The render then stays as its file.
- Numbered clash names follow export's own split: a leading dot is part of the stem.
- staleContent also applies to the transfer owner index (copy/move with DNG conversion), not only to the add-mode index.

## Run on the merge (all passed)

- cargo fmt --all -- --check
- cargo clippy -p lightcraft-engine --all-targets -D warnings
- cargo clippy -p lightcraft-ui-egui --lib -D warnings
- RUST_TEST_THREADS=2 cargo test -p lightcraft-engine --lib: 4123 passed, 0 failed, 12 ignored. No test is ignored by this merge.
- RUST_TEST_THREADS=2 cargo test -p lightcraft-ui-egui --lib -- edit_in i18n: 61 passed.
- cargo xtask layers: OK. cargo xtask parity: OK. cargo xtask wasm: OK, after rustup target add wasm32-unknown-unknown. Its 13 warnings are all in main's code, none in lines this merge changed.

Not run: the full ui-egui suite, other crates' tests, cargo xtask ci, assets, roots, the Windows leg.
