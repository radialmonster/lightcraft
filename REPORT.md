# review-7030-d1: claude/7030-d1 last commit a2f002391 (PR #7030) against its parent 759a19987

Verdict: NOT CLEAN (one medium finding; the rest of the commit holds up)

## Findings

1. Medium, regression from narrowing the claim. crates/engine/src/lib.rs:1589 and :1598 (track_cleanup_ownership),
   with the worker's name-only match at crates/engine/src/import/commit.rs:1493 and :1512.
   In the parent, every Relink/SetFile took the claim, so it was published while the worker could not be between
   its last drain and the unlink. Now a Relink, SetFile or AddPhoto takes the claim only when its path matches a
   waiting original by exact name (lower-cased). A change that names the same file another way (a symlinked folder,
   a second mount or bind mount, /media vs /run/media) takes no claim and is published whenever it commits.
   Scenario: Move import from a card; while the worker holds the claim for IMG_0001.CR3 (recheck plus unlink on a
   slow card), the person relinks a missing older photo by picking the file through a symlinked path to the card,
   or a Local import scans the card through another mount. The op commits without waiting, its notice lands after
   the worker's last drain, the original is unlinked, and the new photo points at a deleted file. The author's
   report admits this ("the original can go"); the brief's rule is keep when in doubt, and the parent kept it.
   Related, same root: the worker compares names exactly (normalize_import_path lower-cases on Windows only), while
   MoveWaiting::names lower-cases. On a case-insensitive card volume where canonicalize does not fold case (exFAT
   or vfat on Linux), a photo added or relinked as img_0001.cr3 takes the claim and is reported, but the worker
   finds no match and still removes IMG_0001.CR3.
   Root-cause fix: decide "another photo uses this original" by file identity, not by name. The worker stats each
   reported path (FileId, already in import_move.rs) and compares with the original's Stamp, keeping on any match or
   stat failure. On the UI side, take the claim for any Relink/SetFile/AddPhoto whose file name (case-folded
   basename) matches a waiting original's, which is cheap, needs no I/O and catches folder-level aliases; the
   import's own later batches point at new library paths with other names in the common case, or exclude paths the
   import just placed. Test: a symlinked-folder relink (Unix) committed while the claim is held keeps the original.

## Nits
- crates/engine/src/import_move.rs:74 (non-Unix FileId and so Stamp): on Windows the recheck is size plus mtime only.
  A file swapped at the same name with the same size and a preserved mtime (sync tools, restore from a backup)
  passes. creation_time is stable in std and would add a signal (with NTFS name tunnelling it is not proof either).
  Keep-when-in-doubt is still met for every other change.
- crates/engine/src/library.rs:1224: the switch replaces cleanup_identity but leaves move_waiting, move_changes and
  cleanup_changes of the old library until an apply finds weak_count 0. Old photo ids and names can make a change in
  the new library take its (free) claim needlessly; harmless today, clearer to clear them at the switch.
- The PR text "Opening another library while an original is being removed is refused" holds only while the
  worker holds the claim (drain, recheck, unlink), not during the byte comparison; then the switch goes ahead and
  the worker keeps the rest ("another library was opened"). Both are safe; the text could say so.

## Review threads, checked against the code
- coderabbit import_move.rs:465 (identity before unlink): settled. Stamp (dev/ino, size, mtime, ctime on Unix) of
  original, copy and backup, taken around each comparison and rechecked in remove_source right before remove_file
  (import_move.rs remove_source). Path-based, as the reply says. Recheck test fails with the recheck disabled (run).
- autocraft commit.rs:1435 (no recheck under the claim): settled, same change; remove_source runs under `held`.
- autocraft lib.rs:1572 (later restore/promote batches fail): settled. SetDeleted{false}/SetLocal{false} of
  non-waiting photos take no claim; a purge of a waiting photo still can (listed by the author).
- coderabbit lib.rs:1575 (new references by AddPhoto): settled for exact names only; see finding 1.
- coderabbit library.rs:1209 (switch vs held claim): settled. try_lock refuses the switch on contention without
  blocking the UI; under the lock the claim is marked retired; worker and RedundantCopy check the mark under the
  claim. The lock is held across finish_sidecar_retries etc.; nothing there applies an op (no self-deadlock found).
- coderabbit task.rs:615 (cancel flag): settled. The worker reads run.cancel (same Arc as the activity's
  Cancel::Flag) plus the drop flag, before each original and again under the claim right before the unlink.
  task.run is always Some at take_moves (tick returns earlier otherwise).
- coderabbit commit.rs:1435 (Trash): not settled at the root, as the reply says. The recheck now keeps the
  original if Trash moved the copy before the recheck; only the recheck-to-unlink gap remains, and only for a
  photo the person is trashing. Fine as a follow-up.

Other paths looked at, no finding: hard-linked copies (same inode as the original; the stamp covers both); symlink
originals (link only is removed); copy or backup missing, truncated, replaced, on a drive that went away (stat
fails or stamp differs: kept); poisoned claim (recovered at all three sites); retired claim (kept); the 64-round
resolve loop (kept); undo/redo of the Move batch (id in `changed`: kept); restore from Recently Deleted of a photo
whose source is a waiting original (claim taken, reported: kept); cancel at each step; wasm path runs the worker
inline with the same stopped().

## Out of scope follow-ups
- Source sidecars removed without a recheck: crates/engine/src/import_move.rs finish_sidecars (main has the same
  compare-then-unlink); an XMP on the card edited between its comparison and its removal is lost.
- close_library (crates/engine/src/library.rs, fn close_library on main) does not retire cleanup_identity; a worker
  already holding it keeps removing after close. Only after a saved commit, so low risk.

## Checks
Ran: cargo fmt --check (clean); cargo clippy -p lightcraft-engine --all-targets -D warnings (clean);
cargo test -p lightcraft-engine --lib tests::import_move (43 passed, 1 ignored), also at RUST_TEST_THREADS=2 (same);
files_that_change_after_the_comparison_keep_the_original with the recheck in remove_source disabled (fails, so it
guards the fix).
Not run: ui-egui clippy and its move_cancel_tests, the other four new tests reverted, full engine suite, engine
integration tests, wasm check, cargo xtask ci, Windows/macOS, any real slow, exFAT or network volume.
