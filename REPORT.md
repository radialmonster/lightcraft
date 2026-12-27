# 7030-d8 report

Branch: claude/7030-d8, head e01b2edaddb2ecc47c123bdc36b67b6775b0ff68. Base: claude/7030-d7 72a7cab3fb979bee49cd836bed8a35a55a074d4c, then
merge of upstream main 51efa7e9b (commit d44c4b9faa49de6dba1ff694819cc7a7d4e10ffc, its own commit), then one commit for this round (e01b2edaddb2ecc47c123bdc36b67b6775b0ff68).

## The merge (its own commit)
Conflicts in import.rs, import/commit.rs, import_move.rs, tests/import_move.rs, ui-egui task.rs, docs/whats-new.md.
Both sides kept:
- FileId: main's shape (Unix inode plus size and modification time on every platform) with this PR's from_meta /
  followed built on it. The PR's identity checks still hold: two looks at one unchanged file give equal ids; a file
  changed since it was compared already keeps its original through the stamp recheck.
- ImportCleanup keeps main's `placed` (a Move's placed files of photos not added, taken back on the cleanup worker) and
  this PR's `moves` (the originals handed to the Move worker). commit_prepared runs the Move's removals on a
  committed batch, then the cleanup job, also after a failed commit (main).
- A batch refused because it names an original being removed hands its placed files (and the duplicates' placed files,
  new with main) to the same cleanup as main's failed commit.
- Main's test the_cleanup_takes_back_what_a_move_placed_for_photos_not_added expected the commit itself to report the
  move; with this PR the worker does it, so the test now runs the Move's removals and counts the move there (same
  relation: one moved, one duplicate, nothing left).
- task.rs: main's commit_tracked and the PR's moves_back side by side; whats-new: both sections.
No catalog format, look version or render cache number is touched by this PR.

## Root cause
Finding 1 (window freezes for good when an import with Move from the control channel meets a running Trash).
- Symptom: library.import {mode: move} over the control channel (or MCP --connect) never answers and the window stops
  drawing while a Move Files to Trash is under way.
- Why does the import block? commit_prepared ran MoveFiles::run on the calling thread, and run_into, once every
  original left was passed over because its name was reserved, slept 2 ms and tried again, with no way out but a stop,
  a retired library or the reservation ending (commit.rs run_into / let_a_change_end on d7).
- Why does the reservation never end? Since d7 it lives in the Trash's lease (trash_job.rs TrashPlan::new), and the
  lease is ended only by the window thread when it takes the survey or work result (ui-egui trash_run.rs received ->
  resolve / start_work / finish_trash / put_back). The control channel runs the import on that same window thread
  (control.rs execute -> app.run -> commit_prepared). Probe from the review, now a test: with the fix reverted the
  import returned only after the other thread let go (30 s in the test).
- Why could that run wait at all? Whether a run may wait was decided by the platform (wasm: no; native: yes), not by
  the thread that runs it. d6 argued in its report that "on that thread no reservation can be alive"; nothing in the
  code held that, and d7's longer-lived reservation broke it. That decision is the root: a reservation always ends on
  the thread that owns the session, so only a thread other than that one may wait for it.
- Fix at that decision: MoveFiles::run / run_into take a MoveThread the caller must choose. MoveThread::Session (CLI,
  MCP, control channel, the web) never waits: an original whose name a change under way reserved stays, with the
  existing reason "a change under way in the library involves it". MoveThread::Worker (the window's lc-import-move
  thread) waits; that variant does not exist on wasm32, so the old platform test is gone.
