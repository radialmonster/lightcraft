Reviewed: d603f3e0c7a9cc2bf0ef92f5c9882539bf2674fc
Verdict: NOT CLEAN

# Review of PR #1425 at claude/1425-d6 (whole PR against merge base 9ee374622; newest commit d603f3e0c read closely)

## Own neighbour list (made before reading the author's report)
- in_use / finish_moves: Move with Fresh / Restore / Leave them; trashed record at the exact source path vs another spelling; a live and a trashed record of one file under two spellings; browsed (Local) records of the source; virtual copies sharing a record's path; later batches after an earlier batch purged a record; failed commit (sources untouched); cancel part way; undo of the import; a record whose path is rewritten between prepare and commit (folder.updateLocation, findMissing); Copy and Add (in_use empty); web (no Move).
- in_library_by_content: review library_hashes, job look_up_library, commit Duplicate index, photos_by_base_hash; not used by revalidate_add (Add), FreshTrash, library_files path lookup.
- is_import_anyway: import_anyway_paths, Shift-click range, checked_by_default / Check All / type toggles, set_trashed, set_on_deleted, copy twin under set_transfer, keyboard ticking.
- match_line: cell tooltip only; badge and accessible name untouched; i18n of the new string.
- CLI / control channel / MCP: all through library.import + commit_prepared; MCP importAnyway made absolute.
The author's list covers all of these except the path-rewrite-between-prepare-and-commit case (see note 2).

## Findings
1. (medium, test gap on a data-loss guard) crates/engine/src/import/job.rs:536 (`by_key.entry(key).or_default().push(path)`) has no test, and a half-right fix passes the whole suite while deleting a live photo's file. Reply 1 says "the job now keeps every record per file, so a purged one can't hide a live one"; the report calls it untestable ("checked by reading"), but it takes a few lines with `./` spellings. Scenario, run here: write src/a.png; import `src/./a.png` (record T); rewrite a.png; import `src/a.png` (live record L, now with stale content); write the first bytes back; trash T; Move-import `src/././a.png` with onDeleted fresh. T is purged by content, L stays and uses the file. With the head code the source stays. With the d5 form put back (`or_insert_with(|| vec![path])`, first record per key) the source src/a.png is removed, L loses its file, and tests::import (all a_move_* tests included) still passes: 15 passed, only my scenario test failed. Fix: add that scenario as a test (it fails with first-only and passes at head, as I ran it).

## Notes (not findings)
2. commit.rs:584-598 releases a source by the record's path string. A record that stays but whose path string was rewritten after the snapshot (folder.updateLocation during a long import, to the real path of a linked folder) would release a source it still uses; d5 kept it. I couldn't reproduce it: relocate refuses when the file's size differs, and a record in in_use is only reached when its content is stale. Keying in_use by PhotoId (keep an entry while one of its ids is still in the catalog) would be immune and cheaper than collecting every path. Low.
3. body.rs:713-718: match_line was inserted between candidate_tip's doc comment and candidate_tip, so the tooltip doc now heads match_line's doc and candidate_tip has none. Nit.
4. The kept reason for the exact-path case (Fresh, trashed record whose file changed) reads "it is also the file of <same path> in the library", with the source's own path and a Recently Deleted photo called "in the library". Wording nit.
5. Follow-up 1 of the author (undo of a Move with Fresh restores a trashed record whose file the Move removed): main removes the source the same way in that case; agreed follow-up.

## Regression pass (whole diff vs merge base; inputs whose result differs from main)
- importable: non-local content duplicates without a browsed twin become clickable (Add/Copy/Move), including duplicates of an earlier file of this import. Intended (#1401). Path duplicates, local content duplicates, unreadable: unchanged.
- checked_by_default / Check All / type toggles / set_trashed / initial ticks: same files as main.
- Shift-click range: skips only is_import_anyway files when ticking; trashed files under every choice and the copy twin are ticked as on main (verified: test fails with the d5 `checked_by_default` condition). Unticking clears all. Intended.
- selected_paths / importAnyway: hand-ticked content duplicates added. Intended.
- Summary counts: "copies of library photos" vs "repeated in this import" split. Intended.
- Tooltip: match line added; Recently Deleted named. Intended.
- Fresh: purges every trashed record with the content (by base digest) plus the path record; main purged one by exact hash. Intended, documented in OnDeleted and the MCP schema.
- Move: a source that a remaining library or browsed record uses under another spelling is kept (main removed it); a trashed record at the exact source path whose file changed keeps the source (main removed it). Intended (safer). Source of a purged record removed as on main.
- Duplicate ranking in review, job, commit and revalidate_add: live before trashed, original before :dup; main took the later photo. Intended.
- by_hash `or_insert(None)`: a later file no longer hides the library photo it duplicates. Intended.
- photos_by_base_hash: trashed Local records no longer make a file a :dup copy (d6). Intended.
- Reload / convert / merge / sync: a :dup photo with unchanged bytes is not "changed"; a new digest keeps its :dup suffix. Intended.
- Catalog-file import of a duplicate original: own :dup<id> key. Intended.
No unintended difference found besides finding 1's guard, which matters only on a regression.

## Rules check
English only; new string goes through tr_format; no other vendor names in new prose or commit messages (XMP namespace URIs in test fixtures only); no CRLF; no scratch files; no unsafe or panics in non-test code; tests assert relations; temp dirs unique per test (no shared ids at RUST_TEST_THREADS=2).

## Checks
Run and passed: cargo fmt --all --check; cargo clippy -p lightcraft-engine -p lightcraft-mcp --all-targets -D warnings (clean); engine lib tests filtered to tests::import, tests::import_move, tests::merge, reload (316 passed, 1 ignored, RUST_TEST_THREADS=2); ui-egui lib tests filtered to dialogs::import (43 passed, RUST_TEST_THREADS=2).
Revert checks run: range test fails with the d5 `checked_by_default` condition; my scenario test for finding 1 passes at head and fails with first-record-per-key (all PR tests still pass then).
Not run: ui-egui clippy, mcp tests, cargo xtask wasm, cargo xtask ci, full engine and ui-egui suites; the revert checks of a_match_in_recently_deleted_is_named_as_such, a_trashed_browsed_photo_makes_no_file_a_copy and a_move_as_new_removes_the_source_of_the_trashed_photo_it_replaces (taken from the author's report, not re-run).
