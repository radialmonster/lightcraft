Reviewed: e7eaf7c87c6d2dcffbb7d056663c457a74bfe2ec
Verdict: CLEAN

Pull request #7015 (issue #6901), branch claude/7015-d8, against merge base 3d58ba6530d94379efc4750a19fd0c86127da81d on upstream main. I read the whole diff (22 files). I read the two newest commits (510416a23, e7eaf7c87) closely: they answer finding 1 and finding 2 of the d7 review. threads/7015.md and mrev/7015.md are not on the data branch at this fetch, so the replies were checked against the d7 review and the code. Note: I read the author's report before I wrote the list below. The list was built from the code, and it is compared with theirs at the end.

Neighbour list (every place that touches Finder's opens or the exit decision)
- Where Finder data comes in: FinderRecord::receive, called from Finder::update (logic passes), from App::note_quit_while_closing (the loss pass, closing passes, on_exit), and from Finder::launch (inside the app creator, with retry_paths from the earlier process).
- Where it leaves Finder's custody: Finder::dispatch (to waiting_import, or to the chooser's pending_import through hold_dropped), Finder::launch (to the launch files), finish_probe (unreadable, or a library, which becomes a notice only), HostImport::Discard (Quit Anyway), and take_for_retry (the ways out).
- The ways out: macOS App::on_exit -> start_again_after_loss (followed by process::exit, so main never reads after it); main's came_up branch (a renderer panic, or the window closed on a loss); main's failed-start branch (the creator never ran); and the next process through relaunch_after_failure and read_finder_retry_paths on stdin, which is per process and not shared between copies.
- What holds a restart: LAUNCH_FILES_HELD, written by the creator and by note_for_restart, the statement right after Finder::update. launch_files_held: the chooser's pending_import, waiting_import, and an import running while files were held.
- The quit record: FinderRecord holds the same QuitIntent Arc that main reads as quit_record (finder.quit_intent()).
- ui-egui readers of host_import: the quit prompt "opens waiting" text (notices.rs:73, 218, 227) and the library-switch refusal (dialogs/settings/libraries.rs:32). Both read Pending, which now comes from has_files() over the record.
- The worker probe thread: it does not touch the record. Its late result after Discard or after an exit read finds checking empty.
- Not touched: undo, catalog, sidecars, presets, sync, CLI, MCP, web/wasm (desktop host only; ui-egui is unchanged in d8).
The author's list covers all of these.

Regression pass (inputs whose result differs from main)
Earlier commits. I re-checked the d7 review's list against the code and it still holds:
- The GPU crate sets no lost callback on an adopted window device (the host forwards it).
- after_loss now also refuses a restart on a quit and on unsaved changes. too_soon is timed from when the loss was heard. A closed_on_loss without a panic stops with an error. A quit exits quietly. A first-frame loss tries the next renderer.
- note_for_restart: waiting_import holds on Linux and Windows too, and launch files stay held while their import runs.
- may_close records quit_closing.
- control app.quit goes through close_to_quit.
- drain_control keeps the same order through waiting_control.
- In closing passes, control requests are answered and drops are discarded.
All of these are intended by #6901 and the earlier reviews.
d8 changes, compared line by line with d7 and with main:
- note_for_restart no longer counts HostImport::Pending on macOS. Opens taken but not handed on (taken, being checked, behind a notice):
  - First-frame loss: d7 refused the retry. Now the retry is given them.
  - Later loss: held_for_restart is still true, through !finder_paths.is_empty(). Same result as d7, and as main's finder_waiting.
  - Opens handed on (waiting_import, pending_import, import running): held exactly as before.
  Intended.
- The panic path on macOS: d7 read only the intake. Now it reads intake + taken + checking + files. Intended (this was the d7 finding).
- The failed-start branch: quit now also includes QuitIntent::asked(). Nothing can count a quit before the creator runs, so nothing reachable changes.
- An ordinary exit or a non-loss panic on macOS: the record is read and dropped, as main read the intake and dropped it. No change.
- Non-macOS: (Vec::new(), quit_record.asked()) is the same as d7.
- Quit Anyway: clears taken, checking and files, as d7 cleared paths, probe.paths and files.
- An open sent twice (twice in the queue, or once in checking and again in the queue): given to one way out once (dedup), as collect_retry_paths did. A second open of a file the app already holds is taken again and is held with it.

Findings
None.

Root cause
- Finding 1 (d7): an open taken from Finder while the window closes was lost when the renderer then panicked. I found the cause myself before reading the author's: opens that had left the shared intake lived only in the app-owned Finder (paths, probe.paths, files), and eframe drops the app on a panic. Only on_exit could read them. The fix removes the cause. Those three copies are gone. "Taken and not handed on" now exists only in FinderRecord (an Arc shared with main), and every way out reads it with one function. It is emptied exactly where custody passes to the app (dispatch, launch) or where an open is legitimately dropped (Quit Anyway, unreadable, library notice).
- I tried to reach the same fault by other paths:
  - an open taken in an ordinary pass, being checked or behind a notice, then a panic;
  - an open at launch, before and after the creator;
  - a Discard while the batch was being checked, followed by a late worker result.
  None loses an open silently: each is given once or is held by the app.
