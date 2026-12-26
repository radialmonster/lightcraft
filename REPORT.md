# 7030-d3 report

Branch: claude/7030-d3, head 3ee9980d2cea3ad664d676d4dcf4bc1fa784ffb5, one commit on claude/7030-d2
(base 19e1bd87feabf79958f02f5c6285ccad48ae19bd). Done as briefed, nothing else.

## Root causes
- Finding 1: Relink/SetFile took the claim only when the new file's name matched a waiting original's name. A link of
  any other name (fav.png -> card/a.png, an 8.3 short name, another Unicode normalization) slipped past the claim and
  could commit inside the worker's window between its last look at the feed and the unlink.
- Finding 2: the worker matched other photos' files only by exact name or (dev, inode). A second mount of the same
  share (or a FUSE mount without stable inodes) gives the same file another identity.
- Nits: a virtual copy of a just-moved photo reports the photo's own copy, which matched the original by identity (hard
  link) or by size and time (non-Unix) and kept it; `placing` had no drop guard.

## What changed
- lib.rs track_cleanup_ownership: while any original waits, every Relink and SetFile takes the claim, unless its path
  is in `placing` (MoveWaiting::may_lead_to). AddPhoto and restores/promotions (SetDeleted/SetLocal false) stay by name.
- commit.rs: the batch's written files (`fresh`) move into TransferBatch and are collected in reconcile for every Ready
  item whose stored path differs from its source, so restores that relink to the batch's own copy or DNG
  (ready_duplicate relocate, restore_regenerated) are in `placing`. `placing` is set by a `Placing` drop guard around
  the commit.
- commit.rs worker: each reported file is looked at with the claim released (Reported: normalized path, case-folded
  name, followed identity, size and modification time). Under the claim the original is kept if a reported file has
  its name, its identity, or its case-folded file name unless it is readable and its size or modification time differs
  from the original's. Reported paths exactly equal to the photo's own placed copy are skipped.
- whats-new: relinking or renaming any photo waits; photos restored to the import's copies don't.

## Tests (engine, tests/import_move.rs)
- a_relink_through_a_link_of_another_name_waits_and_keeps_the_original (Unix): relink through fav.png -> card/a.png is
  refused while the claim is held; once committed the original stays.
- a_file_named_like_an_original_with_its_size_and_time_keeps_it: a separate file (stands in for another mount) with
  a.png's name, size and time keeps a.png; one named b.png with another modification time does not keep b.png.
- a_virtual_copy_of_a_just_moved_photo_does_not_keep_its_original: both originals go.
- a_later_batch_restoring_to_its_own_copy_commits_while_the_claim_is_held: a Copy-as-DNG import that restores a
  deleted photo to the DNG it just wrote commits while the claim is held; the Move's originals still go. (A Move batch
  cannot reach this: only Copy regenerates DNGs, and Move duplicates found before the copy relink to the card file.)
- Reverts, two builds: (relink-by-name + no own-copy skip) failed tests 1 and 3; (no same-name rule + restores not in
  `placing`) failed tests 2 and 4. All pass with the fixes.

## Checks
- Ran: cargo fmt --all --check; cargo clippy -p lightcraft-engine --all-targets -- -D warnings (clean); cargo test -p
  lightcraft-engine --lib tests::import_move (52 passed, 1 ignored); full cargo test -p lightcraft-engine --lib at
  RUST_TEST_THREADS=2 (4192 passed, 12 ignored); cargo check --target wasm32-unknown-unknown -p lightcraft-engine
  (passes; only warnings in files this commit does not touch).
- Not run: ui-egui clippy/tests (no ui-egui file changed), engine integration tests, cargo xtask ci, layers/assets/
  parity, Windows/macOS builds, real FAT/exFAT/network/FUSE volumes.

## Uncertain, the original stays (or the change waits)
- A reported file with the original's file name and the same size and time is treated as the same file even when it
  is not (the original stays).
- Any relink or rename (photo.relink, folder rename/move, convert, find missing) while a worker holds the claim asks to
  try again, not only same-named ones. So does a later batch that restores a deleted photo to a file other than its own
  copies (a duplicate found before the copy relinks to the incoming file), promotes or purges a photo whose file
  might be a waiting original.

## Follow-ups (unchanged)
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
  which compares each reported file with the original by file identity (through links) and by file name: a file with
  the original's name counts as the same unless it is readable and differs in size or modification time, and a file it
  can't look at keeps the original. On the UI side, while an original waits, every relink and rename waits for the
  claim (a link of any name can lead to an original), and an addition or restore waits when its file has a waiting
  original's name (any folder, any case). The copies the import itself just wrote, and restores to them, do not wait.
