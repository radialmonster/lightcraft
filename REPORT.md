Reviewed: f8d730b64f447544d3cb415f935869899e3422e2
Verdict: NOT CLEAN

PR #7015 at claude/7015-d5 (whole PR against merge base 3d58ba6530d9), newest commit f8d730b64 read most closely.

Neighbour list (made before reading the author's report)
- Quit intents: native menu Quit queued and not read, read and obeyed, read and waiting (quit prompt, Quit Anyway, the wait for Trash work), Finder quit, close_requested from the Dock or logout, in-window Quit on Linux/Windows (app.ui.quit).
- Both loss exits: macOS start_again_after_loss (on_exit) and main's post-run/panic path.
- Library save on the loss path: save_for_close vs may_close (tasks, Trash wait), close_library then on_exit's own close, a memory session, the chooser with no library, a failing store.
- First-frame classification: egui multipass (request_discard, will_discard at max_passes), immediate second window, minimised/logic-only passes, painter after run_ui, loss on UI vs worker thread, device lost before the watch exists.
- Launch files: chooser, waiting queue, importer (start_paths, tick taking app.import), a failed start of the import, cancel, browse replacing the import, Finder files on macOS, retry args on other platforms.
- Web: ui-egui notices.rs is shared code.
The author's list covers all of these except a quit the window has read and is still carrying out (finding 1).

Findings

1. Medium. A quit the window has read and is still carrying out is not counted, so a loss during it restarts LightCraft. apps/lightcraft/src/main.rs:346 (start_again_after_loss) and main.rs:1174 (post-run path) set Loss.quit from finder_quit || menu QuitIntent only; QuitIntent drops to 0 as soon as NativeMenu::update reads the Quit (menu_queue.rs:55), and on Linux/Windows menu_quit_pending is always false (main.rs:1168). Nothing reads app.quit_waiting_for_trash, app.quit_confirmed or app.ui.quit (only finder.rs:138 does, for another purpose).
   Scenario (every platform): Move to Trash of many photos is running; the person chooses Quit (Cmd+Q, or File > Quit / Ctrl+Q). may_close -> trash_run::defer_quit sets quit_waiting_for_trash and the window waits, no question shown (notices.rs:227, trash_run.rs:351-361). The driver resets the GPU during the wait: Check::Lost closes the window, after_loss gets quit=false and restarts (or relaunches the next renderer, or shows the stop dialog). Same after "Quit Anyway" in the unsaved prompt (quit_confirmed) if the loss lands before the close. This contradicts Loss.quit's doc ("whether the window read it or not", window_gpu.rs:428), QuitIntent's doc ("it obeys it (or asks first) itself", menu_queue.rs:53 - a closing window obeys nothing) and docs/gpu-pipeline.md ("a quit asked for ... ends quietly ... on every platform"). The author's follow-up about the prompt case is a question still open; this one is a quit already decided.
   Fix: in the Lost arm of watch_window (main.rs:274), record on the watch that the app was already quitting (app.ui.quit || app.quit_confirmed || app.quit_waiting_for_trash.is_some()), and OR that into Loss.quit on both exit paths; note_for_restart can publish it to a static for the panic path, as LAUNCH_FILES_HELD does. Test: a host test with quit_waiting_for_trash set before the loss expects after_loss(..).quiet.

Nits
- window_gpu.rs:563-570: handoff is marked when the last pass ends, before the painter submits; a loss heard on another thread while the painter is still painting that first frame (ms window) counts as a running loss. The next start still recovers (CPU restart), so classification only. The reply's "presenter boundary" is really the painter-handoff boundary; say so in the PR body.
- docs/gpu-pipeline.md (new sentence): "launch files held for the library chooser keep the restart from starting until their import has finished" - launch files imported straight away (no chooser) are held too since LAUNCH_FILES_HELD is stored on every platform (main.rs:957); the sentence undersells it.
- docs/whats-new.md: "starts again with the next renderer" is no longer always true (changes that cannot be written start nothing and the message says so). Optional half-sentence.

Checked and fine
- save_for_close is a pure extraction: may_close behaviour unchanged (same match, prompt text from unsaved_message); quit_unsaved/notices tests pass.
- will_discard in the pinned egui (context.rs:2585) is false on the max_passes pass, so the last pass always hands off; App::ui's early return on closing skips both painting and handoff.
- Menu Quit chosen during the closing frames: counted at send, the closing logic never reads the queue, both paths read pending() - thread PRRT_...qec settled. No other queued command runs.
- launch_files_held: waiting -> import happens inside one logic call (import_waiting -> start_paths sets app.import), so no pass sees both empty with the flag still needed; a failed start puts files back in waiting_import.
- Reply lines in the author's report match the code. No CRLF, whitespace errors, scratch files or other vendors' names in the diff; commit message accurate.

Tests
- Ran with a half-right handoff (handoff ignoring `discarded`): window_gpu::tests::a_loss_while_the_first_frame_is_built_is_a_failed_start and tests::a_window_device_lost_on_the_first_frame_closes_the_window_as_a_failed_start both FAILED; restored, both pass. The tests are not racy at RUST_TEST_THREADS=2 (own watch per test, no shared ids; temp paths unique per case/pid).
- No test covers finding 1.

Out-of-scope follow-ups
- Dock Quit / logout during the one or two closing frames: close_requested is only read by finder.update and frame.rs:147, neither runs while closing (main.rs:404), so it counts as no quit. apps/lightcraft/src/main.rs:404.

Checks run
- cargo test -p lightcraft --bin lightcraft, filters window_gpu:: menu_queue:: a_window_ a_loss what_happens_after launch_files_keep finder::, RUST_TEST_THREADS=2: all passed.
- cargo test -p lightcraft-ui-egui --lib -- quit_unsaved panels::notices: 15 passed.
- cargo clippy -p lightcraft --bins --tests -D warnings: clean. cargo clippy -p lightcraft-ui-egui --lib -D warnings: clean.
- cargo fmt --all --check: clean. git diff --check: clean.
Not run: macOS build (most of the Quit and start_again_after_loss code is macOS-only; read only), wasm check, cargo xtask ci, full ui-egui suite, a real device loss.
