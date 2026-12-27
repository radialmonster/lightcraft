# 1425-d7 report

Branch claude/1425-d7, head bf981614d009f46fda9bb9bd80adc6775db61c2f, base d603f3e0c7a9cc2bf0ef92f5c9882539bf2674fc (claude/1425-d6) plus one commit. No merge of main.

## Threads

PRRT_kwDOU1ac_M7JMfnq (job.rs 444, Move + Import as new keeps a replaced trashed photo's source): fixed in d6; at this head the rule is by record id (below). A purged record is gone after the commit, so it keeps nothing. Test: a_move_as_new_removes_the_source_of_the_trashed_photo_it_replaces.
PRRT_kwDOU1ac_M7JMfnr (import.rs 316, Shift-click range skips Recently Deleted files): fixed in d6, holds at head (import.rs:321 `k == i || !on || !self.is_import_anyway(k)`). Test: a_range_passes_over_only_the_files_that_would_be_imported_anyway.
PRRT_kwDOU1ac_M7JMfnv (body.rs 747, tooltip says "in the library" for a trashed match): fixed in d6, holds at head (match_line, "Same content as {path} in Recently Deleted"). Test: a_match_in_recently_deleted_is_named_as_such.
PRRT_kwDOU1ac_M7JMfnw (commit.rs 248, import-anyway lookup counts trashed Local records): fixed in d6, holds at head (all four content lookups use scan::in_library_by_content, `!p.local`). Test: a_trashed_browsed_photo_makes_no_file_a_copy.
PRRT_kwDOU1ac_M7JQY8j (job.rs 444, maintainer, same as Mfnq; asks for photo ids and a surviving-alias case): done here. The prepared batch now keeps the ids of the records that use each Move source; after the commit each is looked up in the library as it is then, and only a record still there with that file keeps the source. Tests: a_move_as_new_keeps_a_source_a_live_record_still_uses_when_it_replaces_a_trashed_one, a_move_as_new_keeps_a_source_a_surviving_alias_uses, a_move_looks_up_again_a_record_pointed_elsewhere_after_it_was_prepared.
PRRT_kwDOU1ac_M7JQY8m (import.rs 316, maintainer, same as Mfnr): answered by d6, checked at this head, unchanged.
PRRT_kwDOU1ac_M7JQY8o (commit.rs 248, maintainer, same as Mfnw): answered by d6, checked at this head (commit.rs:248 uses in_library_by_content; Fresh trash matching is separate), unchanged.
PRRT_kwDOU1ac_M7JQY8p (body.rs 747, maintainer, same as Mfnv): answered by d6, checked at this head; the tooltip and the badge both read the matched photo's deleted flag. Unchanged.

REVIEW: claude/1425-d7 = d603f3e0c + one commit: Move sources in use are kept as record ids and looked up after the commit (review finding 1 and note 2), with three new tests; plus notes 3 and 4 (candidate_tip doc back, Recently Deleted named in the kept reason). Please review source_user in commit.rs and the half-right list below.

## Root cause

Symptom (finding 1, note 2, thread JQY8j): a Move could remove a source that a record still in the library uses, or keep one that nothing uses.
Why 1: finish_moves decides from `in_use`, worked out when the batch was prepared (job.rs note_sources_in_use), but the commit changes the library in between (Fresh purges trashed records; another op may relink a record).
Why 2: `in_use` named the users of a source by path text: d5 kept the first record's path per file (a purged record could hide a live one, the reviewer's scenario, which passes the d6 suite with first-only); d6 kept every path and filtered them against the committed library's path strings (commit.rs:584-598 at d6), so a record whose path string was rewritten to another spelling of the same file released the source.
Why 3 (the decision): a path string was used as the identity of a record. It is neither: two records can share it, one record's string can change while its file stays the same, and a string match says nothing about the record. Next "why" leaves this code.
Other symptoms of that cause: the kept reason named "the first path", which could be the purged record's or a trashed one called "in the library" (note 4); after a relink to another file the stale string could still match a different record that never used the source. All are gone with ids.
Earlier rounds: d5 and d6 each changed the bookkeeping of which path stands for which record (first-only, then all paths plus a string filter). What they had in common was text standing in for a record. This round removes that: in_use is HashMap<PathBuf, Vec<PhotoId>>, the d6 retain/filter block in commit_prepared is deleted, and one function, source_user (commit.rs), decides per source from the library after the commit: gone keeps nothing; still there with the same file (compare_key via FileKeys) keeps it, live photos named before trashed ones; pointed at another file keeps nothing; a file that can't be looked at keeps it (can't be decided, so the source stays). No flag or second mechanism added; the per-path HashSet build of d6 is gone. The simpler design (string equality to the snapshot path) is what fails note 2.
Evidence: half-right versions below fail the new tests; reviewer's scenario reproduced as a test.

## Neighbour list

