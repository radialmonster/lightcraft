# 7030-d5 report

Branch: claude/7030-d5, head 4876d7f1c73a96ef7be962fa2b1f908903459e82, one commit on claude/7030-d4 (base c46a6751319416dd4f2168e074e3e55ff4dee47b).
PR merge base with upstream main: 1052e8cf2 (main not merged in, as briefed).

## Root causes (the d4 review's nits)
- Nit 2: commit_batch's bounded wait (2 s of 2 ms sleeps) ran on whatever thread called it. Two callers in this PR's
  reach run on the window's thread: the control channel's library.import (and library.autoImportScan with start)
  through import_with -> commit_prepared, and folder sync's import steps (SyncCommit::apply -> commit_prepared, called
  from poll_run every frame). Deeper: commit_prepared, after its commit, ran the batch's own Move removals
  (MoveFiles::run takes the claim with lock()) and duplicate cleanup (RedundantCopy::finish, lock()) on the same
  thread, so even with no sleep it could block behind the window import's Move worker. library.browse on native does
  not reach it: the app routes it to the background import task (menus/run.rs "library.browse" ->
  import::browse), which already holds batches back; on the web the claim is never held.
- Nit 3: no test for the order of held-back batches, none for the retired check in RedundantCopy::finish.
- Nit 4: the Move worker's catch_unwind covered MoveFiles::run as a whole and turned a panic into Err(n), dropping
  what the run had recorded; the originals already removed were counted as kept.
- Nit 1: the reply for PRRT_kwDOU1ac_M7JGWe7 and two doc comments said no original goes after the library closes;
  close_library retires the claim without taking it, so a worker that already holds it and passed its retired check
  still removes that one original.

## What changed
- Session::never_wait_for_claim (engine lib.rs), set by LightcraftApp::new: commands run on the window's thread.
- commit_prepared: with the flag set (and the claim not already held) it calls try_commit_prepared; Busy takes back
  what a Move placed and answers "try again" at once. Without it (CLI, MCP, headless, tests) it keeps the bounded
  wait. Why "try again" here: a control-channel request is answered from inside the command, there is no frame
  loop to hold the batch for; the import task and sync have one and use it.
- try_commit_prepared (new, pub, PreparedCommit): takes the claim with try_lock and holds it (HoldingClaim) through
  commit_batch_held and then the batch's own removals: MoveFiles::run_into(.., claim_held = true) and
  ImportCleanup::job_with(.., claim_held = true) take no claim of their own, so nothing on that thread waits. While a
  worker holds the claim the batch comes back untouched.
- SyncCommit::apply now returns Option<SyncStep>: with the flag set an import step uses try_commit_prepared and comes
  back on Busy. ui-egui sync.rs SyncRun::waiting holds it and the steps after it, in order; they go first on the next
  frame; the run does not end while any wait; a library switch drops them as before (apply refuses them). The
  engine's own synchronous folder.synchronize (sync.rs, used headless) keeps the bounded wait; if it ever ran with the
  flag set a held-back batch is taken back and reported as "try again" (no place to wait).
- MovesDone::checked + MoveFiles::run_into(.., &mut MovesDone): the window's worker (run_moves in task.rs) catches a
  panic around run_into and keeps what was recorded; originals not reached count as kept. MovesBack is now
  (MovesDone, unchecked).
- Docs: CleanupClaim and MoveFiles::library comments; What's New says an original whose removal is under way when the
  library closes still goes, and that the window never waits (browse/sync/import never fail for the claim, a change
  that might need an original asks to try again).

## Neighbour list
- commit_prepared callers: control channel library.import / autoImportScan(start) in the window (changed: no wait),
  library.import from CLI/MCP/headless (not affected: flag unset, bounded wait as before), job.rs import_with (same
  split), sync.rs SyncCommit (changed), the other-catalog import job in the window (flag set, so it would answer
  "try again" at once; not affected in practice because no claim holder can run then: the window refuses imports
  and browsing while the catalog import runs and refuses the catalog import while an import runs; control-channel
  imports finish their removals before they return), library.browse (native: not reached, goes through the import
  task; web: engine command, claim never held).
