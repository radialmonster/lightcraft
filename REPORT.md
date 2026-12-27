Reviewed: 38b8fd7a3d09295ef53afd80afd25a0caabc5600
Verdict: NOT CLEAN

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

Root cause
(Added at the same head 38b8fd7a3 after a root-cause pass over the whole pull request. Each cause was worked out from the code and the pinned wgpu-core 30.0.1 and egui-wgpu (storytold/egui f911a070) sources before reading the author's report. The verdict changes to NOT CLEAN because of finding R1.)

The issue: a window whose device is lost without a panic stays blank. Cause: wgpu reports a lost device only through the device's lost callback. wgpu-core Device::lose (device/resource.rs:5418) calls it at once, on the thread whose call failed. egui-wgpu only skips every later frame ("Dropped frame with error"), and the host never listened. Fix: the host owns the window device's one callback (WindowWatch::install through RenderState::set_device_lost_callback) and forwards it to the photo renderer (gpu::window_device_was_lost; ctx.rs no longer sets its own on the window device). This removes the cause. Other routes checked: (a) a device lost before the callback was set. egui-wgpu's flag covers a device it created. For a device handed over as Existing (probe(), window_gpu.rs:306, which sets no callback), the one poll in install catches it: wgpu-core maintain (resource.rs:973-995) fires the stored closure with Destroyed once the device is invalid and its queue is empty, and nothing has been submitted before the app creator runs. (b) A device still busy is heard by the photo renderer's poll only when the renderer is on the window's device. That is a narrow gap and was already raised by the bot. Not a symptom fix.

First frame versus a running loss: the cause was where the decision was made, a counter at the entry of the UI pass. The fix decides when the loss is heard, at the painter handoff (WindowWatch::handoff after will_discard), and takes "presented" from the next check, which runs after the painter returned. The thread rule (UI thread before the next check means painting the first frame) follows from wgpu calling the callback on the failing thread. Between the handoff and the next check, only the painter does wgpu work on the UI thread. A probe by another order: a loss on another thread while the painter draws frame 1 counts as running. That is the stated limit: eframe gives the app no signal after the present. Not a symptom fix.

Rapid repeat and timing: one decision (after_loss), with too_soon in may_start, is used by every way out, and the time is taken when the loss is heard (Lost::at). Both are at the cause.

Changes not saved: the forced close skipped the close guard. The fix runs the guard's own save (save_for_close, split out of may_close) and blocks any start when it fails. This is at the cause.

Launch files through the import: the restart arguments leave launch files out by design, so the guard is kept while the import runs (launch_files_held). This is a policy at the decision point, not a per-caller patch.

Quit before a loss: the cause of the reported forms (a menu Quit not read, a Finder quit taken, a quit the window is carrying out) is that the quit lived only in state the window consumes. QuitIntent counts at the source, and quitting() is the app's one rule. That removes the cause for those sources. But the pass that finds the loss, and the closing passes after it, still drop the person's input unread: App::logic returns at main.rs:321-322 and App::ui returns at main.rs:339-341, before self.0.ui -> ui_pass -> shortcuts::handle (frame.rs:455) and before drain_control. Only two sources are added by hand: the close button (close_asked, main.rs:211) and the menu (MenuSender::send). That is a per-input special case, and the same fault can be reached by another input:

R1 (Medium, root cause not removed). apps/lightcraft/src/main.rs:211-216 (Lost arm) and main.rs:216 (Closing arm). On Linux and Windows, and on macOS with LIGHTCRAFT_NO_NATIVE_MENU, the person presses Ctrl+Q in the pass that finds the loss or during the closing passes. Typical case: the window stopped drawing and their next input is Quit. The key event is never resolved, quit.asked() is false, and after_loss gives restart (or the next renderer). LightCraft starts again after the person asked it to quit. An app.quit sent over the control channel or MCP --connect in those passes is also never read: the agent's request is never answered and a new copy starts. The author's report says Ctrl+Q and control app.quit are covered when "not run yet". That holds only once the app has read them, not when they arrive in the loss pass. This resembles the earlier menu-Quit thread (PRRT_kwDOU1ac_M7JLqec), reached through another input. No work is lost (the close's save ran), so it is not a data finding, but the quit is not obeyed.
Probe (scratch only, not pushed): a test on the head that runs the real raw_input_hook, then watch_window, with a Cmd/Ctrl+Q key event in the loss pass. Control: the same key in an ordinary headless pass gives quitting() = true. Loss pass: after_loss gives quiet=false, restart=true. The probe FAILED as expected (cargo test -p lightcraft --bin lightcraft probe_keyboard_quit, RUST_TEST_THREADS=2).
Fix at the cause: in the Lost and Closing arms, let the app say whether this pass's input asks to quit, without running anything else. Add a ui-egui LightcraftApp method that matches the pass's key events against the person's binding for app.quit (shortcuts::shortcut_of + shortcuts::format) and peeks the control queue for an app.quit request (answering it). Record the result in QuitIntent through a sticky bit, not note_window, which the next note would overwrite. That replaces the close_asked special case with one rule for every input the window can no longer read. Extend tests::a_window_lost_while_it_quits_does_not_start_again with a "Ctrl+Q in the loss pass" case and a "control app.quit in the loss pass" case.

Checks for this section: read the diff 3d58ba6530d9..38b8fd7a3 (main.rs, window_gpu.rs, quit_intent.rs, menu_queue.rs, finder.rs, gpu ctx.rs/lib.rs, ui-egui frame.rs/notices.rs), wgpu-core 30.0.1 device/resource.rs and global.rs, and egui-wgpu lib.rs at f911a070. Ran the one probe above. Not run: fmt, clippy, other tests, macOS, wasm (no code was changed).
