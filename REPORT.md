Reviewed: e01b2edaddb2ecc47c123bdc36b67b6775b0ff68
Verdict: CLEAN

Review of pull request #7030 (Move: compare and remove originals on a worker, issue #5353) as a whole, at
claude/7030-d8 against its merge base with upstream main 51efa7e9b. Newest work read with care: the merge of main
(d44c4b9fa) and e01b2edad (MoveThread, the condvar wait, one not-catalogued path for refused and failed batches).

Neighbour list (mine, made before reading the author's report)
- Callers of MoveFiles::run / run_into: commit_prepared (CLI, headless MCP, control channel and MCP --connect on the
  window thread), ui-egui task.rs native worker (lc-import-move), task.rs wasm branch (inline in the frame), tests.
- Holders of a MoveReservation and the thread that ends each: apply_through (one call), rename/plan.rs (one call),
  cmd/convert.rs (one call), commit_batch (until it returns), the Trash lease (TrashPlan::new/including_local; ended
  by the window thread in trash_run.rs, inline in cmd/trash.rs headless). The window also holds back import batches
  while a Trash runs (task.rs:662).
- Waits: MoveClaim state mutex, the new Condvar, the job channel of lc-import-move, the duplicate cleanup's
  cleanup_identity lock (main's; apply_through try_lock refuses).
- Retire on open/close library (library.rs), app quit / task drop (Moves::drop sets stop), cancel (run.cancel).
- The cleanup job (ImportCleanup::job): duplicates' copies (main), Move placed files of photos not added (main), and
  now a refused or failed batch's Copy copies, backup copies and Copy-as-DNG outputs; run in place by
  commit_prepared, on its worker by the window only after the Move worker is done (task.rs cleanup_done after
  moves_done).
- What a Written can be: copy_new (new unique file), write_new_unique_open for an import's DNG, backup_copy only when
  `made`; never a file that existed before.
- Platforms: FileId/Stamp on Unix (dev, ino, size, mtime, ctime) and elsewhere (size, mtime, creation time); wasm32
  (no Worker variant, no wait_for_release).
The author's list covers all of these; nothing missing with a real scenario.

Findings
None blocking.

Nits
1. Stale doc comments after e01b2edad: commit.rs:1094 ("On a failed commit a Move's placed files are taken back": now
   also a Copy's copies and backup copies) and commit.rs:1130 ("taken back as for a cancelled import": now by the
   cleanup job, as after a failed commit).
2. The in-place test (tests/import_move.rs:2110) has one original only, so it does not separate the right fix from a
   half-right one that keeps every remaining original of the run once one is reserved. A second original on card2
   whose name nothing reserves, asserted moved, would. It does separate "waits like a worker" (probe below).
3. Session runs with many reserved originals retry each one per kept original (run_into, commit.rs:1849-1857):
   quadratic in the number of reserved originals, but every retry stops at MoveClaim::removing before any file work,
   so this is cheap in practice.

Regression pass (whole diff against main; every difference listed is intended by the issue unless marked)
- apply_through, rename/Move to Folder, undo/redo with files, Convert to DNG, Move Files to Trash / Erase / Empty
  Recently Deleted with files: with no Move worker alive move_names returns early (lib.rs:1673): identical to main.
  With one alive: a change naming the original being removed at that moment is refused "try again" before any work;
  changes to waiting photos, relinks, restores, promotions, Local and ordinary additions are reported and keep the
  original they reach. Trashed, browsed, hidden, duplicate, missing photos: only their waiting originals' names and
  current file names are reserved; nothing else differs.
- commit_batch: originals are no longer removed in it; both callers take them (checked). Refused batch (new) and failed
  commit: what the batch wrote goes to the cleanup job. Differs from main for a failed commit of a Copy (main left its
  copies and backup copies; now each goes back while it is the file written, its original unchanged and no photo
  uses it). Not needed by #5353, but deliberate, safe (Written is always a new file, identity and hash rechecked,
  in-use checked at the job snapshot and again under the cleanup claim), and stated in the PR text.
- commit_prepared: Move originals run in place before the cleanup job (Session: no wait). Without a reservation the
  result equals main's; with a name reserved by a change under way the original now stays with a reason (intended).
- The cleanup job now also exists after a refused or failed Copy batch, so for its short run at the end of the
  import an edit that adds a reference can get main's "Duplicate cleanup is in progress" refusal. Same rule as main.
- verify_copy / remove_source: original, copy and backup stamped around the comparison and rechecked right before the
  unlink (intended). Merge: FileId now has main's size and mtime; two looks at an unchanged file still match.
- Window import: ✕ in the finishing tick still reports a cancel (cleanup_started); after every file is in ✕ stops
  only the removals; the cleanup job starts only after the Move worker is done.
- Library open/close: retire under the state lock, wakes waiters, never waits.

Root cause
- My cause before reading the author's (for d7's freeze): the in-place run on the session thread could wait for a
  reservation that only that same thread can end (the Trash lease, ended by the window thread). Whether a run may
  wait was decided by the target platform, not by which thread runs it.
