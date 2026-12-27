# 7015-d8 report

Head: e7eaf7c87c6d2dcffbb7d056663c457a74bfe2ec (claude/7015-d8)
Base: 698e256785dc0f24eaee09a60f49ce015d954f59 (claude/7015-d7). Two commits on top, not one: 510416a23 is the change, e7eaf7c87 a one-line clippy fix in its test found after the first push (amending would have needed a force-push, which is not allowed). Squash them when landing. No merge of main.
Task: findings 1 and 2 of claude/report-7015-d7-review. threads/7015.md has no new maintainer thread beyond the two answered at d7 (PRRT_kwDOU1ac_M7JQZKd, PRRT_kwDOU1ac_M7JQZKh).

## Root cause

Symptom (finding 1): on macOS, a Finder open sent while the window closes on a lost device is dropped when the renderer then panics: main neither restarts without it knowingly nor hands it to the next renderer.

Why, step by step:
1. The panic path reads Finder's opens only from Finder's intake: d7 main.rs:1203 `finder::collect_retry_paths(&finder_intake, retry_paths)`.
2. The open is no longer in the intake: the closing pass took it. d7 main.rs:326 `window.finder.receive()` moved it into `Finder::paths` (d7 finder.rs:138-146).
3. `Finder` is owned by the app (`HostWindow::finder`, main.rs:151), and a renderer panic unwinds through eframe, which drops the app. Only `Finder::retry_requests` (d7 finder.rs:108) could see those paths, and only `App::on_exit` calls it.
4. The one decision that makes this possible: "taken from Finder, not handed to the app yet" was state private to the window's Finder (three fields: paths, probe.paths, files), while the host's ways out could see only the intake. Quits had already been moved to one shared record (QuitIntent) for exactly this reason; opens had not. The next "why" (why does a panic drop the app) leaves this code.

Evidence: the review's probe (send, receive, drop the Finder, read) failed on d7. It is now the `panicked: true` half of finder::tests::a_closing_window_takes_finder_quits_and_keeps_opens and of the new table test; with the record reduced to main's old reading (intake only, mutation M0 below) both fail.

