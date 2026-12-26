# 5352-r2: Auto Import re-imports deleted photos at every launch (rework after review)

Branch: claude/5352-r2
Head: 846826ea805ad5a7f94c86d2de25dcdc1a2b8d4c (one commit)
Base: ed55d2f8db8de307cd97dbfdbf71604045f237b2 (upstream/main, "Merge #6973 into main")
Replaces claude/5352-fix (7c703ff74); settles the findings on claude/report-5352-review.

## Recheck
Still present on upstream/main: library.autoImportScan skips only catalog paths and the in-memory
Session::auto_import_seen. No later commit on main touches this. Open upstream PRs not checked (this session's
GitHub access does not cover storytold/lightcraft).

## Root cause
Nothing records which files of the watched folder the library has taken. A copy's source is never a catalog path,
and a photo removed with Empty Recently Deleted leaves no trace, so at every launch the whole folder is read again
and photos deleted for good come back. A small persistent record is needed. (Unchanged from the first round.)

## What changed versus claude/5352-fix
The first round's record (prefs.json autoImported: path -> size, modification time) stays. Fixed per the review:
1. (High) A file counts as taken only once its import commits. The scan's watchBatch reservation, until now
   copy-only, is used for add mode too (import_params allows it for add and copy), and WatchBatch::stage reports
   for each finished source whether it was PreparedItem::Ready. complete_watched_copies (after the catalog commit)
   records only those. Nothing is recorded at scan time except paths the catalog already holds in place.
2. (High, second half) A probe failure, a duplicate, an UnverifiedDngPath and an unsupported file are done only for
   the session (auto_import_seen), looked at again at the next launch, as on main.
3. (Medium) A partial listing no longer drops records: a record missing from a non-empty listing is dropped only
   when symlink_metadata says NotFound, and only for paths directly in the current watched folder (fixes the A/B/A
   nit; other folders' records wait). An empty listing still drops nothing.
4. (Medium) A coarse or shifted time no longer invalidates a record (same_file in cmd/library/import.rs): with equal
   size, times within 2 s are the same file, and so are whole-second times that differ by whole quarter hours
   (within 2 s, up to 26 h): a FAT drive after a DST change or in another time zone. A time one side lacks (a
   two-element caller listing) is not compared. Any other time change is a new arrival (looked at again).
5. (Medium, write rate) Commits only mark the record unsaved; prefs.json is written once the import is over
   (finish_auto_import when no reservation is left) or by the next scan with no import running, not per batch of 8.
   Any other prefs save also writes it. The size of prefs.json is unchanged (see follow-ups).
6. Nit: finish_auto_import drops the stamps of reservations it releases.
7. Docs: What's New says undo counts as deleting, that interrupted / unreadable / duplicate files are looked at
   again, and that an older version saving prefs.json forgets the record. Command help updated.

## Tests
- New: tests::import::auto_import_remembers_only_committed_photos_and_keeps_records_through_doubtful_listings (add
  and copy mode): import handed off with start:false and never run, reopen -> imported; an unreadable file is not
  recorded; after delete for good: a listing missing the file, a listing with the time moved by 1 h and one moved by
  1 s keep the record across reopen and the photo stays deleted; a 7 s change -> imported again.
- Fails with the engine source of claude/5352-fix (at the interrupted-import assertion). Also run against three
  single reversions of this change, each fails: prune on listing only (partial-listing check), exact stamp compare
  (stays-deleted check), record every staged item (failed-probe check).
- The first round's test (deleted for good stays deleted after restart; put back / replaced -> imported) still
  passes, and fails on upstream/main (shown in round 1).

## Checks
Ran (RUST_TEST_THREADS=2): cargo fmt --all --check; cargo clippy -p lightcraft-engine --all-targets -D warnings;
cargo test -p lightcraft-engine --lib (4170 passed, 12 ignored); cargo test -p lightcraft-engine --lib auto_import
(18 passed, run 3 times).
cargo clippy -p lightcraft-ui-egui --lib -D warnings; cargo test -p lightcraft-ui-egui --lib auto_import (15 passed);
cargo check --target wasm32-unknown-unknown -p lightcraft-engine (ok; warnings only in files this change doesn't touch).
Note: one full engine run used a stale build (a file restored with its old time after a mutation check); it was
rebuilt and rerun, and the numbers above are from the correct build.
Not run: cargo xtask ci (full or --quick), clippy --all-targets for lightcraft-ui-egui, the full ui-egui suite
(memory), the web app build, xtask layers/assets/parity, real FAT / network-share / Windows / macOS runs.

## Follow-ups
- prefs.json still holds the record: about 120 bytes per file, rewritten by every preference save. A watched folder
  of 50,000 files makes prefs.json about 6 MB. Moving it to its own library file (written once per import) needs
  the library's file list, blocked-read and backup handling: its own change (crates/engine/src/library.rs
  save_prefs).
- A caller of library.autoImportScan with start:false that never runs the returned import leaves its reservation
  held for the session; those files wait until the next launch, and the deferred record write waits for another
  prefs save (crates/engine/src/import/watch.rs finish_auto_import). Same as copy mode before.
- Same size and a time differing by whole quarter hours (within 2 s) is taken as the same file: a camera that
  reuses a name with a byte-identical size (uncompressed raw) exactly that far apart would be passed over. Confirming
  by content hash would need the hash in the record and a read on doubt (cmd/library/import.rs same_file).
- A record whose path stat fails with another error than NotFound (permission) is kept and stat'ed at each scan
  until it is gone.

## Draft PR
Title: Auto Import: don't re-import photos deleted from the library after a restart

Body:
Fixes #5352

Auto Import knew which files of the watched folder it had already taken only for the current session and through
the catalog's file paths. A copy's source is not a catalog path, and a photo removed with Empty Recently Deleted
leaves no trace, so at every launch the whole folder was read again and photos deleted for good came back.

The library now records each file Auto Import took, with its size and modification time, in prefs.json
(autoImported). A recorded file is passed over without being read.

- A file is recorded only after its import commits. Add mode now uses the scan's reservation, as copy mode does, so
  a quit, crash or cancel before the commit leaves the file to be imported at the next launch. Files that could not
  be read, duplicates and unsupported files are skipped for the session only, as before.
- A record is forgotten only when its file is gone (the file system says not found), so a listing that misses
  entries or a share that drops does not bring deleted photos back. Only records of the watched folder are checked.
- The same name with another size, or a time change no file system explains, is a new arrival. A 2 s difference or
  a whole quarter-hour shift of whole-second times (FAT local time after a daylight-saving change) is not.
- The record is written once an import is over, not after every batch.

Libraries from earlier versions start recording at the first scan, so a photo deleted for good before that can come
back once. Undoing an Auto Import leaves the file recorded, so it is not imported again on its own; What's New says
so.

Tests: a new engine test covers an interrupted import, an unreadable file, a partial listing and shifted times in
add and copy mode; it fails without these changes. The existing test for photos deleted for good fails on main.

Checks: cargo fmt --check; clippy -D warnings for lightcraft-engine (all targets) and lightcraft-ui-egui (lib); lightcraft-engine lib tests; lightcraft-ui-egui lib auto_import tests; engine wasm check. Not run: cargo xtask ci, the full ui-egui suite, the web build, real FAT or network-share runs.