- note_sources_in_use / look_up_library move_records: changed (ids with paths, keyed by file).
- commit_prepared: changed (filter block removed); failed catalog commit returns before finish_moves (not affected, sources untouched); persist failure keeps every source (not affected).
- finish_moves: changed (source_user per source, one FileKeys per batch; disk lookups only for sources already found in use, which are rare).
- Fresh purge of a trashed record at the source or another spelling: covered (existing test plus two new ones).
- Leave / Restore with a trashed record that stays: covered (kept, reason says Recently Deleted; existing test tightened).
- Record relinked between prepare and commit to another file / to the same file under another spelling: covered (new test, both directions).
- Record removed by another op between prepare and commit: gone, keeps nothing (same rule; nothing uses the file).
- Virtual copies sharing a file: each id is listed, any survivor keeps the source (same rule).
- Demo-source records: never a file, skipped.
- Later batches of one import: record_keys is built once from the snapshot; ids are looked up fresh at each batch's commit (covered by the rule).
- Browsed (Local) records: listed as before, named "in the library" as before.
- Copy, Add, local browse import: in_use empty (not affected).
- CLI, control channel, MCP: through library.import / commit_prepared (covered); web: no Move (not affected; wasm check passes).
- Undo of the import: not affected by this change (follow-up 1 from d6 stays).
- candidate_tip / match_line: doc comment moved back only.

## What changed

- engine/import/job.rs: move_records Vec<(PhotoId, String)>, record_keys HashMap<PathBuf, Vec<PhotoId>>, Prepared::in_use HashMap<PathBuf, Vec<PhotoId>>; docs.
- engine/import/commit.rs: d6's path-string filter removed; new source_user; finish_moves takes ids and writes the reason ("it is also the file of X in the library" / "it is also the file of X, a photo in Recently Deleted" / "it may be the file of X (one of the two could not be looked at)").
- ui-egui/dialogs/import/body.rs: candidate_tip's doc comment back above candidate_tip (note 3).

## Tests

New: a_move_as_new_keeps_a_source_a_live_record_still_uses_when_it_replaces_a_trashed_one (the reviewer's scenario), a_move_looks_up_again_a_record_pointed_elsewhere_after_it_was_prepared (relinked to another file: removed; to another spelling of the same file: kept), a_move_as_new_keeps_a_source_a_surviving_alias_uses (trashed record at the source purged, live record through a link keeps it, reason names the link). Tightened: a_move_as_new_removes_the_source_of_the_trashed_photo_it_replaces now requires "Recently Deleted" in the kept reason.
Half-right versions tried (each run, then restored):
- first record per file (`or_insert_with(|| vec![id])`): the two trashed+live tests fail, the other five a_move tests pass.
- existence only (no file comparison after the lookup): the relink test fails.
- one wording for live and trashed records: the tightened Recently Deleted test fails.
Not tried as a separate revert: the d6 string filter itself (it is the code removed; note 2's case is the relink test's second half).

## Checks

Run and passed: cargo fmt --all --check; cargo clippy -p lightcraft-engine -p lightcraft-mcp --all-targets -D warnings; cargo clippy -p lightcraft-ui-egui --lib -D warnings; engine lib tests filtered to tests::import (includes import_move), tests::merge, reload: 319 passed, 1 ignored (RUST_TEST_THREADS=2); ui-egui lib tests dialogs::import: 43 passed; mcp lib tests filtered to import: 5 passed; cargo xtask wasm: passed (ui-egui prints 10 warnings on wasm32, none in files changed here).
Not run: ui-egui clippy --all-targets (d6 found 19 unrelated test-file lints with this toolchain), cargo xtask ci, full engine / ui-egui / mcp suites, Windows and macOS.

## Follow-ups

1. (from d6, unchanged) Undo of a Move with "Import as new" restores the purged trashed record whose file the Move removed (commit.rs finish_moves; same on main).

## PR body (full draft)

(The issue number is the one the d6 review cites for this PR, #1401; the original PR body was not reachable here, so check it before replacing.)

Title: Import review: say what a duplicate matches and let a content duplicate be imported anyway

Fixes #1401

The import review now says what each duplicate matches (a library photo's path, its content, or an earlier file in this import), and a content duplicate can be ticked and imported anyway.

- A file imported anyway gets its own content key (`<digest>:dup<id>`) so it isn't mistaken for the first copy. Everything that matches bytes (Find Missing Photos, relocation, Relink, Reload, Synchronize Folder, merges, cross-batch matches, a catalog import, the lens lookup) compares the base digest, so moving a copy imported anyway and relinking it to the same bytes keeps its names.
- Import as new over a photo in Recently Deleted replaces every trashed record with that content; a Local import of a browsed photo keeps its in-place behaviour. A browsed photo imported in the same batch as an identical file ticked to import anyway counts as that file's original, and a browsed photo in Recently Deleted makes no file a copy.
- A file the library already has, under any spelling of its path (`./`, `..`, a link), is never imported anyway.
- A Move never removes a source that a library photo uses, also through a link to the file or to its folder. The records that use each source are found while the batch is prepared, off the UI thread, looking at each library folder once; after the import is saved each one is looked up again, so a photo in Recently Deleted that "Import as new" replaced no longer keeps its file, while any photo still in the library with that file does. When that can't be told, the source stays. The reason names the photo, and says when it is in Recently Deleted.
- Where photos share content, a live photo is matched before one in Recently Deleted, and an original before a copy, the same way in the review and the import.
- `library.import` and the MCP import helper accept `importAnyway`.
- The review's photo cells can be reached with Tab and ticked with Space or Enter; their accessible names include the badge, and cells that can't be imported are not Tab stops. A Shift-click range ticks every file a click would tick except duplicates by content that would be imported anyway; files in Recently Deleted are ticked as before.
- A duplicate's tooltip says whether the matching photo is in the library or in Recently Deleted.

Checks: fmt; clippy (engine and mcp all targets, ui-egui lib); engine import, move, merge and reload tests; mcp import tests; import-dialog tests; wasm. Not run: full ui-egui suite, Windows and macOS.
