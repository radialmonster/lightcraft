# 7015-d7 report

Branch claude/7015-d7, head 698e256785dc0f24eaee09a60f49ce015d954f59 = claude/7015-d6 (38b8fd7a3d09295ef53afd80afd25a0caabc5600) plus one commit. No merge of main. Base of the PR on main: 3d58ba6530d94379efc4750a19fd0c86127da81d.

## Root cause (review R1 of claude/report-7015-d6-review)

Symptom: on Linux and Windows (and macOS with LIGHTCRAFT_NO_NATIVE_MENU), Ctrl+Q pressed in the pass that finds the window's GPU loss, or in a closing pass after it, is ignored and LightCraft starts again. app.quit sent over the control channel or MCP --connect in those passes is never run or answered, and a new copy starts.

Chain of whys, on d6:
1. The key is never turned into a quit. The app reads keys in LightcraftApp::ui -> ui_pass -> shortcuts::handle (crates/ui-egui/src/app/frame.rs:455) and control requests in logic_background -> drain_control (frame.rs:153). Neither runs in these passes: App::logic returns when watch_window says false (d6 main.rs:419), and App::ui returns when closing_on_loss (d6 main.rs:457). That is correct: the app's own logic could hold a window nobody can see open behind a question.
2. So what decides "did the person ask to quit" in those passes is whatever the host reads by hand. On d6 the Lost arm reads only close_requested (d6 main.rs:297), the Closing arm reads nothing (d6 main.rs:302), and the menu and Finder are counted at their intake. Each source was added when a review found it missing: the menu Quit (thread PRRT_kwDOU1ac_M7JLqec), a quit the window had read (d6 review finding 1), and now keys and control (R1).
3. The decision in the code: there is no single rule for the input of a pass the app does not run. Every source that is not on the hand-written list is dropped. The next "why" (why the app must not run) leaves this code.

Other symptoms of the same cause, found by grep and probes:
- A control request of any kind sent in those passes is never answered. The agent waits up to the reply timeout (60 s), or sees "the app dropped the request" once the window is gone.
- app.quit over the control channel, run in an ordinary pass, only sent Close (control.rs "app.quit"). quitting() stayed false until the next pass answered the close. A renderer panic in between restarted LightCraft (the maintainer's panic-path note, reached through the control channel). This is the same pattern on the running side: a quit the app runs but does not record by the one rule.
- macOS: menu-bar items queued in the closing passes were left unread. A Quit there was counted at intake, but nothing said what happens to the rest.
- A request sent after the last closing pass and before the exit decision was dropped unanswered.

Third round on this question. The earlier rounds each added one source to a list at the decision. This round removes the list: one function, App::note_quit_while_closing (main.rs:320), reads everything that can carry a quit in the pass that finds the loss (main.rs:300), in each closing pass (main.rs:305) and in on_exit before either way out decides (main.rs:508). It reads keys and control through the app's own readers, not a second reader:
- LightcraftApp::quit_asked_while_closing (crates/ui-egui/src/app/control.rs:70). Keys: shortcuts::quit_pressed (shortcuts.rs:102) takes Quit's binding with the same lookup and matcher the shortcut pass uses (shortcut_of, parse, matches, the native menu's keys excluded). So the person's own binding counts, and a key the native menu owns does not (its Quit comes through the queue). Control: the same collection drain_control uses (waiting_control, app/control.rs:49, now shared: the agent link, then the control channel). The quit test sits next to the dispatch (control::asks_to_quit, control.rs:641: the app.quit method, or the app.quit command through engine.execute, ui.menu.invoke or command). Every request taken is answered: Quit as done, any other with "not run: the window's GPU device was lost and LightCraft's window is closing". Nothing else is run.
- The close button counts in the pass that finds the loss only.
- macOS: the menu queue is read and nothing in it is run (MenuQueue::take_quit). A Quit is marked in the record before the menu count lets it go, so it counts at every moment. Finder's intake is taken (Finder::receive): a quit counts, opens wait for the retry.
- The result goes to QuitIntent as a sticky "asked while closing" bit. After a loss nothing can take a quit back, and the next note_window cannot overwrite it.
On the running side, one place closes the window to quit: LightcraftApp::close_to_quit (frame.rs:668). The window's Quit (ui.quit) and the control channel's app.quit both use it, so quitting() is true from the pass that runs the quit. A panic before the next pass then sees the quit.

