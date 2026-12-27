# 7030-d4 report

Branch: claude/7030-d4, head c46a6751319416dd4f2168e074e3e55ff4dee47b, one commit on claude/7030-d3 (base 3ee9980d2cea3ad664d676d4dcf4bc1fa784ffb5).
PR merge base with upstream main: 1052e8cf2 (main not merged in, as briefed).

## Root causes
- Finding 1: the worker kept every remaining original when any reported file could not be looked at, whatever the
  reason. A file that is not there (NotFound) leads to no file, so it can be no existing original, except by name
  (the original's drive may be the one that is missing under another mount point).
- Finding 2: the import's own commit could fail on a claim a worker holds for a moment. A later batch that restores a
  deleted duplicate by relinking it to the incoming file (or promotes or purges) needed the claim, got "try again",
  and its copies were rolled back. The deeper cause: the import took the claim per catalog change, at the last step,
  after the batch was built, when the batch can no longer be handed back.
- Nit: close_library marked the claim retired only when it could take it; the retired mark lived inside the mutex.

## What changed
- lib.rs: the claim is now `CleanupClaim` (a `Mutex<()>` plus an atomic `retired`). close_library retires it without
  taking it; open_library still refuses while it is held, then retires it. Workers (Move, duplicate cleanup) check
  `retired()` once they hold the lock. `Session::cleanup_claim_held`: while set, apply_through takes no claim of its own.
- commit.rs: `try_commit_batch` takes the claim with try_lock before it touches anything and holds it through the whole
  batch (check_promotions, ops, commit, save, the Move hand-over); while a worker holds it, it hands the Prepared back
  untouched (`BatchCommit::Busy`). `commit_batch` (CLI, MCP, headless, sync, the other library's catalog import) retries
  for up to 2 s (2 ms sleeps), then fails as before and takes back what a Move placed. Person-driven changes (relink,
  rename, restore, removal, undo, library switch) keep the try_lock refusal; relink still takes the claim.
- commit.rs worker: `Reported` records whether the lookup ended in NotFound (one metadata call). A missing file keeps
  an original only by case-folded name (the same-name rule); any other lookup error keeps the original as before.
- commit.rs: `MoveWaiting::copies` holds each waiting photo's own copy path; a photo given that file (a virtual copy, a
  relink to it) takes no claim and is not reported (found in the regression pass, below).
- ui-egui task.rs: `Waiting` queue on the ImportTask. A Busy batch, and the batches after it, wait and go first on a
  later tick, in order; no new batches are fetched while some wait; the import is not finished while any wait. Dropped
  with the task (quit, replaced), it rolls back what a Move placed, as the import worker already does for unsent batches.
- whats-new: imports never fail for the claim; they wait their turn.

## Neighbour list
- Every caller of commit_batch/commit_prepared: ui-egui import task (changed: try_commit_batch, pending), engine
  commit_prepared (import command, library.browse, auto import scan via the command, sync.rs folder sync, the other-catalog import job, job.rs import): changed, bounded wait. Control channel library.import runs commit_prepared on the
  window's thread: covered by the bounded wait (at most 2 s, and only while a worker holds the claim; that command
  already reads and copies every file on that thread). wasm: the worker runs inline, the claim is never held; on Busy
  commit_batch fails at once (no Instant/sleep on wasm32).
- apply_through callers while the import holds the claim: the batch's own commit and its nested ops (covered by
  cleanup_claim_held); persist/flush, auto-written sidecars, finish_moves (no claim needed).
- Duplicate cleanup (RedundantCopy::finish): changed to the new retired check; it now also waits behind an import
  batch's commit (it blocks on its worker thread only).
- Move worker: changed (retired check, missing files). Trash worker: not affected (takes no claim; follow-up).
- open_library: changed (retire()); still refuses while held. close_library: changed (no lock).
- Undo/redo, delete/restore, remove, relink/rename/convert/find missing/folder moves, browse-only, promotion: unchanged
  rules (try again while held), except a virtual copy or relink to a waiting photo's own copy (changed: no claim).
- Cancel while a batch waits: covered (the batch still goes in, its files are in place; the Move worker reads the
  cancel and keeps the originals). Library switch while a batch waits: refused already (can_switch_library while
  app.import is set). Quit / task dropped: covered (rollback). Close library at quit: covered (retire without lock).
- Files written by older versions: nothing persisted changes.

## Tests (engine tests/import_move.rs, ui-egui move_cancel_tests)
New:
- a_missing_file_given_to_another_photo_keeps_only_the_original_of_its_name (the review's scratch scenario for finding
  1, plus a missing A.png that keeps a.png only).
