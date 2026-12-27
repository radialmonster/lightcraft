# 7015-d6 report

Branch claude/7015-d6, head 38b8fd7a3d09295ef53afd80afd25a0caabc5600 = claude/7015-d5 (f8d730b64) plus one commit. No merge of main. Base of the PR on main: 3d58ba6530d94379efc4750a19fd0c86127da81d.

## 1. A quit under way (review finding 1)

Valid. Root cause: the after-loss decision only knew about quits nobody had read yet (the menu's QuitIntent, Finder's flag). Once the window read a quit, the record of it lived only in app state (ui.quit, the quit prompt, quit_waiting_for_trash, a close under way). Nothing on the host read that state, and part of it was gone a frame later anyway: frame.rs takes ui.quit when it sends Close. Deeper cause: there was no single answer to "is the app quitting". Each exit path put one together from its own sources.

Fix:
- New pub fn LightcraftApp::quitting() (ui-egui, app/frame.rs) is the app's one rule: ui.quit (asked, not run yet) || quit_closing || quit_prompt.is_some() (waiting for the person's answer) || quit_waiting_for_trash.is_some().
- New field quit_closing: set when ui.quit becomes a Close, and set to may_close's answer by may_close itself, so every close handler (the window's close_requested, headless, the macOS menu or Finder path, Retry and Quit Anyway in the prompts) records it the same way. A close refused because typed text could not be saved (may_close_after_saving_edits Err) clears it.
- New host module quit_intent::QuitIntent (every platform) is the one record. It counts: menu Quits chosen and not read (menu_queue now counts in it), a Finder quit taken and not handed on (it replaces Finder's own AtomicBool), and the window's quitting(). The window's part is noted after each logic pass and each UI pass (for a renderer that panics) and in the Lost arm of watch_window. The Lost arm also counts a close asked for in that same pass (close button, AppKit terminate), which the app's logic will not read now. asked() is read by both ways out: macOS start_again_after_loss, and main's post-run path, which covers the panic path too. Finder's intake not drained yet is still read there, because the paths are needed anyway.
- A quit taken back by Cancel counts as none. Cancel clears quit_prompt or quit_waiting_for_trash, and the may_close that raised the prompt had already set quit_closing to false.
- The d5 follow-up (a menu Quit read and then answered with a prompt, lost while the prompt is up) is settled by this: the prompt counts.
- The closing-frames follow-up (Dock Quit or logout during the one or two frames after the loss) is NOT settled. It arrives as close_requested, and in those frames that cannot be told apart from the window's own Close sent in the Lost arm. A close asked for in the pass that finds the loss is counted. It stays a follow-up: apps/lightcraft/src/main.rs, watch_window Closing arm. It would need a winit-level hook.

Every way to quit, times every state. "Quiet" means no restart, no next renderer, no message. With changes the close could not save there is no restart either, but the message names them (unchanged rule).
- macOS menu bar Quit / Cmd+Q: queued, not read -> counted (menu count), quiet. Read, then the prompt is up (tasks or unsaved) -> quitting via quit_prompt, quiet. Read, waiting for Trash work -> quitting via quit_waiting_for_trash, quiet. Read and allowed -> on_exit + exit(0), no loss path. Cancel -> none (restart as for any loss).
- In-window File > Quit / Ctrl+Q (Linux, Windows, macOS with LIGHTCRAFT_NO_NATIVE_MENU), the library chooser's Quit, control channel / MCP --connect app.quit: all set ui.quit. Not run yet -> quitting. Told to close (ui.quit taken, Close sent, not answered) -> quit_closing. Prompt up -> quit_prompt. Trash wait -> quit_waiting_for_trash. Quit Anyway / Force Quit / Try Saving Again succeeded -> ui.quit then quit_closing. Close allowed (closing frames) -> quit_closing. All quiet. Cancel / Cancel Quit -> none.
- Finder quit event (also Dock Quit and logout when they come as the quit event): in the intake, not taken -> drained at exit, quiet. Taken, not handed on -> QuitIntent finder flag, quiet. Handed on -> may_close as for the menu. The states that follow are as above.
- Close button / AppKit terminate (Dock, logout with close_requested_on_terminate): asked in the pass that finds the loss -> counted in the Lost arm, quiet. Answered in an earlier pass -> quit_closing, quit_prompt or the Trash wait, quiet. Refused because typed text could not be saved (toast only) -> none. During the closing frames after the loss -> not counted (follow-up above).
- Any quit, renderer panic instead of a closed window: the state as of the last pass's note, plus queued menu and Finder quits -> quiet.

## 2. Nits
- window_gpu.rs handoff doc: it now says the painter has not drawn the frame yet, so a loss heard on another thread while it draws counts as a loss while running (and the next start still comes up on the CPU). docs/gpu-pipeline.md says the same.
- docs/gpu-pipeline.md: "launch files, held for the library chooser or imported straight away, keep the restart from starting until their import has finished". The quit sentence now lists every quit and state.
- docs/whats-new.md: "starts again with the next renderer (if changes could not be saved, it stops instead and says which)".

## Neighbour list
- macOS menu bar Quit (menu_queue, native_menu): changed (counts in QuitIntent; behaviour the same).
- Finder intake and flag (finder.rs): changed (its flag is the QuitIntent's); tests unchanged and pass.
- In-window menu, the library chooser's Quit, control channel / MCP app.quit (ui.quit): covered by quitting().
- Close button, AppKit terminate (close_requested in logic_background): covered (quit_closing via may_close; the Lost arm reads close_requested in its own pass).
- Quit prompts (Tasks, Unsaved, TrashStalled; Retry, Quit Anyway, Force Quit, Cancel): covered (quit_prompt; Cancel clears it).
- Trash wait (defer_quit, poll_trash_quit): covered (quit_waiting_for_trash, then ui.quit).
- may_close callers: logic_background, headless Close, the macOS menu/Finder path, notices::logic re-ask, prompt buttons. All record quit_closing through may_close. The re-ask in notices::logic always answers false (a prompt is up), so it is not affected.
- Headless host: covered (may_close sets the answer); its tests pass.
- Both exit paths and the panic path: changed (read QuitIntent::asked()).
- after_loss: not affected (same rule; only its input changed).
- Web (wasm): the field and quitting() are shared code; nothing reads quitting() there.
- Second window close (panels/second.rs): not affected, because it does not quit and never calls may_close.
- quit_confirmed: not used by the rule, because it can stay true after a refused close (see follow-ups).
- Unsaved changes on the loss path: not affected (save_for_close unchanged; unsaved still blocks starting again and makes a quit not quiet).
- Settings, presets, undo, sync, CPU/GPU: not affected (no state they read).

## Tests (each run with the fix reverted or half-right: each FAILED; all pass with the fix)
- tests::a_window_lost_while_it_quits_does_not_start_again (new, host, not macOS). Cases: app.quit not run yet, the quit prompt up, the close allowed, the close button pressed in the loss pass, and two that must restart: Cancel, and no quit. Checks the record as of the last pass (panic path) and after the Lost arm (closed window). Failed with: nothing noted (the d5 behaviour), no Lost-arm note, no close-button term, quitting() without ui.quit, without quit_closing, without quit_prompt.
- tests::quit_unsaved::a_quit_is_under_way_until_it_is_taken_back (new, ui-egui): asked, told to close but not answered (one pass without the close handler), prompt up, Cancel (not quitting), Quit Anyway through the close. Failed with: quitting() without ui.quit, without quit_closing, without quit_prompt; frame.rs not setting quit_closing on the Close; may_close not recording its answer (then Cancel still reads as quitting).
- tests::trash_files::a_stalled_trash_quit_has_a_safe_keyboard_default_and_an_explicit_force_choice (two assertions added): quitting while waiting for Trash, not after Cancel Quit. Failed with quitting() without quit_waiting_for_trash, and with may_close not recording its answer.
- quit_intent::tests::a_quit_counts_until_the_window_lets_it_go (new, unit): Finder taken -> handed on -> window -> taken back.
- Without the fix at all, the ui-egui tests do not compile (quitting() does not exist), and the host test fails as in "nothing noted".
- Half-right versions were tried through a temporary env switch in one build, removed before the commit. The final code was rebuilt and retested.

## Regression pass (every start, restart, quit and loss that ends differently from main 3d58ba65)
- Window device lost, no panic (the issue): main leaves the window blank. PR: the window closes; first frame -> next renderer; later -> restart on CPU, or the message.
- Loss or panic before the first frame was handed to the painter: main shows the message or restarts. PR: failed start, next renderer.
- Loss while quitting (every state above), or a menu/Finder quit not read: main restarts on a panic (a queued Finder quit gave the message instead), or stays blank. PR: quiet; with unsaved changes, the message naming them.
- Loss with changes the close cannot write: main restarts. PR: no restart, no next renderer, the message names them. (Panic path: unchanged from main, follow-up.)
- Loss with launch files imported straight away and still importing: main restarts and drops them. PR: no restart, the message.
- Loss heard just under two minutes after a GPU-loss restart, exit work ending after two minutes: main restarts. PR: stops (measured to when it was heard).
- Start marker: also armed while the first frame is painted, so a crash then blames the renderer (the next start tries it last).
- Ordinary quit, close, Cancel, start with no loss: same as main. quit_closing and the record are read only after a loss, and may_close gives the same answers.
- Cases right at the new rule: a close refused only by a toast (typed text could not be saved) -> not quitting, as main. quit_confirmed left true after such a refusal -> not counted (the rule does not read it). The Tasks prompt up -> counted as a quit (the person asked; a restart would drop the tasks too).

## Checks
- cargo fmt --all --check: clean. git diff --check: clean.
- cargo clippy -p lightcraft --bins --tests -- -D warnings: clean (Linux).
- cargo clippy -p lightcraft-ui-egui --lib -- -D warnings: clean.
- cargo test -p lightcraft --bin lightcraft, RUST_TEST_THREADS=2, filters window_gpu:: finder:: menu_queue:: quit_intent:: a_window_ a_loss what_happens_after launch_files_keep: 39 + 3 subprocess tests passed, 0 failed.
- cargo test -p lightcraft-ui-egui --lib, RUST_TEST_THREADS=2, filters quit_unsaved panels::notices trash_files: 43 passed, 0 failed.
- cargo check --target wasm32-unknown-unknown -p lightcraft-web: passes; its warnings are all in files this change does not touch.
- Not run: macOS build (the macOS-only changes in main.rs, finder.rs, native_menu.rs and menu_queue.rs were read twice: types, cfg gates and imports match). cargo xtask ci, the full ui-egui suite (out of memory here), a real device loss.

## Follow-ups
- apps/lightcraft/src/main.rs, watch_window Closing arm: a Dock Quit or logout in the one or two closing frames after the loss is not counted. Its close_requested cannot be told from the window's own Close. A loss followed at once by a Dock Quit then restarts.
- crates/ui-egui/src/app/frame.rs:643 (may_close_after_saving_edits): after Quit Anyway, a close refused because typed text could not be saved leaves quit_confirmed true. The next quit then skips the unsaved prompt. Pre-existing, not read by the new rule.
- Panic path with unsaved changes (from d5): still restarts on the catalog as it is on disk.

## Replies
Finding 1 (no thread id given): "Counted now. 'Is the app quitting' is decided in one place. The app's rule is LightcraftApp::quitting(): asked and not run yet, the quit prompt waiting, the wait for Trash work, or the close told or allowed. The host records it with the menu's and Finder's unread quits in quit_intent::QuitIntent, after each pass and as the window closes on the loss, along with a close asked for in that pass. Both ways out and the panic path read that record. Cancel takes a quit back. The host test covers each state and a cancelled quit."
PRRT_kwDOU1ac_M7JLqec (corrected): "A quit counts from the moment it is asked for until the person takes it back: a menu Quit chosen and not read, a Finder quit taken and not handed on, and whatever the window is carrying out (the quit prompt, the wait for Trash work, the close). All of them are in one record (quit_intent::QuitIntent) that the closing path and the panic handler both read, so such a quit ends quietly and no other queued menu command runs."
PRRT_kwDOU1ac_M7JLqee (corrected): "The handoff is now recorded in one place, WindowWatch::handoff, at the end of a frame's last pass (Context::will_discard), not when the UI pass is entered. That is the painter-handoff boundary, before the painter has drawn the frame. A loss on any thread before it is a failed start. One heard on another thread while the painter draws is a loss while running, and the next start renders on the CPU. The host test injects an off-thread loss while the first frame is built."
REVIEW: Finding 1 holds and is fixed at the root: one quit record (QuitIntent) holding LightcraftApp::quitting() and the unread menu and Finder quits, read by both exit paths and the panic path, with Cancel taking a quit back. The three nits are fixed in the docs and the handoff comment. Tests fail with each half-right variant.

## PR body: sentences for the whole state
Replace the quit sentence with: "A quit asked for and not taken back ends quietly after a loss, on every platform: Quit in the menu bar or the window's menu, app.quit on the control channel, Finder, the Dock or the close button, whether the window read it or not, while the quit prompt waits for an answer, while it waits for Trash work, and while it closes. Cancel takes it back. One record (quit_intent::QuitIntent) holds it, and the closing path and the panic handler both read it."
Replace the handoff sentence with: "Until the first frame's last pass is built and handed to the painter, a loss on any thread is a failed start. After that, including while the painter still draws that frame, a loss heard on another thread counts as a loss while running."
Replace the launch-files sentence with: "Launch files, whether held for the library chooser or imported straight away, keep the restart from starting until their import has finished."
Keep: "Before anything starts again, the library is saved by the same rule as an ordinary close. Changes that still cannot be written to disk stop both the renderer retry and the restart, because either would open the library without them; the stop message names them."
Title stays. What's New now says the restart gives way to a stop when changes could not be saved.
