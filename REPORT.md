# 7015-w2: the lost-window exit waits for Trash Undo/Redo file work

Branch claude/7015-w2, head ea4301efb (one commit), base 429683a58cee7e0a923ece7c96d7dd58f724220f (the pull request's head). No merge of main.

## Root cause
Symptom: after a lost window device, the catalog says an Undo (Redo) of Move Files to Trash is done while files are still in the Trash (still in their folders).
- Why: on_exit (apps/lightcraft/src/main.rs:521) closes the library right after finish_background_file_work_at_exit -> trash_run::settle_at_exit.
- Why does that not wait: settle_at_exit (trash_run.rs, before: `let Some(run) = app.trash_run.take() else { return }`) only looked at a Move Files to Trash run, never at the Trash lease an Undo/Redo's history task holds (session.trash_busy()).
- Why was that enough before: every exit used to pass defer_quit first, which asks "run or lease?" and holds the quit. The lost-device exit (watch_window, main.rs:272) is the first that skips it. So there were two rules: defer_quit/poll_trash_quit asked "run or lease", the exit settle asked "run" only. Evidence: the two new tests fail at trash_files.rs:1020 (`!trash_busy()`) without the fix.
- The decision in the code: the exit settle had its own, narrower question. Fix: one question, trash_run::file_work_running (run or lease), asked by defer_quit, poll_trash_quit and settle_at_exit.
Other symptoms of the same cause: the Redo direction (photos gone from the library, files still in folders), and the history entry's Trash step staying Pending (so the reverse can't run later). Both covered by the tests. pending_trash_restores is never made either; covered, since the work is now recorded.

## What changed
- trash_run.rs: new `file_work_running`; defer_quit uses it (same behaviour). settle_at_exit, when there is no run and the person did not force the quit, calls finish_history_at_exit: it polls the task list (tasks::poll) until the lease is free, i.e. finish_history ran and recorded the step (HistoryDone::finish lets the lease go). Returns Some(message) at a 60 s limit. The run branch is unchanged (moved to settle_run_at_exit).
- notices.rs poll_trash_quit: asks file_work_running (same behaviour).
- app.rs: finish_background_file_work_at_exit returns that Option; Drop ignores it.
- main.rs on_exit: on a lost device, the message joins what the close left unsaved in watch.last_save.
How I know the completion can be taken with a lost device: the history task's result comes through an mpsc channel in app.tasks (tasks.rs start/poll), not through a frame or the GPU; the wait applies it with the window's last ctx (or a default one). The tests run the exit with no frames.
The limit: a dead share can block a rename for ever, and nobody can answer the stalled-quit question now. At 60 s the exit goes on: the library is saved as it is, an error is logged, and watch.last_save gets "LightCraft closed while files were still being put back from the Trash or moved to it. Some photos may show as missing: look for their files in the Trash or in their folders." A non-empty last_save means no restart opens the library (after_loss: unsaved -> no restart, not quiet) and the stop message shows that text. Restart order: the wait is before close_library, and the restart comes after on_exit, so it can't start before the library is closed.
An ordinary close is unchanged: it reaches on_exit only after defer_quit saw the lease free (the wait finds nothing), or after Force Quit (quit_force_trash: no wait).
Simpler design considered: a fixed 2 s wait (the judge's). It leaves a large batch or a Trash on another volume half done, the case that matters.

## Neighbour list
- defer_quit, poll_trash_quit (ordinary close): changed to the shared question, same results.
- ask_erase_later (trash_run.rs:185): asks the same two plus dialog/quit; not a way out, not affected.
- Drop for LightcraftApp (app.rs:1650): settles only when a run exists, so a history task at Drop (tests, headless) is not waited for. Not affected by this change; follow-up below.
- lightcraft-web: does not call finish_background_file_work_at_exit (grep); wasm branch of the wait does one poll (work runs inline there).
- CLI / MCP: Session-level undo runs file work inline (no execute_trash_history_apart), not affected.
- cfg(windows)/cfg(macos) uses of the changed signature: none besides main.rs on_exit, which is not cfg'd (grep finish_background_file_work_at_exit|settle_at_exit over the repo).
- Library switch half way: openLibrary/newLibrary refuse while the lease is held (trash_busy), not affected.

## Tests (crates/ui-egui/src/tests/trash_files.rs)
FolderBin's put_back now waits at the gate for files going back into a `held` folder.
- the_exit_after_a_lost_window_waits_for_the_file_work_of_an_undo / _of_a_redo: put-back (move) held on the gate, another thread opens it 300 ms after the exit sequence starts; then finish_background_file_work_at_exit, then close_library. Asserts: no message, lease free, task list empty, files where the catalog says, and the reversing step is recorded (Redo/Undo through execute_trash_history_apart hands back file work, not Pending, and moves the files).
- a_forced_quit_does_not_wait_for_the_file_work_of_an_undo: with quit_force_trash the exit returns at once, work still held.
Without the fix (history branch off): both exit tests FAIL at line 1020 (lease still held); the forced test passes (expected, it guards the other side).
Half-right versions tried: (1) wait also on a forced quit: forced test FAILS (60 s wait). (2) wait for the lease without taking the task's result (no tasks::poll): both exit tests FAIL (times out, returns the message, lease still held).

## Checks
- cargo fmt --all --check: clean.
- cargo +stable clippy -p lightcraft-ui-egui -p lightcraft --all-targets -D warnings, rustc 1.101.0 (rustup update stable): clean.
- cargo test -p lightcraft-ui-egui --lib tests::trash_files: 34 passed.
- cargo test -p lightcraft -- loss lost (the lost-window/exit tests of the desktop app): 22 passed.
- cargo check -p lightcraft-ui-egui --target wasm32-unknown-unknown: builds; no warning in the changed files (the warnings it prints are in files this commit does not touch).
Not run: full ui-egui suite (runs out of memory here), cargo xtask ci, Windows/macOS builds.

## New issues
- Drop for LightcraftApp (crates/ui-egui/src/app.rs:1650) settles only `if self.trash_run.is_some()`: a headless end (CLI snapshot, a test) with an Undo/Redo's file work running closes nothing and waits for nothing; the worker is killed with the process. Steps: headless, Move Files to Trash, Undo on a slow volume, end the run. Expected: the work is recorded before the library closes. Main: no such history task on main (the pull request adds it).
- settle_run_at_exit still detaches a cancelled Move Files to Trash run after 100 ms at the lost-device exit; the process then ends and the detached worker can't finish putting files back. Pre-existing in the pull request's design, not this finding.

## Reply to CodeRabbit
Confirmed and fixed. The at-exit settle now asks the same question as an ordinary close (a Move Files to Trash run or the Trash lease), and unless the person forced the quit, it takes the Undo/Redo file work's result from the task list until the lease is free, before the library closes. The result comes through the task channel, not a frame, so it works with the device gone. If a share stops answering, it gives up after 60 s, and the lost-window message tells the person to look for the files in the Trash or their folders, with no restart. Tests cover Undo, Redo and a forced quit.

## Sentence for the pull request's text
After a lost window device, the exit waits for the file work of an Undo or Redo of Move Files to Trash (up to 60 s) and records it before the library closes, as an ordinary close does.
