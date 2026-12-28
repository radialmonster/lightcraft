# 7015-w3: the lost-window exit waits for a Move Files to Trash run too

Branch claude/7015-w3, head 4d07fdd2f (one commit), base ea4301efbf982077a8d7643f0dee5a0e3c42fdc4 (claude/7015-w2). No merge of main.

## Root cause
Symptom (finding 1 of claude/report-7015-w2-review): at the exit after a lost window device, a running Move Files to Trash is cancelled and let go after 100 ms; the process ends while its worker puts files back, nothing is recorded, and the restart opens the library quietly.
- Why: settle_at_exit (trash_run.rs, at w2) had two branches: a run went to settle_run_at_exit (cancel, recv_timeout 100 ms, then drop the receiver; a `stopping` run was dropped at once), and only "no run" waited for the lease.
- Why two: w2 added the wait for the history task beside the old forced-quit detach instead of replacing it, so the exit still answered "run or lease?" with two rules, and the stricter one applied only to the lease's history holder.
- The decision in the code: the exit decided by WHO holds the lease, not by whether the person forced the quit. Fix: settle_at_exit decides on quit_force_trash only. Forced: the old 100 ms detach (now detach_run_at_exit), unchanged. Not forced: cancel a run (it stops after the file in hand), then one loop takes the run's result (trash_run::follow -> received: finish_trash, or put_back for a run of another library) and the history task's (tasks::poll -> finish_history) until !file_work_running, or the limit passes and the message is returned.
Other symptoms of the same cause, now covered: a run the person already stopped with the row's ✕ (also detached after 100 ms before), a run of another library (`stopping`, detached at once before; now put back by `received`), the survey phase (Surveyed with cancel ends the run and drops the plan and its lease).
A run waiting on the window: none. The worker never waits for an answer from the window: the Erase question is asked after the run (ask_erase_later), and files needing it just stay (trash_job.rs:1124-1131). So the wait is one file long after the cancel, bounded by the limit on a stuck share.
Earlier rounds in common: each exit path got its own settle rule. Now there is one rule, shared with the ordinary close's question (file_work_running), and one loop.

## What changed
- trash_run.rs settle_at_exit: as above; finish_history_at_exit folded into it; HISTORY_EXIT_WAIT replaced by the app field below.
- lib.rs/app.rs: `pub exit_file_work_wait: Duration` (60 s), so tests can use a short limit.
- main.rs: comment on on_exit.
- forced_exit_puts_the_file_in_hand_back now sets quit_force_trash (it tests the forced detach, which is unchanged).

## Neighbour list
- defer_quit / notices::poll_trash_quit (ordinary close): not affected; a non-forced close reaches on_exit with no file work, so the loop returns at once.
- Forced quit (on_exit after Force Quit): unchanged (detach_run_at_exit, no wait for history).
- Drop for LightcraftApp (app.rs:1652, only with a run): a headless end with a run now waits for it (up to 60 s) instead of the 100 ms detach; same rule, records the work. History-only Drop still waits for nothing (w2 follow-up, unchanged).
- lightcraft-web / wasm: one pass (work runs inline); lightcraft-web does not call this.
- CLI / MCP: trash work runs inline there; not affected.
- cfg(windows)/cfg(macos)/wasm uses of the changed items: settle_at_exit and finish_background_file_work_at_exit signatures unchanged; the new field is set only in LightcraftApp::new (app.rs:201), no other struct literal (grep). The desktop test is cfg(all(unix, not(target_os = "macos"))) like its neighbour (needs a Trash).

## Tests
- ui-egui tests::trash_files: the_exit_after_a_lost_window_waits_for_a_move_to_trash_run and ..._waits_for_a_run_already_stopped (exit_waits_for_a_run, trash_files.rs:993): file held on the gate, opened 300 ms into the exit; asserts no message, run gone, lease free, the moved file recorded as trashed, the one not reached in the library with its file, before close_library. the_exit_after_a_lost_window_gives_up_on_trash_work_at_its_limit (:1034): 200 ms limit, message returned, work still held, close_library Ok.
- lightcraft (desktop) trash_work_the_exit_gives_up_on_keeps_a_lost_window_from_starting_again (tests.rs:2177): limit 200 ms through on_exit after a recorded loss; watch.unsaved has the message, after_loss gives no restart and is not quiet.
- Without the fix (trash_run.rs at w2): all four FAIL (trash_files.rs:1013 lease held x2, :1043 no message; tests.rs:2236 no unsaved text). Forced and Undo/Redo tests pass both ways.
- Half-right tried: wait without cancelling the run: ..._waits_for_a_move_to_trash_run FAILS (:1015, the photo not reached was trashed too). Not tried with a build: waiting also on a forced quit (forced_exit_puts_the_file_in_hand_back would hit the limit with the run still held).
- "A run of another library (`stopping`)" has no test: it can't be reached while a run holds the lease (openLibrary/newLibrary are refused, asserted in forced_exit_puts_the_file_in_hand_back); the code path is received's existing put_back.

## Checks
- cargo fmt --all --check: clean.
- tests::trash_files (lib test binary built for ui-egui + lightcraft together): 37 passed.
- desktop app `loss lost` filter: 23 passed (incl. the new one and a_trash_result_the_exit_cannot_write...).
- cargo +stable clippy -p lightcraft-ui-egui -p lightcraft --all-targets -- -D warnings, rustc 1.101.0 (rustup update stable): clean.
- cargo check -p lightcraft-ui-egui --target wasm32-unknown-unknown: builds, no warning in the changed files.
Not run: full ui-egui suite, cargo xtask ci, Windows/macOS builds.

## Regression list against w2
Inputs whose result differs: lost-device exit, not forced, with a run (any phase, stopped or not) -> waits and records (intended); same at the limit -> message, no restart (intended); headless Drop with a run -> waits instead of 100 ms (same rule). Forced quit, no file work, Undo/Redo-only: unchanged.

## New issues
- Drop for LightcraftApp (app.rs:1652) still settles only when a run exists: a headless end with only an Undo/Redo's file work running waits for nothing (from w2, unchanged; main has no such task).

## Reply to CodeRabbit
Confirmed and fixed. Unless the person forced the quit, the exit after a lost window now stops a running Move Files to Trash after the file in hand and, in one wait with the file work of an Undo or Redo, takes their results until nobody holds the Trash lease, so what moved is recorded as trashed (or put back) before the library closes. A share that stops answering is given up on after 60 s; the message then says to look for the files in the Trash or their folders, and no restart opens the library over it.

## Sentence for the pull request's text
After a lost window device, the exit stops a running Move Files to Trash after the file in hand and waits (up to 60 s) for it and for the file work of an Undo or Redo, recording the result before the library closes, as an ordinary close does.