What stays (a limit, not a remaining cause): a close-button press in a closing pass. The window's own Close sets the same flag in that pass, so the two cannot be told apart below winit. The test pins this: the window's own close is not a quit. A click on File > Quit in the window's menu in those passes cannot happen, because nothing is drawn.

Simpler designs considered: (a) run the app's logic and UI in those passes with everything but Quit filtered out. That would run panels and prompts, which is what the loss path must avoid. (b) Count control quits at intake on the server thread, as the menu does. That would read requests outside the app's dispatch and still leave them unanswered. Both are rejected. The added state is one sticky bit.

## Maintainer notes (written at a5e0ff0c, checked on d6 first)
- PRRT_kwDOU1ac_M7JQZKd (P2, off-thread loss while the first frame's UI is built): already settled on d6. The handoff is recorded in one place, WindowWatch::handoff, at the end of a frame's last pass (Context::will_discard, after the UI is built: window_gpu.rs handoff, called from App::ui after self.0.ui). WatchState::record makes a loss a failed start unless the frame was handed over and the loss came off the UI thread. window_gpu::tests::a_loss_while_the_first_frame_is_built_is_a_failed_start records an off-thread loss after painting() and before handoff, both in the first pass and in the pass after a discarded one, and gets lost() == Some(true). It passes on d7. Nothing changed here.
- PRRT_kwDOU1ac_M7JQZKh (P3, late native-menu Quit; panic path): on d6 the menu Quit is already shared at intake (MenuSender::send counts it in QuitIntent, read by on_exit and by main's catch path, main.rs after run_native). d7 also reads the queue in every closing pass and at exit through the one rule above, without running anything in it. For the panic path, the same fault was found on another source: control app.quit did not record the quit before the next pass. close_to_quit fixes that.

## Neighbour list
- shortcuts::handle / pressed_in (the running key reader): not affected. quit_pressed uses the same lookup and matcher, and the ordinary pass is unchanged.
- drain_control: changed (it uses the shared waiting_control). Order and the take() check are as before: agent link sync, the agents-page refusal, the control queue, then observe_browse.
- control::handle: "engine.execute"-family arm is now a guard on runs_a_command (same methods). The app.quit method uses close_to_quit, so quit_closing is set at once. quit_closing is read only by quitting(), and quitting() only by the host after a loss.
- frame.rs draw_window ui.quit: changed to close_to_quit (same two statements).
- The agent link (Settings > AI Agents), MCP --connect, --control: covered (waiting_control reads all of them).
- Headless host, web: not affected. quit_asked_while_closing is called only by the desktop host. The headless Close handler answers through may_close, as before. wasm builds waiting_control without the agent link.
- macOS native menu (native_menu.rs take_quit, menu_queue.rs take_quit) and Finder (receive made pub(super)): changed. This code is macOS-only and was checked with cargo check --target aarch64-apple-darwin (see Checks).
- QuitIntent: changed (sticky closing bit). Both ways out and the panic path read asked(), as before.
- The close button in the loss pass: covered, unchanged in meaning (passed in as close_button). In closing passes: not counted (the limit above).
- on_exit: changed. Only when closing_on_loss: drain the completions, then the rule. An ordinary exit is unchanged.
- Updater Close (dialogs/updates_ui.rs:363, restart to install an update): not affected. It is not a quit the person asked for. Follow-up below.
- Unsaved changes, too-soon, launch files, Finder opens, CPU/GPU, caches, catalog: not affected (after_loss and its other inputs are unchanged).
- A failure part way: a request whose sender gave up is skipped (take() false). A reply to a gone sender is ignored. Nothing here can panic (no indexing or unwrap in non-test code).

## What changed
- crates/ui-egui: LightcraftApp::quit_asked_while_closing, waiting_control (shared with drain_control), shortcuts::quit_pressed, control::asks_to_quit and runs_a_command, LightcraftApp::close_to_quit (used by the window's Quit and control app.quit).
- apps/lightcraft: App::note_quit_while_closing, called from the Lost arm, the Closing arm and on_exit. QuitIntent::asked_while_closing. MenuQueue::take_quit and NativeMenu::take_quit. Finder::receive made pub(super).
- docs/gpu-pipeline.md (the closing window still hears a quit, by one rule) and docs/whats-new.md (the #6901 entry: asking to quit while the window goes quits).

## Tests (all pass on d7; each fails with the fix reverted or half-right)
- tests::every_quit_asked_while_the_window_closes_on_a_loss_is_obeyed (host, not macOS). It runs the real watch_window loss pass, a closing pass and eframe::App::on_exit, then after_loss. Table: key x (loss, closing); control app.quit x (loss, closing, exit), answered ok; close button in the loss pass. Controls: nothing asked (restart), and the closing pass's own Close (restart). In every case a non-quit request is answered with ok=false and not run (the view is unchanged).
  Reverted: no rule in the Closing arm FAILED ("Key in the ClosingPass"). No rule in on_exit FAILED ("Control in the Exit"). The d6 Lost arm (close button only) FAILED ("answered in the pass": the request is never answered).
- tests::quit_unsaved::a_closing_window_reads_only_a_quit (ui-egui). Rows: the Quit key; another key; Quit rebound away (old key does nothing); the new key; a key the native menu owns; control app.quit as a method, as engine.execute and as ui.menu.invoke; another request (answered with an error, not run). It also checks that nothing is read twice and the window itself carries out nothing.
  Half-right: Quit's default key instead of the person's binding FAILED ("Quit's key, rebound away"). Only the app.quit method counted: FAILED ("control command"). Native-menu keys not excluded: FAILED ("Quit's key, the native menu's").
- tests::quit_unsaved::a_control_quit_is_under_way_from_the_pass_that_runs_it (ui-egui): one pass of logic+ui without the host answering the close. quitting() is true for the app.quit method and the command. With control app.quit sending Close only (d6) it FAILED ("app.quit: run, the close not answered yet").
- menu_queue::tests::a_closing_window_takes_only_the_quit and finder::tests::a_closing_window_takes_finder_quits_and_keeps_opens: the macOS sources at each moment (read in a pass, or found when the exit decides), plus the no-quit control. These are plain Rust and run on Linux.
- The whole fix reverted: the new tests do not compile (quit_asked_while_closing and take_quit do not exist). The host test fails as in the Lost-arm and Closing-arm rows.

## Inputs whose result differs from d6 (and main)
- Quit key, control app.quit (method or command), menu Quit or Finder quit in the pass that finds the loss or a closing pass: d6 and main restart. d7 ends quietly (with the message naming changes that could not be saved, as for any quit).
- Any control request in those passes, or queued at exit: d6 and main never answer it. d7 answers it: ok for Quit, an error for anything else.
- Control app.quit run, then a renderer panic before the next pass: d6 and main restart. d7 quits quietly.
- The Quit key with a dialog or text field focused, in those passes: counted. The running window might have kept the key for the dialog, but that dialog is gone with the window.
- Ordinary passes and an ordinary exit: same as d6. The new code runs only after a loss. close_to_quit sets the flag the draw_window path already set, and the control path now sets it too, read only after a loss.

## Checks
- cargo fmt --all --check: clean. git diff --check: clean.
- cargo clippy -p lightcraft --bins --tests -- -D warnings (Linux): clean.
- cargo clippy -p lightcraft-ui-egui --lib -- -D warnings: clean. With --tests it reports 41 errors, all in files this change does not touch (icon_button_tests.rs, tests_text_button.rs, date_picker, history, red eye and point colour test files). The same 41 appear on d6 with this change stashed: pre-existing under this toolchain.
- cargo test -p lightcraft --bin lightcraft, RUST_TEST_THREADS=2: 216 passed, 0 failed (plus the 3 subprocess tests).
- cargo test -p lightcraft-ui-egui --lib, RUST_TEST_THREADS=2, filters quit_unsaved panels::notices trash_files: 45 passed, 0 failed.
- cargo test -p lightcraft-gpu --lib, RUST_TEST_THREADS=2: 77 passed, 8 ignored (they need a GPU adapter; none here).
- cargo check --target wasm32-unknown-unknown -p lightcraft-web: passes. Its warnings are all in files this change does not touch.
- Reverted and half-right runs: as listed under Tests (3 host builds, 3 ui-egui builds). The files were restored byte for byte (cmp) before the commit.
- NOT run: the macOS check. cargo clippy --target aarch64-apple-darwin -p lightcraft stops in ring's build script, which needs an Apple C SDK. Two attempts failed (gcc, then clang without the SDK headers), so I stopped. I read the macOS-only lines by hand instead: HostWindow.finder, Finder::receive (pub(super) from a child module of the crate root), self.4: Option<NativeMenu> with is_some_and(NativeMenu::take_quit), MenuQueue::take_quit, and the cfg gates and the shadowed asked binding. Also not run: cargo xtask ci, the full ui-egui suite (out of memory here), a real device loss.

## Follow-ups
- A close-button press in a closing pass is not counted (the window's own Close sets the same flag). It would need a winit-level hook. Outcome: a restart the person can close, nothing lost.
- crates/ui-egui/src/dialogs/updates_ui.rs:363: a window closed to install a ready update that loses its device in the closing passes is treated as a GPU loss and may restart alongside the update helper. Not a quit, so not changed here.
- crates/ui-egui/src/app/frame.rs (may_close_after_saving_edits): after Quit Anyway, a close refused because typed text could not be saved leaves quit_confirmed true (pre-existing, from earlier rounds).

## Replies
- PRRT_kwDOU1ac_M7JQZKd: "Settled since the previous head. The painter handoff is recorded once, by WindowWatch::handoff at the end of a frame's last pass (after the UI is built, when Context::will_discard is false). It is no longer recorded when the UI pass starts. A loss on any thread before that point is a failed start. window_gpu::tests::a_loss_while_the_first_frame_is_built_is_a_failed_start records an off-thread loss during the first frame's UI construction, and also during the pass after a discarded one, next to the post-handoff case."
- PRRT_kwDOU1ac_M7JQZKh: "The menu's Quit has been counted at intake since the previous head: MenuSender::send records it in QuitIntent, and both exits and the panic path read that record. The window no longer lists its quit sources by hand once its device is lost. One rule (App::note_quit_while_closing) runs in the loss pass, in every closing pass and in on_exit before the exit decision. It reads the menu queue without running anything in it, Finder's intake, the person's Quit key and control app.quit (each request answered). A control app.quit now counts from the pass that runs it, so a panic before the next pass sees it too. Tests cover each source at each moment, plus the no-quit case, which restarts."
- REVIEW (claude/report-7015-d6-review R1): "Fixed at the cause. Hand-picked quit sources in the loss and closing passes are replaced by one rule built on the app's own key and control readers, which also answers every control request. The table test covers each source x (loss pass, closing pass, exit) and the no-quit control."

## PR body draft
Title: Close a window whose GPU device is lost and start again, instead of leaving it blank

Fixes #6901

## The problem
On some Windows machines with DX12 and little free graphics memory, the window's GPU device is lost while LightCraft draws its first frame. wgpu reports a lost device only through the device's lost callback. egui-wgpu then skips every later frame, and nothing in LightCraft listened, so the window stayed blank and white. The same holds on every platform for a device lost later.

## What changes
- The app owns the window device's one lost callback (window_gpu::WindowWatch, set through egui-wgpu's RenderState) and passes the loss on to egui-wgpu and to the photo renderer. A device lost before the callback was set is found by egui-wgpu's flag and one poll.
- Each pass checks the watch before the app's logic. On a loss the window closes and the app's own logic and UI are not run, because they could hold the window open behind a question nobody can see. Before it closes, text being typed is saved, then the library by the same rule as an ordinary close (notices::save_for_close: the log, then a snapshot, retried).
- Lost before the first frame was presented, it is a failed start: the next start is relaunched at once and tries that renderer last. Until the first frame's last pass is built and handed to the painter, a loss on any thread is a failed start. After that, including while the painter still draws that frame, a loss heard on another thread counts as a loss while running. Lost later, the loss is recorded and LightCraft restarts and renders photos on the CPU, as after other GPU failures.
- One rule decides what follows on every platform and both ways out, the window closed or the renderer panicked (window_gpu::after_loss):
  - A quit asked for and not taken back ends quietly. This covers Quit in the menu bar or the window's menu, the Quit key as the person bound it, app.quit on the control channel or through an agent, Finder, the Dock and the close button. It holds whether the window read the quit or not, while the quit prompt waits for an answer, while it waits for Trash work, and while it closes. Cancel takes it back. One record (quit_intent::QuitIntent) holds it, and the closing path and the panic handler both read it.
  - Once the window closes on the loss it runs nothing more, but what it would have read is still heard by one rule (App::note_quit_while_closing). The rule runs in the pass that finds the loss, in each closing pass and at exit, and reads the Quit key, control and agent requests, the menu bar's queue and Finder. Every control request gets an answer: Quit as done, anything else with an error saying it was not run.
  - Changes that still cannot be written to disk stop both the renderer retry and the restart, because either would open the library without them. The stop message names them.
  - A loss within two minutes of a GPU-loss restart starts nothing again, timed from when the loss was heard, and shows the message.
  - Launch files, whether held for the library chooser or imported straight away, keep the restart from starting until their import has finished. Finder opens the window had taken go to the retry.
- docs/gpu-pipeline.md describes the watch and the rule. What's New has an entry.

## Known limits
- A click on the close button in the one frame between the loss and the window closing is not counted as a quit: the window's own close sets the same flag then. LightCraft starts again, and nothing is lost.
- A loss heard on another thread while the painter draws the first frame counts as a loss while running. eframe gives the app no signal after the present. The next start still comes up, on the CPU.
- A running task is stopped when a window is lost while the quit prompt about it is up. A restart would have stopped it too.

## Tests
- Window watch: a failed start told from a running loss, including an off-thread loss while the first frame's UI is built and after the handoff. The loss timed when heard. The start marker.
- after_loss: every combination of quit, unsaved changes, too soon, memory session and held files.
- The host: a window lost while it quits (asked, prompt, closing, close button, cancelled, never). Each way of asking to quit in the pass that finds the loss, in a closing pass and at exit (the Quit key, control app.quit, the close button), against a no-quit control that restarts. A request that is not a quit is answered and not run.
- The app: the Quit key by the person's binding, rebound, or owned by the native menu. Control Quit as a method or as a command. A control Quit is under way from the pass that runs it. A quit is under way until it is taken back.
- Menu queue and Finder: a Quit counts from intake, through the closing passes, to the exit decision. Opens are kept for the retry.
- Launch files keep the guard through their import.

Not tested here: a real device loss on hardware; the macOS build is checked with cargo check for that target, but not run.

