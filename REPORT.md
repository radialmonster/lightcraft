Review of claude/2683-r2 at 0f46f3c8f (one commit on upstream/main c652b3c11), "Part of #2683". Earlier review: claude/report-2683-review. PR text: claude/report-2683-r2.

Verdict: NOT CLEAN (one finding; the three round-1 findings are settled)

Round-1 findings
1. Settled. A note naming this pid that no lock of this process wrote now logs only what is known (lock.rs:158-161) and returns InUse(None); module doc, whats-new and PR text no longer claim an earlier session.
2. Settled. HELD holds token and program only; no stored backtraces, no per-lock info log (the token is no longer logged); one backtrace, only on an InThisProcess refusal, taken after the HELD guard is dropped (the guard is a temporary in lock.rs:148, released at the end of that statement).
3. Settled. The message names the holder's program and promises no restart (lock.rs:124).
Nits from round 1: spawn_holder is now shared; the token log is gone; the PR body's log claim is now limited to the in-process path.

Finding (medium)
1. The in-process check depends on the owner note, so this process's own lock is still blamed on "another LightCraft program" whenever the note can't be read. lock.rs:142-162 (refusal reads only the note), :208 (listed before the note is written), :293 vs :299-300 (note removed before the unlock).
   Scenarios, all with this process holding the lock and the second open in this same process:
   a) Two threads: thread A has passed try_lock but not yet written its note (create_staging removes the old note first, then the JSON is written), or is in Drop between remove_own_note (:293) and unlock. Thread B's refusal reads no note or a partial one: InUse(None). The comment at :299 ("an open refused until then still finds this lock listed") is true of the list but useless, because the match goes through the note, which is already gone.
   b) The note write failed (write_note warns and keeps the lock; for example something at catalog.lock.owner that create_staging can't remove). Every later open in this process: InUse(None).
   c) A failed unlock while a spawned child still holds a descriptor copy (#680): entry and note are both gone, the lock lingers until the child execs. Same text; transient, and pre-existing.
   Shown text in each case: "This library is already open in another LightCraft program. Close it there first." Proven with a throwaway test (not committed): hold a lock in a dir where catalog.lock.owner is a non-empty folder, open again: InUse(None) with that text; same after removing the note by hand. The behaviour is the same on main, so the change makes nothing worse, but the commit title and whats-new promise that a library this process holds is not blamed on another LightCraft, and the case most like #2683 (two opens racing at launch) is the one that still is.
   Root-cause fix: decide "held by this process" from the lock itself, not the note. Keep the locked folder (LibraryLock.folder, an OpenedFolder) in Held, and on WouldBlock compare OpenedFolder::at(dir) with each held folder (same_folder; on a file system without folder ids fall back to the token match as now). Then the note is only needed to name another process. Fix the :299 comment either way. A test: hold a lock with an unwritable note (folder at the name) and assert the second open is InThisProcess.

Nits
- whats-new (docs/whats-new.md:7-8) and the PR body say a note that names this process but that it didn't write "no longer names anyone: who has the library open is then unknown". The user still sees "already open in another LightCraft program. Close it there first." (the InUse(None) text). Either say that, or give InUse(None) a text that doesn't claim another program.
- apps/lightcraft-cli/src/main.rs:152 appends "Use only one headless `mcp --library` connection per library ... close any headless owner" to every LibraryInUse, InThisProcess included. No known CLI path opens twice, so it is cosmetic.
- tests/fixtures.rs lock_as_another_process rewrites the note, so the lock's Drop no longer recognises it as its own and leaves the note in the test's temp folder. Harmless.

Checked and fine
- Forks: std spawns with fork+exec and runs no Rust code in the child before exec, so the copied HELD and its mutex are never used there; a child's own locks list under its own pid. The child-holds-a-descriptor tests still pass.
- Panics: no unwrap, indexing or new panic path; HELD is poison-tolerant; Backtrace::force_capture does not panic. Nothing returns between the push (:208) and building the LibraryLock, so no entry is left behind; an unprotected lock (held=false) is never listed and never removed.
- Failed unlock: logged as before; the entry is removed anyway, which is right (the note is already gone, see finding c).
- Two threads: tokens are unique per lock, push/retain are under the mutex, retain matches by token only, so two locks never remove each other's entry.
- Every match on LockError: no code outside lock.rs and tests matches it; the engine maps every LockError through to_string() into EngineError::LibraryInUse (engine/src/library.rs:677, :1020), so app, CLI, MCP and the launch window get the new text unchanged. The only matches are tests (tests_lock.rs, engine library.rs:2336), updated.
- Messages: InThisProcess says nothing false when it is returned (token match means this process wrote the current note while holding a lock).
- No CRLF, no scratch files, no unrelated changes, no other vendors' names. No version numbers touched.

Out-of-scope follow-ups
- host_name() empty on macOS GUI launches (crates/catalog/src/lock.rs host_name on main): a note with an empty host counts as this computer.
- NFS on Linux: flock emulated by POSIX locks, a second open in one process is not refused (pre-existing).

Tests fail without the change: yes. With lock.rs replaced by upstream/main's (InThisProcess stubbed so it compiles), second_opener_is_refused_until_the_first_lets_go and a_note_with_this_process_id_that_it_did_not_write_names_no_one fail; the other 13 lock tests pass. New tests use serial() and their own temp dirs, assert relations, and pass at RUST_TEST_THREADS=2.

Checks run (RUST_TEST_THREADS=2), passed:
- cargo fmt --all -- --check
- cargo clippy -p lightcraft-catalog -p lightcraft-engine --all-targets -- -D warnings
- cargo test -p lightcraft-catalog --lib: 600 passed
- cargo test -p lightcraft-engine --lib -- library opened_folder trash: 416 passed
- cargo test -p lightcraft-ui-egui --lib -- library_problem launch_library: 61 passed
- the revert test above, and the throwaway probe for the finding
Not run: clippy for lightcraft-ui-egui and the apps, the full engine and ui-egui suites, CLI integration tests, the wasm check, cargo xtask ci, Windows and macOS, the app.