Other symptoms of the same cause, reported or not:
- An open taken in an ordinary pass before the loss (being checked on the worker, or waiting behind a notice) and then a renderer panic: lost the same way (the review's out-of-scope follow-up; also on main).
- d7 papered over part of it with a second mechanism: note_for_restart counted `host_import == Pending` (Finder still holds files) as LAUNCH_FILES_HELD on macOS. That made the panic path refuse the retry ("files held") instead of losing silently, but only when a logic pass had noted it, never for an open taken in a closing pass (note_for_restart does not run there), and it kept the next renderer from being given opens it could be given.
- A renderer that fails while the app creator runs, after `Finder::launch` took `retry_paths` and the intake: d7 kept that batch only in the Finder.
All three are the same cause and are fixed by the same change.

Earlier rounds: this is the third round on the exit paths (d6 R1, d7 finding 1). What they had in common: each round added a reader by hand for a source the previous one missed (quit key, control, menu, then Finder's intake in closing passes), and each reader moved state out of somewhere main can see into somewhere only the app can see. The fix that makes the wrong state impossible is one owner: the state lives in the shared record and nowhere else, so there is no copy the app can take away with it.

What changed (non-test code: finder.rs 231 -> 278 lines, +47, mostly the record type and its docs; main.rs +2, mostly comments; three copies of the same state and two readers become one record and one reader):
- apps/lightcraft/src/finder.rs: new `FinderRecord` (Arc, shared by the window's Finder and main): Finder's intake, `Taken { paths, checking, files }` behind a Mutex (poison tolerated), and the QuitIntent. It is filled where the intake is read (`FinderRecord::receive`), and emptied where a file is handed to the app (`Finder::dispatch`) or to the launch (`Finder::launch`). `Finder` keeps no opens of its own any more: its `paths`, `files` and `probe.paths` fields are gone (the probe is just the worker's receiver), and so are `Finder::retry_requests` and the free `collect_retry_paths`. One reader for every way out: `FinderRecord::take_for_retry(earlier)`, which gives earlier + taken + still in the intake, deduplicated, and empties the record as it reads (an open goes to one way out), plus whether a quit is counted.
- apps/lightcraft/src/main.rs: `start_again_after_loss` (on_exit), main's panic path and main's failed-start path all call `take_for_retry` on the same record. The separate `finder_intake` reading and the macOS `host_import == Pending` line in note_for_restart are removed. `quit` in Loss comes from the record (it includes QuitIntent::asked, so `finder_quit || quit_record.asked()` became one value).
- docs/gpu-pipeline.md: the Finder sentence now says what is true (opens not handed on are kept in one shared record and given to the retry once, also after a renderer panic; opens handed to the app hold the restart like launch files).

Simpler design considered: read only the Quit in closing passes and leave opens in the intake (the review's cheaper option). It does not work: opens taken in ordinary passes (checking, behind a notice) would still be lost on a panic, which is the same cause.

## The table (item 1)

Ways out: W1 macOS App::on_exit after a loss (start_again_after_loss); W2 main after a renderer panic (the came_up branch; window and Finder gone); W3 a try with the next renderer, from W1 or W2, or main's failed-start branch when the app creator never ran. All three read `take_for_retry` once.

- Waiting in the intake: W1/W2/W3 read the intake through the record: given once.
- Taken (an update pass or a closing pass): in record.paths: given once.
- Being checked on the worker: in record.checking: given once. A late worker result finds the record empty and does nothing.
- Checked, waiting behind a notice or a quit prompt: in record.files: given once.
- Handed on (waiting_import, the chooser's pending_import, then the import): the record was emptied in the same call that handed them over; note_for_restart, the next statement after Finder::update in the same pass (main.rs:464), stores LAUNCH_FILES_HELD. Not given to a retry; held_for_retry/held_for_restart stop the retry and the restart and the stop message shows. Never twice.
- Held at launch: launch puts retry_paths and the intake into the record, takes them out as it hands them to the launch files, and the creator stores LAUNCH_FILES_HELD on the next statement: as "handed on". If the creator never ran, W3 is given retry_paths and the intake once.
- Discarded by Quit Anyway: the record is cleared; given to no one (the person chose that).
After a loss that is not a failed start, W1/W2 do not restart while the record gave opens (held_for_restart): the stop message shows, as before. A restart is handed no Finder opens; that rule is unchanged.

Linux runs this table on the plain-Rust part (finder::tests::every_finder_open_is_given_to_a_way_out_once_or_held_by_the_app): each state, read with the Finder alive (W1) and after dropping it (W2), given once or held by the app, and a second read gives nothing. The main.rs wiring is macOS-only and was read, not compiled.

## Same shape elsewhere (item 2)

- Menu: a Quit is counted at intake (MenuSender::send -> QuitIntent::menu_chosen), before the window reads the queue; other items carry nothing the exit decides on. Safe.
- Control: the control queue is the app's, not shared with main. A control app.quit goes through close_to_quit in the logic pass and is noted in QuitIntent at the end of that logic pass (note_quitting, main.rs:477), before anything is painted, so a renderer panic sees it. Safe.
- Launch files: LAUNCH_FILES_HELD is stored in the creator right after launch, the CLI arguments are given again to a retry, and Finder's part now goes through the record until launch hands it on. Safe.
- Imports waiting: not a queue shared with main, but the same lag shape: waiting_import is mirrored into LAUNCH_FILES_HELD at the start of each logic pass (main.rs:464). A batch queued later in a pass (a control import or a drop while another import runs) is first noted at the next pass, so a renderer panic while that frame is painted restarts without it. Not fixed here: it is on every platform, it changes which ordinary imports hold a restart, and a test would race on the global static at RUST_TEST_THREADS=2. Follow-up below.
- File drops queued by raw_input_hook: the app's queue; a drop the window never read is lost with the window. Not held by design (an import started at once is not held either).

## Neighbour list

- Finder::launch, update, receive, poll_probe, finish_probe, accept, has_files, dispatch: changed (all now use the record).
- HostImport::Discard (Quit Anyway): covered, clears the record.
- App::note_quit_while_closing (receive in closing passes): changed (as_ref; it now fills the shared record).
- App::start_again_after_loss (on_exit, macOS): changed.
- main panic path and failed-start path (macOS): changed; non-macOS unchanged (no Finder; quit from quit_record as before).
- note_for_restart / LAUNCH_FILES_HELD: changed (macOS Pending line removed); launch_files_held unchanged.
- window_gpu::relaunch_after_failure and read_finder_retry_paths (the batch handed to the next process): not affected, same Vec<String>.
- QuitIntent (finder_taken / finder_handed_on): not affected; the record holds the same clone.
- Native menu, menu_queue: not affected.
- ui-egui (HostImport, notices, quit prompt): not affected; no ui-egui change in this step.
- Web/wasm, CLI, MCP, GPU crate: not affected (desktop host only, macOS module).
- Undo/redo, library switch, presets, sync: not affected (no catalog state touched).

## Tests

- finder::tests::every_finder_open_is_given_to_a_way_out_once_or_held_by_the_app (new): the table above.
- finder::tests::a_closing_window_takes_finder_quits_and_keeps_opens: now also reads after dropping the Finder (the review's probe; the old one asserted only retry_requests, which the panic path never called).
- finder::tests::a_window_closing_keeps_the_opens_it_took: removed, its two states are rows of the table.
- The other Finder tests are moved to the record's API with the same assertions.

Revert and half-right versions, each run against the three record tests (all failed as they should; restored after):
- M0, main's d7 reading (intake only): both the closing test and the table fail ("nothing, panicked: false"; "Taken ... given once").
- H1, record keeps only taken-not-checked opens: table fails at BeingChecked.
- H2, record not emptied at the hand-off: table fails at HandedOn (given although the app holds it).
- H3, record not emptied when read: table fails "never given twice".
- H4, launch leaves its batch in the record: table fails at HeldAtLaunch.
Not tried as a mutation: the note_for_restart Pending removal (macOS-only, in App, which Linux tests cannot build with a Finder).

## Inputs whose result differs from d7 (regression pass)

- macOS, first-frame loss with Finder opens taken but not handed on: d7 on_exit refused the retry (Pending counted as held) and stopped with a message; d7 panic path did the same if a logic pass had noted Pending, else lost them silently. Now both give them to the next renderer. Intended.
- macOS, later loss with such opens: d7 as above or silent loss after a closing-pass take; now always "files waiting" (no restart, stop message). Intended.
- macOS failed start before the creator ran: quit now includes QuitIntent::asked(), but nothing can set it before the creator runs (no menu, Finder untouched), so no reachable change.
- Reading empties the record: on_exit ends the process and main's two branches are exclusive, so nothing reads twice today.
- Linux and Windows: no change.
Read once more as a new change: the new rule is "the record owns taken opens". Ordinary cases near it: an empty batch is never started (poll_probe returns on empty paths), so an empty `checking` safely means "discarded"; a batch discarded while checked keeps the worker's slot busy until it ends, as before.

## macOS-only lines read as a compiler would (not compiled)

main.rs:322-329 `self.2.as_ref()` then `Finder::receive(&self)`, the borrow ends before `self.4.as_ref()`. main.rs:383 `window.finder.record().take_for_retry(Vec::new())` on `&HostWindow`, `quit` feeds `Loss { quit, .. }` (bool); `start.quit` is no longer read there and `start` is still used. main.rs:970-972 `finder.record()` is taken before `finder` moves into the creator closure; `finder_record` is used only outside the closures (1208, 1301), in branches that both return, so `retry_paths` is moved once per path. `quit_record` on macOS is used by the clone at 980. No other `quit` binding in main's scope. finder.rs: `install` and `quit_intent` (cfg macos) use fields of the private `Shared` from the same module; `FinderRecord` and `take_for_retry` are pub(super) and main is the parent; every item is used on macOS without tests (no dead code). `notices` is still used in main after the Pending line went (HostImport was its only macOS use there; the import is `notices::{self as notices, Notice}`, used elsewhere).

## Checks

Run (RUST_TEST_THREADS=2), all at e7eaf7c87 unless noted:
- cargo test -p lightcraft --bin lightcraft: 216 passed, 0 failed.
- cargo test -p lightcraft-ui-egui --lib, filters quit_unsaved (11 passed), trash_files (27), panels::notices (7), control (188 passed, 1 ignored): all passed (at 510416a23; ui-egui is unchanged by this step).
- Revert/half-right mutations M0, H1-H4 above: each failed as expected, restored afterwards.
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft --bins --tests -- -D warnings: clean (first run at 510416a23 found cloned_ref_to_slice_refs in the new test; fixed in e7eaf7c87).
- cargo clippy -p lightcraft-ui-egui --lib -- -D warnings: clean.
Not run:
- Any macOS build or test (no Apple target and SDK here; ring's build script needs it). The macOS-only lines were read, not compiled.
- The wasm check (no shared crate changed in this step), cargo xtask ci, the full ui-egui suite, a real device loss.

## Follow-ups

- apps/lightcraft/src/main.rs:464 (note_for_restart at the start of the logic pass only): a batch queued into waiting_import later in a pass (control import, a drop while an import runs) is noted one pass late; a renderer panic while that frame paints restarts without it. Call note_for_restart with note_quitting at the end of logic and ui; needs a way to test without the global static.
- Carried over: the updater's Close racing a loss in a later closing pass (crates/ui-egui/src/dialogs/updates_ui.rs:362); the d7 review's nits (a 20 ms sleep in window_gpu tests a_loss_is_timed_when_it_is_heard; one line in docs/control-protocol.md that ui.key Quit is answered as not run in closing passes).

## Replies

- PRRT_kwDOU1ac_M7JQZKd: Settled at d7; unchanged here. The painter handoff is recorded once at the end of a frame's last pass, and an off-thread loss while the first frame's UI is built is a failed start (window_gpu::tests::a_loss_while_the_first_frame_is_built_is_a_failed_start).
- PRRT_kwDOU1ac_M7JQZKh: Settled at d7 (the menu's Quit counts at intake and is read while closing). This step also moves Finder's opens into one record shared with main, so a Finder open taken while the window closes is no longer lost when the renderer then panics.
- REVIEW: Finding 1 is fixed at its cause: Finder's taken-not-handed-on opens now live only in one record shared by the window and main, filled where Finder's queue is read and emptied where a file is handed to the app, and every way out reads it once; the Finder's own copies, main's separate reading of the queue and the Pending flag are gone. Finding 2: the body now says the macOS lines were read, not compiled.

## PR body draft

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
  - Changes that still cannot be written to disk stop both the renderer retry and the restart, because either would open the library without them. The stop message names them.
  - A loss within two minutes of a GPU-loss restart starts nothing again, timed from when the loss was heard, and shows the message.
  - Launch files, whether held for the library chooser or imported straight away, and Finder opens handed to the app keep the restart from starting until their import has finished. Finder opens not handed to the app yet are kept in one record the window and the host share (finder::FinderRecord), filled where Finder's queue is read and emptied where a file is handed on, so every way out, also after a renderer panic, gives them to the retry once.
- docs/gpu-pipeline.md describes the watch and the rule. What's New has an entry.

## Known limits
- A click on the close button in the one frame between the loss and the window closing is not counted as a quit: the window's own close sets the same flag then. LightCraft starts again, and nothing is lost.
- A loss heard on another thread while the painter draws the first frame counts as a loss while running. eframe gives the app no signal after the present. The next start still comes up, on the CPU.
- A running task is stopped when a window is lost while the quit prompt about it is up. A restart would have stopped it too.
- A restart after a later loss is handed no Finder opens: with opens waiting it does not restart and says so.

## Tests
- Window watch: a failed start told from a running loss, including an off-thread loss while the first frame's UI is built and after the handoff. The loss timed when heard. The start marker.
- after_loss: every combination of quit, unsaved changes, too soon, memory session and held files.
- The host: a window lost while it quits (asked, prompt, closing, close button, cancelled, never). Each way of asking to quit in the pass that finds the loss, in a closing pass and at exit, against a no-quit control that restarts. A request that is not a quit is answered and not run.
- The app: the Quit key by the person's binding, rebound, or owned by the native menu. Control Quit as a method or as a command, under way from the pass that runs it and until taken back.
- Menu queue and Finder: a Quit counts from intake to the exit decision. Every state a Finder open can be in (in Finder's queue, taken, being checked, behind a notice, handed on, at launch), read with the window still there and after it is gone: given to the retry once, or held by the app, never twice.
- Launch files keep the guard through their import.

Not tested here: a real device loss on hardware. The macOS-only lines were read by hand, not compiled: a cargo check for the macOS target could not run here (ring's build script needs the Apple SDK).
