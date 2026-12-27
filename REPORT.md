# 7015-d9 report

Branch claude/7015-d9, head 5b4a4ae5b7926370b9b2efc76f98a5a7f9b7a975.
Base claude/7015-d8 e7eaf7c87c6d2dcffbb7d056663c457a74bfe2ec. Merged upstream/main 189649f6b42843a3a7377b3ec07ecb1056f53492.
Commits:
- 2050cb033: merge of main, its own commit.
- 5b4a4ae5b: one commit for the review's first two nits.

## The merge: conflicts, file by file

What main changed in this area: pull request #6964 (issue #6948), plus its follow-ups 010ecd083, 9629da83a and 78ca8dd6f. "Quit Anyway" at "Quit while tasks are running?" no longer drops the files waiting to be imported. They are set aside (`GivenUp`; `HostImport::Discard` now means "set aside"). They come back on Cancel at the following unsaved-changes question, or when refused text keeps the app open (`HostImport::Restore`, `quit_refused`). `may_close` was split so that a task warning already accepted is not asked again (`may_close_with`, `may_close_after_tasks`, `quit_tasks_confirmed`).

This pull request needs three things to hold:
- one record for a quit: `LightcraftApp::quitting`, with `quit_closing` set by the close's answer;
- one record for Finder's opens: `FinderRecord`, which every way out reads;
- one decision after a loss: `after_loss`.

### apps/lightcraft/src/finder.rs
- Main's change: the Finder struct got `aside` (paths to check again, files already checked). Discard moves the held opens into it, and Restore moves them back.
- This pull request's side: Finder's own copies of the opens are gone. Everything not yet handed to the app lives in the shared `FinderRecord`.
- The merge: `aside` lives in the record's `Taken`, not in the Finder.
  - Discard moves `checking` and `paths` into aside.0 and `files` into aside.1. The batch being checked is let go: its late result finds `checking` empty, as before. This keeps main's rule that those paths are checked again after Restore.
  - Restore moves them back.
  - `has_files` does not count `aside`, so the app sees Idle, as on main.
  - Every way out reads `aside` too. An open set aside by a quit is still not held by the app. If the quit is taken back, and the window is lost before the next pass restores it, the open goes to the retry. A later loss with it waiting does not restart. If the quit goes on, the decision is a quiet quit and the paths are not used.
- Main's test `finder_opens_given_up_by_a_quit_come_back_when_it_is_cancelled` is ported to the record. Its loop now waits for the let-go batch's result, as main's filter did. The way-out table test has two more states, set aside while being checked and set aside behind a notice: each is given to the way out and not held.

### crates/ui-egui/src/panels/notices.rs
- Main split `may_close` into `may_close_with(check_tasks)`.
- This pull request recorded `quit_closing` in `may_close` only.
- The merge records `quit_closing` in `may_close_with`. Every answer to "may the app close?" (`may_close`, `may_close_after_tasks` after Quit Anyway at the task warning, and Try Saving Again) now goes through that one place.
- No reachable input changes. Where the two new callers answer yes, they also set `ui.quit`, which `quitting()` reads anyway. It is one rule instead of two.
- Main's `quit_refused` (the quit is over, as after Cancel) now also clears `quit_closing` first. That clearing is the line this pull request had in frame.rs, now in the one function main made for this. It clears before main's early return. While a prompt or a Trash wait is still up, `quitting()` stays true through them, as before.

### crates/ui-egui/src/app/frame.rs
- `may_close_after_saving_edits`, when the save is refused: main calls `quit_refused`. That function now also clears `quit_closing`, so the line this pull request had there is gone.

### crates/ui-egui/src/tests/quit_unsaved.rs
- Both sides added tests at the same place. All are kept: this pull request's `a_quit_is_under_way_until_it_is_taken_back`, and main's `cancelling_the_unsaved_prompt_keeps_the_files_waiting_to_be_imported` and `photos_waiting_in_the_launch_list_stay_with_the_first_library_opened`.

### Merged without a conflict, but meaning something new
- `GivenUp::take` moves `waiting_import` and the chooser's `pending_import` out of the app while a quit is under way. The host's `launch_files_held` then sees nothing held.
  - Not affected, because these files are away only while a quit is under way: the prompt is up, or `ui.quit` is set. `quitting()` is true for that whole time, `after_loss` gives a quiet quit, and held files do not matter.
  - Cancel and `quit_refused` restore them in the same pass that ends the quit. The host notes `quitting` after that pass, and again from the app's state at a loss.
- `HostImport::Restore` is a new state the host must handle. `Finder::update` handles it (see finder.rs above). ui-egui's `GivenUp::needs_library` and `can_switch_library` read it as main meant.
- Main's other changes in apps/lightcraft (session.rs Photo Servers, tests.rs, a doc line in native_menu.rs) and in crates/gpu (a finish-kernel test) do not touch quits, Finder or losses.
- docs/whats-new.md merged without a conflict. This pull request's entry is still there once.

