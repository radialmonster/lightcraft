# 1401-w2: import a duplicate by content anyway (engine, command, MCP)

Branch claude/1401-w2, head fb04e0c7c01d36aa9423c2fe7a1fec5e3c383bb4, base claude/main-1230 = 13f7f1613fd78c4037f7b968bdde587d51fb91fa. One commit. Follows report-1401-w8 section 4 (b). Nothing taken from known.rs of claude/1425-w6.

## Root cause
Nothing in the import can say "this file, although its content is known". The job turns every content match into
`PreparedItem::Duplicate` (import/job.rs `duplicate_for` -> the Duplicate push after `import_sidecar`), and the commit
matches every new file against the library's contents again (`TransferBatch::reconcile` -> `ready_duplicate`). There was
no option to carry the person's choice, and no rule saying when going on is safe (main has the pieces: `same_file_identity`,
the `:dup<id>` form of Photo > Duplicate).

## What changed (non-test code: 112 added, 7 removed; tests 210; docs 9)
- import/types.rs: `ImportOptions.import_anyway: HashSet<String>` (paths). Empty by default.
- import/anyway.rs (new, 62 lines): `Anyway` holds the chosen paths (normalized as the job does), the library's files by
  base content (only when something is chosen) and the files this import takes, by content. `lets_in(path, hash, existing)`:
  chosen, the match is a live photo (or an earlier file of this import: `existing: None`), and `same_file_identity` is
  `Some(false)` against every library photo of that base content and every earlier taken file with it. `None` refuses.
