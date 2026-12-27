Reviewed: 72a7cab3fb979bee49cd836bed8a35a55a074d4c
Verdict: NOT CLEAN

Review of pull request #7030 (Move: compare and remove originals on a worker, issue #5353) as a whole, at
claude/7030-d7 against its merge base 1052e8cf2. d6 (reservations by name) and d7 (the Trash reserves) read with care.

Neighbour list (mine, made before reading the author's report)
- Every catalog change through apply_through: commands, CLI, control channel, MCP, Synchronize Folder steps, the
  import's own batches, Local browse (library.browse = Add local), Add to My Photos, restore, relink, Find Missing.
- Changes that touch the disk before their commit: rename / Move to Folder (apply_file_plans), undo/redo with file
  moves (apply_with_files), Convert to DNG, Move Files to Trash and Erase (window, headless photo.trashFiles, Empty
  Recently Deleted with files), undo/redo of a Trash (HistoryFiles), folder.move / folder.rename (browse.rs
  move_folder), cross-volume moves (rename/moves.rs copy then remove).
- Catalog changes that bypass apply_through: browse.rs forget_gone / stamp_browsed / forget_local (Local records
  only, never a waiting photo), Catalog::repair / replay (open only).
- Where reservations live and who ends them: stack scopes on the session thread (apply_through, rename, convert,
  commit_batch) and, new in d7, the TrashLease that travels through the survey and work threads and is ended only
  by the window thread (trash_run.rs received -> resolve / start_work / finish_trash / put_back).
- Where the removals run: the window's worker (ui-egui task.rs Moves), and in place on the calling thread
  (import::commit_prepared: control channel / MCP --connect library.import on the window thread, CLI, headless MCP).
- Library close / open (retire), app exit, task drop, wasm (inline, no wait), panics (guard::catch, counts).
- Files: original, copy, backup, sidecars; hard-link placement; FAT/exFAT inode numbers on Linux; Windows FileId
  (size + time); network shares; names in another case; links of another name; NFC/NFD names.
The author's list covers all of these except the in-place run as a waiter for a reservation held on another thread
(finding 1) and folder.move / folder.rename (harmless: the copy moves with the folder and the catalog follows it).

Findings, by severity

1. High (d7 regression): the window freezes for good when a control-channel Move import meets a running Trash.
   crates/engine/src/import/commit.rs:985-990 (commit_prepared runs MoveFiles::run(&|| false) on the calling thread),
   :1645-1655 and :1691-1700 (every original left waits for a reservation: sleep 2 ms, try again, no way out but stop,
   retire or a released name), crates/engine/src/trash_job.rs:408 (d7: the reservation now lives in the TrashLease),
   crates/ui-egui/src/trash_run.rs:229-275 (the lease ends only when the window thread takes the survey or work
   result: resolve/start_work, finish_trash or put_back).
   Scenario: in the desktop app a Move import of card A is still removing its originals (its worker alive). The user
   moves library photo IMG_0042.JPG to the Trash; TrashPlan::new reserves "img_0042.jpg" and the plan goes to the
   survey thread. Meanwhile an automation client sends library.import {mode: "move"} of a folder with IMG_0042.JPG
   over the control channel (or MCP --connect); it runs on the window thread (control.rs execute -> app.run ->
   import_with -> commit_prepared). Its MoveFiles::run finds the name reserved and waits; the reservation can only end
   when the window thread handles the Trash's message; the window thread is in the wait. The window never draws
   again, the control request is never answered, and the Trash's files sit in the bin with the catalog never told;
   the app must be killed. Nothing in library.import refuses while a Trash is at work.
   Probe (engine test, not committed): committed_move + another_photo, a real TrashPlan::new for the photo on
   lib/x.png handed to a thread that drops it after 3 s, then library.import mode move of card2/x.png on the test
   thread: the import returned after 3.0016 s, i.e. exactly when the other thread let go; in the app nobody lets go.
   With d7's line trash_job.rs:408 removed the probe returns at once (and d7's two Trash tests fail), so d7 brings it.
   d6's report stated the invariant this breaks: "on that thread no reservation can be alive, so it never waits".
   Root-cause fix: a removal run on the session's own thread must never wait for a reservation; only the worker
   thread may. Give MoveFiles::run (in place) no waiting: an original whose name is reserved stays, with the
   existing "a change under way in the library involves it" reason, as wasm already does (let_a_change_end false).
   Test: the probe above returns at once with x.png kept. (Refusing library.import while trash_busy would only remove
   this one holder.)