- try_commit_batch / ImportTask Waiting: unchanged (already held back).
- MoveFiles::run callers: tests and headless commit_prepared (unchanged behaviour), window worker (now run_into).
- RedundantCopy::finish / ImportCleanup::job: window import task's cleanup worker (unchanged, takes the claim on its
  thread), commit_prepared (window: under the held claim; headless: lock as before).
- apply_through inside the held commit: cleanup_claim_held makes it take no claim (as for try_commit_batch).
- Web (wasm32): flag set by the app; claim never held there, try_lock always succeeds.
- Undo/redo, library switch, quit while a sync step waits: undo/redo between frames is unchanged (the step is not in
  the catalog yet); switch: the step is refused and dropped with "another library was opened"; quit: SyncRun dropped,
  an Add-mode batch placed nothing. Cancel while a step waits: still committed, as every readied step is.
- Files written by older versions: nothing persisted changes.

## Tests
New, each failing without its fix (revert runs below):
- engine tests/import_move.rs an_import_on_the_windows_thread_does_not_wait_for_a_workers_claim (claim held on another
  thread for up to 800 ms: refused at once, copies taken back; then with the claim free the Move commits and removes
  its own originals under the claim it took).
- engine import/commit.rs tests a_redundant_copy_stays_once_the_library_was_closed (nit 3b).
- engine tests/sync.rs a_batch_held_back_by_a_workers_claim_comes_back_and_goes_in_later.
- ui-egui move_cancel_tests batches_held_back_go_in_in_the_order_they_were_readied (nit 3a: three batches wait, the
  third holds the first's picture; with DNG conversion on a duplicate whose photo is not in yet fails, so committing
  out of order fails it), a_panic_in_the_move_worker_counts_what_it_removed (nit 4),
  an_import_on_the_windows_thread_does_not_wait_for_a_workers_claim (app.run("library.import") while a worker holds
  the claim).
- ui-egui tests/sync.rs new_photos_held_back_by_a_workers_claim_go_in_on_a_later_frame.
Changed: the_move_worker_stops_on_the_imports_own_cancel reads the new MovesBack shape (same assertions plus
"nothing left unchecked").
Revert and half-right runs:
- Engine A (fixes reverted: no window branch in commit_prepared, sync always commit_prepared, no retired check in
  RedundantCopy): all three new engine tests failed (0/3).
- Engine B (half-right: the window path takes the claim but its removals lock again; sync drops a Busy step after
  taking it back): the sync test failed; the window import test deadlocked on its own claim (killed after 60 s).
- ui-egui C (the app does not set the flag; a caught panic discards the run's record): the panic test, the window
  import test and the sync UI test failed (47 passed, 3 failed).
- ui-egui D (held-back batches committed newest first; sync allowed to end while steps wait): batches_held_back_go_in_in_the_order_they_were_readied failed ("1 not readable": the duplicate in
  the last batch committed before its photo) and new_photos_held_back_by_a_workers_claim_go_in_on_a_later_frame failed.
- First version of the order test (no DNG conversion) still passed with the queue reversed (the duplicate is decided
  before the commit), so it was made stricter as above.
- Nit 1 is wording only (no behaviour change); no test.

## Checks
- Ran on the pushed commit: cargo fmt --all --check (clean); cargo clippy -p lightcraft-engine --all-targets -D warnings
  (clean); cargo clippy -p lightcraft-ui-egui --lib -D warnings (clean); cargo clippy -p lightcraft-ui-egui
  --all-targets -D warnings fails only on clippy::drop_non_drop in untouched test files (icon_button_tests.rs,
  tests_text_button.rs, date_picker/interaction_tests.rs, history_sdk_action_tests.rs, point_color_controls_tests.rs;
  pre-existing), none in files this PR changes; full cargo test -p lightcraft-engine --lib at RUST_TEST_THREADS=2
  (4201 passed, 0 failed, 12 ignored); ui-egui lib tests filtered dialogs::import and tests::sync at
  RUST_TEST_THREADS=2 (91 passed); cargo check --target wasm32-unknown-unknown for lightcraft-engine and
  lightcraft-ui-egui (both pass; the wasm target had to be added to this container first).
- Not run: the full ui-egui suite (runs out of memory here), engine integration tests, cargo xtask ci (and layers/
  assets/parity), Windows/macOS builds, real FAT/exFAT/network volumes, the desktop app by hand.

## Regression pass (whole PR diff vs main), additions for d5
- Inputs whose result differs from d4: an import run on the window's thread while a worker holds the claim (control
  channel library.import, autoImportScan with start) answers "try again" at once instead of waiting up to 2 s; a
  folder sync import step waits a frame instead of up to 2 s; a control-channel Move or Copy import now holds the
  claim during its own removals on the window thread (the window import's Move worker waits on its own thread
  meanwhile). Headless results are unchanged.