- a_file_given_to_another_photo_that_cannot_be_looked_at_keeps_the_originals (Unix; a folder on the path is a file).
- a_later_batch_comes_back_while_a_worker_holds_the_claim_and_commits_after (the review's scratch scenario for finding
  2: Busy while held, catalog and files untouched, then restored=1, and the earlier originals still go).
- a_batch_waits_a_moment_for_a_workers_claim (commit_batch with the claim held 100 ms elsewhere).
- a_batch_gives_up_on_a_claim_held_throughout_and_takes_back_its_copies.
- closing_the_library_while_the_claim_is_held_retires_it.
- ui-egui: a_batch_held_back_by_a_workers_claim_goes_in_on_a_later_tick, a_dropped_import_takes_back_its_waiting_batch,
  a_cancel_while_a_batch_waits_adds_it_and_keeps_the_originals.
Changed (the d3 design let the import commit while the claim was held; the brief replaces that with waiting): four
tests that committed a later batch with the claim held throughout now have a worker hold it for a moment, check the
batch waits and commits, then run the earlier worker and still expect every original to go:
a_move_worker_removing_an_original_does_not_block_the_next_batch, a_later_batch_that_restores_or_promotes_..., 
a_later_batch_named_like_a_waiting_original_..., a_later_batch_restoring_to_its_own_copy_... (the last three renamed
from "..._commits_while_the_claim_is_held" to "..._waits_for_the_claim_and_keeps_no_original"). Their assertions on
the outcome (restored, promoted, originals removed) are unchanged. a_virtual_copy_of_a_just_moved_photo_... now makes
the copy while the claim is held (stricter).
Reverted and half-right runs (engine, three builds):
- A (the fixes reverted: any failed look keeps all; close retires only when the claim is free; no claim taken up
  front; no own-copy exemption): failed a_missing_file_..., closing_the_library_while_the_claim_is_held_retires_it,
  a_later_batch_comes_back_..., a_batch_waits_a_moment_..., a_batch_gives_up_..., a_virtual_copy_of_a_just_moved_photo_...
  (52 passed, 6 failed).
- B (half-right: every failed look counts as missing; no wait where nothing draws): failed
  a_file_given_to_another_photo_that_cannot_be_looked_at_..., a_batch_waits_a_moment_..., and the four adapted
  later-batch tests (52 passed, 6 failed).
- C (half-right: a missing file keeps no original even by name; giving up without taking the copies back): failed
  a_missing_file_..._keeps_only_the_original_of_its_name and a_batch_gives_up_..._takes_back_its_copies (56/2).
- ui-egui D (the window calls the waiting commit_batch, as before): all three new UI tests failed (5 passed, 3 failed).
- ui-egui E (Waiting dropped without taking back): a_dropped_import_takes_back_its_waiting_batch failed (7/1).
All pass with the fixes.

## Checks
- Ran on the pushed commit: cargo fmt --all --check (clean); cargo clippy -p lightcraft-engine --all-targets -D warnings
  (clean); cargo clippy -p lightcraft-ui-egui --lib -D warnings (clean); full cargo test -p lightcraft-engine --lib at
  RUST_TEST_THREADS=2 (4198 passed, 0 failed, 12 ignored); cargo test -p lightcraft-ui-egui --lib dialogs::import (46
  passed, incl. move_cancel_tests and kept_profile_tests); cargo check --target wasm32-unknown-unknown -p
  lightcraft-engine (passes; its warnings are in files this PR does not touch).
- clippy -p lightcraft-ui-egui --all-targets -D warnings fails only on clippy::drop_non_drop in untouched test files
  (pre-existing).
- Not run: the full ui-egui suite (runs out of memory here), engine integration tests, cargo xtask ci, layers/assets/
  parity, Windows/macOS builds, real FAT/exFAT/network/FUSE volumes, the desktop app by hand.

## Regression pass against main (whole PR diff)
Library changes main allows during or after a Move that are refused, delayed or answered differently now:
- Refused with "try again" only while the Move worker holds the claim (a moment per original): undo of the import,
  delete, remove or browse-only of a moved photo; any relink or rename of any photo (relink, folder rename/move, convert
  to DNG, find missing, folder sync relinks) while any original of the run waits; restore or promotion of a photo whose
  file has a waiting original's name; opening another library. Intended (the PR's guard).
- Delayed: every import batch while any cleanup worker holds the claim (window: next tick; command line, automation,
  control channel: up to 2 s, then "try again" with the copies taken back). Main failed an import batch outright while a
  duplicate cleanup held the claim, so this is no worse than main. Intended.
