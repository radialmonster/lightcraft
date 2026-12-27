Reviewed: ab539900b1e43fdc4f2f390f6850061c2dedbd1a
Verdict: NOT CLEAN

Review of pull request #7015 (issue #6901) at claude/7015-d11, whole diff against merge base 189649f6b, newest commits d10 (8419699f6, try_update) and d11 (ab539900b, the restart decided on the exit's last save) read closely. One Low finding: a rule d11 adds to keep the app from starting again over unsaved changes has no test, and every test still passes with it removed. The fix is otherwise right at its root.

Neighbour list (made before reading the author's report)
- Writers of the watch's unsaved slot: the loss pass (main.rs:290-294), on_exit's pending mark (main.rs:507-510), and the answer after close_library (main.rs:521-531).
- Readers: main after run_native (main.rs:1237 after_loss input, main.rs:1298 with_unsaved on every Err exit, loss or not) and macOS start_again_after_loss (main.rs:392).
- Catalog writes after the loss pass: on_exit steps (drain_ui_completions, note_quit_while_closing, trash settle_at_exit -> finish_trash, Photo Server import stop, save_settings_at_exit, close_library: end_interaction, persist, save_view, prefs.json, locations, snapshot), then the second ui.json save, stop_background_work_at_exit, remember_incomplete_image. Then LightcraftApp::drop (app.rs:1647, closes only when a Trash run is left), face index Drop (face files, not the catalog).
- Other ways into on_exit: eframe save_and_destroy on wgpu and glow (both call on_exit once, after egui's on_exit and App::save, which LightCraft does not implement), the macOS menu or Finder Quit from logic (main.rs:462), and every existing test that calls on_exit.
- Ordinary exits with a WindowStart but no loss: the pending mark and the new answer are written but read only by main's with_unsaved on an Err exit.
- Panics: in on_exit before the answer, in on_exit after it, in the renderer before any loss pass, in a closing pass after the loss pass, in Drop.
- Platforms: Windows and Linux (main decides after run_native), macOS (on_exit decides and exits), wasm (notices.rs compiles there; on_exit and window_gpu are desktop only).
- save_for_close's other users (close button, Quit, Try Saving Again): the left_unsaved split.
The author's list covers all of these except main's with_unsaved on a panic without a loss (see the regression pass) and the extra flush's wait.

Findings
1. Low. The pending mark has no test, and the PR's tests all pass without it. apps/lightcraft/src/main.rs:507-510 writes "LightCraft stopped before it finished saving the library" into the slot as on_exit starts. That is the only thing that stops a restart when on_exit panics after a loss pass that saved everything. Scenario: the loss pass saves everything, so the slot is None. Then a change reaches memory that no save has written, the drive fails, and close_library panics in the store. main reads None and starts a copy over a catalog without the change. I replaced the mark with `let _ = watch;`: all 220 tests of the app still passed. The author's report says this cannot be tested without a test-only hook. That is not true: a catalog Store test double that panics in append or write_atomic does it in about 40 lines, the same way the PR's Unplugged double fails. My probe (not pushed) passes at this head and fails without the mark. In order: a loss pass that saves everything (asserts None); then fail=true, album.create, so unsaved is Some; then armed=true and on_exit in catch_unwind; then assert that watch.unsaved() is Some. Fix: add that test (cfg(not(target_os = "macos")), like its neighbours).

Root cause
- The cause I found before reading the author's: on d10, after_loss read WindowWatch::unsaved, which only the loss pass wrote (d10 main.rs:290-293, could_not_save, never cleared). on_exit wrote the catalog after that pass: it settled Trash work, stopped the Photo Server import, ran end_interaction and save_view in closing_snapshot, and retried prefs.json and locations. Nobody updated the answer, so the decision was taken at the wrong point in time. That matches the author's cause.
- The fix acts at that cause. The slot is now replaced, not set once: the loss pass, a pending mark at the start of on_exit, and the answer read after close_library, which is the last step that writes the catalog. It uses the same rule as save_for_close (left_unsaved, a pure extraction; save_for_close returns the same thing for every input). I checked the steps after the answer: the ui.json save (prefs.rs:166, no session writes), app.shutdown (renders, GPU gate, warm-up; no catalog), remember_incomplete_image (a marker in the settings folder), the macOS lock release and update, and LightcraftApp::drop (closes only when a Trash run is left, which settle_at_exit has taken). None of them writes the catalog.
- Other paths to the same fault: a Trash result at exit (the author's test), a first failure that the exit writes (the author's test), and a panic inside on_exit (my probe, covered by the mark). A panic after the answer leaves the true answer. A hang before the answer: settle_at_exit waits at most 100 ms, the Photo Server stop 2 s, a log flush 1 min, the same as main's exit. A hang in close_library on a stalled drive hangs main's ordinary quit the same way.
- Not a symptom fix: no new flag at a caller, no retry, no wait. One slot, written last, read by the one decision. The earlier rounds' quit question had the same shape and was fixed the same way.
- Follow-up 1 of the author (the renderer panics before on_exit runs): it does not belong to this pull request. Before any loss pass, main already restarts after a renderer panic over a lost device with no unsaved check (main's main.rs, the restart_after_gpu_lost branch). The PR only adds an input that can stop that restart. After a loss pass, the only catalog change left is a Trash result applied by LightcraftApp::drop (app.rs:1647, untouched), and main restarts over that panic just the same. The body's Known limits says so. A real fix hands Drop's answer to the host, as the author says.

d10 (try_update): correct. AtomicUsize::try_update has the same arguments and is stable since 1.95, the repository's rust-version. No fetch_update is left anywhere in the repository. clippy -D warnings with rustc 1.101.0 passes.

Questions from the brief
- Every on_exit step after the answer, on Windows, Linux and macOS: listed above. None writes the catalog. On macOS the decision (start_again_after_loss, main.rs:557) runs after all of them, before exit(0). Elsewhere main decides after eframe drops the app.
- A step before the answer panics: the slot holds the pending sentence, so there is no restart and the message names it (proved by the probe at this head). It hangs: no decision is made, as main's quit would also hang there. Neither is new.
- Quit and close without a lost device: main's start_again_after_loss returns early when closed_on_loss is None, and main's decision needs window_lost. Only two things differ. One is the message after a panic inside on_exit (regression pass). The other is one more log flush after close_library (nit 1).
- The message twice: no. macOS shows it once in start_again_after_loss and exits. Elsewhere main shows it once.
- Restarting over unsaved changes: no, for every path that runs on_exit. The pending mark covers a panic in it. The renderer-panic path is main's (above).

Regression pass (inputs whose result differs from main, whole diff)
- Earlier rounds, read again for ordinary cases. drain_control (control.rs): the same order of agent requests, then channel requests; same skipping. "app.quit" and Quit in the window now go through close_to_quit, which sets quit_closing; only the host reads it. may_close_with records its answer in quit_closing, and quit_refused clears it. The close prompt and its answers are unchanged (save_for_close returns the same thing the old inline code did, and its Err becomes the same QuitPrompt::Unsaved). The gpu lost callback is no longer set on the window's own device (ctx.rs). The host forwards that loss through window_device_was_lost, and devices of the renderer's own keep the callback. For a window with no loss, nothing changes.
- d11, a window lost and then closed: the first save fails and the exit's save writes it: restart (intended). The first save works and the exit leaves Trash, prefs.json, locations or a closing interaction unsaved: no restart, and a message (intended). A panic in on_exit: no restart, and a message (intended).
- d11, no loss: a panic inside on_exit before close_library (on Windows, Linux, or macOS on the menu or Finder Quit path at main.rs:462) adds ". LightCraft stopped before it finished saving the library" to the stop message. That is true and follows from the same rule, so it is accepted. An exit that ends Ok shows nothing, as on main.
- d11, every exit: one more catalog log flush after close_library (nit 1).
- Batch, range and trashed-item filters: not touched.

Outside reader's pass: no folder probe on the UI thread is added (the flush is at exit). There is no success message after partial work, and the decision reads the exit's own result, not a later state. The pending mark is replaced in the same hook and is not reused. A fixed wait in a test: nit 2.

Nits
1. apps/lightcraft/src/main.rs:528 and crates/ui-egui/src/panels/notices.rs:389. unsaved_after_close flushes the log once more after close_library on every exit, loss or not. close_library has just flushed when it saved, and it set log_held from journal.unwritten() either way (library.rs:1834-1846). When the log's thread is stuck on a stalled network drive, this can add the log's one-minute wait (log_writer.rs:99-105) to an ordinary quit. Reading session.unsaved() after the close without a second flush, or only when the watch has a loss, keeps ordinary quits as they are on main.
2. apps/lightcraft/src/tests.rs:2144-2147. The Trash test relies on the exit's 100 ms recv_timeout in settle_at_exit (trash_run.rs:376). The worker must reach its rendezvous send within 100 ms of `moved`. A slow CI runner could miss that, and the move is then put back, so the assert at :2147 fails. This is rare: the worker has only in-memory work left.
3. tests.rs:2146 and :2193 call on_exit in the test process. on_exit runs gpu::begin_shutdown, which closes the process-wide GPU gate for the rest of the test binary. main.rs:1407 says such tests are run in a child process. every_quit_asked_while_the_window_closes_on_a_loss_is_obeyed (an earlier round) already does this, and nothing in the binary failed.

Out of scope follow-ups
- Drop's close is not seen by the restart decision (apps/lightcraft/src/main.rs:1195-1240 with crates/ui-egui/src/app.rs:1647): the author's follow-up 1, main's behaviour.

Checks run (RUST_TEST_THREADS=2, this head, rustc 1.101.0 after rustup update stable)
- cargo +stable clippy -p lightcraft -p lightcraft-ui-egui --all-targets -- -D warnings: ok.
- cargo fmt --all --check: ok.
- cargo +stable test -p lightcraft --bins: 220 passed.
- Reverting d11's code (main.rs, window_gpu.rs, notices.rs at d10) with d11's tests kept: both new tests fail (tests.rs:2151 and :2194).
- Half-right version (the answer read after the Trash settle but before close_library): a_change_the_exit_writes... fails, so that position is pinned.
- Half-right version (no pending mark): all 220 pass. The probe fails, and passes at this head (finding 1).
- cargo +stable test -p lightcraft-ui-egui --lib -- notices quit_unsaved close: 120 passed.
- Hygiene: no CRLF in the diff, no scratch files, no other vendors' names in the new prose or commit messages. What's New and docs/gpu-pipeline.md match the code.
Not run: the macOS target check (needs the Apple SDK), the Windows build (CI), cargo xtask wasm (notices.rs only gained a function built from existing engine calls; the author ran it), GPU tests, a real device loss, full cargo xtask ci.
