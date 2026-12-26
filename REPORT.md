Review of claude/6901-r3 at e70660e6a: only its last commit, on top of fb5009d51. The earlier commits were reviewed in claude/report-6901-r2-review. Fix report: claude/report-6901-r3.

Verdict: CLEAN

The earlier finding is fixed
- macOS start_again_after_loss (apps/lightcraft/src/main.rs:296-330) now shows stopped_while_running whenever it does not start the app again: after a second loss (relaunched_after_gpu_lost), with launch files held, with Finder opens waiting, with an in-memory library, when relaunch_after_failure and restart_after_gpu_lost both return false (retries used up, no current_exe, a failed spawn), or when nothing was armed. Only a Finder quit request stays silent. WindowStart.log_file is set from app_log_file (main.rs:1037), so the dialog names the log.
- No path ends silently, loops or shows the dialog twice:
  macOS: on_exit runs once and ends in exit(0) (main.rs:445), so main's code after run_native, which has the Linux/Windows dialog, is never reached. relaunch_after_failure, relaunch_after_gpu_lost and respawn show no dialogs. If the window closes on a loss and then the renderer panics, on_exit does not run and main shows one dialog.
  Linux/Windows: unchanged except for the shared text (main.rs:1068-1070). Each case still ends in exactly one stopped_while_running, a relaunch, or a restart.
  Loops: every relaunch and restart counts against the same MAX_RETRIES bound (window_gpu.rs:686). On macOS, a process that was itself a GPU-loss restart never restarts again. Elsewhere the 120 s too_soon guard still applies.
- The decision order matches main's: try the next renderer first, then disarm, record the loss, and restart on the CPU, else show the dialog.

Nits from the r2 review
- Pass index: settled. WindowWatch::painting counts only pass 0 (window_gpu.rs:447-450). check() still runs on every pass, so a loss in pass 1 of the first frame sees painted == 1 and counts as a first-frame loss, which is correct. I reverted the guard (pass_index != 0 && false) and both tests failed: tests.rs:1832 and window_gpu.rs:845. With the guard restored, both pass.
- install() doc: reworded as the nit asked (window_gpu.rs:410-413).
- Finder paths taken but not opened: left as a follow-up. main has the same gap.

New nits (not findings)
- main.rs:318 and 329 on macOS, and main.rs:1091-1137 elsewhere: the dialog text from stopped_text(.., Some(reason)) says "LightCraft renders on the CPU from its next start". In two cases nothing was recorded: an in-memory library, and a record_gpu_lost write that failed. Main says the same on Linux and Windows, so the macOS path now matches existing behaviour. Follow-up below.
- macOS shows the native dialog from inside on_exit, while winit is still handling an event and the window with the lost device is still open. Before this change, Linux and Windows showed it only after run_native had returned. Nothing should go wrong (rfd's macOS dialog runs modally on the main thread, and exit(0) follows), but this was not run on a Mac.

Out-of-scope follow-ups
- The stop text promises CPU rendering when nothing was recorded. stopped_text is at apps/lightcraft/src/launch.rs:161, and its callers pass Some(reason) even when record_gpu_lost was not run or failed. Scenario: an in-memory session, or a read-only settings folder, loses the device; the next start uses the GPU again despite the message. Fix: pass whether the loss was recorded and leave out that sentence when it was not.
- The ones already listed in claude/report-6901-r3: macOS finder.rs:21-26 paths are not carried over, first-frame memory, the GL "Could not lock adapter context" panic, and a fallback remembered after a brief out-of-memory loss.

Checks run on e70660e6a
- cargo fmt --all --check: ok
- cargo clippy -p lightcraft --all-targets -- -D warnings (Linux): ok
- RUST_TEST_THREADS=2 cargo test -p lightcraft --bins: 198 passed
- Revert check of the pass-index guard: the 2 tests failed as expected; with the guard restored, all pass
Not run: the aarch64-apple-darwin check and clippy (the fix report did a type check and lint; I did not repeat it), any macOS link or run, Windows builds, a real device loss, lightcraft-gpu tests and the wasm check (this commit changes only apps/lightcraft), cargo xtask ci.
Hygiene: no CRLF, no scratch files, no unrelated changes, no other vendors' names. The commit message matches the diff, and the draft PR text in the fix report matches the branch.
