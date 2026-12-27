# 1425-d8 report

Branch claude/1425-d8: claude/1425-d7 (bf981614d) + merge of upstream main b51c8c56f (c2226012824cb7e59c954eea350b51d414a330a8) + one commit (5e132895804965d57eb6b00c06d6823143d585d1).
Head: 5e132895804965d57eb6b00c06d6823143d585d1. Base: bf981614d009f46fda9bb9bd80adc6775db61c2f; main merged: b51c8c56f.

## Merge of main (its own commit, c2226012824cb7e59c954eea350b51d414a330a8)

Fifteen files conflicted. Each settled keeping both sides' meaning; no line of main's behaviour dropped:
- crates/engine/src/cmd/convert.rs: main's sensor-promotion stamp for preview_checked and `content_stamp()`; the PR's `same_content_hash` (base digest) and the `:dup` suffix kept through a Reload. Main's new `superseded_read_ops` compared exact hashes: it now uses `same_content_hash`, so a Duplicate is the same bytes there too (as everywhere else in the PR).
- crates/engine/src/cmd/reload.rs: main's superseded-read code taken whole; its last retain compares by `same_content_hash`.
- crates/engine/src/cmd/library/import.rs: main's `local` variable plus the PR's `import_anyway`.
- crates/engine/src/cmd/library/specs.rs: the PR's text plus main's `inaccessible?` and `notConverted?` (checked: main's text is base plus exactly those two).
- crates/engine/src/import/scan.rs: `library_hashes` takes main's photo iterator and main's DNG raw-hash alias, ranked by base digest (`ContentRanks`) as in the PR; the caller filters with `in_library_by_content`. Main's `restore_refused` kept.
- crates/engine/src/import/job.rs (10 hunks): main's Restore sources and index, `UnverifiedDngPath`, `copies_for_restore`, `own_deleted`, input-hash aliases, `for_library`, `local_files` and normalize_import_path body; the PR's anyway set, ranked `by_hash` (a virtual copy of a deleted master doesn't take the master's place, main's rule, checked by base digest), Move bookkeeping and `revalidate_add` skip for anyway files.
- crates/engine/src/import/commit.rs (9 hunks): main's TransferBatch, restore_duplicate, cleanup, DNG origin and owners; the PR's FreshTrash (every trashed record with the content) replaces main's `fresh_replacement_targets` (one per hash), now also fed the input hash; `new_hash` kept beside main's `owners` (it is first-wins by base digest for import anyway); `existing_hashes` ranks by base digest; `prepared_hashes` uses `in_library_by_content`.
- crates/engine/src/import/types.rs: both new fields (`earlier`, `restore_refused`).
- crates/engine/src/import_move.rs: both additions (FileKeys; main's `compare_key_in`, `folders_overlap` by file id).
- crates/mcp/src/headless.rs: main's `expand_startup_paths` plus the PR's public `absolute` (main's private copy dropped: same body).
- crates/ui-egui/src/dialogs/import.rs: the PR's importable rule plus main's `restore_refused` refusal; tests adapted to main's shared `Arc` candidate list.
- crates/ui-egui/src/dialogs/import/body.rs: the PR's counts with main's `selected_count`; tooltip = refusal line, match line, file line; main's badge rows.
- crates/engine/src/tests/import.rs, tests/import_move.rs, docs/parity-checklist.md: both sides' additions (the checklist: the PR's LR-IMP-DUPES row, main's LR-IMP-DEVICE row).
Also the PR's merge test was given main's two new `MergeJob` fields.

## Root cause

Symptom (review finding 1): `library.import` of `[a.png, link.png → a.png]` (or `a.png` and `dir/./a.png`) with the later spelling in `importAnyway` made two catalog records for one file; the review offered the later spelling as a content duplicate that one click ticks.
Why 1: the job let the later spelling through as a file to import anyway. Evidence (d7): job.rs `import_anyway` → `same_file_in_library` compared it only with `anyway_records`, the library snapshot's records.
Why 2: the files this import had already accepted were known only by their path text (`by_path`, and `by_hash` by content). A file imported anyway is by definition not matched by content, so for it nothing compared the file itself with the earlier files (d7 job.rs:718 area, review finding).
Why 3 (the decision): "which file is this" was answered in three places with three keys: path text for this import's files (`by_path`), file identity only for library records and only for two special purposes (`anyway_keys` for import anyway, `record_keys` for Move sources), and nothing in the review scan. Next "why" leaves this code.
Other symptoms of the same cause, reported or not:
- The related case of the review: Restore relinks a trashed photo to F, a second spelling of a Move source S imported anyway in the same batch; `in_use` was worked out from library records only, so the Move removes S, the restored photo's file. Either order of S and F.
- The review and the import disagreed: an alias of a library file was a tickable content duplicate in the review and a path duplicate in the import (d7 scan.rs has no file check at all).
- A non-anyway alias of a library file or of an earlier file was reported "content" by the import, though it is the same file.
- Two lookups of the library by file key (anyway_keys, record_keys) each listing every library folder.
Earlier rounds (d5, d6, d7 and the stale-digest round): each added or reshaped one special lookup beside the text one (anyway same-file check over records by digest, then over all records; Move `in_use` by path strings, then by ids). What they had in common: a file's identity was a property of one use (import anyway, Move) instead of what every decision about "is this file known" reads.
The fix: one lookup, `import/known.rs` `KnownFiles`, of the files known so far by file key (`compare_key`): the library's records and every file this import meets, in order, across batches. One rule, `KnownFiles::same_file`: a file that a library photo (not a browsed one; not a trashed one under Import as new) or an earlier file of this import has under another spelling is a path duplicate of it; the first spelling stands for the file. The job (`prepare_files`) and the review scan (`scan_with`) both call it, so they say the same; the Move's `in_use` reads the same lookup. Removed: `anyway_records`, `anyway_keys`, `move_records`, `record_keys`, `file_keys`, `import_anyway`, `same_file_in_library`. Not a second special case beside anyway_keys: anyway_keys is gone.
The related case is settled by the same rule: whichever of S and F comes second is a path duplicate of the first, so Restore never relinks onto a file the Move removes (test a_restore_never_takes_another_spelling_of_a_source_the_move_removes, both orders).
Why not "only files this import accepts": a review can't know which files the user ticks, so a rule that depends on ticks can't be said the same in the review and the import; "the first spelling stands" can.
Simpler design considered: register only the files the import accepts (Ready, relinks, promotions). It does not work: the review can't know the ticks, so review and import would disagree (a later spelling ticked while the first spelling is skipped as a copy). Test a_later_spelling_of_a_skipped_file_is_not_imported_anyway holds the chosen rule.
Second thing found by the tests, from the merge: main's commit folds a Ready file into an earlier one with the same content (`ready_duplicate`, meant for converted outputs and temporary downloads). It undid import anyway for every file whose twin was in the batch (five PR tests failed after the merge). A file to import anyway is now never folded (TransferBatch carries the `anyway` set). That is the PR's rule applied where main added a new place that dedupes; it belongs to the merge, so it is listed here.

## Neighbour list

- ImportJob::prepare_files content step and anyway step: changed (one lookup, KnownFiles::same_file).
- ImportJob::note_sources_in_use (Move `in_use`): changed (same lookup, thorough).
- scan_files (the review): changed (same lookup for content duplicates).
- sort_by_library promotions of browsed files: changed (noted as known).
- Exact-path matches (by_path, own_deleted, restore_sources at a trashed photo's own path): not affected, because same_file skips an entry written as the file is, and the lookup is skipped when own_deleted.
- Later batches of one import: covered (KnownFiles lives in the job; library listed once).
- Pending transfers (pending_hashes): not affected, because a file is noted when it is planned; a later spelling is a path duplicate whatever the transfer does (and `cancel_copies` turns it into a cancelled item with the earlier, by its hash).
- Commit: Duplicate path with existing None resolves by hash to the photo made of the earlier spelling (covered by test); Restore branch now reports a second file of an already restored photo (changed, below); ready_duplicate skips anyway files (changed).
- Fresh (Import as new): trashed records don't count for duplicates (same as by_path), do count for in_use (as d7). Covered by the existing a_move_as_new tests.
- Browsed (Local) records: not a library photo for duplicates (as d7), but a record for in_use (as d7).
- Virtual copies sharing a file: every record is listed; any survivor keeps a Move source (as d7).
- Copy as DNG / input hashes: not affected (the lookup reads files, not hashes); revalidate_add (catalog import) now filters browsed records like the other lookups (nit 2).
- Undo/redo: not affected (nothing new is stored; the lookup is per job).
- Dialog: importable (path duplicate not importable, unchanged rule), is_import_anyway (only content), DuplicateCounts (path with earlier counts as repeated: changed), badge (path with earlier: "Duplicate"), tooltip (changed), accessibility name (takes the badge).
- CLI, control channel, MCP: through library.import / library.importPreview (covered by engine tests); MCP tool text updated.
- Web: no links or `./` from the browser's file list; FileKeys finds nothing on wasm32 (canonicalize fails), so the lookup says "not known" (not affected; wasm check below).
- A step that fails part way: a lookup that can't reach a file finds nothing (the file is treated as before); finish_moves keeps a source whose record can't be looked at (unchanged).

## What changed (the one commit)

- crates/engine/src/import/known.rs (new): KnownFiles and KnownFile; `note`, `find(path, thorough)`, `same_file(path, fresh, thorough)`.
- crates/engine/src/import/job.rs: the five fields and two functions above removed; `known` field; the lookup in prepare_files before the content step; notes for every file met and for promoted browsed files; note_sources_in_use through `known`; revalidate_add filters browsed records (nit 2); `known_folders` for tests.
- crates/engine/src/import/scan.rs: the same lookup for content duplicates; a browsed twin isn't spent on a path duplicate.
- crates/engine/src/import/commit.rs: source_user resolves each file with `file_key` (two canonicalizations, no folder listing, nit 1); ready_duplicate skipped for anyway files; Restore branch reports a second file of a photo it already brought back.
- crates/engine/src/import_move.rs: `file_key`.
- crates/engine/src/import/types.rs: DuplicateCounts counts a path duplicate of an earlier file as repeated; import_anyway doc.
- crates/ui-egui/src/dialogs/import/body.rs: match_line "Same content as {path} earlier in this import" (nit 3), "Same file as {path} earlier in this import", "Same file as {path} in the library / in Recently Deleted"; badge.
- specs.rs, mcp tools.rs: the importAnyway text says a later spelling of an earlier file is a path duplicate.

## Cost

What is looked up and when:
- An ordinary Add or Copy of new files (no content known, nothing ticked): nothing more. Test telling_files_apart_looks_at_folders_not_files: 12 new files, Add and Copy, 0 folders looked at.
- A file whose content is known already (a card imported before): its folder and the folders of known files with its name are each listed once (FileKeys), never once per file; library records are listed as text from the snapshot once. Same test: 12 files re-imported under `./`: at most 2 folders.
- A file ticked to import anyway, and a Move's sources: a thorough lookup, keying every known file once (one listing per library folder), as d7 did for both; now one table for both instead of two.
- The commit on the window's thread (finish_moves): for a source a record had, two canonicalize calls per record (nit 1: was a folder listing).
- All of it runs on the thread that prepares the files (or the review's scan thread), except the last.

## Where this meets #7030 (fix for import with Move, newest claude/7030-d7)

Not built on it. Both change `finish_moves` in crates/engine/src/import/commit.rs: here it keeps a source while a record looked up by id after the commit (`in_use`, `source_user`) still has that file; #7030 hands the sources to a worker (`MoveFiles`, `cleanup.moves`) and reserves the originals' names (`move_waiting`, `move_key`) against later changes. Whoever lands second must keep: (1) the `in_use` check, run after the commit and before a source is handed to the worker, with its "kept" reason naming the photo (as a reason the source stays, not removed); (2) `source_user` resolving files on their own (no folder listing) on the window's thread; (3) #7030's reservations, which go by name (`move_key`): a record relinked later to another spelling of a source is caught only by file key, so the worker's last check before removing a source should use the same file key (`import_move::file_key`) as `source_user`. Also `Prepared::in_use` must travel with the placed files into #7030's `MovePlaced`.

## Tests

New (engine, crates/engine/src/tests/import.rs):
- a_later_spelling_of_a_file_of_this_import_is_a_path_duplicate_of_it: the review's probe. `./` spelling and a link (unix), Add, Copy and Move: importPreview lists the later spelling as `duplicate: path` with `earlier` = the first; library.import with the later spelling in importAnyway: one photo, the later spelling a path duplicate naming that photo, no importedAnyway, the record's file there.
- a_later_spelling_of_a_skipped_file_is_not_imported_anyway: the first spelling is a copy of a library photo (skipped); the later spelling ticked anyway is still that file (review and import).
- a_restore_never_takes_another_spelling_of_a_source_the_move_removes: the related case, both orders (source first, relink target first): the later spelling is a path duplicate, and every photo not in Recently Deleted has its file after the Move.
- telling_files_apart_looks_at_folders_not_files: cost (see Cost).
New (ui-egui, dialogs/import.rs): a_later_spelling_of_a_file_is_named_the_same_file: tooltip lines ("Same file as … earlier", "Same content as … earlier" for nit 3, "Same file as … in the library", none at its own path), counted as repeated, can't be ticked.
A case spelling on a case-insensitive volume: not made (this machine's temp volume is case-sensitive); the key is compare_key (lower case on Windows; on macOS the resolved path).
Without the fix (job.rs, scan.rs, commit.rs, import.rs, types.rs, import_move.rs at the merge commit, known.rs removed, tests kept but the cost test, which needs the fix's counter): all three engine behaviour tests fail (run). The ui-egui test was not run reverted.
Half-right versions tried:
- The lookup knows only the library (no file of this import noted, in the job and the review): the three behaviour tests fail.
- The job asks only for files to import anyway, and the review doesn't ask: the review assertions (later-spelling and skipped tests) fail, and the Restore test (`source first`: the relink target is a copy by content, never asked) and the cost test (a re-imported `./` file reported "content", not "path") fail.
- The Move's lookup by file name only (not thorough): the existing test a_move_keeps_a_source_a_linked_library_photo_uses (library photo stored under a link with another name) failed in my first run; hence `thorough` for Move sources and files to import anyway.
- First found by the PR's own tests after the merge: without skipping `ready_duplicate` for files to import anyway, five import-anyway tests fail (import_anyway_in_a_batch_keeps_the_first_file_as_the_original and four more).

## Regression pass (inputs whose result now differs)

From d7 (the PR before this step):
- A file whose content the library or an earlier file has, and that is the same file under another spelling: the import reports it "path" (was "content"), with that photo as existing; the review lists it as a path duplicate (was a content duplicate, tickable). Intended (the issue).
- A file ticked to import anyway that is the same file as an earlier file of the import: a path duplicate (was imported: finding 1).
- A path duplicate of an earlier file counts as "repeated in this import" (DuplicateCounts), its badge is "Duplicate" (a path duplicate of a library photo stays "In library").
- A second file of a photo in Recently Deleted that this batch restores is reported as a duplicate of it (was left out of the report on main and d7). Small, reached by the related case.
- The Move's check on the window's thread: same decisions, two canonicalize calls per record instead of a folder listing.
- revalidate_add (catalog import only): a file whose only match is a browsed (Local) photo is no longer a duplicate there, as in prepare (nit 2).
Ordinary cases checked unchanged: new files (no lookup at all), a file at a library photo's own path (exact path, before the lookup), a trashed photo's own file (own_deleted skips the lookup), Import as new over a trashed alias (trashed doesn't count under Fresh, as by_path), a browsed photo's alias (a browsed photo doesn't count, as d7).
Outside reader's pass: specs.rs, the MCP tool text and the ImportOptions doc say what a later spelling is; the tooltip names the earlier file.

## Checks

Run (RUST_TEST_THREADS=2):
- cargo fmt --all --check: pass.
- cargo clippy -p lightcraft-engine -p lightcraft-mcp -p lightcraft-ui-egui --lib --tests -D warnings: only main's known drop_non_drop errors in ui-egui test files (20, none in files changed here); with `-A clippy::drop_non_drop`: pass.
- Engine lib tests filtered import, merge, reload, convert, sync (covers tests::import, tests::import_move, import::tests_known, merge, reload, convert, sync): 935 passed, 0 failed, 1 ignored.
- ui-egui lib tests dialogs::import: 51 passed.
- mcp lib tests: 116 passed, 1 ignored; mcp integration tests (tests/it): 8 passed.
- cargo xtask wasm: pass (warnings only in main's code).
- Revert run and half-right runs above.
Not run: clippy --all-targets (benches/examples), cargo xtask ci, the full engine and ui-egui suites, cargo xtask layers/parity (no command ids or crate edges changed), Windows and macOS (case-insensitive spelling).

## Threads

PRRT_kwDOU1ac_M7JMfnq: Fixed earlier (d6/d7): a record the commit purges no longer keeps the source; ids are looked up after the commit. This round reads those records through the one lookup of known files, unchanged in result.
PRRT_kwDOU1ac_M7JMfnr: Fixed earlier (d6): a Shift-click range skips only files that would be imported anyway (is_import_anyway); Recently Deleted files are ticked as before. Unchanged here.
PRRT_kwDOU1ac_M7JMfnv: Fixed earlier (d6): the tooltip reads the matched photo's deleted flag. This round adds "Same file as …" lines for another spelling, with the same flag.
PRRT_kwDOU1ac_M7JMfnw: Fixed earlier (d6): every content lookup leaves browsed (Local) photos out through one filter; this round also applies it to the catalog import's recheck.
PRRT_kwDOU1ac_M7JQY8j: Fixed in d7 (ids looked up after the commit, surviving-alias test); this round the records come from the one lookup of known files, and a Restore can no longer point a record at another spelling of a source the same Move removes (new test, both orders).
PRRT_kwDOU1ac_M7JQY8m: Fixed in d6 (range uses is_import_anyway); checked at this head, unchanged.
PRRT_kwDOU1ac_M7JQY8o: Fixed in d6 (in_library_by_content in the commit index; Fresh matching separate); checked at this head, and the catalog import's recheck now uses it too.
PRRT_kwDOU1ac_M7JQY8p: Fixed in d6 (tooltip and badge read the same deleted flag); checked at this head, unchanged.
REVIEW: Merged main; a file named twice in one import (a link, `./`) is now one file in the review and the import: the later spelling is a path duplicate of the first, through one lookup of known files that replaces the two special ones, with tests for Add, Copy, Move and the Restore case.

## Follow-ups

1. (from d6) Undo of a Move with "Import as new" restores the purged trashed record whose file the Move removed (commit.rs finish_moves; same on main).
2. A library photo whose file was replaced and whose record still names the old content (stale digest), imported again under another spelling WITHOUT being ticked: the import makes a second record of the file (main does the same; the lookup asks only files whose content is known or that are ticked, to keep ordinary imports free of disk look-ups). Scenario: add X, replace X's bytes outside the app with new ones, import `dir/./X`.
3. The review asks by file name: a library photo stored under a link whose name differs from its target's, met under the target's path and ticked: the review offers it as a copy, the import refuses it as a path duplicate (thorough there). Rare (a photo added through a link file).
4. On a case-insensitive macOS volume, `A.PNG` and `a.png` are compared by the resolved path; no test can make such a volume here.

## PR body (full draft)

Title: Import review: say what a duplicate matches and let a content duplicate be imported anyway

Fixes #1401

The import review now says what each duplicate matches (a library photo's path, its content, or an earlier file in this import), and a content duplicate can be ticked and imported anyway.

- A file imported anyway gets its own content key (`<digest>:dup<id>`) so it isn't mistaken for the first copy. Everything that matches bytes (Find Missing Photos, relocation, Relink, Reload, Synchronize Folder, merges, cross-batch matches, a catalog import, the lens lookup) compares the base digest, so moving a copy imported anyway and relinking it to the same bytes keeps its names.
- One file is one file, however its path is written (`./`, `..`, a link to it or its folder): the review and the import tell files apart by the file itself, in one lookup of the library's photos and the files of the import met so far. A file the library has, or that a path named earlier in the same import already is, is a path duplicate: it is never imported anyway, and the review doesn't let it be ticked. The first spelling stands for the file.
- Import as new over a photo in Recently Deleted replaces every trashed record with that content; a Local import of a browsed photo keeps its in-place behaviour. A browsed photo imported in the same batch as an identical file ticked to import anyway counts as that file's original, and a browsed photo in Recently Deleted makes no file a copy.
- A Move never removes a source that a library photo uses, also through a link to the file or to its folder. The photos that use each source are found while the batch is prepared, off the window's thread; after the import is saved each one is looked up again, so a photo in Recently Deleted that "Import as new" replaced no longer keeps its file, while any photo still in the library with that file does. When that can't be told, the source stays. The reason names the photo, and says when it is in Recently Deleted. A Restore never points a photo at another spelling of a file the same Move removes.
- An ordinary import of new files asks the disk nothing more for this; files whose content is known are compared one folder look at a time, never one per file.
- Where photos share content, a live photo is matched before one in Recently Deleted, and an original before a copy, the same way in the review and the import.
- `library.import` and the MCP import helper accept `importAnyway`.
- The review's photo cells can be reached with Tab and ticked with Space or Enter; their accessible names include the badge, and cells that can't be imported are not Tab stops. A Shift-click range ticks every file a click would tick except duplicates by content that would be imported anyway; files in Recently Deleted are ticked as before.
- A duplicate's tooltip says what it matches: the same file or the same content, in the library, in Recently Deleted, or earlier in this import.

Checks: fmt; clippy (engine, mcp, ui-egui lib and tests; ui-egui test files have main's drop_non_drop lints); engine import, move, merge, reload, convert and sync tests; mcp tests; import-dialog tests; wasm. Not run: full ui-egui suite, Windows and macOS.
