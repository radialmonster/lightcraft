Reviewed: 38b8fd7a3d09295ef53afd80afd25a0caabc5600
Verdict: CLEAN

PR #7015 at claude/7015-d6, whole diff against merge base 3d58ba6530d9 (19 files); the newest commit 38b8fd7a3 (quit record, LightcraftApp::quitting) read line by line.

Neighbour list (made before reading the author's report)
- Every quit source: macOS menu-bar Quit (queued / read / refused by toast), Finder quit event (intake / taken / handed on), in-window File > Quit and app.quit over the control channel and MCP --connect, the library chooser's Quit, the close button, AppKit terminate (Dock, logout), Trash wait and its stalled prompt, the Tasks and Unsaved prompts with Retry / Quit Anyway / Force Quit / Cancel.
- Every caller of may_close: logic_background close_requested, headless Close, the macOS menu/Finder path, the notices::logic re-ask (notices.rs:74), the prompt buttons.
- Both exits: macOS on_exit -> start_again_after_loss, and main's post-run path, both with and without a renderer panic; the closing frames after the Lost pass.
- Shared ui-egui state on web and headless hosts (quit_closing is never cleared by a host that ignores Close).
- Unsaved changes, launch files through import, too-soon restart, memory session, as inputs to after_loss.
- quit_confirmed staying true after a refused close; second window (panels/second.rs) closes.
The author's list covers all of these.

Findings
None that block.

Checked against the review threads and earlier rounds
- PRRT_kwDOU1ac_M7JLqec (menu Quit during the closing frames): settled. The Closing arm (main.rs:302) never reads the queue, so the menu count in QuitIntent stays > 0 and both exits read it (main.rs:364, main.rs:1183). No other queued command runs. Reply is true.
- PRRT_kwDOU1ac_M7JLqee (handoff vs UI construction): settled in the earlier round (WindowWatch::handoff at will_discard, after the UI is built). Reply is true, including the stated limit (a loss heard off-thread while the painter draws counts as running).
- Previous review's finding 1 (a quit the window read and is carrying out): settled at the root. quitting() (frame.rs:660) = ui.quit || quit_closing || quit_prompt || quit_waiting_for_trash, noted after each logic and UI pass (main.rs:328) and in the Lost arm with the close asked in that pass (main.rs:297). quit_closing is set at the Close (frame.rs:772) and set to may_close's answer by may_close itself, so every caller records it; a toast refusal clears it.
- Architecture findings 1-4 and the bot's 1-4: unchanged from the round before and still settled (save_for_close gates the restart and the retry; launch_files_held keeps the guard through the import; the panic path returns quietly on a quit before stopped_while_running; handoff at the painter boundary).

Regression pass (inputs whose result differs from main 3d58ba65)
- Window device lost, no panic: main leaves the window blank; PR closes it and decides by after_loss. Intended.
- Loss/panic before the first frame's last pass is handed to the painter: main restarts or shows the message; PR tries the next renderer. Intended.
- Loss while any quit is asked or under way (each source above, read or not, prompt up, Trash wait, closing): main restarts (panic) or stays blank; PR quits quietly, or shows the message naming unsaved changes. Intended (the issue and review findings).
- Loss after Cancel / Cancel Quit, or after a close refused by a toast: restart, as for no quit. Matches main's restart.
- Loss with changes the close cannot write: main restarts; PR stops with the message. Intended (architecture finding 1).
- Loss while launch or Finder files are being imported: main restarts and drops them; PR stops. Intended (architecture finding 2). launch_files_held ends when app.import is cleared (task.rs keeps it only until cleanup is done), so ordinary later losses restart as on main.
- Loss shortly after a GPU-loss restart with long exit work: interval now measured to when the loss was heard. Intended.
- Start marker armed again while the first frame is painted. Intended.
- Ordinary quit, close, Cancel, starts without a loss: same as main. may_close's answers are unchanged (close_answer is the old body); quit_closing and QuitIntent are read only after a loss. The notices::logic re-ask (notices.rs:74) only runs with host_import Pending, so close_answer returns false there and quit_closing stays false; the prompt covers it.
- Finder: finder_handed_on/finder_taken are the old swap/store; retry_requests' quit now also counts menu and window quits, read only by start_again_after_loss, which ORs the same record anyway.
- Compute device lost callback: unchanged for devices of the renderer's own; on the window's device the host forwards (gpu/lib.rs window_device_was_lost). Same as the earlier round.

Nits
- main.rs:302, Closing arm: a window close-button press that arrives in the one frame between the Lost pass's Close and the window closing merges with the window's own Close event and is not counted, so LightCraft starts again (the author lists it as a follow-up). On macOS Cmd+Q, Dock Quit and logout come through the menu or Finder and are counted; what remains is a click on the close button within about one frame, and the outcome is a restart the person can close, nothing lost. Not worth a winit-level hook in this PR; keeping it as a known limit in the PR body would be honest.
- tests.rs:2113: the host test calls App::note_quitting() itself, so removing the calls from eframe::App::logic/ui (main.rs:448, main.rs:469) would not fail it (eframe::Frame can't be built in a test). The doc on the test says "as of the last pass"; it proves the rule, not the wiring.
- A loss while the Tasks prompt is up now ends quietly: the tasks are dropped without a message. A restart (the old outcome) dropped them as well, and the person had asked to quit, so this is a wording point: the PR body's "ends quietly" could say a running task is stopped.

Out-of-scope follow-ups
- crates/ui-egui/src/app/frame.rs:643 (main's may_close_after_saving_edits): after Quit Anyway, a close refused because typed text could not be saved leaves quit_confirmed true, so the next quit skips the unsaved prompt. Same on main; this PR does not read quit_confirmed.
- Panic path with unsaved changes restarts on the catalog as it is on disk (renderer panic without a loss heard): same as main, code path untouched.

Hygiene
- No CRLF, no whitespace errors (git diff --check), no scratch files, no unrelated changes, no other vendors' product names in new prose. Commit message matches the diff. The author's proposed PR body sentences match the code.

Checks run
- cargo fmt --all --check: clean.
- cargo test -p lightcraft --bin lightcraft, RUST_TEST_THREADS=2, filters window_gpu:: finder:: menu_queue:: quit_intent:: a_window_ a_loss what_happens_after launch_files_keep: all passed.
- cargo test -p lightcraft-ui-egui --lib, RUST_TEST_THREADS=2, filters quit_unsaved panels::notices trash_files: 9 + 7 + 27 passed.
- Half-right check (one build, then restored): without `quit_closing = true` at the Close (frame.rs:772), quit_unsaved::a_quit_is_under_way_until_it_is_taken_back FAILED ("told to close"); without the close-button term in the Lost arm (main.rs:297-298), tests::a_window_lost_while_it_quits_does_not_start_again FAILED ("close button"). Both pass on the head.
- cargo clippy -p lightcraft --bins --tests -- -D warnings: clean. cargo clippy -p lightcraft-ui-egui --lib -- -D warnings: clean.
- cargo check --target wasm32-unknown-unknown -p lightcraft-web: passes; its warnings are all in files this PR does not touch.
Not run: macOS build (macOS-only code in main.rs, finder.rs, native_menu.rs, menu_queue.rs read: cfg gates, imports and the shared QuitIntent clone match), cargo xtask ci, the full ui-egui suite (out of memory here), a real device loss.