- Is there a gap between a hand-off and the hold? dispatch is followed in the same pass by note_for_restart, and launch by the LAUNCH_FILES_HELD store. Both run on the UI thread before any paint, so a renderer panic cannot fall between the parts.
- Is it the smallest design? Yes. It follows QuitIntent's design, it deletes more state than it adds (three fields, retry_requests, collect_retry_paths and the Pending line), and the cheaper option the d7 review offered (leave opens in the intake) would not cover opens taken in ordinary passes.
- The other points the brief named:
  - Two libraries: the record belongs to the process, which has one library at a time. A retry only follows a first-frame loss, which opens the launch library, and a later loss with opens waiting does not restart. Finder sends opens to only one running copy, and the hand-off to the next copy goes through that process's own stdin, not a shared file.
  - A stale record: it never outlives its process and is emptied on read.
  - A file opened twice on purpose: deduplicated within what Finder holds, as before. Once the app holds the file, a new open is taken afresh.
- The Pending flag that d7 added in note_for_restart was a second, partial mechanism for the same cause. Removing it, instead of keeping both, is right.
- Finding 2 (d7, PR text): fixed. The body now says the macOS lines were read, not compiled.

Reply lines
- PRRT_kwDOU1ac_M7JQZKd: true (no code here changed).
- PRRT_kwDOU1ac_M7JQZKh: true. The second sentence matches finder.rs:31-45 and main.rs:1208.
- REVIEW: true.

Nits
- finder.rs:79-97: take_for_retry empties the record as it reads, but no caller needs that. on_exit ends the process, and main's two branches each return. If code after the read in start_again_after_loss ever panicked, main's came_up branch would read an empty record: held_for_restart would be false, and the restart would drop the opens. A non-destructive read would remove that coupling.
- PR body, Known limits, "with opens waiting it does not restart and says so": the stop message (window_gpu.rs:415) says only that the window stopped drawing, not that the opened files were not imported. That is the same as main. Either reword it ("and stops with a message") or name the files in the message.
- finder.rs table test, row HeldAtLaunch: "held" is read from launch's return value. The LAUNCH_FILES_HELD store in main's creator, which is what really holds the restart, is macOS-only and is not covered by a test.
- Tests in tests.rs (a_window_closed_on_a_lost_device_saves_the_text_being_typed, a_window_lost_while_it_quits_does_not_start_again) and the finder click_quit helper use fixed `for _ in 0..4 { h.step() }` counts. They are synchronous headless passes, not timed waits, so they are not flaky, but step_until on the expected state would say what they wait for. The 20 ms sleep in window_gpu a_loss_is_timed_when_it_is_heard (d7 nit) is still there.

Out-of-scope follow-ups
- note_for_restart runs only at the start of logic (apps/lightcraft/src/main.rs:464). A batch queued into waiting_import later in the same pass is first noted one pass late, so a renderer panic while that frame is painted restarts without it. main has the same timing (note_for_restart at the start of logic on main, and no hold at all on Linux or Windows), so this PR does not make it worse. This is the author's follow-up, and I agree with it.
- The updater's Close racing a loss in a later closing pass (crates/ui-egui/src/dialogs/updates_ui.rs:362), as listed at d7.

macOS lines (read as a compiler would; not compiled)
- main.rs:322-329: self.2.as_ref() with Finder::receive(&self).
- main.rs:384: record().take_for_retry gives (Vec<String>, bool). It feeds Loss.quit and &finder_paths. start is still used, and start.quit is still read through note_window elsewhere.
- main.rs:970-977: finder_record is cloned before `mut finder` moves into the creator closure. It is not named inside the closure, so it is not captured. quit_intent() is taken before the move.
- main.rs:1208 and 1301: retry_paths is moved on two paths that each return, and the &mut borrow at 984 has ended.
- finder.rs:
  - install and quit_intent are cfg(macos) and use the private Shared from the same module.
  - FinderRecord is pub(super) with a private field of a private type (allowed).
  - Every macOS item is used, so there is no dead code.
  - The craft::platform::open API used (FileIntake::take, Intake, apple_events::install) is unchanged from main and is compiled here under cfg(test).
Confidence: high. The macOS-only surface is these few lines, and finder.rs itself is compiled and tested on Linux.

Checks run (RUST_TEST_THREADS=2, at e7eaf7c87)
- cargo test -p lightcraft --bin lightcraft: 216 passed, 0 failed.
- Half-right mutations, each reverted afterwards:
  - take_for_retry without `files`: every_finder_open_is_given_to_a_way_out_once_or_held_by_the_app FAILED (BehindANotice).
  - Discard leaving `checking`: quit_anyway_discards_finder_opens_held_or_still_classifying FAILED.
  - The author's M0 and H1-H4 were not re-run by me.
- cargo fmt --all --check: clean.
- git diff --check over the PR: clean. No CRLF, no scratch files. No other vendors' product names in the d8 commits or prose.
- cargo clippy -p lightcraft --bins --tests -- -D warnings: clean.
Not run: any macOS build or test (no Apple SDK here), lightcraft-ui-egui tests and clippy (ui-egui is unchanged since d7, where they were run), the wasm check (no shared crate changed in d8), cargo xtask ci, and a real device loss.
