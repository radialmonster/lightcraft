# 1425-d6 report

Branch claude/1425-d6, head d603f3e0c7a9cc2bf0ef92f5c9882539bf2674fc, base acb129368cb051872782fa37c08e4387b2082bdb (claude/1425-d5) plus one commit. No merge of main. PR merge base 9ee374622d5.

## Root causes

1. Move + "Import as new" kept the source of a trashed photo the same import purged. `note_sources_in_use` (job.rs) records every library record whose file is a Move source, trashed ones included; the commit then purges the trashed record (FreshTrash, by content), but `finish_moves` still read the stale "in use" entry. The deeper cause: the in-use map was a fact about the library before the commit, used after the commit changed it. Also, the job kept only the first record per file key (`or_insert`), so a purged record could hide a live one with the same file under another spelling.
2. A Shift-click range used `checked_by_default` to leave content duplicates out, which also leaves out a Recently Deleted file under "Leave them" (and is not the rule the PR meant). There was no single predicate for "a content duplicate that would be imported anyway".
3. The match tooltip built its line from the matched photo's path and never looked at its `deleted` flag.
4. `photos_by_base_hash` (commit.rs) kept `!p.local || p.deleted`, while every other content lookup keeps `!p.local`; the filter was written four times.

## What changed

- engine/import/job.rs: `record_keys` and `Prepared::in_use` keep every record path per file key (`Vec<String>`), not the first.
- engine/import/commit.rs: after the catalog commit and before `finish_moves`, each `in_use` entry keeps only the record paths the committed catalog still has (one set of `Source::File` paths, built only when `in_use` is not empty); an entry left empty is dropped, so its source is removed as any other. The kept reason names the first remaining record. A failed commit returns before this (sources untouched, as before).
- engine/import/scan.rs: `in_library_by_content(p)` (`!p.local`), the one filter used by the review's `library_hashes`, the job's `look_up_library`, the commit's Duplicate index and `photos_by_base_hash` (finding 4).
- ui-egui/dialogs/import.rs: `ImportDialog::is_import_anyway(i)` (content duplicate, not trashed, not the copy twin), used by `import_anyway_paths` and by the range in `click` (`k == i || !on || !is_import_anyway(k)`).
- ui-egui/dialogs/import/body.rs: the match line is `match_line(catalog, candidate)`; a match in Recently Deleted reads "Same content as {path} in Recently Deleted" (new English string).

## Neighbour list

