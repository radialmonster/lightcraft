# PR #6933, round d4

Branch claude/6933-d4. Base 81c70b65d3f5016e563c2c7a107cfb55c651dfa2 (claude/6933-d3). Head ca75faf087a719564284aabf7d141b807bef90ce.
Two commits on top of d3: e208cfd24, a merge of upstream main 51efa7e9b as its own commit (one conflict, docs/whats-new.md: both entries kept, ours first); then ca75faf08, the one fix commit. No catalog, look or render cache number is involved in this pull request.

## Root cause
- Symptoms of the last rounds (d2 review finding 1, d3 review findings 1 and 2): on a file system without locks another copy's scan empties a living marker and the writer appends at its old offset (NULs plus a record no launch reads or removes); d3's length check then read the writer's own torn tail as "taken", let the marker go, and a start that FINISHED was reported as one that did not.
- Why 1: d3's append_record (startup_stages.rs:168 at 81c70b65d) compared the file's length with `end`, and write_marker (:347) dropped the Marker on a mismatch, so finish (:385) had nothing to remove.
- Why 2: that check existed because another process could change a living marker: take_leftovers read, emptied and removed a marker whose lock it could not get (:559 at 81c70b65d, `Err(TryLockError::Error(e)) => log::info!(..)` then fall through), and create_marker kept a marker it could not lock (:650, same pattern).
- Why 3, the decision: "no lock" was treated as "go ahead without one" in both places. Every fault of c2..d3 follows from that one case; each round added a check on the writer's side (length, taken, Ok(None), forgetting at finish) to notice what the reader had done.
- Fix: where the lock can't be had, nothing is done. create_marker returns an error when the folder gives no lock (the start keeps no marker, stages go to the log only, as with --memory); take_leftovers and remove_stale_new leave every file they can't lock alone. Now only the writer ever changes a living marker, so `end` is again exactly where the complete records stop, and the length check, len_now, Ok(None), the "another copy took" warning and the forgetting go. A torn tail of the writer's own is written over at `end`, as the doc always said.
- Other symptoms of the same cause, all gone with it: the watchdog's marks written into a taken file; a marker cut short or grown from outside; a stale `.new` file of a lock-less copy removed by a scan that could not lock it.
- What the rounds had in common: each patched the writer to detect another process's change. This round removes the possibility instead (one owner of a living marker: the lock holder). Non-test code of startup_stages.rs: 665 lines at d3, 661 now (the other files of the pull request are unchanged by this round). Simpler designs weighed: keep reading unlockable markers but never empty them (still reports a living start as dead on a lock-less share, wrong direction too); keep d3 and fix only the tail (the reviewer's two-length proposal: adds state). Neither removes the cause.
- clear_marker (new, ~10 lines): finish's empty-then-remove moved into a function generic over the file so the "finished => never reported" relation can be tested with injected faults. It also changes one thing: a failed removal after a successful emptying is no longer logged (the empty file is harmless and the next launch removes it unreported); only "neither worked" is logged, saying the next launch may report this start.

Checked against the brief's cases:
- Lock refused at once (TryLockError::Error at create): no marker, the `.new` file is removed, no file in the folder changes (test).
- A lock that fails later (a share that drops a held lock when its connection is lost): can't be detected through std's API; another computer's launch could then take the marker and the old fault comes back for that start. Said in the module doc, not solved.
- A folder that gives locks on one computer only: copies on the lock-less one keep no marker and touch none; markers of starts that died on the other wait for a launch there. A file system that grants locks it does not enforce between computers (NFS mounted with local locks only) can still let a launch take a living marker. Both in the module doc.
- A finished start whose removal fails: the file was emptied through the locked handle first; the next launch reads an empty marker and removes it unreported (relation test).
- Full disk with and without a cut-back: with it the file ends at `end`; without, the torn tail is written over by the next record, and a finish empties it (test the_writers_own_torn_tail_is_written_over, relation test).
- A crash that leaves zeros: zeros after the records are a torn last line and the last whole record is read (a_torn_last_record_reads_as_the_one_before). A `.marker` that is all zeros (a machine crash after the rename but before the header reached the disk) does not start with the magic word and is left alone for good, as in d3; it counts toward the scan's limit of 64 journal files. A machine (not process) crash within seconds after finish can bring the records back if the file system had not committed the emptying; then the next launch reports a finished start. Not solved: a sync on the window's thread at the end of every start costs more than this diagnostic is worth.
- THE ONE THING: finish reached => no later launch reports it. Holds for every injected fault (full disk at every byte of three records, cut-back failing or not, emptying failing, removal failing, both) except emptying AND removal both failing, where the file can't be changed at all; that one case is logged at the end ("the next launch may report this start as one that did not finish").