## The nits commit (5b4a4ae5b)

1. Reading Finder's record at a way out no longer empties it. `FinderRecord::for_retry` replaces `take_for_retry`. It is simpler, so it is done:
   - It takes Finder's queue into the record as the window does (`receive`: a quit counts in QuitIntent, opens join `paths`), reads the lists, and answers quit from `QuitIntent::asked()`.
   - The second loop over the intake, the only other place that read Finder's quits, is gone. 8 lines fewer.
   - Each way out ends the process: `on_exit` calls process::exit, and main's two branches return. If a later reader ever came, it would get the same answer, where before it got an empty one. That was the coupling the review named.
   - The three macOS callers in main.rs are renamed only.
2. Known limits now quotes the stop message exactly (see the body below). No code change.

## Root cause

- The conflicts happened because main and this pull request each changed who holds a waiting Finder open while a quit is being decided. Main added a third place, the Finder's `aside`. This pull request had moved every place into one shared record so that every way out reads it.
  - Both hold because `aside` is now one more list inside that record. Main's meaning is kept: set aside, not shown as Pending, restored on cancel, checked again. This pull request's meaning is kept too: nothing Finder sent and the app was not handed exists outside the record. Putting `aside` back in the Finder would have rebuilt the d7 bug, where an open lived only in the app-owned Finder and was lost when the renderer panicked.
- In notices.rs, main added two more callers of the close question. Recording the answer in the function they all share, rather than in one of its callers, keeps "the close's answer is the record" true for every path main adds.
- Nit 1: the record was emptied on read because the earlier design moved the opens out. Nothing needs that, so reading it without emptying removes the coupling, and the duplicate intake loop goes with it.

## Neighbour list (what the merge and the nits touch)

- FinderRecord readers: `App::start_again_after_loss` (main.rs:384, macOS), main's came_up branch (main.rs:1208, macOS) and main's failed-start branch (main.rs:1301, macOS). Changed by the rename only; each reader ends the process.
- `Finder::update` Discard and Restore: changed (aside in the record).
- `has_files` and `HostImport` Pending/Idle: not affected. `aside` is left out on purpose, as on main.
- ui-egui readers of `host_import`:
  - notices.rs:73: Pending, unchanged.
  - libraries.rs:36: Pending, unchanged.
  - GivenUp:223/243: Restore, as main meant.
- `quitting()` (frame.rs:665): its inputs are unchanged. `quit_closing` is set in `may_close_with` and cleared in `quit_refused`.
- The host's `note_window` and `note_quitting`: unchanged.
- `launch_files_held`: not affected, see above.
- Other platforms: a plain-text search for `may_close`, `quit_refused`, `for_retry`/`take_for_retry` and `quit_closing` found no use under cfg(windows) or wasm32 outside the code above. The finder module is macOS plus test, and it compiles here under test. The main.rs callers are cfg(macos) and were read, not compiled.
- Web/wasm: ui-egui's notices.rs is shared. See the checks below.

## Tests and which fail without the change

- every_finder_open_is_given_to_a_way_out_once_or_held_by_the_app: new states SetAsideWhileChecked and SetAsideBehindANotice, and the new "read, not emptied" assertion.
  - Half-right version tried: `for_retry` without the aside lists. The test fails: "SetAsideWhileChecked, panicked: false: given once, not held: []".
  - Half-right version tried: the old destructive read. The test fails at the "read, not emptied" assertion.
  - Half-right version tried: Discard that sets aside paths and files but forgets the batch being checked. Three tests fail: this one, main's ported test, and quit_anyway_discards_finder_opens_held_or_still_classifying.
  - Each change was reverted after its run.
- finder_opens_given_up_by_a_quit_come_back_when_it_is_cancelled: main's test, ported. It passes on the merge.

## Checks (RUST_TEST_THREADS=2)

- cargo test -p lightcraft (bin, all 218): passed.
- cargo test -p lightcraft-gpu --lib: 78 passed, 8 ignored.
- ui-egui lib, filters quit / notices / native_menu / finder: all passed.
  - quit: 36 passed. It includes main's new quit tests and this pull request's a_quit_is_under_way_until_it_is_taken_back.
  - notices: 12 passed.
  - native_menu: 3 passed.
  - finder: 1 passed.
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft -p lightcraft-ui-egui -p lightcraft-gpu --lib --bins --tests -- -D warnings: the only errors are the 20 known drop_non_drop errors in ui-egui test files this change does not touch (icon_button_tests.rs, tests_text_button.rs, and three others). Run again with --keep-going and -A clippy::drop_non_drop: clean.
- cargo check --target wasm32-unknown-unknown -p lightcraft-ui-egui -p lightcraft-web: clean.
- Not run:
  - any macOS build or test (no Apple SDK here). The macOS lines the merge and the nits touch are the three `for_retry` calls in main.rs, renames only. `for_retry` itself is in finder.rs, which compiles and is tested here under cfg(test).
  - the full ui-egui suite (runs out of memory here).
  - cargo xtask ci.
  - a real device loss.

