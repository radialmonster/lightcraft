Reviewed: ea4301efbf982077a8d7643f0dee5a0e3c42fdc4
Verdict: NOT CLEAN

review-7015-w2: one commit (ea4301efb) on 429683a58, judged against judge report part A and the author's second "New issue".

Root cause
The lost-device exit (watch_window -> on_exit, apps/lightcraft/src/main.rs:272, :521) is the first controlled exit that reaches trash_run::settle_at_exit without passing defer_quit, and the at-exit settle asked a narrower question than the close: it waited only briefly for a Move Files to Trash run and never for the Trash lease. The commit fixes that for the lease of an Undo/Redo (a bounded wait that takes the task's result; real, tested, fails without it) but keeps the old 100 ms detach for a running Move Files to Trash run, which is the same cause on the other half of the lease. So the cause is removed for history work only; the exit still does not wait as an ordinary close does for every holder of the lease.

Finding 1 (blocks): a running Move Files to Trash is detached after 100 ms at the lost-device exit
- Where: trash_run.rs:423-444 settle_run_at_exit (unchanged, called from settle_at_exit :382). It sets cancel, waits recv_timeout(100 ms), and on a timeout drops the receiver; a run with `stopping` set returns at once. The worker then finishes the file in hand, its Worked can't be sent, the dropped work (trash_job.rs:1669 Drop for Moved) puts the moved files back on the worker thread, while on_exit goes on to close_library and the process ends (exit(0) on macOS, main returns elsewhere). The put-back is killed part-way.
- Steps: select many photos (or ones on another drive / a share), Move Files to Trash, confirm; while it runs the window's GPU device is lost (driver reset, DX12 out of memory).
- What happens: files already moved stay in the system Trash; the catalog never recorded them (finish_trash never ran), pending_trash_restores lives in memory only, and settle_run_at_exit returns nothing, so watch.last_save is None and the restart opens the library quietly. Photos show as missing with nothing recorded and no message. Same harm as part A, by the same exit.
- Main: the ordinary close waits until the run is gone (notices.rs:411 poll_trash_quit); only Force Quit reaches this detach, after the stalled-quit text warns exactly of this (notices.rs:421). Main has no lost-device exit, so this pull request adds the path without the person's choice.
- Evidence: probe in forced_exit_puts_the_file_in_hand_back (trash_files.rs:977, not forced): right after finish_background_file_work_at_exit returns, session.trash_busy() is still true (assert !trash_busy fails at :978), i.e. the worker still holds a file and the lease when the library would close.
- Smallest fix, same place: in settle_at_exit, unless quit_force_trash, treat a run like the history work: set cancel, then loop until !file_work_running(app) or HISTORY_EXIT_WAIT, calling trash_run's own poll (so `received` applies Worked by finish_trash, or put_back for a stopping run, and clears trash_run) and tasks::poll; return the same Some(message) at the limit. Keep the 100 ms detach only for the forced quit. The cancel stops the worker after the file in hand, so the normal wait is one file long. Test: the probe above, asserting the photos moved so far are recorded as trashed (or put back) and trash_busy() is false before close_library.

Other points the brief asked about (no finding)
- 60 s with the window gone or blank: on_exit runs with frames stopped; the window may show blank or "not responding" for up to 60 s. Main leaves it blank indefinitely after a loss, so not worse. Note only.
- Deadlock: the history worker needs only its slot mutex and the files (trash_run.rs:300-319); finish runs on the exit thread via tasks::poll; no lock is held by on_exit across the wait. None found. tasks::poll also applies other tasks' completions during the wait (as drain_ui_completions already does just before); harmless at exit.
- Quit pressed during the wait: nothing reads input in on_exit; the quit was already noted (note_quit_while_closing at :516). Fine.
- Restart: the wait is before close_library and the restart after on_exit, so no copy opens the library before it closes. At the limit last_save is non-empty -> no restart, and the stop message shows the new text. True as the author says.
- Message at the limit (trash_run.rs:411): clear, English, says what to look for. Fine.
- Ordinary close: defer_quit / poll_trash_quit now ask file_work_running; old and new give the same result for every (run, lease, forced) combination. Drop ignores the new return value; Drop still settles only with a run (author's follow-up).

Regression list against the base head (inputs whose result differs): lost-device exit with Undo/Redo file work running, not forced -> now waits up to 60 s and records it (intended); same at the limit -> message and no restart (intended); forced quit -> unchanged; no file work -> unchanged; run present -> unchanged (finding 1).

Reply and pull request sentence in the author's report: true of the code for Undo/Redo. Neither may claim the exit waits for Trash file work in general while finding 1 stands.

New issues
- Drop for LightcraftApp (crates/ui-egui/src/app.rs:1652) settles only with a run, so a headless end with Undo/Redo file work running waits for nothing. Author's follow-up; code this pull request adds; not a user-facing desktop path. Main: no such history task.

Notes
- No test covers the 60 s limit path or the message joined into watch.last_save (main.rs:533-539).

Checks
- cargo test -p lightcraft-ui-egui --lib tests::trash_files: 34 passed at the head.
- History branch disabled: both the_exit_after_a_lost_window_* tests FAIL at trash_files.rs:1021 (lease held); forced test passes. Probe for finding 1 fails at :978.
- cargo fmt --all --check: clean.
- cargo +stable clippy -p lightcraft-ui-egui -p lightcraft --all-targets -- -D warnings, rustc 1.101.0: clean.
Not run: full ui-egui suite, cargo xtask ci, wasm check, desktop app tests, Windows/macOS builds.