- Fixed here (not intended by the PR): a virtual copy of a just-moved photo was refused while the claim was held (its
  file has the original's name); now it takes no claim.
- The message for the claim changed from "Duplicate cleanup is in progress" to "An import is removing files...".
Originals main removed that stay now:
- Cancel after the photos are in; library closed, another opened, or app quit before the worker reaches them; the
  photo undone, removed or relinked first; copy or backup changed, missing or replaced after the comparison; another
  photo given the same file (identity), a file of the same name not differing in size or time, a missing file of the
  same name, or a file that cannot be looked at for a reason other than its absence; the worker not starting or
  panicking; the library changing 64 rounds in a row. All intended by the PR and the brief; each is listed in the
  import report with the reason.

## Uncertain
- A reported file that is missing when the worker looks at it but appears later (a share mounted afterwards under
  another name) is treated as no original for the rest of the run, unless it has the original's name.
- A command-line or automation import while a worker holds the claim for over 2 s (a very slow unlink) still fails
  with "try again"; the window's imports never do.
- The copy paths in MoveWaiting::copies are trusted for the run; if such a copy were replaced by a link to an original
  and a photo relinked to it, that relink would take no claim (the worker still compares it by identity once reported).

## Follow-ups (unchanged)
- Trash worker does not take the claim (commit.rs MoveFiles::run, thread PRRT_kwDOU1ac_M7JGWe2).
- Source sidecars: import_move.rs finish_sidecars compares then unlinks with no identity recheck.
- ui-egui clippy --all-targets fails on clippy::drop_non_drop in test files this PR does not touch
  (widgets/icon_button_tests.rs:191 and others); pre-existing with toolchain 1.98.

## Reply lines
- PRRT_kwDOU1ac_M7JGWez: Done. The original, its copy and its backup are stamped (file identity, size, modification
  time, plus status change time on Unix or creation time elsewhere) around each comparison and checked again under the
  claim right before the unlink; any difference keeps the original. Removal is still by path, so this narrows the
  window rather than closing it.
- PRRT_kwDOU1ac_M7JGWe2: Not in this PR. Trash still does not take the claim. The recheck keeps the original when the
  copy was moved to the Trash before it; only the moment between the recheck and the unlink is left. Tracked as a
  follow-up.
- PRRT_kwDOU1ac_M7JGWe4: Done. Additions, relinks, renames, restores and promotions are reported to the Move worker,
  which compares each reported file with the original by file identity (through links) and by file name: a file with
  the original's name counts as the same unless it is readable and differs in size or modification time. A file that
  is not there keeps only an original of its name; one that can't be looked at for another reason keeps the original.
  On the UI side, while an original waits, every relink and rename waits for the claim, and an addition or restore
  waits when its file has a waiting original's name; the copies of the waiting photos themselves never do.
- PRRT_kwDOU1ac_M7JGWe7: Done. Opening another library takes the claim with try_lock: while a worker holds it the
  switch is refused with "try again" (the UI never waits); otherwise it marks the claim retired. Closing the library
  marks it retired without waiting for it. A worker checks the mark each time it takes the claim, so none removes
  anything after either.
- PRRT_kwDOU1ac_M7JGWe-: Done. The Move worker reads the activity's own cancel flag (plus the task's drop flag) before
  each original and again under the claim right before the unlink; a cancel seen in the tick where the import ends
  still counts as a cancel.
- PRRT_kwDOU1ac_M7JHsoQ: Done. An import batch takes the claim before it starts and holds it through its own commit,
  so none of its changes (adds, restores to the incoming file, promotions, purges) can fail for it. While a worker
  holds the claim the batch is handed back untouched: the window commits it on a later frame (never waiting on its
  thread), the command line and automation wait up to 2 s. Nothing is rolled back unless the claim stays held past
  that wait. Tests: a later batch restoring a deleted duplicate whose file is gone comes back while the claim is held
  and commits after; a held-back batch in the window goes in on a later tick, is taken back if the import is
  dropped, and still goes in after a cancel.
- PRRT_kwDOU1ac_M7JHsoR: Done, with the same recheck as the first thread: copy and backup identity, size and times are
  checked under the claim right before the unlink. Test files_that_change_after_the_comparison_keep_the_original
  removes or replaces the copy, removes the backup, or replaces the original while the worker waits; each keeps the
  original.

REVIEW: Originals are compared and removed on a worker and rechecked right before removal; another photo's file keeps
an original by identity, by name unless it differs in size or time, or when it can't be looked at for a reason other
than being missing; changes that might need an original wait for the claim, and the import's own batches never fail
for it (the window holds them a frame, the command line waits a moment); cancel, quit, closing or switching the library
keep the originals not yet removed.

