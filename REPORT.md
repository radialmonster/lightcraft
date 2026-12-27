Reviewed: 5b4a4ae5b7926370b9b2efc76f98a5a7f9b7a975
Verdict: CLEAN

Review of pull request #7015 at claude/7015-d9 (merge 2050cb033 of upstream main 189649f6b into the d8 head e7eaf7c87, which was reviewed CLEAN, then the nits commit 5b4a4ae5b). Merge base with upstream main: 189649f6b. Upstream main has moved on since (076d19650); not a finding.

My neighbour list (made before reading the author's report)
- Finder record: Finder::update Discard/Restore (now on Taken in the shared record), poll_probe/finish_probe with a batch let go mid-check, has_files -> HostImport Pending/Idle, dispatch, launch (retry paths seeded into the record), FinderRecord::for_retry and its three macOS readers (main.rs:384 on_exit, main.rs:1205 after the event loop, main.rs:1298 failed start).
- Quit record: QuitIntent finder flag now set by for_retry's receive (was a local bool), asked(); note_quit_while_closing's window.finder.receive (main.rs:327).
- ui-egui quit state: may_close / may_close_after_tasks / may_close_with (Try Saving Again), quit_refused and its early return, quitting() (frame.rs:665), close_to_quit, GivenUp::take/take_from_host/restore/needs_library, quit_tasks_confirmed, notices.rs:73 re-ask about opens.
- Host: after_loss inputs held_for_restart/held_for_retry from for_retry paths and launch_files_held (LAUNCH_FILES_HELD), which main's GivenUp::take now empties while a quit is under way.
- Main's other merged changes in the same crates: gpu ctx.rs/lib.rs (finish-kernel test, looks::needs_cpu) next to this PR's device_was_lost; frame.rs immich ticks; library_problem can_switch_library.
- Other platforms: finder.rs is cfg(any(macos, test)); quit_refused/may_close shared with wasm.
The author's list covers all of these; nothing missing with a real scenario.

Merge, against both sides
- finder.rs: main (#6964, issue #6948) added Finder.aside and Discard = set aside / Restore = bring back. Here aside lives in the record's Taken. Discard moves checking+paths -> aside.0 and files -> aside.1; main took probe.paths (the batch in check) into aside.0 and the late result then found probe.paths None and returned. Here checking is emptied, finish_probe finds it empty and returns: same behaviour. A new probe cannot start before the let-go one reports (self.probe stays Some), so the restored batch can't be mixed with the let-go result. has_files on main did not count a let-go batch or aside; here neither: Pending/Idle unchanged. for_retry now also reads aside: an open set aside and not handed on is given to the way out, which is this PR's rule. With a quit still under way the decision is quiet and the paths unused; in the one pass between Cancel (host_import = Restore) and Finder::update applying it, a loss now holds the restart back instead of dropping the opens. Correct.
- notices.rs/frame.rs: main split may_close into may_close_with(check_tasks) with new callers (Quit Anyway at the task warning, Try Saving Again) and added quit_refused. quit_closing is now written in may_close_with (every answer) and cleared at the top of quit_refused (before its early return; quitting() stays true through a prompt or Trash wait via quit_prompt/quit_waiting_for_trash). Where the new callers answer yes they also set ui.quit, so quitting() is unchanged for every input I could find. Both sides hold.
- tests/quit_unsaved.rs: both sides' tests kept whole; compared line by line with each parent.
- Merged without conflict: GivenUp::take empties waiting_import/pending_import only while quitting() is true (prompt up or ui.quit), and Cancel/quit_refused restore in the same pass; launch_files_held is then irrelevant (quiet quit). gpu ctx.rs/lib.rs changes are independent hunks. whats-new entry present once.

Nits commit
- for_retry reads without emptying and takes the intake through receive(), so a Finder quit counts in QuitIntent (finder flag) instead of a local bool: same answer. Every caller ends the process after it (on_exit -> process::exit; both main branches return), so nothing relied on emptying. The three macOS call sites are renames.

Regression pass (inputs whose result differs from main)
- Finder open set aside by Quit Anyway, window lost before Cancel is applied: main had no way-out reading; now given to the retry / holds the restart back. Intended (#6901).
- Finder open set aside, quit goes on, window lost: quiet quit, same files given up as on main. Intended.
- Batch being checked at Discard: let go and rechecked on Restore, as main. Same.
- Quit Anyway at task warning, then Cancel at the unsaved prompt: files restored as on main; quitting() false after Cancel (quit_prompt None, quit_closing false from may_close_after_tasks). Same as main plus the new record.
- Text save refused during a close: quit_refused restores as main, and quit_closing cleared (the PR's former frame.rs line). Intended.
- Try Saving Again succeeding: ui.quit and quit_closing set; main set ui.quit only. No observable difference outside quitting().
No unintended difference found.

Findings
None that make this NOT CLEAN.

Nits
1. PR text, Known limits, last bullet: "the message says only 'LightCraft stopped unexpectedly: its window stopped drawing (the GPU device was lost)'" is not exact. stopped_text (launch.rs:161-173) adds ". GPU failure (<reason>). LightCraft renders on the CPU from its next start. You can turn GPU rendering back on in Settings ..." and stopped_message (i18n.rs:467) adds the log file line. Suggested: "the message begins 'LightCraft stopped unexpectedly: its window stopped drawing (the GPU device was lost)', names the GPU failure and says the next start renders on the CPU; it does not say that the opened files were not imported."
2. finder.rs:136-150 Finder::launch takes the record's paths into a local Vec for launch_imports and puts the result back after; FinderRecord's doc ("nothing of it is kept anywhere else") is not true for that call. Only a panic inside launch_imports (unlike poll_probe, not under catch_unwind) would expose it: the app creator unwinds, main's failed-start branch reads the record and the retry gets no Finder opens. Needs a panic, which the never-crash rule forbids; the path on disk is untouched. Cheap fix if wanted: keep the batch in `checking` until accept, as poll_probe does.
3. No test pins that the new may_close_with callers record the close (quit_closing); it is not observable today because they set ui.quit too. Not needed.

Root cause
- Merge: the conflict came from two changes to who holds a Finder open while a quit is decided. Main added a third holder (Finder.aside); this PR had moved every holder into the shared record so each way out reads it. Putting aside inside Taken removes the cause rather than patching a reader: there is still one record, and both meanings (set aside / restore / recheck; every way out sees what the app was not handed) hold. Probe by another path: a batch mid-check at Discard, Restore before the let-go result returns, a new open while the unsaved prompt shows, and a loss between Cancel and the next Finder pass all keep the open in exactly one list of the record. Verified by mutation: dropping the checking->aside line makes 3 tests fail (every_finder_open_is_given_to_a_way_out_once_or_held_by_the_app, finder_opens_given_up_by_a_quit_come_back_when_it_is_cancelled, quit_anyway_discards_finder_opens_held_or_still_classifying); dropping aside from for_retry makes every_finder_open... fail. Both reverted.
- notices.rs: recording the close answer in may_close_with, the function every answer goes through, rather than in one caller, is the cause-level place; main's new callers are covered without a list kept by hand.
- Nit commit: the destructive read was a leftover of moving opens out; nothing needed it. Making the read pure and taking the intake through the same receive() removes the second intake loop (one rule for Finder quits). Not a symptom fix.

macOS lines (not compiled; read as a compiler would)
cargo check -p lightcraft --target aarch64-apple-darwin was tried: it stops in ring's build script (no Apple SDK), so the bin was not checked. Read by hand, high confidence:
- main.rs:384 window.finder.record().for_retry(Vec::new()): window is &HostWindow, record(&self) -> FinderRecord, for_retry(&self, Vec<String>) -> (Vec<String>, bool); tuple destructured as before.
- main.rs:1205 and 1298 finder_record.for_retry(retry_paths): retry_paths is the outer `mut Vec<String>` (main.rs:831); the &mut borrow at main.rs:984 lives inside the catch_unwind closure, which is consumed before; the two moves are in branches that both return. Unchanged apart from the name.
- main.rs:327 window.finder.receive(): Finder::receive(&self) still exists and is pub(super).
- finder.rs on macOS non-test: install and quit_intent are the only cfg(macos) items, unchanged; open_paths, Intake, TryRecvError, has_files, record, receive, for_retry all used in a non-test macOS build; no import left unused by the nit (Intake still used in receive and open_paths). The rest of finder.rs compiles and is tested here under cfg(test).

Thread replies (checked on this head): PRRT_kwDOU1ac_M7JLqec (note_quit_while_closing, main.rs:320-334, reads the menu bar queue), PRRT_kwDOU1ac_M7JLqee and PRRT_kwDOU1ac_M7JQZKd (watch_handoff main.rs:350 -> WindowWatch::handoff window_gpu.rs:569; test at window_gpu.rs:1055), PRRT_kwDOU1ac_M7JQZKh (QuitIntent::menu_chosen from menu_queue.rs:27): true as written. REVIEW line: true. PR text: true except nit 1.

Follow-ups (not about code this PR adds): none new.

Checks run (RUST_TEST_THREADS=2, this head)
- cargo test -p lightcraft --bins: 218 passed.
- cargo test -p lightcraft-gpu --lib: 78 passed, 8 ignored.
- cargo test -p lightcraft-ui-egui --lib with filters quit (36 passed), notices (12), native_menu (3), finder (1).
- Mutation runs of finder tests described under Root cause.
- cargo fmt --all --check: clean. No CRLF, no whitespace errors in the diff.
- cargo clippy -p lightcraft -p lightcraft-ui-egui -p lightcraft-gpu --lib --bins --tests --keep-going -- -D warnings -A clippy::drop_non_drop: clean (drop_non_drop is the known failure on main in ui-egui test files).
- cargo check --target wasm32-unknown-unknown -p lightcraft-ui-egui -p lightcraft-web: clean.
Not run: macOS build or tests (ring build script), full ui-egui suite (memory), cargo xtask ci, a real device loss.