2. Low (tests prove less than they say): a cancel between two originals is not covered, though PRRT_kwDOU1ac_M7JQZ4u
   asked for exactly that. ui-egui task.rs move_cancel_tests::the_move_worker_stops_on_the_imports_own_cancel sets
   the flag before the worker starts; the engine tests pass a constant stop (tests/import_move.rs:1236
   run_moves_elsewhere). A worker that read the flag once per batch would pass all of them. Fix: an engine test whose
   hook at MoveStage::Unlink of a.png sets the flag, asserting b.png is kept "stopped"; or the UI test with the flag
   set from the hook between two originals.

Nits
- commit_batch now has two failure paths that differ: the new refusal (commit.rs:1222-1229) removes the batch's Copy
  outputs and backups, the existing failed commit (commit.rs:1239-1245) still leaves them.
- The waiting worker polls every 2 ms (commit.rs:1694) for as long as a Convert to DNG or a Trash holds a name
  (minutes on a big batch); a wake-up on MoveReservation drop would cost nothing while idle.
- Convert to DNG: a reused DNG is not marked as new (convert.rs:474 marks only written ones), so its name is reserved
  only at the commit; if that name is an original being removed at that moment the commit is refused after the
  other DNGs were written, leaving them on disk. Rare; nothing lost.
- Browsing the card folder in Local while its originals are being removed keeps every original not yet removed
  (each new browsed record is reported as a reference). Safe, but a Move can silently end as a copy; the kept list
  says why.

Regression pass (whole diff against main: what differs)
- apply_through, all catalog changes: with no Move worker alive, nothing differs (move_names returns early;
  duplicate-cleanup tracking and its claim condition are equivalent to main's). With one alive: a change naming, by
  file name in any case and folder, the original being removed at that moment is refused "Try again" (intended);
  changes to waiting photos, relinks, restores, promotions and additions are reported and keep the original they
  reach (intended). Trashed/deleted, browsed, hidden, duplicate and missing items: deleting a non-waiting photo names
  nothing; a restore names the photo's file; a relink of a missing photo names the new file; a Move duplicate is
  rolled back before commit as on main.
- Rename, Move to Folder, undo/redo with files, Convert to DNG, Move Files to Trash / Erase / Empty Recently Deleted
  with files: the same refusal, before any disk work (intended).
- commit_batch: no longer removes originals itself; both callers (window task, commit_prepared) take them (checked
  all callers). The refusal takes back what the batch wrote (see nit).
- commit_prepared (CLI, MCP, control channel): same report as main, but can now wait (finding 1).
- finish_moves: auto-written sidecars of other photos now go before the removals instead of after (harmless).
- verify_copy / remove_source: new keeps when a file's stamp changes around or after the comparison (intended;
  Linux FAT inode renumbering keeps the original, stated in the body).
- Window import: ✕ after every file is in now stops the removals and the row stays cancellable until they end
  (intended); a ✕ first seen in the finishing tick still reports a cancel (bot finding 1 fixed, tested); non-Move
  imports turn non-cancellable in the same tick as before; the empty detail set each finished tick hides nothing
  (no other detail is set).
- open/close library: retire the Move claim, no wait (intended; see PRRT_kwDOU1ac_M7JQZ4w).

