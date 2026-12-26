# 7030-d2 report

Branch: claude/7030-d2, head 19e1bd87feabf79958f02f5c6285ccad48ae19bd, one commit on claude/7030-d1 (base a2f0023912bb9e7b1fc19809da91dffd5bb0c159).

## Root causes
- Review finding 1: "another photo uses this original" was decided by name. The UI took the claim only for a path
  equal (lower-cased) to a waiting original, and the worker compared exact or canonicalized names. A folder link,
  a second mount, or a case-insensitive card (a name in another case for the same file) got past both: the change
  committed without the claim and the worker could unlink a file a photo now uses.
- Looking deeper: d1 reported every addition to the Move worker, including the import's own copies. The desktop
  commits every batch ready in a tick into one cleanup, so a second batch's own additions landed in the first batch's
  feed and marked its own photos "changed": their originals were kept (safe, but a Move left files behind).
- Close did not retire the claim (switch did); the switch left the old library's feeds and waiting sets in place.

## What changed
- Worker (commit.rs MoveFiles::run): each reported path is looked at with the claim released (through links,
  FileId::followed). Under the claim, the original is kept if any reported file is the same file as the original
  (the link itself or the file it leads to), or if any reported file could not be looked at. Name equality still
  keeps it too. Canonicalize of reported paths is replaced by the identity read.
- UI (MoveWaiting): holds the case-folded file names of waiting originals. Any AddPhoto, Relink, SetFile, restore or
  promotion whose file has such a name, in any folder, takes the claim. Excluded: `placing`, the copies the committing
  batch itself wrote (stored path differs from the source path), set only around commit_batch's commit. Those copies
  are also not reported to the Move workers (a new file is no one's original).
- import_move.rs: FileId::followed; Stamp gains the creation time on non-Unix (review nit).
- library.rs: close_library marks the claim retired when it can take it (try_lock; a worker holding it finishes the
  one original it already checked), replaces it, and clears the feeds. The switch clears the old library's feeds and
  waiting sets (Session::forget_cleanup_feeds). Retired message: "the library was closed, or another library was opened".
- whats-new: aliases, close, "a file of the same name".

## Tests (engine, tests/import_move.rs)
- a_relink_or_addition_through_a_linked_folder_keeps_the_original (Unix): with the claim held, a relink of an
  unrelated photo and a Local import, both through a symlinked card folder, are refused; once committed the worker
  keeps that original. Fails with the old full-path name rule (relink accepted while held) and with the identity
  check removed (original deleted).
- a_name_in_another_case_for_the_same_file_keeps_the_original (Unix; a hard link A.PNG simulates the case-insensitive
  volume): refused while held, then the worker keeps a.png. Fails with the identity check removed.
- a_later_batch_named_like_a_waiting_original_commits_while_the_claim_is_held: a later Move batch whose copy is named
  A.png commits while the claim is held; all originals go. Fails without the `placing` exclusion.
- batches_committed_together_remove_every_original: two batches into one cleanup, all originals go. Fails with
  additions of the batch's own copies reported (d1 behaviour).
- closing_the_library_keeps_the_originals_a_worker_holds: a worker holding the claim across close keeps both
  originals. Fails without the close change.
- Reverts were run in two builds (R1 name rule + R4 report + R5 close; R2 identity + R3 placing); every new test
  failed under its revert, all pass with the fixes.

## Checks
- Ran: cargo fmt; cargo clippy -p lightcraft-engine --all-targets -D warnings (clean); cargo test -p lightcraft-engine
  --lib tests::import_move (48 passed, 1 ignored); full cargo test -p lightcraft-engine --lib at RUST_TEST_THREADS=2
  (4188 passed, 12 ignored); cargo check --target wasm32-unknown-unknown -p lightcraft-engine (passes).
- Not run: ui-egui clippy/tests (no ui-egui file changed), engine integration tests, cargo xtask ci, layers/assets/parity,
  Windows/macOS builds (the non-Unix Stamp field compiles only by reading), real exFAT/network/slow drives.

## Uncertain, the original stays (or the change waits)
- Without inode numbers (non-Unix) the identity is size plus modification time: two different files that share both
  count as the same, so the original stays.
- A reported file that can't be looked at (gone, unplugged, no permission) keeps every remaining original of that
  worker.
- A later batch that restores or promotes a photo whose file has a waiting original's name, or purges a waiting photo,
  still takes the claim and can fail with "try again".
- Close while the worker holds the claim does not wait: that worker finishes the original it already checked under
  the claim; the rest stay.
- Still path-based between the recheck and the unlink.

## Follow-ups (unchanged here, as briefed)
- Trash worker does not take the claim (commit.rs MoveFiles::run, thread PRRT_kwDOU1ac_M7JGWe2).
- Source sidecars: import_move.rs finish_sidecars compares then unlinks with no identity recheck.

## Reply lines
- PRRT_kwDOU1ac_M7JGWez: Done. The original, its copy and its backup are stamped (file identity, size, modification
  time, plus status change time on Unix or creation time elsewhere) around each comparison and checked again under the
  claim right before the unlink; any difference keeps the original. Removal is still by path, so this narrows the
  window rather than closing it.
- PRRT_kwDOU1ac_M7JGWe2: Not in this PR. Trash still does not take the claim. The recheck now keeps the original when
  the copy was moved to the Trash before it; only the moment between the recheck and the unlink is left. Tracked as a
  follow-up.
- PRRT_kwDOU1ac_M7JGWe4: Done. Additions, relinks, renames, restores and promotions are reported to the Move worker,
  which compares each reported file with the original by file identity (through links); the same file, or one it can't
  look at, keeps the original. On the UI side any such change whose file has a waiting original's name (any folder, any
  case) waits for the claim; the copies the import itself just wrote do not, so unrelated and the import's own
  additions commit without waiting.
