# 1425-d9 report

Branch claude/1425-d9 = claude/1425-d8 (5e132895804965d57eb6b00c06d6823143d585d1) + one commit (5173f9b968d414bfdfe745dc2e2b4a243e0c0f00).
Head: 5173f9b968d414bfdfe745dc2e2b4a243e0c0f00. Base: 5e132895804965d57eb6b00c06d6823143d585d1 (its main: b51c8c56f).
Main was not merged: a trial merge of current upstream/main (076d19650) into the base went through with no conflict, and the section merges only on a conflict.

## Thread lines (threads/1425.md, each re-checked at this head)

- PRRT_kwDOU1ac_M7JMfnq (bot) and PRRT_kwDOU1ac_M7JQY8j (maintainer), "Move plus Import as new leaves the original behind": fixed in an earlier round, still holds. The Move notes, for each source, the ids of the records that had that file. After the import is saved, each id is looked up again: a record the import purged keeps nothing, and a record still in the library with that file (a second surviving alias included) keeps the source. This commit only widens "has that file" to hard links (below). Tests a_move_as_new_removes_the_source_of_the_trashed_photo_it_replaces, a_move_as_new_keeps_a_source_a_surviving_alias_uses and a_move_as_new_keeps_a_source_a_live_record_still_uses_when_it_replaces_a_trashed_one pass.
- PRRT_kwDOU1ac_M7JMfnr (bot) and PRRT_kwDOU1ac_M7JQY8m (maintainer), "Shift-click skips Recently Deleted files": fixed in an earlier round, not touched here. A range passes over only content duplicates that would be imported anyway. Under "Leave them" it ticks Recently Deleted files, as main does (ui-egui test a_range_passes_over_only_the_files_that_would_be_imported_anyway).
- PRRT_kwDOU1ac_M7JMfnv (bot) and PRRT_kwDOU1ac_M7JQY8p (maintainer), "tooltip says in the library for a trashed match": fixed in an earlier round, not touched here. The tooltip reads the matched photo's deleted flag, the same flag the badge reads.
- PRRT_kwDOU1ac_M7JMfnw (bot) and PRRT_kwDOU1ac_M7JQY8o (maintainer), "headless Import Anyway counts a trashed browsed record": fixed in an earlier round, not touched here. Every content lookup (review, job, commit, catalog-import recheck) leaves browsed records out through one filter; the Fresh trash match stays separate.
- The maintainer's earlier stale-digest point (a second record of one file through another path): the last open form, a hard link, is closed by this commit (review finding 1 of d8).
- REVIEW: claude/report-1425-d8-review, finding 1 (hard links) and its four nits are the task of this commit. Each is answered below.

## Root cause