- import/job.rs: `look_up_library` notes each photo; after the Recently Deleted restore decision, a chosen file that
  `lets_in` goes on (not for a changed browsed Local file, which keeps its own record) and is listed in `Prepared.anyway`.
  Move: such a file gets `How::Copy` and a Kept entry ("imported anyway although its content was already there: copied,
  the original stays"); no path can place (remove) it. Its sidecar is looked up as a new file's is.
- import/commit.rs: a chosen Ready file skips `reconcile` (which would make it a duplicate again), does not become the
  owner of its content for later duplicates in the batch, and stores `content_hash = <hash>:dup<id>`.
- cmd/library/import.rs + specs.rs: `importAnyway` param and its description. mcp/tools.rs: `importAnyway` on the import
  tool (paths made absolute as `paths` are).
- docs: whats-new entry, LR-IMP-DUPES parity row.
- Without `importAnyway`: `note_library`/`note_arrived` return at once, `chose` is false, so no disk read, no state and no
  decision differs from main. With it, only chosen files read their identity (one stat per file of the group).

## Readers of content_hash and the `:dup<id>` form
Main already has this form (Photo > Duplicate, cmd/convert.rs:1418) and these readers strip or allow it:
sync.rs:531 `base_hash` (Synchronize Folder, relink), cmd/missing.rs:417 `stored_hash` (relink, restore source),
sidecar.rs:508 `content_changed`, catalog index.rs:499 `content_key`, cmd/convert.rs:402, job.rs:1343 restore sources,
model.rs:608 `imported_raw_hash` (the `:dup` hash never equals the DNG output, as for a Duplicate). `scan::library_hashes` and
the job's `by_hash` key by the stored hash, so a `:dup` photo is never named as a match: later scans name the original (tested).
Read but not proven: cmd/convert.rs:755 `content_facts_op` and :1345 `file_changed` compare the probed hash with the stored
one without stripping; a Reload from Disk of a Duplicate (or an import-anyway photo) may write the plain hash back. If so, the
next import's "later wins" could name that photo. Main has it for Photo > Duplicate; listed under New issues.

## Neighbour list
- Scan / importPreview, review dialog: not affected (no field added; the tick comes in the next lane).
- Restore / Import as new / Skip: not affected; a match in Recently Deleted is never let in (tested with skip).
- Synchronize Folder, watched folders, camera import (temporary sources), Lightroom import, Local browse: not affected, they
  never set `import_anyway` (all use `..Default` or the command without it).
- Copy as DNG: covered by the same path (output hash gets `:dup`, `dng_origin` keeps plain hashes, as Duplicate does). Not
  tested with a real raw.
- Several batches of one job: `Anyway` lives on the job, so earlier batches' files count.
- Undo: one step as any import (tested). Second import of the same file: path duplicate (tested).
- Web (wasm32): `same_file_identity` is `None` there, so a chosen file stays a duplicate. Compiles (wasm check).
- Windows/macOS: `same_file_identity` has both; path normalization reuses `normalize_import_path`. No cfg code changed.
- Other users of the changed struct: ImportOptions literals are lightroom_job.rs (`..Default`), cmd/library/import.rs (set),
  tests (`..Default`); ui-egui only passes it through (dialogs/import/task.rs:251). `Prepared` is built only with `..Default`.

## Tests (crates/engine/src/tests/import_anyway.rs, crates/mcp/src/tests.rs)
a_chosen_content_duplicate_is_imported_as_a_photo_of_its_own (incl. later scan names the original, re-import is a path
duplicate); undoing_an_import_anyway_...; copy_and_move_import_a_chosen_duplicate_as_a_copy_and_keep_its_source;
a_library_photos_file_under_another_name_stays_a_duplicate (unix: hard link, symlink, `lib/./a.png`; add and move);
in_one_batch_the_first_file_stays_the_original (plus a hard link to the first stays a duplicate naming it);
a_match_in_recently_deleted_is_not_imported_anyway; a_chosen_duplicate_keeps_its_own_sidecar;
a_later_file_in_the_same_import_still_matches_the_library_photo; mcp import_tool_imports_a_named_duplicate_anyway.
Run against the code without the change (lets_in always false): 6 of 8 engine tests fail (the two that pass assert refusals).
MCP test without the tool's forwarding: fails. Half-right versions tried, each caught: no identity check (2 fail), no
deleted check (1), Move placed instead of copied (1), sidecar not looked up (1), reconcile not skipped (1), no `:dup` (3),
commit owners not skipped (2 after tightening the batch test). The job-side by_hash skip I first had was caught by none, because
the commit decides the owner: removed.

## Checks
- rustup update stable -> rustc 1.101.0. clippy +stable -D warnings --all-targets on lightcraft-engine, lightcraft-mcp,
  lightcraft (app): clean.
- engine lib tests filtered import (653 ok), sync (140), missing (108), restore (60); mcp tests (119+10 ok); fmt; xtask wasm: ok
  (the wasm target had to be installed first; one pre-existing unused-import warning in face_download.rs).
- After those runs one message string changed (the Kept reason); fmt and the wasm check ran after it, tests and clippy not again.
- Not run: ui-egui tests (not changed), full xtask ci, Windows/macOS builds.

## Clash with #2034 (`ImportOptions.import_duplicates: bool`, same hash form, for Synchronize Folder)
Not readable here (no branch for it on the fork); judged from the brief. Textual: both add a field at the end of ImportOptions
and both change the `p.content_hash = ...` line in commit_batch; the field also in cmd/library/import.rs's literal. Behaviour:
a bool that lets every content duplicate through would bypass `lets_in`, so it must still go through the same identity rule and
the Move copy rule, and skip `reconcile` the same way. Merging: make one rule, e.g. `import_duplicates` = "every content
duplicate is chosen" feeding `Anyway::chose`, and keep a single place that forms `:dup<id>` (the line here).

## New issues (not fixed here)
- Reload from Disk of a Photo > Duplicate (and now an import-anyway photo) may replace `<hash>:dup<id>` with the plain hash:
  cmd/convert.rs:755 and :1345 compare without `stored_hash`. Steps: Photo > Duplicate, Reload from Disk, then import another
  copy of the file: which photo is named? Main has it too (unverified, by reading).
- A library photo with no stored hash (header-probed) that matches by `unhashed_duplicate` is not in the content group, so a
  chosen file matching it is refused (safe, but the person gets no reason). job.rs `lets_in` caller.

## Pull request text
Title: Import a file anyway although the library has its content (engine, automation)

Part of #1401.

When a file's content is already in the library, import skips it as a duplicate, and there was no way to import it on
purpose. `library.import` and the MCP import tool now take `importAnyway`, a list of files to import anyway:
- each becomes a photo of its own, stored the way Photo > Duplicate stores a duplicate, so later imports still name the
  photo the library had;
- a Move copies such a file and keeps the original, and says so in `kept`;
- a file that is the library photo's own file under another name (a hard or symbolic link, another spelling of its path),
  or one that can't be told apart from it, is never imported a second time; it stays a duplicate;
- a match in Recently Deleted follows the Recently Deleted choice as before.
Without `importAnyway` nothing changes, and no file is read for it. The import review's tick for this comes in a later
pull request.

Checks: clippy -D warnings --all-targets (Rust 1.101) on engine, mcp and the app; engine tests for import, sync, missing
and restore; mcp tests; fmt; the wasm check. Not run: the full CI and Windows/macOS builds.
