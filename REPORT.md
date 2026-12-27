Report: 7015-d11 (pull request #7015, issue #6901)
Head: ab539900b1e43fdc4f2f390f6850061c2dedbd1a on claude/7015-d11
Base: 8419699f60b0a9c6c073c0f32881abd6787e2e86 (claude/7015-d10), one commit on top. No merge of main.

Maintainer's note (12-27 16:18, P2), checked on d10: true. The restart decision read WindowWatch::unsaved, which only watch_window wrote (save_for_close in the loss pass, main.rs:290 on d10). on_exit then ran finish_background_file_work_at_exit (Trash settle -> Session::finish_trash, which can leave the change unsaved), the settings and close_library (error only logged, main.rs:514 on d10), and nothing updated the answer. Both new tests below fail on d10.

Root cause
- Symptom A: a Trash result the exit cannot write still lets LightCraft restart; the new copy opens a catalog that still lists a photo whose file is already in the Trash. Symptom B: an early save failure that the exit's close then writes still blocks the restart.
- Why: after_loss gets `unsaved` from WindowWatch::unsaved (main.rs:1222 elsewhere, start_again_after_loss on macOS). Why is that stale: it was set once, by could_not_save, from the loss pass's save (d10 main.rs:290-293), and never replaced. Why does that matter: on_exit changes the catalog after that pass (d10 main.rs:512-516: settle Trash work, close the library). The decision in the code: "is anything unsaved?" was answered at the first save and kept as a verdict, instead of being read after the last step that writes the catalog.
- Other symptoms of the same cause: any catalog change on_exit makes after the loss pass, not only Trash: UI completions drained at the top of on_exit (a Trash history task's finish), the Photo Server import stopped at exit, end_interaction/save_view inside closing_snapshot, prefs.json or locations still failing in close_library. Also a panic inside on_exit after a good first save: main took the loss pass's "saved" and restarted. All are covered now: the answer is read after close_library, and is "unsaved" while the hook runs.
- Earlier rounds: this PR's earlier rounds (d7, d8) had the same shape for the quit question: answered from separate sources at separate times. They moved it to one rule read at the end (QuitIntent, note_quit_while_closing including on_exit). This round does the same for the save: one answer, written last, read by the one decision (after_loss through start_again_after_loss / main).
- Smallest design: could_not_save is gone. WindowWatch keeps one slot (`unsaved`), now written by last_save, which replaces what was there. on_exit writes it as its first step ("stopped before it finished saving", so a panic in the hook blocks a restart) and again right after close_library with notices::unsaved_after_close. That function is the tail of save_for_close split out (left_unsaved), so the close button, Quit and the exit use one rule for "still only in memory". The loss pass still writes the slot because it is the only save when the renderer panics before on_exit runs (then the app is dropped without a close). Simpler designs tried in thought: not writing in the loss pass at all loses the reason on that panic path and restarts over unsaved changes; computing the answer in main after the app is gone is impossible (the session is dropped) and macOS never returns from on_exit.

on_exit, in order, and whether the decision comes after it
1. watch.last_save(pending) - new; the answer is "unsaved" from here.
2. drain_ui_completions (task completions, can write the catalog): before the answer.
3. note_quit_while_closing (quit requests; other control requests answered, not run): before.
4. finish_background_file_work_at_exit (Trash settle -> finish_trash writes the catalog; Photo Server import stop): before.
5. save_settings_at_exit (ui.json; sync of prep settings): before.
6. close_library (log flush, snapshot, prefs.json, locations), then unsaved_after_close (flush_log + Session::unsaved) -> watch.last_save(answer). This is the catalog's last write.
7. Second settings save for a default library (ui.json only; failure logged): after. Does not touch the catalog; the restart's library comes from RESTART_LIBRARY, not from it.
8. stop_background_work_at_exit (renders, GPU idle, warm-up): after; writes no catalog (render cache only).
9. remember_incomplete_image (marker in the settings folder): after; not the catalog.
10. macOS: release_library_lock, before start_again_after_loss, so the new copy finds the lock free. Elsewhere eframe drops the app after on_exit (lock and owner note released in Drop) before main decides and spawns.
11. macOS: start_pending_update; Nightly finish; start_again_after_loss (the decision, reads the slot); exit(0).
After on_exit elsewhere: LightcraftApp::drop closes the library only when a Trash run is left, and settle_at_exit has taken it already; the face index's Drop saves face data files, not the catalog; the face worker's Drop only frees threads. A panic inside on_exit is caught around run_native: main reads watch.lost() and the slot, which then holds the pending text: no restart, and the message says the library was not finished saving.

How the message reaches the person with no window: unchanged path. after_loss makes `quiet` false when unsaved, so main (or macOS start_again_after_loss) calls with_unsaved + stopped_while_running: written to the log and shown in a native message box naming the log file. The text is Unsaved::message ("N changes couldn't be written to disk: <why>") or the pending sentence, which goes through tr().

Neighbour list
- notices::save_for_close (close button, Quit, Try Saving Again, loss pass): changed to call the shared left_unsaved; same answers for every input (pure extraction).
- WindowWatch::unsaved readers: main.rs after the event loop (after_loss input and with_unsaved), macOS start_again_after_loss (same two uses): covered, they now read the exit's answer.
- could_not_save callers: only main.rs:290; removed. Searched the whole repository, cfg(macos/windows/wasm32) included: no other use of could_not_save, save_for_close, unsaved_after_close or last_save.
- macOS menu-bar / Finder quit path (logic -> on_exit -> exit(0)): runs the same on_exit, covered.
- Renderer panic before on_exit: loss pass's answer stands (as on d10); see follow-up 1.
- Web: on_exit and window_gpu are desktop-only; notices.rs is shared and compiles for wasm (wasm check below).
- CPU/GPU, caches, presets, sync, CLI/MCP: not affected; this is the desktop exit only. A headless session (CLI/MCP) never builds a WindowWatch.
- Library switch half way: on_exit closes whatever library is open; the answer is about that one, and RESTART_LIBRARY names the same one (note_for_restart).
- Undo/redo: not affected (no history change).

What changed
- apps/lightcraft/src/main.rs: loss pass records its answer with last_save (no longer a verdict); on_exit marks "pending", then records unsaved_after_close after close_library.
- apps/lightcraft/src/window_gpu.rs: could_not_save -> last_save (replaces, may clear); docs of Loss::unsaved.
- crates/ui-egui/src/panels/notices.rs: left_unsaved split out of save_for_close; new pub unsaved_after_close.
- docs/gpu-pipeline.md: the rule sentence.
No What's New line: the existing #6901 entry covers it.

Tests (apps/lightcraft/src/tests.rs, both run the exit hook)
- a_trash_result_the_exit_cannot_write_keeps_a_lost_window_from_starting_again: Trash run started in the app, the worker held in its own Bin; loss pass saves everything (asserted None); drive unplugged; worker finishes; on_exit applies the move and cannot write it: unsaved names "drive unplugged", no restart, a quit is not quiet, the stop text names it. Fails on d10 (tests.rs:2151, the answer is None).
- a_change_the_exit_writes_after_a_failed_first_save_lets_a_lost_window_start_again: first save fails (unplugged), drive back, on_exit writes it: unsaved None, restart. Fails on d10 (tests.rs:2189).
- Half-right version tried, in one build: the answer read before the Trash settle, recorded only when it is a failure (never cleared), and no pending mark. Both tests fail on it (the first through the early read, the second through the missing clear). Not covered by a test: the pending mark for a panic inside on_exit (no way to inject a panic there without a test-only hook); checked by reading main.rs:1195-1222.
- Existing a_window_closed_on_a_lost_device_does_not_start_again_over_unsaved_changes still passes (loss-pass answer unchanged).

Regression pass (inputs whose answer now differs from d10)
- First save fails, exit saves: restart now (asked).
- First save good, exit leaves changes (Trash at exit, prefs.json/locations failing at close, interaction ended at close): no restart, message (asked).
- Panic inside on_exit: no restart and a message (was: restart). Intended, same cause.
- Ordinary exits without a loss: one extra flush_log after close_library (returns at once; no library: Ok). Answer unused. No difference to the person.
- close_library failing only because the Smart Previews folder is busy (everything saved): Session::unsaved None and the flush Ok -> not unsaved: restart, as on d10.

Checks run (RUST_TEST_THREADS=2, this head)
- cargo fmt --all --check: ok.
- cargo +stable clippy -p lightcraft -p lightcraft-ui-egui --all-targets -- -D warnings with rustc 1.101.0 (rustup update stable): ok.
- cargo test -p lightcraft --bins: 220 passed (filters loss/lost/quit/exit/restart/unsaved first: 42 passed).
- cargo test -p lightcraft-ui-egui --lib -- notices trash quit close: 173 passed.
- cargo test -p lightcraft-engine --lib -- trash close_library persist: 243 passed.
- cargo xtask wasm (after rustup target add wasm32-unknown-unknown): ok, exit 0; its warnings are all in files this change does not touch.
Not run: macOS target check (ring's build script needs the Apple SDK here, as in earlier rounds); the macOS lines changed are none (on_exit is shared; start_again_after_loss untouched and reads the same slot). GPU tests, Windows leg, full cargo xtask ci.

Follow-ups (not this change)
1. apps/lightcraft/src/main.rs:1195 with crates/ui-egui/src/app.rs:1647: when the renderer panics in a later pass before any loss pass ran (or after a good loss-pass save while a Trash run is still out), the app is dropped without close_library, except LightcraftApp::drop's close when a Trash run is left, whose answer nobody reads. main then restarts on unsaved = None. Scenario: change made with the drive unplugged, renderer panics on the lost device before the next pass: restart over the catalog on disk. Fix would be the same rule in Drop, handing its answer to the host; needs its own change.

Reply to the review (thread for the maintainer's note): True on d10: the answer came from the loss pass's save and on_exit wrote the catalog after it. Fixed in ab539900b: the exit hook asks once, after the library's close (notices::unsaved_after_close, the rule save_for_close uses), and leaves the answer in the window watch, which the one decision reads on every platform; until it is in, a panic in the hook counts as unsaved. Tests for both directions run the exit hook and fail on the previous head.

REVIEW: true for this head; the PR body below replaces the previous one (one bullet changed and one test line added).

PR body (full, final state)

Title: Close a window whose GPU device is lost and start again, instead of leaving it blank

Fixes #6901

## The problem
On some Windows machines with DX12 and little free graphics memory, the window's GPU device is lost while LightCraft draws its first frame. wgpu reports a lost device only through the device's lost callback. egui-wgpu then skips every later frame, and nothing in LightCraft listened, so the window stayed blank and white. The same holds on every platform for a device lost later.

## What changes
- The app owns the window device's one lost callback (window_gpu::WindowWatch, set through egui-wgpu's RenderState) and passes the loss on to egui-wgpu and to the photo renderer. A device lost before the callback was set is found by egui-wgpu's flag and one poll.
- Each pass checks the watch before the app's logic. On a loss the window closes and the app's own logic and UI are not run, because they could hold the window open behind a question nobody can see. Before it closes, text being typed is saved, then the library by the same rule as an ordinary close (notices::save_for_close: the log, then a snapshot, retried).
- Lost before the first frame was presented, it is a failed start: the next start is relaunched at once and tries that renderer last. Until the first frame's last pass is built and handed to the painter, a loss on any thread is a failed start. After that, a loss heard on another thread counts as a loss while running. Lost later, the loss is recorded and LightCraft restarts and renders photos on the CPU, as after other GPU failures.
- One rule decides what follows on every platform and both ways out, the window closed or the renderer panicked (window_gpu::after_loss):
  - A quit asked for and not taken back ends quietly: Quit in the menu bar or the window's menu, the Quit key as the person bound it, app.quit on the control channel or through an agent, Finder, the Dock and the close button; read or not, while the quit prompt or the Trash wait is up, and while the window closes. Cancel takes it back. One record (quit_intent::QuitIntent) holds it, and both ways out read it.
  - Once the window closes on the loss it runs nothing more, but what it would have read is still heard by one rule (App::note_quit_while_closing), in the pass that finds the loss, in each closing pass and at exit: the Quit key, control and agent requests, the menu bar's queue and Finder. Every control request gets an answer: Quit as done, anything else with an error saying it was not run.
  - Changes still not on disk after the exit's last save stop both the renderer retry and the restart, because either would open the library without them. The exit asks once, after Trash work handed back at exit and the library's close (notices::unsaved_after_close, the rule save_for_close uses); a panic before then counts as unsaved. The stop message names the changes.
  - A loss within two minutes of a GPU-loss restart starts nothing again, timed from when the loss was heard, and shows the message.
  - Launch files and Finder opens handed to the app keep the restart from starting until their import has finished. Finder opens not handed on yet, set aside by Quit Anyway included, are kept in one record the window and the host share (finder::FinderRecord), so every way out, also after a renderer panic, gives them to the retry once.
- docs/gpu-pipeline.md describes the watch and the rule. What's New has an entry.

## Known limits
- A click on the close button in the one frame between the loss and the window closing is not counted as a quit: the window's own close sets the same flag then. LightCraft starts again, and nothing is lost.
- A loss heard on another thread while the painter draws the first frame counts as a loss while running. eframe gives the app no signal after the present. The next start still comes up, on the CPU.
- A running task is stopped when a window is lost while the quit prompt about it is up. A restart would have stopped it too.
- A restart after a later loss is handed no Finder opens: with opens waiting it does not restart. The message begins "LightCraft stopped unexpectedly: its window stopped drawing (the GPU device was lost)", names the GPU failure and says the next start renders on the CPU; it does not say that the opened files were not imported.
- When the renderer panics before the window could close on the loss, the app ends without the exit's save, and the answer is the last save before it.

## Tests
- Window watch: a failed start told from a running loss, including an off-thread loss while the first frame's UI is built and after the handoff. The loss timed when heard. The start marker.
- after_loss: every combination of quit, unsaved changes, too soon, memory session and held files.
- The host: a window lost while it quits (asked, prompt, closing, close button, cancelled, never). Each way of asking to quit in the pass that finds the loss, in a closing pass and at exit, against a no-quit control that restarts. A request that is not a quit is answered and not run.
- The exit's save decides: a Trash result handed back at exit that cannot be written keeps LightCraft from starting again and is named; a change the first save could not write and the exit's save wrote lets it start again.
- The app: the Quit key by the person's binding, rebound, or owned by the native menu. Control Quit as a method or as a command, under way from the pass that runs it and until taken back.
- Menu queue and Finder: a Quit counts from intake to the exit decision. Every state a Finder open can be in, read with the window still there and after it is gone: given to the retry, or held by the app.
- Launch files keep the guard through their import.

Not tested here: a real device loss on hardware. The macOS-only lines were read by hand, not compiled: a cargo check for the macOS target could not run here (ring's build script needs the Apple SDK).