- The fix (MoveThread, commit.rs:1716 and 1893-1908) removes that cause: the Session variant has no wait of any kind,
  and every caller picks correctly: commit_prepared (commit.rs:1103) Session; task.rs:238 wasm Session; task.rs:251
  Worker, only inside the spawned lc-import-move thread, with no inline fallback when the spawn fails (the originals
  are counted kept, task.rs:265-268). No other caller in the repository (searched all crates and apps, wasm and
  platform cfgs included).
- Other paths probed for the same fault: reservations held across calls other than the Trash lease (none: apply,
  rename, convert, commit_batch end within the call; headless Trash is inline); something on the window thread
  joining or blocking on the Move worker (none; poll uses try_recv; Moves::drop only sets stop); retire blocking on a
  removal (no, it only takes the state mutex, never held across file work). Not reachable another way.
- The condvar: the predicate (all waiting keys still reserved and not retired) is read under the state mutex;
  MoveReservation::drop changes the counts under that mutex and notifies after; retire sets the flag under it and
  notifies. No lost wake-up; each wait is also bounded at 100 ms so a cancel is seen. Keys are the same move_key in
  removing() and in the wait (commit.rs:1971, lib.rs:4080). Not a symptom fix: it replaces the 2 ms poll the last
  review named.
- Not catalogued batches: one path now, at the cleanup job, guarded by the file identity and hash written, the
  original unchanged, and the in-use check; no special case at one caller. Settled at its root.

Merge of main (d44c4b9fa), read against both sides
- import_move.rs FileId: main's fields kept, the PR's of/followed/from_meta built on them. Correct on Unix and
  elsewhere.
- commit.rs: ImportCleanup keeps main's `placed` and the PR's `moves`; commit_prepared runs moves only on a committed
  batch, then main's job also after a failure (main's behaviour kept). The refused path joins main's cleanup.
- tests: main's the_cleanup_takes_back_what_a_move_placed_for_photos_not_added now runs the Move's removals on a
  thread and keeps main's relation (one moved, one duplicate, placed file left to the cleanup).
- task.rs: main's commit_tracked and the PR's moves_back side by side. whats-new: both sections.

The thirteen threads on this head
- PRRT_kwDOU1ac_M7JGWez: settled (Compared::around stamps; remove_source rechecks). Reply true.
- PRRT_kwDOU1ac_M7JGWe2: settled (the Trash reserves before touching a file; in-place runs keep such an original).
  Reply true.
- PRRT_kwDOU1ac_M7JGWe4: settled (AddPhoto, Local included, reserves its name and is reported). Reply true.
- PRRT_kwDOU1ac_M7JGWe7: partly, as for PRRT_kwDOU1ac_M7JQZ4w. Reply should start "Partly:" rather than "Done
  differently:", so the two threads on the same point agree.
- PRRT_kwDOU1ac_M7JGWe-: settled; a cancel between two originals is now tested. Reply true.
- PRRT_kwDOU1ac_M7JHsoQ: settled. Reply true as far as the Move claim goes.
- PRRT_kwDOU1ac_M7JHsoR: settled. Reply true.
- PRRT_kwDOU1ac_M7JQZ4V: settled, copy and hard link tested. Reply true.
- PRRT_kwDOU1ac_M7JQZ4g: settled. Reply true.
- PRRT_kwDOU1ac_M7JQZ4k: reply now says refused, not deferred. True.
- PRRT_kwDOU1ac_M7JQZ4r: as PRRT_kwDOU1ac_M7JGWe2. Reply true.
- PRRT_kwDOU1ac_M7JQZ4u: settled; the test sets the flag from the first unlink. Reply true.
- PRRT_kwDOU1ac_M7JQZ4w: partly, honestly stated: an original already past its checks still goes after a switch;
  its copy and backup were verified and rechecked, so nothing is lost.

Out-of-scope follow-ups
- Source sidecars are compared then removed without a recheck (import_move.rs finish_sidecars), as on main.
- remove_source unlinks by path; pinning the original first (open handle, rename into a private folder, as
  import/job.rs does) would close the window the threads accept as narrowed. On Windows the stamp is size, mtime and
  creation time, which NTFS name tunnelling can carry over to a file put back under the same name.

Checks run (RUST_TEST_THREADS=2)
- cargo fmt --all --check: clean. No CRLF, no scratch files, no other vendors' names in the diff.
- lightcraft-engine lib tests, filters tests::import_move tests::trash tests::sync import::commit: 275 passed,
  1 ignored. Filters tests::import tests::rename cmd::convert rename:: trash_job import::: 573 passed, 1 ignored.
- Probe: the Session branch of let_a_change_end made to wait like a Worker: the new in-place test fails (came back
  after 30 s). Restored.
- cargo clippy -p lightcraft-engine -p lightcraft-ui-egui --all-targets -- -D warnings: engine clean; ui-egui only the
  20 drop_non_drop lints in test files this change does not touch (from main), none in task.rs.
- lightcraft-ui-egui lib tests, filter dialogs::import: 49 passed.
Not run: the full engine and ui-egui suites, engine integration tests, cargo xtask ci, the wasm
check, Windows and macOS builds, the desktop app by hand.