## Replies (checked on this head)

- PRRT_kwDOU1ac_M7JLqec: Fixed earlier and still true here. While the window closes on a lost device, every pass, and the exit too, reads the menu bar's queue through one function (`note_quit_while_closing`, main.rs:320-334), and a Quit found there counts to the end, so the app does not start again.
- PRRT_kwDOU1ac_M7JLqee: Fixed earlier and still true here. The handoff to the painter is recorded when a frame's last pass ends (`watch_handoff`, window_gpu.rs:569). A loss on another thread while the first frame's UI is being built is a failed start (test `a_loss_while_the_first_frame_is_built_is_a_failed_start`).
- PRRT_kwDOU1ac_M7JQZKd: Same as above: entering the UI pass no longer counts as handing the frame to the painter, and the case during first-frame UI construction is tested next to the after-the-frame case.
- PRRT_kwDOU1ac_M7JQZKh: Fixed earlier and still true here. A menu Quit counts from the moment it is queued (`QuitIntent::menu_chosen`) until the window reads it, so a renderer panic before the next pass still sees it, and closing passes drain the queue. Finder's opens and quits now sit in one record every way out reads, which also covers opens set aside by a quit that is then cancelled.
- REVIEW: Merged with current main. Main's "set aside, then bring back on Cancel" for waiting Finder opens is kept, inside the one shared record, and the record of a quit in progress covers main's new close paths. A way out now reads Finder's record without emptying it. Known limits quotes the stop message exactly.

## Follow-ups

- No test checks that refused text clears the quit in progress (`quit_refused` at notices.rs:254, before the merge frame.rs). Scenario: Quit from the window (`close_to_quit`), then a refused text save. `quitting()` must become false. Reading confirms it does. A one-line assertion in text_field_saves.rs `a_refused_save_stops_quit_and_a_second_quit_discards` would guard it.
- Carried over: note_for_restart runs only at the start of logic (main.rs:464); the updater's Close racing a loss (updates_ui.rs:362); the 20 ms sleep in window_gpu `a_loss_is_timed_when_it_is_heard`; the HeldAtLaunch row reads `launch`'s return, not the macOS `LAUNCH_FILES_HELD` store.

## Pull request text

```text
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
  - Launch files, whether held for the library chooser or imported straight away, and Finder opens handed to the app keep the restart from starting until their import has finished. Finder opens not handed to the app yet are kept in one record the window and the host share (finder::FinderRecord), filled where Finder's queue is read and emptied where a file is handed on, so every way out, also after a renderer panic, gives them to the retry once. Opens that Quit Anyway set aside, in case the quit is cancelled, stay in that record too.
- docs/gpu-pipeline.md describes the watch and the rule. What's New has an entry.

## Known limits
- A click on the close button in the one frame between the loss and the window closing is not counted as a quit: the window's own close sets the same flag then. LightCraft starts again, and nothing is lost.
- A loss heard on another thread while the painter draws the first frame counts as a loss while running. eframe gives the app no signal after the present. The next start still comes up, on the CPU.
- A running task is stopped when a window is lost while the quit prompt about it is up. A restart would have stopped it too.
- A restart after a later loss is handed no Finder opens: with opens waiting it does not restart, and the message says only "LightCraft stopped unexpectedly: its window stopped drawing (the GPU device was lost)". It does not say that the opened files were not imported.

## Tests
- Window watch: a failed start told from a running loss, including an off-thread loss while the first frame's UI is built and after the handoff. The loss timed when heard. The start marker.
- after_loss: every combination of quit, unsaved changes, too soon, memory session and held files.
- The host: a window lost while it quits (asked, prompt, closing, close button, cancelled, never). Each way of asking to quit in the pass that finds the loss, in a closing pass and at exit, against a no-quit control that restarts. A request that is not a quit is answered and not run.
- The app: the Quit key by the person's binding, rebound, or owned by the native menu. Control Quit as a method or as a command, under way from the pass that runs it and until taken back.
- Menu queue and Finder: a Quit counts from intake to the exit decision. Every state a Finder open can be in (in Finder's queue, taken, being checked, behind a notice, handed on, at launch, set aside by a quit), read with the window still there and after it is gone: given to the retry, or held by the app. Reading the record does not empty it.
- Launch files keep the guard through their import.

Not tested here: a real device loss on hardware. The macOS-only lines were read by hand, not compiled: a cargo check for the macOS target could not run here (ring's build script needs the Apple SDK).
```