## What's New (docs/whats-new.md, final)
### Import with Move no longer freezes the window
- An import with **Move** compares each original with its copy, and with its backup copy, in the background before it
  removes the original. The window stays responsive while large raws on a slow card or a network drive are checked.
- While they are checked the import's row says **Removing the moved originals…**. ✕ there stops before the next
  original: the originals not reached stay where they were, and the photos use their copies.
- An original is still removed only after its copy, and its backup when there is one, read back the same, and only
  while its photo is in the open library with that copy. Undo of the import, removing or relinking the photo, or
  relinking or adding another photo with the original before then keeps the original, even through a linked folder,
  another mount or a name in another case; so does closing the library or opening another. The original, its copy
  and its backup are looked at again right before the original goes: if any of them was replaced, changed or removed
  since it was compared, the original stays.
- While an original is being removed, a change that might need it (opening another library, relinking or renaming
  any photo, restoring a photo whose file has the same name) asks you to try again in a moment. Imports never fail
  for it: their photos wait their turn and go in a moment later.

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
  is caught. A file that is not there counts only by its name; one that cannot be looked at for another reason (no
  permission, a drive not answering) keeps the original. A virtual copy of the photo itself does not.
- Right before the unlink, under the claim, checks the original, copy and backup again against their stamps; any
  difference keeps the original. Removal is by path, so this narrows the window rather than closing it.
- Stops before the next original when the import is cancelled (the activity's own cancel flag), when the library is
  closed or another one is opened (the claim is marked retired, without waiting for it), or when the app quits.
Every original that stays is listed in the import report with the reason.

The claim and the rest of the app:
- While an original waits, any relink or rename waits for the claim (a link of any name can lead to an original), and
  so does a change that takes a waiting photo away or restores or adds a photo with a file named like a waiting
  original (any folder, any case). The UI never blocks on it: such a change, and opening another library, ask you to
  try again in a moment while the worker is removing an original. A virtual copy of a moved photo does not wait.
- An import batch takes the claim before it starts and holds it through its own commit, so none of its changes fail
  for it. While a worker holds the claim, the window keeps the readied batch and commits it on a later frame (never
  waiting on its thread); the command line and automation wait up to 2 seconds. If the import is dropped (the app
  quits) while a batch waits, what the Move placed for it is taken back.

Not covered:
- An import that adds a photo through a differently named link to a waiting original is not held back by the claim;
  it can land between the worker's last look at the library and the unlink.
- The Trash worker does not take the claim; a copy moved to the Trash between the final recheck and the unlink is not
  caught (one moved earlier is).
- Source sidecars are still compared and then removed without an identity recheck.
- On systems without inode numbers the file identity is size plus modification time, and a file with the original's
  name, size and modification time counts as the same everywhere, so some originals stay that could have gone.
- A command-line or automation import while a worker holds the claim for more than 2 seconds still fails with "try
  again", and its copies are taken back.

Tests: engine tests in crates/engine/src/tests/import_move.rs cover the worker on every way out (cancel, changed or
missing copy, missing backup, quit, closed session), undo, removal and relink before the worker, another photo
relinked or added for an original (directly, through a linked folder, through a link of another name, by a name in
another case, and by a file with its name, size and time), a missing file given to another photo (keeps only the
original of its name) and one that cannot be looked at (keeps them all), a virtual copy of a moved photo, files changed
after the comparison, a poisoned claim, a later batch that waits for a held claim and then commits (restoring,
promoting, adding a same-named copy, restoring to its own copy), a batch that gives up on a claim held throughout and
takes back its copies, batches committed together, opening another library and closing the library while a worker
holds the claim. ui-egui move_cancel_tests cover the cancel flag, a cancel seen in the last tick, a batch held back by
a worker's claim that goes in on a later tick, a dropped import that takes back its waiting batch, and a cancel while a
batch waits. Each new test fails without its fix.

Checks run: cargo fmt; clippy -D warnings --all-targets for lightcraft-engine; clippy -D warnings for the
lightcraft-ui-egui library; the full lightcraft-engine lib suite; the ui-egui import dialog tests; cargo check for
wasm32 of lightcraft-engine. Not run: the full ui-egui suite, engine integration tests, cargo xtask ci, Windows and
macOS builds, and real exFAT, network or slow drives. clippy --all-targets for ui-egui fails on drop_non_drop in test
files this PR does not touch.

Fixes #5353