- Other symptoms of the same cause, all removed by the same change: any reservation that outlives one call on the
  session thread (today only the Trash lease) met by any in-place run (CLI is single-threaded with an inline Trash,
  headless MCP likewise; the window's control channel and MCP --connect are the reachable ones). A future long-lived
  reservation can't bring it back: an in-place caller has no waiting variant to pick.
- Earlier rounds: d1 to d5 met refusals and freezes from one lock held across file work; d6 replaced it with
  reservations by name; d7 made one reservation outlive a call. What they share: whether a thread may block was argued
  per mechanism in prose instead of being fixed by who runs. This round makes it a type the two callers choose.
- Simpler design considered: refuse library.import while a Trash is busy. Rejected (as the review says): it removes
  this one holder only.

Finding 2 (a cancel between two originals not covered): the code already read the activity's own flag before each
original and before the unlink (task.rs stopped, commit.rs compare_move / remove_compared); only the test was missing.
New engine test: the hook at the first unlink sets the flag; the second original stays with a reason that says the
import was stopped.

Nits:
- One failure path: the refused batch and the failed commit now leave one labelled block through one call,
  ImportCleanup::not_catalogued, which hands the cleanup's worker the Move's placed files (with the duplicates'), a Copy's
  copies and the backup copies made. Before, the refusal removed them on the calling thread (with main's merged
  remove_written that now hashes both files: work on the window's thread), and a failed commit left a Copy's copies.
  The cleanup takes each back only while it is still the file written, its original still holds what was read, and no
  photo uses it (the same in-use check and duplicate claim as main's placed files; remove_written_claimed added for that).
- The 2 ms poll is gone: MoveClaim has a Condvar; a reservation's drop and retire wake it; the worker waits until one
  of the names it waits on is free or the claim is retired, at most 100 ms at a time so a cancel is still seen.

## Every wait in this pull request (thread that waits, thread that ends it)
1. MoveClaim state mutex: taken by the session/window thread (reserve, reservation drop, retire), the Move worker
   (removing, removal drop, wait predicate) and whichever thread drops a Trash lease (the window thread). Held for a few
   count updates only, never while another wait or any file work runs; ended by the holder's next statement.
2. MoveClaim Condvar (wait_for_release): only MoveThread::Worker waits (lc-import-move; spawned test threads), at most
   100 ms per wait; ended by the thread that drops a reservation (session/window thread: apply_through, rename,
   convert, commit_batch scopes; the Trash lease in trash_run.rs) or retires the claim (window thread: open or close a
   library). The worker holds no reservation, and its MoveRemoval is dropped before it waits (remove_compared returns
   first), so it never waits for itself.
3. MoveThread::Session: no wait of any kind.
4. ui-egui task.rs `for files in jobs`: lc-import-move waits for the next batch; ended by the window thread sending one
   or dropping the Sender (the task ends; Moves::drop also sets stop). The window only polls (try_recv), never joins.
5. Duplicate cleanup's cleanup_identity lock (main's; now also around taking back a Copy's copies): the cleanup worker,
   or the thread running commit_prepared, holds it around one unlink; the session thread takes it in apply_through when
   a change needs it. The job never runs inside apply_through, so no thread waits for itself.
No production code joins the Move worker or a Trash thread.

## Neighbour list
- In-place runs: commit_prepared (CLI, headless MCP, control channel / MCP --connect on the window thread): changed
  (Session). Web import (task.rs wasm branch): changed (Session; same as before, no wait). Window import worker
  (task.rs native): changed (Worker; condvar instead of poll).
- Every reservation holder (apply_through, apply_file_plans, apply_with_files, Convert to DNG, commit_batch, the Trash
  lease): not changed; their drop now wakes waiting workers.
- Library close/open (retire): wakes waiting workers; result unchanged.
- Refused and failed import batches (window, CLI, MCP): changed (one path to the cleanup worker). Cancelled batches
  (job.rs cancel_file / undo_disk): not affected, they take back their own files as on main.
- Abandoned import cleanup (main's claims.rs remove_written): not affected; remove_written keeps its behaviour.
- Undo/redo, sync, copy/paste, presets, caches, catalog files, older libraries: nothing persisted changes.
- wasm32: Session only; wait_for_release is not built there.

## Tests (crates/engine/src/tests/import_move.rs)
- a_move_run_in_place_keeps_an_original_whose_name_a_change_under_way_reserved: the review's probe. A real TrashPlan for
  another photo whose file is lib/x.png is held by another thread; library.import mode move of card2/x.png returns while
  the plan still holds the name, with x.png kept "a change under way". Fails without the fix (the import came back only
  when the holder let go, after 30 s, and the original was gone).
- a_cancel_between_two_originals_keeps_the_second: the flag set from the hook at the first unlink; one moved, the other
  kept "stopped". Fails with a worker that reads the flag once per batch (tried: two moved).
- a_refused_copy_batch_leaves_no_copies_behind (existing) passes through the new single path.
- the_cleanup_takes_back_what_a_move_placed_for_photos_not_added (main's) adapted in the merge, as above.
Half-right versions tried: the in-place run waiting like a worker (probe fails); the stop flag read once per batch
(cancel test fails). Not separated by a test: an in-place run with a bounded wait shorter than 30 s (the probe bounds the
holder at 30 s; the type leaves no such branch to write); the condvar against the old poll (same results, by design).

## Regression pass (merge and this commit, against main)
- MoveFiles on a Worker: same decisions as before; while every left original waits it sleeps on the condvar (woken by
  a release or retire, at most 100 ms) instead of 2 ms polls; a cancel during that wait is seen within 100 ms.
- MoveFiles on the Session thread: with no reservation, identical. With a name reserved by another change at its second
  look, the original stays with the reason above (before: waited, forever if the holder was this thread).
- commit_batch refused: before, placed files and a Copy's copies were removed at once on the calling thread; now the
  cleanup job takes them back (window: its worker at the end of the import; commit_prepared: right after, same thread),
  including a Move duplicate's placed file, which the merge would otherwise have left.
- commit_batch failed commit: main took back a Move's placed files and left a Copy's copies and backup copies; now those
  go back too, each only while it is the file written with its original unchanged and no photo uses it.
- FileId equality now includes size and time on Unix (main): differs only for a file changed in between, which the
  stamp recheck keeps anyway.
- retire takes the state lock and wakes waiters: same results.
Outside reader's pass: no file work added on the window thread (the refusal's hashing moved off it); no success after
partial work (a kept original is in `kept` with why); no value saved by one path and read unchecked by another; the
cleanup acts only on files no photo uses at the moment of removal; no fixed wait in the new tests (a 30 s bound, never
a sleep).

## Where this meets #1425 (claude/1425-d7)
#1425 adds to finish_moves a check that keeps a Move's source other library records use (prepared.in_use, source_user
with FileKeys), inside the loop that removed originals. Here finish_moves no longer removes anything: it registers the
waiting photos and hands them to MoveFiles, which removes on the worker. Whoever lands second must keep: the in-use
decision made on the session thread (it reads the catalog) with such an original reported kept and never handed to
MoveFiles (filter before moves.placed.extend); no disk lookups on the window thread (FileKeys lists and canonicalizes
folders: do that when the batch is prepared, or on the worker with the user ids); and #1425's commit.rs is written
against the pre-batch commit_prepared (base 2026-12-20), so it has to be re-applied to commit_batch / finish_moves.
Both touch import_move.rs and tests/import_move.rs with no shared symbols.

## Threads
PRRT_kwDOU1ac_M7JGWez Done: the original, copy and backup are stamped around each comparison and checked again right before the unlink; any difference keeps the original. Removal is by path, so this narrows the window.
PRRT_kwDOU1ac_M7JGWe2 Done: Move Files to Trash reserves its photos' file names and waiting originals before it touches a file, until its commit or put-back; it is refused while one of them is being removed, otherwise the worker waits for it. An import that removes its originals on the calling thread never waits for it: such an original stays, with why.
PRRT_kwDOU1ac_M7JGWe4 Done: additions, Local ones included, reserve their file name and are reported to the worker, which keeps an original another photo now uses.
PRRT_kwDOU1ac_M7JGWe7 Done differently: opening another library never waits; it retires the claim and wakes the worker, and originals not yet entered stay. One whose removal already passed its checks still goes.
PRRT_kwDOU1ac_M7JGWe- Done: the worker reads the activity's own cancel flag before each original and before the unlink; a test now sets it between two originals.
PRRT_kwDOU1ac_M7JHsoQ Done: no lock is held across file work; the import's later batches go in at once unless they name the original being removed at that moment.
PRRT_kwDOU1ac_M7JHsoR Done: copy and backup are rechecked right before the unlink (identity, size, times).
PRRT_kwDOU1ac_M7JQZ4V Done, with copy and hard-link variants of the recheck test.
PRRT_kwDOU1ac_M7JQZ4g Done (see PRRT_kwDOU1ac_M7JGWe4).
PRRT_kwDOU1ac_M7JQZ4k Later batches no longer meet a lock; one that names the original being removed at that very moment is refused (try again) with its copies taken back, not deferred.
PRRT_kwDOU1ac_M7JQZ4r Done (see PRRT_kwDOU1ac_M7JGWe2).
PRRT_kwDOU1ac_M7JQZ4u The worker now gets the activity's own flag and reads it before each original and before the unlink; a new test sets it from the first unlink and checks that the second original stays as stopped.
PRRT_kwDOU1ac_M7JQZ4w Partly: the switch never waits; an unlink already past its checks still completes after it. Serializing it would make a switch refusable; left open for a decision.

REVIEW: merge of main (its own commit) and one commit: MoveFiles::run takes MoveThread (Session never waits, Worker waits on a condvar), one not_catalogued path for refused and failed batches through the cleanup worker, two tests. Check every MoveFiles caller's choice, that no thread waits for itself (list above), and the merged cleanup job's in-use checks for a Copy's copies.

## Checks
Run (RUST_TEST_THREADS=2):
- cargo fmt --all --check: clean.
- cargo test -p lightcraft-engine --lib, filters tests::import tests::import_move tests::trash tests::sync
  tests::convert tests::rename import:: trash_job rename:: cmd::convert: 761 passed, 0 failed, 1 ignored (after the
  merged main test was adapted; before that, that one test failed, as described above).
- The two new tests with the fix reverted (the in-place run waiting like a worker) and with the stop flag read once per
  batch: both fail (the in-place one after 30 s). Restored.
- cargo clippy -p lightcraft-engine --all-targets -D warnings: clean.
- cargo clippy -p lightcraft-ui-egui --all-targets -D warnings: 20 drop_non_drop errors, all in test files this PR does
  not touch (point_color_controls_tests, history_sdk_action_tests, date_picker interaction_tests, icon_button_tests,
  tests_text_button), from main; none in task.rs.
- cargo test -p lightcraft-ui-egui --lib, filters dialogs::import tests::trash trash_run: 80 passed.
- cargo test -p lightcraft-mcp: 115 + 8 passed, 1 ignored.
- cargo check --target wasm32-unknown-unknown -p lightcraft-engine: passes; warnings only in main's code (claims.rs,
  job.rs, immich.rs, devices.rs, disk_space.rs, face_download.rs, Written helpers, preview pool.rs).
Not run: the full engine and ui-egui suites (ui-egui runs out of memory here), engine integration tests, cargo xtask
ci, the tests at the merge commit alone (its one test change was verified only at the head), the ui-egui sync tests,
Windows and macOS builds, the desktop app by hand.

## Follow-ups
- Source sidecars are compared then removed without a recheck (import_move.rs finish_sidecars), as on main.
- Convert to DNG: a reused DNG is not marked new (cmd/convert.rs, written-only marking), so its name is reserved only at
  the commit; if it is an original being removed at that moment the commit is refused after other DNGs were written.
- Browsing the card folder in Local while its originals are removed keeps the ones not yet removed (safe; the kept list
  says why).
- remove_source could pin the original before removing it (open handle, rename into a private folder, as
  import/job.rs does), closing the path-swap window the threads accept as narrowed.
- ui-egui clippy --all-targets: drop_non_drop in test files this PR does not touch (from main).

## Pull request text
Title: Compare moved originals on a worker, not the UI thread (#5353)

An import with Move compared each original with its copy (and its backup) on the UI thread before removing it, so large raws on a slow card or a network drive froze the window. The comparison and the removal now run on a background worker after each batch is committed and the library saved.

For each original, the worker:
- compares the copy, and the backup when one was requested, byte for byte, and stamps each file (identity, size, times) around the comparison;
- reads the changes the library reported since the commit and keeps the original if its photo was undone, removed, relinked, renamed or moved to the Trash, or if another photo now uses the same file (by file identity through links, or by a file of the same name that can't be told apart);
- marks the original as being removed, reads the changes again, and right before the unlink checks the original, copy and backup against their stamps; any difference keeps it. Removal is by path, so this narrows the window rather than closing it;
- stops before the next original on cancel (the activity's own flag, read before each original), when the library is closed or another opened, or when the app quits. Every original that stays is listed in the import report with the reason.

How the worker and the library's changes meet without waiting for each other:
- They share two small sets, locked only for lookups in memory, never during file work: the file names (lower case) of the originals being removed right now, and the names that changes under way have reserved.
- A change reserves, before it touches any file and until it is committed (or undone) and reported to the worker, the names it might lead to: the original of a moved photo it removes, relinks, renames, restores or moves to the Trash, the file a photo has now and the one it is given, and the file of an added photo. This covers rename, move to folder, undo/redo of file moves, Convert to DNG, Move Files to Trash (including erasing on disks without a Trash and Empty Recently Deleted), relinks, restores, imports (also the import's own later batches) and Synchronize Folder.
- If one of those names is being removed at that moment, the change is refused at once ("try again in a moment") before anything is done. A refused import batch, like one whose commit failed, leaves what it wrote (a Move's placed files, a Copy's copies, backup copies) to the cleanup worker, which takes each back only while it is still the file written and no photo uses it.
- The worker skips an original whose name is reserved, does the others, and sleeps until that change ends (woken when its reservation is dropped), then sees it.
- Who runs the removals decides whether they may wait: the window's worker may; an import that removes its originals on the thread that owns the library (command line, automation, the web) never waits, because a change under way can only end on that same thread. There an original whose name is reserved stays, with the reason.
- Opening another library or closing this one never waits: originals not yet reached stay.
- Duplicate cleanup after an import works as before.

Not covered:
- A change that reaches an original through a link of another name, or another mount under another name, is not refused; the stamp recheck still protects the copy.
- An original whose removal has already passed its checks when another library is opened still goes.
- Source sidecars are still compared and then removed without an identity recheck.
- Without inode numbers, file identity is size plus modification time, so some originals stay that could have gone. On Linux, FAT/exFAT cards may get new inode numbers if a file is reloaded between comparison and recheck; the original is then kept.
- An import asked through the control channel still compares its originals on the window's thread, as before.

Tests (engine, crates/engine/src/tests/import_move.rs, plus sync and ui-egui import tests): the worker on every way out; undo, removal, relink and addition before the worker, including through a linked folder, a link of another name, another case and a same-named file; files changed or removed after the comparison (copy, hard-linked copy, backup, original); later batches that restore, promote or copy while an original is removed; a cancel set between two originals. With a real worker held right before an unlink: rename, move to folder, undo/redo, imports, Convert to DNG and Move Files to Trash (also erase) go through at once unless they name that original, and those that do are refused with no file touched and nothing catalogued. The reverse order: a rename or a Trash under way when the worker reaches the photo's original is waited for, and the original is kept. An import with Move on the calling thread while a Trash holds its original's name comes back at once with that original kept. Each new test was checked against the change with its part left out.

Checks run: cargo fmt; clippy -D warnings --all-targets for lightcraft-engine (lightcraft-ui-egui: only lints in test files this change does not touch); the lightcraft-engine lib tests for import, import_move, trash, sync, convert and rename; the ui-egui import and trash tests; the lightcraft-mcp tests; the wasm32 check. Not run: the full ui-egui suite, engine integration tests, cargo xtask ci, Windows and macOS builds, real exFAT, network or slow drives.

Fixes #5353
