Report for storytold/lightcraft#2683, round 2 (after the review on claude/report-2683-review)

Branch: claude/2683-r2, head 0f46f3c8f, one commit on upstream/main c652b3c11.
Replaces claude/2683-lock (b13760b8a). 119 lines added, 26 removed, against 163/11 before; lock.rs +57 instead of +94.

Root cause: none found. As in round 1, no path that opens a library twice in one process at launch was found, so the double open in the report and the window without a message stay open. This change only stops the refusal from naming this process as another LightCraft.

What changed (crates/catalog/src/lock.rs)
- The process keeps a list of the locks it holds: token and program only (HELD, under a mutex, poison-tolerant). A lock is listed after try_lock and before its note is written, and removed after unlock.
- A refused open whose note names this process (its id, this computer or no host) and whose token one of those locks wrote: new LockError::InThisProcess(program). The message is "This library is already open in this <program>, which tried to open it a second time." It names the program the lock was taken for and makes no promise about a restart.
- The same, but no lock of this process wrote the note: InUse(None) (the existing unknown-owner text), logged only as what is known: "its owner note names this process id but none of this process's locks wrote it; who holds the lock is unknown". No cause is claimed.
- Dropped from round 1: stored backtraces, the per-lock info log (and with it the token in the log), the held-lock listing and note contents in refusal logs, the log on ordinary refusals by another process. One backtrace is taken, at an InThisProcess refusal only, after the list's mutex is released.
- Tests (tests_lock.rs): second_opener_is_refused_until_the_first_lets_go now expects InThisProcess naming the holder's program, with no "another" or "Close it there". New a_note_with_this_process_id_that_it_did_not_write_names_no_one (a child holds the lock, the note has this pid and a token it never issued). spawn_holder is shared with lock_held_by_another_process_is_released_when_it_dies instead of a copy of its loop. Carried over from round 1: the engine test release_library_lock_removes_the_owner_note expects InThisProcess, and two ui-egui tests that stand in for another program rewrite the note's pid (tests/fixtures.rs lock_as_another_process).
- docs/whats-new.md: entry rewritten: no restart advice, no claim about earlier sessions, no log promises.

Review follow-up taken: none. The leftover-note one is already covered: create_staging (store.rs:321) removes whatever is at the note's name before writing, so a holder's failed note write leaves the old note only when that removal itself fails (or the folder no longer leads to the locked one, where the note isn't ours), and removing it again would fail the same way. No code added.

Tests that fail without the change: with lock.rs reverted to upstream/main (variant stubbed so it compiles), second_opener_is_refused_until_the_first_lets_go and a_note_with_this_process_id_that_it_did_not_write_names_no_one fail; the other 13 lock tests pass.

Checks run (RUST_TEST_THREADS=2), passed:
- cargo fmt --all -- --check
- cargo clippy -p lightcraft-catalog -p lightcraft-engine --all-targets -- -D warnings
- cargo clippy -p lightcraft-ui-egui --lib -- -D warnings
- cargo test -p lightcraft-catalog --lib: 600 passed
- cargo test -p lightcraft-engine --lib -- library opened_folder trash: 416 passed
- cargo test -p lightcraft-ui-egui --lib -- library_problem launch_library switch_library: 79 passed
- the revert test above
Failed, not from this change: cargo clippy -p lightcraft-ui-egui --all-targets -- -D warnings gives 20 "drop of a value that does not implement Drop" errors (drop(draw) on closures) in test files this change doesn't touch (point_color_controls_tests.rs:271, history_sdk_action_tests.rs:375, date_picker/interaction_tests.rs:524, icon_button_tests.rs:191 and :212, others); none in the changed files. Not checked on main itself.
Not run: cargo xtask ci (full or --quick), the full engine and ui-egui suites, the CLI integration tests (cli.rs:1274 uses a separate holder process, so it should be unaffected), the wasm check, Windows and macOS, the app.

Follow-ups (not done)
- host_name() is empty on macOS GUI launches (lock.rs host_name): a note with an empty host counts as this computer, so another Mac on a shared library with the same pid can match; the token check still keeps it from being called InThisProcess.
- NFS on Linux emulates flock with POSIX locks, so a second in-process open is not refused there at all (pre-existing).
- The ui-egui --all-targets clippy failures above.

Draft PR
Title: Library lock: a library this process already holds is not blamed on another LightCraft

Body:
Part of #2683.

When a library's lock was refused, the message named whatever process the owner note held. If that was this same process, it said the library was "already open in LightCraft (process N)" with this window's own process number.

The process now keeps a list of the library locks it holds. When a refused open's owner note names this process:
- If one of this process's locks wrote the note, the library is being opened a second time in this process. The error says so (`LockError::InThisProcess`) and names the program that holds it. The log records where the second open came from.
- If none of them wrote it, the note names this process id for some other reason (for example a note the current holder failed to replace). Who holds the lock is reported as unknown.

A library that another process has open is refused as before.

No cause of the double open in the report was found: at launch the library is opened once, and the launch list, renderer retries, restarts and the Open Library check don't take a second lock. The window that showed no message isn't explained either. Both stay open in #2683.

Tests: a second lock in this process gets the new error, naming the holder's program and not another LightCraft. A note with this process's id that it didn't write, while a child process holds the lock, names no one. Both fail without the change.

Checks run: cargo fmt --check; clippy -D warnings --all-targets on catalog and engine, and on the ui-egui lib; catalog lib tests; engine lib tests filtered to library, opened_folder and trash; ui-egui lib tests filtered to library_problem, launch_library and switch_library. Not run: cargo xtask ci, the full engine and ui-egui suites, CLI integration tests, wasm, Windows and macOS.
