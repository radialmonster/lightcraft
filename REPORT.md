# #2683: the library refused as open by the launch's own process

Branch: claude/2683-lock
Head: b13760b8a1c5cf7bb8862bae98061e27d735183c
Base: upstream/main ed3b2c0ff95b4599bfe36e74b00b2ce11476bda2

## What of the report is already settled on main
- The double open: nothing on main changed it. PRs #2701 (launch list waits for a re-check), #2725 (macOS quit removes the owner note), #2742 (Open Library says which library is opening) and #3825 (opened-library writes guarded) do not touch how the lock is taken or how a refusal is worded.
- The silent window: v0.13.0 and main both turn a refused launch open into the blocking "Your library couldn't be opened" window (apps/lightcraft/src/session.rs open_library_session -> app.library_problem; crates/ui-egui/src/tests/library_problem.rs unopenable_library_asks_instead_of_running_a_demo). The window is cleared only once a library is open (panels/library_problem.rs logic). No code path was found that refuses the launch library and hides the window, so this part is not explained and stays open.
- The unclear message: not fixed before this branch. lock.rs named whatever process id the owner note held as "already open in LightCraft (process N on this computer)", even when N is this process.

## What was found
Launch paths read in v0.13.0 and main: the app opens the library once, in eframe's app creator (open_session -> open_library_session -> Session::open_library -> LibraryLock::acquire). A file argument only chooses which library that one open uses (launch_library_choice). The launch list (Launch::Ask) lists libraries without probing locks. Renderer retries and the GPU-loss restart spawn a new process; in v0.13.0 the renderer retry runs only when the app creator never ran, so no library was locked. check_library's take-and-release probe runs only for Open Library from the menus, not at launch. The Trash restore retry locks another library, not the open one. No second lock in one process at launch was found, so no cause is fixed here.

Same-process refusals are real where they happen: on both Windows (LockFileEx) and Unix (flock) a second handle in the same process is refused, and the note then names this process. The other way to get this process's id in the note: a note left by an earlier session that crashed or was ended, whose process id Windows has given to this launch, while something else holds the lock.

## What changed
- crates/catalog/src/lock.rs: the process keeps a list of the library locks it holds (token from the owner note, folder, program, thread, where it was taken). When a lock is refused and the note names this process (same id, this computer):
  - the note's token is one of this process's locks: new LockError::InThisProcess. The message says this LightCraft already has the library open and tried to open it a second time, never "another LightCraft". The log gets an error with the locks held, where each was taken (backtrace) and where the second open came from.
  - no lock of this process wrote it: the note is from an earlier session with a reused id. Treated as unknown owner (the existing "another LightCraft program" text, without a process id), logged with the note's contents.
  - Every refusal logs the note and the locks this process holds; every lock taken logs its folder, thread and token.
  - A library held by another process is refused as before.
- Tests: tests_lock second_opener_is_refused_until_the_first_lets_go now expects InThisProcess and a message without "another"; new a_leftover_note_with_this_process_id_does_not_name_this_process (a child process holds the lock, the note names this process with a token it never issued). The engine test release_library_lock_removes_the_owner_note expects InThisProcess for its in-process hold. Two ui-egui tests that stand in for "another program" with an in-process lock now rewrite the note to another process id (tests/fixtures.rs lock_as_another_process).
- docs/whats-new.md: one entry.

## Tests that fail without the change
With lock.rs reverted (the new variant stubbed in so the tests compile): second_opener_is_refused_until_the_first_lets_go and a_leftover_note_with_this_process_id_does_not_name_this_process both fail. The other 13 lock tests pass.

## Checks
All at RUST_TEST_THREADS=2, all passed:
- cargo fmt --all -- --check
- cargo clippy -p lightcraft-catalog -p lightcraft-engine -p lightcraft --all-targets -- -D warnings
- cargo clippy -p lightcraft-ui-egui --lib -- -D warnings
- cargo test -p lightcraft-catalog --lib: 600 passed
- cargo test -p lightcraft-engine --lib -- library:: opened_folder trash::: 256 passed
- cargo test -p lightcraft-ui-egui --lib -- library_problem launch_library switch_library: 79 passed
- cargo xtask layers, cargo xtask parity: OK

Not run: cargo xtask ci, the full engine and ui-egui suites (only filtered), wasm check, the Windows CI leg, the app itself.

## Follow-ups
- The silent window from the report is not explained by the code. If it happens again, the new log lines show which locks the process held and where each was taken.
- A note that names another live process that reused a dead session's id still names that process. Telling them apart needs the process's start time, which the note's `since` could be compared against. Not done here.
- crates/engine/src/library.rs:1809: Trash work holds a lease on the open library's lock past a switch. Not checked whether that library can be reopened in the same session while the lease is held; if it can, the new error now names it as this process.

## Draft PR
Title: Library lock: a refusal by LightCraft itself no longer names this process as another LightCraft

Body:
Part of #2683.

When a library's lock was refused, the message named whatever process the owner note held. If that was this same process, it said the library was "already open in LightCraft (process N)" with this window's own number.

Now, when the note names this process:
- If one of this process's own locks wrote it, the library is being opened a second time in this process. The error says so (`LockError::InThisProcess`) and the log records where each lock was taken and where the second open came from.
- If none did, the note was left by an earlier session that had the same process id. The holder is reported as unknown.

A library that another process really has open is still refused. Each lock taken and each refusal is logged with what is needed to find the cause next time.

Launch was checked in v0.13.0 and main: the library is opened once, and the launch list, renderer retries, restarts and Open Library's check don't take a second lock at launch. So the double open in the report is not explained. Nor is the window that showed no message, which the library problem window should have covered. Both stay open in #2683.

Tests: a second lock in this process gets the new error and its message doesn't mention another LightCraft. A leftover note with this process's id, while a child process holds the lock, doesn't name this process. Both fail without the change.

Checks run: cargo fmt --check; clippy -D warnings --all-targets on catalog, engine and lightcraft, and on the ui-egui lib; catalog lib tests; engine lib tests filtered to library, opened_folder and trash; ui-egui lib tests filtered to library_problem, launch_library and switch_library; cargo xtask layers and parity. Not run: full `cargo xtask ci`, full engine and ui-egui suites, wasm, Windows CI.