- PRRT_kwDOU1ac_M7JGWe7: Done. The switch takes the claim with try_lock: while a worker holds it the switch is refused
  with "try again" (the UI never waits); otherwise it marks the claim retired under the lock before replacing it, and
  the worker checks the mark under the claim. Closing the library retires it the same way (without refusing: a worker
  holding it finishes only the original it already checked).
- PRRT_kwDOU1ac_M7JGWe-: Done. The Move worker reads the activity's own cancel flag (plus the task's drop flag) before
  each original and again under the claim right before the unlink; a cancel seen in the tick where the import ends
  still counts as a cancel.
- PRRT_kwDOU1ac_M7JHsoQ: Done. Promotions and restores of other photos to files not named like a waiting original take
  no claim, nor do the copies a later batch adds (even when named like a waiting original) or restores to those
  copies; batches committed in the same tick no longer keep each other's originals. Tests: a later batch that
  restores a deleted duplicate, an import that promotes a browsed photo, a later batch with a same-named copy, and a
  batch that restores a deleted photo to the DNG it just wrote all commit while the claim is held. Still waiting
  ("try again"): any relink or rename, and a later batch that restores to a file other than its own copies, promotes
  or purges a photo whose file might be a waiting original.
- PRRT_kwDOU1ac_M7JHsoR: Done, with the same recheck as the first thread: copy and backup identity, size and times are
  checked under the claim right before the unlink. Test files_that_change_after_the_comparison_keep_the_original
  removes or replaces the copy, removes the backup, or replaces the original while the worker waits; each keeps the
  original.

REVIEW: Originals are rechecked right before removal; another photo's file keeps an original when it is the same file
by identity or has its name (unless it differs in size or time), so links, other mounts and case-insensitive cards are
caught; every relink waits for the claim while an original waits, additions by name, the import's own copies and
restores to them never; cancel, opening another library and closing the library keep the originals not yet removed.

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
  file identity (through links), and a file with the original's name counts as the same unless it can be read and
  differs in size or modification time; so a linked folder, another mount of the same share or a name in another case
  is caught. A file it cannot look at also keeps the original. A virtual copy of the photo itself, made meanwhile,
  does not.
- Right before the unlink, under the claim, checks the original, copy and backup again against their stamps; any
  difference keeps the original. Removal is by path, so this narrows the window rather than closing it.
- Stops before the next original when the import is cancelled (the activity's own cancel flag), when the library is
  closed or another one is opened (the claim is marked retired), or when the app quits.
Every original that stays is listed in the import report with the reason.

The claim and the UI:
- While an original waits, any relink or rename waits for the claim (a link of any name can lead to an original), and
  so does a change that takes a waiting photo away or adds or restores a photo with a file named like a waiting
  original (any folder, any case). The UI never blocks on it: such a change, and opening another library, ask you to
  try again in a moment while the worker is removing an original. The copies an import writes, and restores to those
  copies, commit without waiting, so the import's own later batches do not fail.
- Closing the library retires the claim; a worker that holds it at that moment finishes only the original it already
  checked.

Not covered:
- An import that adds a photo through a differently named link to a waiting original is not held back by the claim;
  it can land between the worker's last look at the library and the unlink.
- The Trash worker does not take the claim; a copy moved to the Trash between the final recheck and the unlink is not
  caught (one moved earlier is).
- Source sidecars are still compared and then removed without an identity recheck.
- On systems without inode numbers the file identity is size plus modification time, and a file with the original's
  name, size and modification time counts as the same everywhere, so some originals stay that could have gone.
- A later batch that restores a photo to a file other than its own copies, promotes or purges a photo whose file might
  be a waiting original still waits for the claim and can fail with "try again".

Tests: engine tests in crates/engine/src/tests/import_move.rs cover the worker on every way out (cancel, changed or
missing copy, missing backup, quit, closed session), undo, removal and relink before the worker, another photo
relinked or added for an original (directly, through a linked folder, through a link of another name, by a name in
another case, and by a file with its name, size and time), a virtual copy of a moved photo, files changed after the
comparison, a poisoned claim, a held claim during a later batch that restores, promotes, adds a same-named copy or
restores to its own copy, batches committed together, opening another library and closing the library while a worker
holds the claim. ui-egui move_cancel_tests cover the cancel flag and a cancel seen in the last tick. Each new test
fails without its fix.

Checks run: cargo fmt; clippy -D warnings --all-targets for lightcraft-engine; the full lightcraft-engine lib suite;
cargo check for wasm32 of lightcraft-engine; in an earlier step also the ui-egui move_cancel_tests and
kept_profile_tests. Not run: the full ui-egui suite, engine integration tests, cargo xtask ci, Windows and macOS
builds, and real exFAT, network or slow drives.

Fixes #5353