- PRRT_kwDOU1ac_M7JGWe7: Done. The switch takes the claim with try_lock: while a worker holds it the switch is refused
  with "try again" (the UI never waits); otherwise it marks the claim retired under the lock before replacing it, and
  the worker checks the mark under the claim. Closing the library retires it the same way (without refusing: a worker
  holding it finishes only the original it already checked).
- PRRT_kwDOU1ac_M7JGWe-: Done. The Move worker reads the activity's own cancel flag (plus the task's drop flag) before
  each original and again under the claim right before the unlink; a cancel seen in the tick where the import ends
  still counts as a cancel.
- PRRT_kwDOU1ac_M7JHsoQ: Done. Restores and promotions of other photos take no claim, and neither do the copies a later
  batch adds, even when named like a waiting original; batches committed in the same tick no longer keep each other's
  originals. Test: a later batch that restores a deleted duplicate, an import that promotes a browsed photo, and a
  later batch with a same-named copy all commit while the claim is held. Still waiting ("try again"): a later batch
  that restores, promotes or purges a photo whose file might be a waiting original.
- PRRT_kwDOU1ac_M7JHsoR: Done, with the same recheck as the first thread: copy and backup identity, size and times are
  checked under the claim right before the unlink. Test files_that_change_after_the_comparison_keep_the_original
  removes or replaces the copy, removes the backup, or replaces the original while the worker waits; each keeps the
  original.

REVIEW: Originals are rechecked right before removal; whether another photo uses one is decided by file identity, so
links, other mounts and case-insensitive cards keep it; only changes that might need a waiting original wait for the
claim; cancel, opening another library and closing the library keep the originals not yet removed.

## Draft PR
Title: Compare moved originals on a worker, not the UI thread (#5353)

Body:

An import with Move compared each original with its copy (and its backup) on the UI thread before removing it, so
large raws on a slow card or a network drive froze the window. The comparison and the removal now run on a background
worker after the batch is committed and the library saved.

What the worker does, for each original:
- Compares the copy, and the backup when one was requested, with the original byte for byte. Each file is stamped
  (identity, size, modification time, plus status change time on Unix or creation time elsewhere) before and after its
  comparison; a change during it keeps the original.
- Takes the library's claim, reads the changes the library made since the commit, and keeps the original if its photo
  was undone, removed, relinked or renamed, or if another photo was given the same file. "The same file" is decided by
  file identity (through links), so a linked folder, another mount or a name in another case is caught; a file it
  cannot look at also keeps the original.
- Right before the unlink, under the claim, checks the original, copy and backup again against their stamps; any
  difference keeps the original. Removal is by path, so this narrows the window rather than closing it.
- Stops before the next original when the import is cancelled (the activity's own cancel flag), when the library is
  closed or another one is opened (the claim is marked retired), or when the app quits.
Every original that stays is listed in the import report with the reason.

The claim and the UI:
- Only a change that takes a waiting photo away, or gives a photo a file with a waiting original's name (any folder,
  any case), waits for the claim. The UI never blocks on it: such a change, and opening another library, ask you to
  try again in a moment while the worker is removing an original. The copies an import writes, restores and
  promotions of other photos commit without waiting, so the import's own later batches do not fail.
- Closing the library retires the claim; a worker that holds it at that moment finishes only the original it already
  checked.

Not covered:
- The Trash worker does not take the claim; a copy moved to the Trash between the final recheck and the unlink is not
  caught (one moved earlier is).
- Source sidecars are still compared and then removed without an identity recheck.
- On systems without inode numbers the file identity is size plus modification time, so two different files with
  both equal are treated as the same (the original stays).
- A later batch that restores, promotes or purges a photo whose file might be a waiting original still waits for the
  claim and can fail with "try again".

Tests: engine tests in crates/engine/src/tests/import_move.rs cover the worker on every way out (cancel, changed or
missing copy, missing backup, quit, closed session), undo, removal and relink before the worker, another photo
relinked or added for an original (directly, through a linked folder, and by a name in another case), files changed
after the comparison, a poisoned claim, a held claim during a later batch that restores, promotes or adds a
same-named copy, batches committed together, opening another library and closing the library while a worker holds
the claim. ui-egui move_cancel_tests cover the cancel flag and a cancel seen in the last tick. Each new test fails
without its fix.

Checks run: cargo fmt; clippy -D warnings --all-targets for lightcraft-engine; the full lightcraft-engine lib suite;
cargo check for wasm32 of lightcraft-engine; in the earlier step also the ui-egui move_cancel_tests and kept_profile_tests. Not run: the full ui-egui suite, engine integration tests, cargo xtask ci, Windows and macOS builds, and real
exFAT, network or slow drives.

Fixes #5353