- vs main: main failed these at once only while a duplicate cleanup held the claim; now any worker holding it gives
  the same "try again" for the control channel, and sync no longer fails for it.

## Outside reader's pass over my diff
- UI-thread waits: grep of every lock()/sleep on the claim: MoveFiles::run_into and RedundantCopy::remove lock only
  when claim_held is false (worker threads, headless); commit_batch's sleep is reached only with the flag unset;
  open_library and apply_through use try_lock. The new sync UI test and the window import test run with the claim
  held by the test thread itself, so any lock() on the window thread would deadlock them; they pass.
- Success message after partial work: on Busy nothing is catalogued and Move placements are taken back; the reply
  is an error. A Copy import's copies stay at the destination, as for any failed commit (pre-existing, see
  follow-ups). The panic path now reports removed originals as moved and the rest as kept.
- State taken from "now": a held-back sync step commits with the run's own `now` and options, as before; its
  catalog checks (duplicates, promotions, held paths) run at commit time against the current catalog.
- A delayed job acting on something since reused: a held-back sync step is dropped if another library was opened
  (library identity check); the import task's held batches were already covered in d4.

## Follow-ups
- A Copy import refused with "try again" (control channel in the window, or headless after 2 s) leaves its copies at
  the destination (Prepared::rollback takes back only a Move's placements); a retry copies again under new names.
  commit.rs commit_prepared / import/job.rs Prepared::rollback.
- Unchanged from d4: Trash worker takes no claim; source sidecars unlinked without an identity recheck; ui-egui
  clippy --all-targets fails on drop_non_drop in untouched test files.

## Reply lines (final wording)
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
  While an original waits, every relink and rename takes the claim, and so does an addition or restore whose file has
  a waiting original's name (the copies of the waiting photos themselves never do); while a worker holds the claim
  such a change is refused with "try again" in the window, never waited for.
- PRRT_kwDOU1ac_M7JGWe7: Done. Opening another library takes the claim with try_lock: while a worker holds it the
  switch is refused with "try again" (the window never waits); otherwise it marks the claim retired. Closing the
  library marks it retired without waiting for it. A worker checks the mark each time it takes the claim, so none
  removes anything after either, except one original whose removal was already under way (the worker held the claim
  and had passed its check when the library closed): that one still goes; its photo's record and copy are saved.
- PRRT_kwDOU1ac_M7JGWe-: Done. The Move worker reads the activity's own cancel flag (plus the task's drop flag) before
  each original and again under the claim right before the unlink; a cancel seen in the tick where the import ends
  still counts as a cancel.
