Reviewed: 4d07fdd2fce1a015061583d767879c687ccb8d0e
Verdict: CLEAN

review-7015-w3: one commit (4d07fdd2f) on ea4301efb, judged against finding 1 of claude/report-7015-w2-review. w2+w3 sit linearly on 429683a58 and are ready to push.

Root cause
The lost-device exit reached settle_at_exit without defer_quit, and settle_at_exit chose its rule by who held the Trash lease (run: 100 ms detach; history: wait) instead of by whether the person forced the quit. The commit makes quit_force_trash the only switch: forced keeps the 100 ms detach, otherwise the run is cancelled and one loop takes the run's result (follow -> received: finish_trash / put_back) and the history task's (tasks::poll) until file_work_running is false or the limit passes. That removes the cause, not a symptom: the exit now asks the same question as the ordinary close (file_work_running) for every holder of the lease.

Holders covered (read and tested)
- Survey phase: cancel set first, so Surveyed (even if already queued) hits received's cancel branch; the plan and its lease drop.
- Moving: work_real stops after the file in hand; Worked is recorded by finish_trash before close_library (tested, fails without the fix at trash_files.rs:1013).
- Already stopped with the row's x: same path (tested, fails without the fix).
- Run of another library (stopping): received's existing put_back; unreachable while the run holds the lease (openLibrary refused).
- Undo/Redo: unchanged from w2 (tests pass with and without w3).
- Two in a row: history and a run can't both hold the lease; the loop exits only when both are gone.
- Completion during the wait: report() only sets a toast and queues an Erase question (ask_erase_later is not called in the loop); no dialog, no new work.
- Forced quit: unchanged (detach_run_at_exit); forced_exit_puts_the_file_in_hand_back now sets the flag and passes.
- Ordinary close: reaches on_exit with no file work; loop returns after one pass.
- Limit: message says to look in the Trash or folders; joined into watch.last_save, so after_loss gives no restart (desktop test passes).

Regression list against w2 (inputs whose result differs)
- Lost-device exit, not forced, run in any phase or stopped: waits and records (intended).
- Same at the limit: message, no restart (intended).
- Headless Drop with a run: waits up to exit_file_work_wait instead of 100 ms (same rule; tests open their gates on drop, OpenGateOnDrop drops before Headless, so no hang).
- Every non-forced exit now runs tasks::poll once even with no file work: completions finished since the last frame are applied before close_library (they were dropped before). Benign; note only.
- Forced quit, Undo/Redo only, no work: unchanged.

New issues (non-blocking)
- After the exit gives up at its limit, the app's Drop waits a second full limit. What a person does: Move Files to Trash on a share that stops answering, window device lost (Linux/Windows). What happens: on_exit waits 60 s and leaves trash_run in place (it no longer takes it, unlike w2); eframe then drops LightcraftApp, Drop sees trash_run Some (app.rs:1653) and waits another 60 s, then calls close_library again. The invisible process holds the library lock ~120 s, so a relaunch in that minute is refused as in use. No loss: a result arriving then is recorded and saved. Should: at the limit, take the run and detach it (detach_run_at_exit), or have Drop skip what on_exit already settled. Probe: limit 200 ms, then drop with the gate closed and limit 1.5 s: drop took 1.507 s. The new tests even rely on it ("the app's end takes the result"). Main: no (code this PR adds); macOS: no (exit(0) skips Drop). Rare (share stuck > 60 s), so not blocking.
- Drop with only Undo/Redo file work still waits for nothing (author's, from w2).

Notes
- Author's neighbour list omits the second wait above; otherwise accurate.
- Reply to CodeRabbit and the pull request sentence: true of the code.
- Drop during a panic's unwinding with a run now runs received/finish_trash; a second panic there would abort. Rare; note only.

Checks run
- cargo test -p lightcraft-ui-egui --lib tests::trash_files at head: 37 passed.
- trash_run.rs reverted to ea4301efb: the three new run/limit tests FAIL (trash_files.rs:1013 x2, :1043); undo/redo tests pass.
- cargo test -p lightcraft --bin lightcraft trash_work_the_exit_gives_up: 1 passed.
- cargo fmt --all --check: clean.
- cargo +stable clippy -p lightcraft-ui-egui -p lightcraft --all-targets -- -D warnings, rustc 1.101.0: clean.
Not run: desktop test without the fix, full ui-egui suite, cargo xtask ci, wasm check, Windows/macOS builds.