Symptom (d8 review finding 1): /card/h.png is a hard link of library photo /lib/a.png. The review offers h.png as a content duplicate that can be ticked, and library.import with importAnyway:[h.png] makes a second record of the same file. The same happens with two names of one new file in one import.
Why 1: KnownFiles::same_file found nothing for h.png. Evidence: d8 known.rs find() matched only by_key, the compare_key (canonical path) of each known file.
Why 2: a hard link has no path in common with its other name, so no canonical path joins them. Only the file's identity does (device and inode; volume and file id on Windows).
Why 3 (the decision): "which file is this" was answered with a third key beside main's. Main already tells files apart by identity in RestorePaths/RestoreIdentity (Restore's relink refusal, import/job.rs) and in OriginalGuard (originals.rs). d8 added KnownFiles with the weaker key. The next "why" leaves this code.
Other symptoms of the same cause:
- In the review and the import, a hard link of an earlier file of the same import, ticked or not. Without the tick it is skipped as a content copy instead of a path duplicate; ticked, it becomes a second record.
- A Move whose source is a hard link of a library photo whose stored digest is stale. Before the save, the source was noted as in use (d8: only by canonical path, so not noted). After the save, source_user in commit.rs compared by canonical path only. So even an identity-aware preparation would have been overruled after the save (shown by a test run during this step: the Move removed h.png while the lookup had it).
- Restore and Import Anyway disagreed: Restore refuses to relink onto a hard link of another photo's file, but Import Anyway accepted one.
Earlier rounds (d5 to d8) each added or reshaped one lookup of "is this file known" beside the text one. d8 merged them into one lookup, but under its own key. What they had in common: a file's identity was worked out per use instead of by the one type main has.
The fix makes the wrong state impossible by sharing the type, not by adding a check:
- main's RestoreIdentity moves to import/known.rs as FileIdentity, the one type. RestorePaths uses it unchanged in meaning, and KnownFiles uses it too.
- KnownFiles::find matches by canonical path, as before. For an asked file with more than one link (one stat, safe_file::has_multiple_links, the gate RestorePaths uses), it also matches by FileIdentity. The identity of every known file is read once per job, at the first such file; files noted later are read at the next one.
- known::one_file(a, b) is the same rule for two paths. source_user (the check after the save, on the window's thread) uses it, so the check before the save and the check after it tell files apart in the same way.
- A file with one link has no name but its spellings, so it asks nothing more than the one link count (tested: 20 lookups, 0 identities read).
- The Move's sources are looked up before the transfers run (note_sources_in_use, called from run_plan). In d8 it ran after them. But a Move places its file as a hard link on the same volume, so after the transfer every source has two links, and each one would have read identities. The probe found this (3 stats per source instead of 1). Before the transfers the answer is the same, because the library snapshot and the known files are the same.
Simpler designs considered:
- Identity for every lookup, without the link gate: one more stat per asked file and a stat of every known file. Rejected because the cost reaches ordinary re-imports for nothing.
- Identity in place of the canonical key: it can't replace it. On a file system without identities, FileIdentity is the resolved path, and symbolic links and `./` would still need the key.

## The Move and hard links (asked in the section)

A Move source that is a hard link of a library photo's file is KEPT, with a reason naming the photo. Removing it would lose nothing only if the photo's own name survives the Move. That holds today, because a library photo's own path is a path duplicate and never a Move source. But proving it at the removal would need a second rule ("the other name is not removed in this Move"), and a later change that let a photo's own path be moved would silently break it. Keeping is the one rule: a source that is a library photo's file stays.
Move of both names of one new file (x.png, more/y.png): x is imported and moved, and y is a path duplicate of x, so its name stays. The file keeps its y name, and the photo has its copy at the destination. Nothing is lost, in Add, Copy and Move, ticked or not (test a_hard_link_is_the_file_it_links).

## Neighbour list

- KnownFiles::find / same_file (review scan and job, every caller): changed (identity for files with more than one link).
- note_sources_in_use (Move in_use, thorough find): covered (reads find).
- source_user (commit, after the save, window's thread): changed (one_file).
- RestorePaths (Restore's relink refusal): changed type name only, same identity, same gate.
- OriginalGuard (originals.rs): not affected. It has its own same_file_strict for writes over originals, compares pairs found by name, and needs no table. Sharing it was not needed for one type of identity per lookup table.
- import_move::FileKeys / file_key: not affected (the canonical key, still asked first).
- Platforms: Unix dev+inode; Windows volume + 128-bit file id through crate::read_file::open_for_read + open_file_id (main's code, moved whole), and the resolved path where a volume gives no id (FAT, some shares). On FAT there are no hard links, so nothing is lost. A share with hard links but no ids is a documented limit, tested with the stand-in. wasm: has_multiple_links is true there, FileIdentity::of fails (no canonicalize), so it finds nothing (checked: wasm build).
- Searched the whole repository (cfg windows, macos and wasm32 included) for RestoreIdentity, KnownFiles::new, look_up_library and source_user: the only uses are import/job.rs, import/scan.rs, import/commit.rs and the new tests. originals.rs has an unrelated private FileIdentity (write-target state).
- Caches: KnownFiles lives per job (later batches reuse its identities, as they reuse its keys). Not stored, so not part of undo, the catalog or the render cache.
- CLI, control channel, MCP: through library.import / importPreview. The texts in specs.rs and mcp tools.rs now name hard links.
- Fails part way: an identity that can't be read matches nothing (the file is treated as before). source_user keeps the source when either file can't be looked at (unchanged).

## Nits of the d8 review

- Clone of the whole catalog per review: fixed. KnownFiles holds an Arc<Catalog>. The review passes its Arc, and the job wraps its snapshot once and hands the same Arc back (look_up_library returns it).
- Folders listed for an ordinary Move: kept, and the cost is stated in the PR text. Listing only the folders that can matter needs to know which library records are symbolic links under another name than their target, and that takes the same listing (OriginalGuard's resolve_symlinks lists every folder for the same reason). Measured below.
- Sentences too strong: the PR text now reads "A file the library has… under another path: a spelling, a link to it or its folder, a hard link", and it states the two limits (a stale digest under another path that isn't ticked; a share with hard links and no file ids).
- Tests of known.rs itself: added, crates/engine/src/import/known/tests.rs (5 tests).

## What changed

- crates/engine/src/import/known.rs: FileIdentity (main's RestoreIdentity, moved); one_file; KnownFiles holds Arc<Catalog>, reads identities for multi-link files (by_identity, identified, an identity function so tests can stand in a file system without identities); test counters.
- crates/engine/src/import/known/tests.rs (new): 5 tests.
- crates/engine/src/import/job.rs: RestoreIdentity removed, RestorePaths uses FileIdentity; look_up_library shares the snapshot as Arc; note_sources_in_use takes the batch's Place transfers and runs in run_plan before run_transfers (was after, on the placed items).
- crates/engine/src/import/scan.rs: passes the review's Arc (no clone).
- crates/engine/src/import/commit.rs: source_user through one_file.
- crates/engine/src/import/types.rs, cmd/library/specs.rs, crates/mcp/src/tools.rs: texts name hard links.
- crates/engine/src/tests/import.rs: a_hard_link_is_the_file_it_links (new); a_move_keeps_a_source_a_library_photo_uses_under_another_spelling gains the hard-link case.
- docs/whats-new.md: an Unreleased entry for the pull request (neighbouring features have one; the PR had none).

## Tests

New or extended:
- known::tests: a spelling and another file; library before earlier file, browsed and Fresh-trashed not counted; hard link of a library photo and of an earlier file, both orders, thorough or not, and with no identities (the stand-in: the hard link is another file, a `./` spelling is still found); a link made after the identities were read; a file with one link reads no identities.
- tests::import::a_hard_link_is_the_file_it_links: Add, Copy, Move × ticked or not. In the review and the import: a hard link of a library photo is a path duplicate naming it, and a hard link of an earlier file is a path duplicate of it. One record per file; every record's file is there; a Move of both names leaves the second name.
- tests::import::a_move_keeps_a_source_a_library_photo_uses_under_another_spelling: plus a hard link of a stale library photo, kept with a reason.
Without the fix: run. find() without the identity part and one_file without it (d8's behaviour), with the tests of this commit: 4 fail. They are known::tests::a_hard_link_is_the_file_it_links_under_any_name_and_not_on_a_volume_without_identities, known::tests::a_hard_link_made_after_the_identities_were_read_is_still_found, tests::import::a_hard_link_is_the_file_it_links and tests::import::a_move_keeps_a_source_a_library_photo_uses_under_another_spelling. The other 21 of that filter pass.
Half-right versions tried:
- Identity in the lookup but not after the save (source_user by path only): this was my own first version. It ran, and the Move test failed (h.png moved and removed).
- Move sources looked up after the transfers (where d8 did it): the tests pass, but the cost probe showed 3 stats per Move source instead of 1. Every source on the same volume looked multi-linked because of its own new destination link, which started an identity sweep of the library. Hence the lookup moved before the transfers (below).
- Identity only for thorough lookups (files ticked anyway and Move sources): by reading, the untouched cases of a_hard_link_is_the_file_it_links (ticked=false) and the review's assertions (the review never asks thoroughly) fail. Not run separately, to save a 10-minute build.
- No link gate (identities for every asked file): a_file_with_one_name_reads_no_identities fails, by its assertion (identities_read == 0). Not run separately.
- Identities read once and never again: a_hard_link_made_after_the_identities_were_read_is_still_found fails, by reading. Not run separately.

## Cost: disk calls of an ordinary import of 1,000 new files

Probe (local, not pushed): a library of 50 photos in 5 folders, then 1,000 new PNGs in one folder, imported with Add, Copy and Move (flat destination). Counted with strace -f -c over file-path system calls and getdents64, minus a run that only sets up.
- main (b51c8c56f, the PR's base): Add 15,026, Copy 42,030, Move 46,030.
- d8 behaviour (this branch with the identity part switched off): Move 46,065 (+35 over main: every library folder listed once, +12 getdents64, +17 readlink, +6 openat).
- this head: Add and Copy measured before the last change (which touches only Move): 15,027 and 42,031, i.e. main's counts. Move 47,065 (+1,035 over main, +1,000 over d8: one link-count stat per source).
- this head's first version, with the Move lookup after the transfers: Move 49,116 (+3,050 statx), now fixed.
Add and Copy ask the disk nothing more. A Move asks about each source and lists every library folder once (one job).

## Regression pass (this commit; inputs whose result now differs from d8)

- A file with more than one link that is asked about (content known, ticked anyway, or a Move source), whose other name is a library photo or an earlier file of the import: a path duplicate of it (was a content duplicate, or imported as a second record). Intended (finding 1).
- A Move source that is a hard link of a library photo: kept, with a reason (was removed after its verified copy). Intended and conservative (see above).
- Every file that is looked up (content known, ticked anyway, a Move source): one more stat, the link count. A file with more than one link also reads its identity, and the identity of every known file once per job (the library's records included: one stat each on Unix, one open each on Windows). After the save, a source in in_use whose key differs from a record's: one more stat and two identity reads per such record.
Checked unchanged: a file with one link, i.e. every ordinary file (no identity read: test); a file system without identities (resolved path: the stand-in test); a file whose identity can't be read (matches nothing); a library record that is a symbolic link (key, as d8); Restore's relink refusal (same identities, now one type).
Since main: d8's regression pass still holds, plus the lines above.

Outside reader's pass: the Move's "kept" reason for a hard link says "it is also the file of /lib/a.png in the library", which is true. The tooltip "Same file as … in the library" is true for a hard link. No new work on the window's thread except source_user (bounded by the in_use records).

## Follow-ups (not this issue)

- A file moved by an earlier batch of the same job is known by its source name only (KnownFiles notes the source; after the Move the name is gone). A later batch's other spelling or hard link of it is then not found, and Add would import it as a second record if it is ticked. This is d8's design and affects every spelling, not only hard links. Fix: note the destination of each committed Move transfer. import/job.rs note_sources_in_use / commit's finish_moves.
- A library photo with a stale digest met under another path and not ticked is still added as a second record (job.rs, the lookup is gated on known content). Same on main.
- From d8: undo of a Move with Import as new brings back a purged record whose file the Move removed (same on main).
- Where this meets #7030 (Move worker): as d8 said, and the worker's last check before removing a source should use known::one_file (not only file_key), so a hard link stays told apart in the same way.

## Checks

Run (Linux, RUST_TEST_THREADS=2):
- cargo fmt --all --check: pass.
- lightcraft-engine lib tests filtered import, import_move, sync, missing, merge, reload, convert: 1007 passed, 0 failed, 1 ignored. After that run, one edit: known.rs's `#[path]` attribute dropped for a plain `mod tests;` (same file) and a doc comment rewrapped. Clippy --tests compiled that edit; the tests were not run again after it.
- Targeted after the last code change (the Move lookup moved): known::tests, hard_link, a_later_spelling, a_move_, a_restore_never, telling_files_apart, import_anyway_never: 39 passed.
- lightcraft-mcp lib tests: 116 passed, 1 ignored.
- lightcraft-ui-egui lib tests dialogs::import: 51 passed.
- cargo clippy -p lightcraft-engine -p lightcraft-mcp -p lightcraft-ui-egui --lib --tests -D warnings: only main's known clippy::drop_non_drop errors in ui-egui test files (none in files changed here). With -A clippy::drop_non_drop: pass.
- cargo xtask wasm (wasm32-unknown-unknown check, with the web app): pass. 14 warnings, all in lightcraft-ui-egui, which this commit doesn't touch.
- Revert run and disk-call probe: above.
Not run: cargo xtask ci, the full engine and ui-egui suites, Windows and macOS (file ids, case-insensitive volumes), a share without file ids (only the stand-in).

## Pull request

Title: Import review: say what a duplicate matches and let a content duplicate be imported anyway

Fixes #1401

The import review now says what each duplicate matches: a library photo's file, its content, or an earlier file in this import. A content duplicate can be ticked and imported anyway.

- A file imported anyway gets its own content key (`<digest>:dup<id>`), so it isn't mistaken for the first copy. Everything that matches bytes compares the base digest: Find Missing Photos, relocation, Relink, Reload, Synchronize Folder, merges, cross-batch matches, a catalog import and the lens lookup. So moving a copy imported anyway and relinking it to the same bytes keeps its names.
- One file is one file under any path that reaches it: `./`, `..`, a link to it or to its folder, or a hard link. The review and the import tell files apart by the file itself, in one lookup of the library's photos and the files of the import met so far. The key is the resolved path, and for a file with more than one link also its identity on disk (device and inode; volume and file id on Windows). That identity is the same one Restore already uses to refuse a relink onto another photo's file. A file the library has, or that a path named earlier in the same import already is, is a path duplicate. It is never imported anyway, and the review doesn't let it be ticked. The first path stands for the file.
- Import as new over a photo in Recently Deleted replaces every trashed record with that content. A Local import of a browsed photo keeps its in-place behaviour. A browsed photo imported in the same batch as an identical file ticked to import anyway counts as that file's original, and a browsed photo in Recently Deleted makes no file a copy.
- A Move never removes a source that a library photo uses, whether through a link to the file or its folder or through a hard link. The photos that use each source are found before the files are transferred, off the window's thread. After the import is saved, each one is looked up again and the file is told apart the same way. So a photo in Recently Deleted that "Import as new" replaced no longer keeps its file, while any photo still in the library with that file does. When this can't be told, the source stays. The reason names the photo and says when it is in Recently Deleted. A Restore never points a photo at another path of a file the same Move removes. A Move of two hard links of one new file moves it once and leaves the other name.
- Where photos share content, a live photo is matched before one in Recently Deleted, and an original before a copy, the same way in the review and the import.
- `library.import` and the MCP import helper accept `importAnyway`.
- The review's photo cells can be reached with Tab and ticked with Space or Enter. Their accessible names include the badge, and cells that can't be imported are not Tab stops. A Shift-click range ticks every file a click would tick except duplicates by content that would be imported anyway. Files in Recently Deleted are ticked as before.
- A duplicate's tooltip says what it matches: the same file or the same content, in the library, in Recently Deleted, or earlier in this import.

Cost: an ordinary Add or Copy of new files asks the disk nothing more. Measured on 1,000 new files: the same file calls as main. Only files whose content is already known, files ticked to import anyway, and a Move's sources are looked up. Each folder involved is looked at once, never once per file, and a file with one link reads no identity. A Move lists every folder of the library once per import, because a library photo kept as a symbolic link under another name can be any source's file. Measured on 1,000 new files into a library of 5 folders: main 46,030 file calls, this pull request 47,065 (one more stat per source, and each library folder listed once).

Known limits: a library photo whose stored content is out of date, met under another path and not ticked, is still added as a second photo (as before this change). On a share that has hard links but gives no file ids, a hard link can't be told from another file.

Checks: fmt; clippy (engine, mcp and ui-egui, lib and tests; ui-egui test files have main's drop_non_drop lints); the engine import, move, sync, missing, merge, reload and convert tests; mcp tests; import-dialog tests; wasm. Not run: the full ui-egui suite, Windows and macOS.