- PRRT_kwDOU1ac_M7JHsoQ: Done. An import batch takes the claim before it starts and holds it through its own commit,
  so none of its changes (adds, restores to the incoming file, promotions, purges) can fail for it. While a worker
  holds the claim, nothing on the window's thread waits for it: the import window keeps the readied batch and commits
  it on a later frame, and so does Synchronize Folder; an import asked through the control channel (which runs on the
  window's thread) answers "try again" at once, with what a Move placed taken back. The command line and headless
  automation wait up to 2 s, and only past that is the batch taken back. Tests: a later batch restoring a deleted
  duplicate whose file is gone comes back while the claim is held and commits after; a held-back batch in the window
  goes in on a later tick, in order with the batches after it, is taken back if the import is dropped, and still goes
  in after a cancel; a synchronize's new photos wait a frame; a control-channel import is refused at once.
- PRRT_kwDOU1ac_M7JHsoR: Done, with the same recheck as the first thread: copy and backup identity, size and times are
  checked under the claim right before the unlink. Test files_that_change_after_the_comparison_keep_the_original
  removes or replaces the copy, removes the backup, or replaces the original while the worker waits; each keeps the
  original.

REVIEW (d4): Batches the import readies are held by the window and committed on a later frame while a worker holds
the claim; the command line waits up to 2 s; closing or switching the library retires the claim without waiting.
REVIEW (d5): Nothing on the window's thread waits for a worker's claim any more: the control channel's import takes
the claim once for its commit and its own removals or says "try again" at once, folder sync holds its new photos for a
later frame, and a panic in the Move worker counts what it really removed.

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
  closed or another one is opened (the claim is marked retired, without waiting for it; an original whose removal is
  already under way at that moment still goes), or when the app quits.
Every original that stays is listed in the import report with the reason. If the worker panics, the originals it
removed before still count as moved and the rest as kept.

The claim and the rest of the app:
- While an original waits, any relink or rename takes the claim (a link of any name can lead to an original), and so
  does a change that takes a waiting photo away or restores or adds a photo with a file named like a waiting original
  (any folder, any case). Nothing on the window's thread waits for it: such a change, and opening another library, ask
  you to try again in a moment while the worker is removing an original. A virtual copy of a moved photo takes none.
- An import batch takes the claim before it starts and holds it through its own commit, so none of its changes fail
  for it. While a worker holds the claim, the import window keeps the readied batch and commits it on a later frame,
  in order with the batches after it, and Synchronize Folder does the same with its new photos. An import asked
  through the control channel runs on the window's thread: it takes the claim once, without waiting, for its commit
  and its own removals, and answers "try again" at once while a worker holds it. The command line and headless
  automation wait up to 2 seconds. If the import is dropped (the app quits) while a batch waits, what the Move placed
  for it is taken back.

Not covered:
- An import that adds a photo through a differently named link to a waiting original is not held back by the claim;
  it can land between the worker's last look at the library and the unlink.
- The Trash worker does not take the claim; a copy moved to the Trash between the final recheck and the unlink is not
  caught (one moved earlier is).
- Source sidecars are still compared and then removed without an identity recheck.
- On systems without inode numbers the file identity is size plus modification time, and a file with the original's
  name, size and modification time counts as the same everywhere, so some originals stay that could have gone.
- On Linux, FAT and exFAT cards get inode numbers when a file is loaded; if the system drops and reloads a card file
  between its comparison and the recheck, its identity differs and the original is kept as "changed after it was
  compared".
- A command-line or headless import while a worker holds the claim for more than 2 seconds, or a control-channel
  import while it holds it at all, fails with "try again"; a Move's placed files are taken back, a Copy's copies stay
  at the destination as for any failed commit.

Tests: engine tests in crates/engine/src/tests/import_move.rs cover the worker on every way out (cancel, changed or
missing copy, missing backup, quit, closed session), undo, removal and relink before the worker, another photo
relinked or added for an original (directly, through a linked folder, through a link of another name, by a name in
another case, and by a file with its name, size and time), a missing file given to another photo (keeps only the
original of its name) and one that cannot be looked at (keeps them all), a virtual copy of a moved photo, files changed
after the comparison, a poisoned claim, a later batch that waits for a held claim and then commits (restoring,
promoting, adding a same-named copy, restoring to its own copy), a batch that gives up on a claim held throughout and
takes back its copies, batches committed together, opening another library and closing the library while a worker
holds the claim, and an import on the window's thread refused at once while a worker holds the claim. The import
commit tests cover duplicate cleanup after the library was closed, and the sync tests a synchronize batch handed back
while the claim is held. ui-egui move_cancel_tests cover the cancel flag, a cancel seen in the last tick, a batch held
back by a worker's claim that goes in on a later tick, three held-back batches going in in order, a dropped import that
takes back its waiting batch, a cancel while a batch waits, a panic in the Move worker, and a control-channel import
while a worker holds the claim; the sync UI tests cover new photos held back a frame. Each new test fails without its
fix.

Checks run: cargo fmt; clippy -D warnings --all-targets for lightcraft-engine; clippy -D warnings for the
lightcraft-ui-egui library; the full lightcraft-engine lib suite; the ui-egui import dialog and sync tests; cargo check
for wasm32 of lightcraft-engine and lightcraft-ui-egui. Not run: the full ui-egui suite, engine integration tests,
cargo xtask ci, Windows and macOS builds, and real exFAT, network or slow drives. clippy --all-targets for ui-egui fails
on drop_non_drop in test files this PR does not touch.

Fixes #5353