Root cause
- d7 (the Trash): the symptom is an original unlinked while its copy just went to the system Trash or was erased.
  My cause before reading the author's: the Trash does its disk work before the catalog commit that reports it, and
  until d7 took no reservation, so the worker's last look could pass while the copy left. d7 reserves in
  TrashPlan::new, before the survey, and ends it after the commit or the put-back (Moved::drop runs before its fields
  drop). That removes the cause for every Trash entry (window, headless, Erase, Empty Recently Deleted with files,
  all through TrashPlan::new; undo/redo of a Trash apply the catalog first). Other path probed by reading: folder.move
  / folder.rename touch the disk before their commit without a reservation, but the copy moves with the folder and
  the catalog follows, so nothing is lost. Settled at the root for the worker; but the fix makes a reservation that
  outlives the window thread's call and is ended only by that thread, and the in-place run waits for it: finding 1.
  That is not a symptom fix but a new fault; its cause and fix are given above.
- d6 (redesign): the earlier rounds' refusals came from one mutex held over file work; d6 removes it (two count maps
  held for lookups only). I agree this is the root. Stated residue: a change through a link of another name is not
  reserved (the identity check still catches it unless it lands between the last look and the unlink; the copy is
  never at risk).
- Source replaced between recheck and unlink (GWez, QZ4V): narrowed, not removed, as the replies say. The code base
  already removes a file only after pinning it (import/job.rs:376-415: open handle, rename into a private folder,
  names_handle, then remove or put back); the same in remove_source would close that window. Suggested, not required
  by the threads.

The thirteen threads on this head
- PRRT_kwDOU1ac_M7JGWez: settled (Compared::around stamps, remove_source rechecks). Reply true.
- PRRT_kwDOU1ac_M7JGWe2: settled for the worker (d7); the fix brings finding 1. Reply true as far as it goes.
- PRRT_kwDOU1ac_M7JGWe4: settled (AddPhoto reserves its name and is reported; Local included). Reply true.
- PRRT_kwDOU1ac_M7JGWe7: partly, as the reply says (an original already entered still goes after a switch; its copy
  was verified and rechecked, so nothing is lost). Reply true.
- PRRT_kwDOU1ac_M7JGWe-: settled (task.rs stopped() reads run.cancel before each original and the unlink). Reply
  true; the test covers only a cancel before the first original (finding 2).
- PRRT_kwDOU1ac_M7JHsoQ: settled (no lock across file work; a later batch is refused only if it names the original
  being removed at that moment). Reply true.
- PRRT_kwDOU1ac_M7JHsoR: settled. Reply true.
- PRRT_kwDOU1ac_M7JQZ4V: settled, copy and hard link tested. Reply true.
- PRRT_kwDOU1ac_M7JQZ4g: settled. Reply true.
- PRRT_kwDOU1ac_M7JQZ4k: the batch is not deferred or retried, as asked; in the rare collision it is refused and its
  copies taken back. "Done" overstates it; reply should say: "Later batches no longer meet a lock; one that names the
  original being removed at that very moment is refused (try again) with its copies taken back, not deferred."
- PRRT_kwDOU1ac_M7JQZ4r: as GWe2.
- PRRT_kwDOU1ac_M7JQZ4u: wiring settled; "Cover cancellation between two originals" not done (finding 2), so the
  reply's test claim is not true yet.
- PRRT_kwDOU1ac_M7JQZ4w: partly, honestly stated.

Out-of-scope follow-ups
- Source sidecars are compared then removed without a recheck (import_move.rs finish_sidecars), as on main.

Checks run
- cargo fmt --all --check: clean. No CRLF, no scratch files, no other vendors' names in the diff or commit messages.
- cargo test -p lightcraft-engine --lib -- tests::import_move tests::trash tests::sync import::commit
  (RUST_TEST_THREADS=2): 260 passed, 1 ignored; plus my probe, which fails (finding 1).
- d7's line trash_job.rs:408 removed: both new Trash tests fail, the probe passes (so the tests guard the change, and
  the hang comes from it). Line restored.
- cargo clippy -p lightcraft-engine --all-targets -- -D warnings: clean.
- cargo test -p lightcraft-ui-egui --lib -- dialogs::import (RUST_TEST_THREADS=2): 45 passed, 0 failed (the four move_cancel_tests included).
Not run: the full engine and ui-egui suites, cargo xtask ci, the wasm check, Windows/macOS, the desktop app by hand.