- in_use / finish_moves: Move (changed); Copy and Add (not affected: `in_use` is only filled for placed sources of a Move, `moves` requires Move and not local); local browse import (not affected, same reason); Restore/Leave choices (not affected: no record is purged, so every entry stays); Fresh with a trashed record whose file changed since (covered: record not purged, source kept, tested); live record under another spelling, links (covered by the existing a_move_keeps_* tests, still passing); browsed record of the source (not affected: a promoted browsed file is not placed, so never a Move source; a browsed record under another spelling is never purged, so it stays in use); failed commit (not affected: returns before finish_moves, placed files rolled back); cancel part way (not affected: commit is per batch, same path); undo of the import afterwards (not affected by this change: undo restores the purged trashed record whose file the Move removed, which is what main does for every Move with Fresh; noted as follow-up 1); later batches of one import (covered: each batch's commit filters against the catalog as committed then; record_keys is built once from the snapshot, entries for records purged by an earlier batch are dropped by the same filter); CLI, control channel, MCP (all go through library.import / commit_prepared: covered); web (not affected: Move needs the filesystem).
- in_library_by_content: review scan (covered, unchanged result), job look_up_library (unchanged result), commit Duplicate index (unchanged result), photos_by_base_hash (changed: trashed Local records no longer count); FreshTrash (not affected, intentionally keeps all trashed records, Local ones too, since Fresh purges by content); scan library_files path lookup `(!p.local || p.deleted)` (not affected: a path lookup, a trashed browse record still owns its path, kept on purpose); relocate.rs:394 (not affected: not a duplicate lookup).
- is_import_anyway: import_anyway_paths (changed, same result), click range (changed), checked_by_default / Check All / file-type toggles (not affected: still exclude every non-trashed, non-twin content duplicate, i.e. the same files), set_trashed, set_on_deleted, restored_count, selected_paths (not affected).
- match_line: the cell tooltip only (changed); the badge already used `in_trash` (not affected); the accessible name uses the badge, not the tooltip (not affected).

## Tests (each fails without its fix; run reverted)

- engine tests::import::a_move_as_new_removes_the_source_of_the_trashed_photo_it_replaces: without the commit filter, fails (source kept). Half-right tried: leaving `p.deleted && fresh` records out of move_records early (the alternative in thread 1) fails the "file changed since" case (the trashed record stays but its source was removed).
- engine tests::import::a_trashed_browsed_photo_makes_no_file_a_copy: with the old `!p.local || p.deleted` filter, fails (`importedAnyway` 1, `:dup` key).
- ui-egui dialogs::import::tests::a_range_passes_over_only_the_files_that_would_be_imported_anyway: fails with the PR's `checked_by_default(k)` (trashed file under "Leave them" skipped); also fails with the review's suggested condition without the copy-twin clause (twin skipped in Copy mode).
- ui-egui dialogs::import::tests::a_match_in_recently_deleted_is_named_as_such: fails with the old single "in the library" line.
- Not tested by a failing test: the Vec of record paths per key (a purged record hiding a live one under another spelling of the same file); it needs two records of one file under two spellings, one trashed and replaced, one live. Checked by reading.

## Regression pass over the whole PR diff (vs merge base 9ee374622)

Inputs whose result differs from main, and whether intended:
- importable: a non-local content duplicate with no browsed twin is now clickable (Add, Copy, Move). Intended (#1401). Path duplicates, browsed files when copying, local content duplicates, unreadable files: same as main.
- checked_by_default (Check All, file-type toggles, set_trashed): same files as main (the new clause only removes the newly importable content duplicates).
- click range: ticking now passes over only is_import_anyway files; trashed files under every deleted choice and copy twins are ticked as on main (fixed here; d5 differed). Unticking: same as main plus hand-ticked content duplicates (intended).
- Initial ticks, Uncheck All, set_on_deleted, restored_count: same as main.
- selected_paths: adds hand-ticked content duplicates; import_anyway_paths sends them as importAnyway (intended).
- Summary line: content duplicates of library photos now count as "copies of library photos" instead of "already in the library"; "identical copies" is now "repeated in this import" (same files: earlier in this import). Intended.
- Cell: badge in the accessible name, Tab stop for importable cells, unimportable cells hover-only (intended, a11y).
- Tooltip: adds the match line (intended; trashed wording fixed here).
- Fresh: purges every trashed record with the content (main: the last one by exact hash) plus the path record. Intended and documented.
- Move: keeps a source a remaining library record uses under another spelling (intended); keeps nothing for a record the commit purged (fixed here, same as main).
- Duplicate ranking (review, job, commit): live before trashed, original before `:dup` copy; main took the later photo. Intended.
- `by_hash.entry().or_insert(None)` in the job: a later file of the import no longer hides the library photo it duplicates. Intended (same match the review shows).
- Reload/convert/merge: a `:dup` photo with unchanged bytes is no longer "changed"; a new digest keeps its `:dup` suffix. Intended.
- Catalog import of a duplicate original: own `:dup<id>` key instead of the matched photo's hash. Intended.
- photos_by_base_hash: trashed Local records not counted (fixed here; main had no such lookup).
No other unintended difference found.

## Checks

Run and passed: cargo fmt --all --check; engine lib tests filtered to tests::import, tests::import_move, tests::merge, reload (316 passed, 1 ignored as before, RUST_TEST_THREADS=2); ui-egui lib tests filtered to dialogs::import (43 passed, including the import dialog SDK tests); cargo clippy -p lightcraft-engine --all-targets -D warnings (no errors); cargo xtask wasm (passed, after installing the wasm32 target).
Failed, not from this change: cargo clippy -p lightcraft-ui-egui --all-targets -D warnings stops on 19 `drop` of non-Drop values in test files this branch does not touch (widgets/icon_button_tests.rs, widgets/tests_text_button.rs, widgets/date_picker/interaction_tests.rs, panels/edit/point_color_controls_tests.rs, panels/right/history_sdk_action_tests.rs) with this toolchain (rustc 1.98.1); no lint in the changed files.
Not run: cargo xtask ci --quick, the full engine and ui-egui suites, mcp tests (mcp is unchanged here).

## Follow-ups

1. Undo of a Move with "Import as new" restores the purged trashed record, whose file the Move removed (commit.rs finish_moves; same on main). Scenario: delete a photo to Recently Deleted, Move-import its folder as new, undo: the restored trashed photo is missing its file.

## Thread replies

1 (job.rs 444): Fixed at the commit: after the catalog commit, a source stays only for the records the committed library still has, so a trashed record this import purges no longer keeps it; if the record stays (its file changed, so it is not replaced) the source stays too. The job now keeps every record per file, so a purged one can't hide a live one. Test: a_move_as_new_removes_the_source_of_the_trashed_photo_it_replaces.
2 (import.rs 316): Fixed: one predicate, `is_import_anyway`, used by the range and by `import_anyway_paths`; a range now ticks trashed files under "Leave them" and the copy twin again. Test: a_range_passes_over_only_the_files_that_would_be_imported_anyway.
3 (body.rs 747): Fixed: a match in Recently Deleted reads "Same content as {path} in Recently Deleted". Test: a_match_in_recently_deleted_is_named_as_such.
4 (commit.rs 248): Fixed: all four content lookups share `in_library_by_content` (`!p.local`). Test: a_trashed_browsed_photo_makes_no_file_a_copy.

REVIEW: claude/1425-d6 = acb129368 + one commit fixing the four d5 review findings (Move+Fresh source, Shift-click range predicate, Recently Deleted tooltip, shared content-lookup filter) with four failing-without tests; please review the in_use change in commit.rs/job.rs and the regression list.

## PR body: sentences to add

- "A Move keeps a source only while a record the library still has after the import uses it: a photo in Recently Deleted that "Import as new" replaces no longer keeps its file."
- "A Shift-click range ticks every file a click would tick except duplicates by content that would be imported anyway; files in Recently Deleted are ticked as before."
- "A duplicate's tooltip says whether the matching photo is in the library or in Recently Deleted."