## Neighbour list
- create_marker: changed (no lock => no marker, staging removed).
- take_leftovers: changed (unlockable markers left alone).
- remove_stale_new: changed (removed only when its lock is had; was: unless WouldBlock).
- append_record, RecordFile: changed (length check and len_now removed; returns the new end).
- write_marker (reach, watchdog report): changed (no taken branch).
- finish: changed (clear_marker).
- Journal::begin: changed (passes File::try_lock).
- Leftover::parse, is_journal_file, the watchdog: not affected (reading and names unchanged).
- window-init.marker (window_gpu.rs), gpu_crash.rs: on main, not touched; follow-ups below.
- main.rs hooks, render.rs, docking.rs, frame.rs, people.rs, native_menu.rs: not affected by this commit (unchanged since d2's review).
- CLI, MCP, control channel, web: not affected; the journal exists only in the desktop binary. Undo, sync, presets, libraries: no relation.
- Older versions: main has no marker and d3 and earlier are unreleased, so no released version reads or writes these files. An unreleased d3 build on a lock-less folder would still scan markers it can't lock, but this build keeps none there, so there is nothing of ours for it to take.

## Tests (apps/lightcraft startup_stages)
- New the_writers_own_torn_tail_is_written_over: the review's probe 1 (write fails after 5 bytes, cut-back fails, the next record is written at `end` and the bytes are exactly header + that record) and probe 2 (tail past the end, a stage, finish: take_leftovers gives exactly [] and the folder is empty).
- New a_finished_start_is_never_reported_whatever_fails: the relation over every byte offset of three records x cut-back failing or not x the four emptying/removal outcomes; asserts exact leftovers ([]) and an empty folder whenever clear_marker reports success, and that it reports failure only when emptying and removal both fail.
- New without_locks_a_start_keeps_no_marker_and_touches_none: a living marker, a dead one and a stale `.new` file; a lock-less scan and create change no byte and no name; a launch with locks then reports exactly the dead one; the living one writes on and its end leaves nothing.
- Removed (what they tested is gone): a_marker_emptied_from_outside_gets_no_more_records, a_marker_cut_short_from_outside_gets_no_more_records (with its `any` assertion), a_marker_removed_from_outside_leaves_nothing, the cut_from_outside helper, FullDisk::len_now.
- Revert and half-right runs (each restored), all with RUST_TEST_THREADS=2:
  - scan reads an unlockable marker (d3): without_locks test fails.
  - create keeps a marker without a lock (d3): without_locks test fails.
  - stale `.new` removed when the lock errors (only WouldBlock spares it): without_locks test fails.
  - finish only removes, no emptying: relation test fails.
  - clear_marker always Ok: relation test fails.
  - d3's length check kept (as a seek to the end): torn-tail test fails.
  - no cut-back after a failed write: a_full_disk_keeps_the_last_whole_record fails.

## Regression pass (whole diff against main)
- startup_stages.rs, README, what's new: new on this pull request; README and what's new now also name a folder without file locks.
- Inputs that differ from d3: a lock-less folder (no marker, nothing scanned); a removal that fails after emptying (no warning now). From main: unchanged since the d3 review's pass (render.rs forget_all clears view_drawn and variant ageing per drawn frame; docking/frame add note_view_drawn; people.rs adds holds_back_faces; native_menu returns MenuFrame; main.rs journal hooks). The merge brought main's changes; no conflict in code.
- Ordinary cases near the new rule: WouldBlock (a living copy) is skipped as before; Ok is read as before; only Error differs. A local disk always gives Ok or WouldBlock, so ordinary starts are unchanged (an_ordinary_start_keeps_its_marker_to_the_end still writes every record exactly).

## Outside reader's pass
- No new state, flag or retry; one function and one fn-pointer type for the lock (the test's stand-in).
- A start on a lock-less share now logs "no stage marker in the settings folder (the folder gives no file locks: ...); stages go to the log only" once per launch, plus one info line per unlockable marker in its scan.
- A stale `.new` file on a lock-less folder whose removal failed at create stays until a launch with locks: harmless, counted toward the scan limit.

## Checks
- Run (RUST_TEST_THREADS=2): cargo test -p lightcraft --bins startup: 34 passed. cargo test -p lightcraft (whole desktop app test set, startup tests included): 226 passed (plus three single-test targets, 1 each). cargo test -p lightcraft-ui-egui --lib -- first_view people_view renderer_reset queued_face thumbnail (the pull request's ui-egui tests and their neighbours): 182 passed. cargo fmt --all --check: clean. cargo clippy -p lightcraft --bins --tests -- -D warnings: clean. cargo xtask wasm: passes (after installing the wasm32 target; the first try failed only because it was missing).
- Not run: cargo xtask ci, the full ui-egui suite (runs out of memory here), a real app run, Windows and macOS, a real lock-less share.

## Thread replies
PRRT_kwDOU1ac_M7JQY-3: Records are appended after the complete ones and the reader takes the last line that ends, so a kill or a full disk mid-record leaves the previous record readable (tests for torn and empty last records and a full disk at every byte). The marker is now also changed only by the copy that holds its lock: where the folder gives no locks a start keeps no marker, and a launch leaves any marker it can't lock alone, so no other process can cut a living marker short either.
REVIEW: Both findings came from a marker another copy could change, so that case is gone instead of detected: no lock, no marker, and a scan only touches markers it locked. The length check and "taken" are removed; the writer's own torn tail is written over at the end of the complete records, and a test checks over every injected fault that a start that reached its end is never reported.

## PR body (full)
Startup stages: the log says how far a start got

Part of #260.

When LightCraft closes or stops responding while it is still starting, nothing says how far it got. Now each start logs the stages it reaches: reading the settings, starting the window's renderer, opening the library, setting up the window, the first frame, waiting to draw the photo view, and restoring the last view. Each stage is also added as one line to a small marker in `startup/` in the settings folder until startup has finished.

The next launch reports a start that never finished, for example: "startup: an earlier start of LightCraft (0.24.0) did not finish: it stopped while opening the library, last recorded 12.3 s after it was launched", and removes its marker. A start still going after 10, 30 and 120 s of running time logs its stage and records it again with the time. So a start that hangs and is then ended shows roughly how long it ran, not only when the stage began. Time when the process was paused or the computer slept is not counted.

Finished means the photo view has been drawn with part of it on screen and its own pictures are in. Pressing a key or button, typing or scrolling also counts; on macOS, choosing a menu bar item by click or shortcut counts too. The pointer only moving does not. A renderer that starts over (a new screen profile or another library) waits for the view to be drawn again. The People view counts as drawn only once its unnamed faces have their first order. A quit, a closed window or a relaunch during startup ends it without a report.

The marker:
- One per process, under an OS lock while that copy runs. Only the copy holding a marker's lock writes to it; a launch reads and removes only markers whose lock it gets. A locked marker is a start in flight and is left alone. A crash or kill releases the lock.
- Created under a `.new` name, with its header, locked, and only then renamed, so another copy's scan never sees it unlocked or without a header. The random part of the name keeps two computers that share a settings folder apart.
- Only ever added to: each record is a line after the complete ones, so whenever the process is killed or the disk fills, the last complete record is in the file. The next launch reads the last line that ends. A marker holds at most ten records, under 1 KiB.
- At the end of startup it is emptied, then removed. If the removal fails, the next launch finds it empty and removes it without a report: a start that finished is never reported as one that did not, unless the file can be neither emptied nor removed, which is logged.
- Holds the version, process id, stages and times; never a path or a library name.
- Only files with the journal's own names and contents are read or removed. Anything else in the folder stays.

With `--memory`, `LIGHTCRAFT_NO_PREFS`, a settings folder that can't be written or one whose file system gives no locks (some network shares), there is no marker: the stages go to the log only, and such a launch leaves other copies' markers alone. Known limits: a file system that grants locks it doesn't enforce between computers, or drops a lock while a copy holds it, can still let another computer's launch take a running start's marker; a machine crash within seconds of the end can bring back a marker whose emptying had not reached the disk. The watchdog only writes to the log and never stops anything.

Tests cover a start that died, two copies at once, the same process id on two computers, files that aren't the journal's, a hung start's time, torn and empty last records, a full disk with and without its cut-back, a folder without locks, that a finished start is never reported whatever write, emptying or removal fails, the watchdog's marks, and when startup counts as finished (view, input, renderer reset, People view).

## Follow-ups
- apps/lightcraft/src/window_gpu.rs:159 WindowGpu::arm rewrites window-init.marker in place (set_len(0), then write); a kill between them loses which renderer failed. On main.
- apps/lightcraft/src/gpu_crash.rs:80 record_gpu_lost uses fs::write, same fault. On main.
- An all-zero `.marker` (machine crash after the rename, before the header reached the disk) is never removed; it counts toward the scan limit. Same as d3.
- Squash the d2/d3 commit pairs and this one when the pull request is taken.
