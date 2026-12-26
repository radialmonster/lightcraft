Review of claude/2683-lock at b13760b8a1c5cf7bb8862bae98061e27d735183c (one commit on upstream/main ed3b2c0ff), for storytold/lightcraft#2683.

Verdict: NOT CLEAN

The change is correct as far as it goes: it does what it says for a lock this process holds, nothing panics, it builds and its tests pass. But it does not fix a cause, the second branch claims a cause it can't know, and the size of the change is large for a message that no known path in the product reaches.

Findings, most severe first

1. The "reused process id" branch and its log assert a cause that is rarely the real one. crates/catalog/src/lock.rs:170 and :186-191, also :30-33, whats-new and the PR text.
   Scenario: a holder overwrites the owner note right after it takes the lock (lock.rs:249, write_note), so a leftover note can only outlive into another holder's lock if that holder failed to write its own note, or during the short gap between try_lock and write_note. Other ways the note can name this pid without being this process's: Linux PID namespaces (Flatpak, Snap and container instances count from low ids, so two instances often share a pid on one host), or another computer on a shared library when both host names are empty. host_name() (lock.rs:104) reads COMPUTERNAME, HOSTNAME or /etc/hostname: a macOS GUI app usually has none of these, so the host is empty, and names_me treats an empty host as this computer. In each case the log says "it is left over from an earlier session that had the same process id", which is false, and that sends whoever reads the log the wrong way.
   The result (InUse(None), owner unknown) is fine. Fix: log only what is known ("the note names this process id but none of this process's locks wrote it; who holds the lock is unknown"). Say the same in the module doc, whats-new and the PR. The PR calls this "the other way to get this process's id in the note"; it should say the case needs the holder's note write to have failed.

2. The amount of code and runtime cost is out of proportion to what a user gains. lock.rs:132-165 and :237-248.
   The draft PR says no second lock in one process was found at launch. The one other in-process path (Trash lease kept past a library switch, engine/src/library.rs:1809) is blocked in the UI by can_switch_library (ui-egui/src/dialogs/settings/libraries.rs:11). So InThisProcess has no known trigger. Its cost:
   - a process-wide registry under a mutex;
   - Backtrace::force_capture() on every lock taken, including each check_library take-and-release probe (engine/src/library.rs:1020);
   - on the InThisProcess path, every held lock's backtrace is turned into text while the HELD mutex is held (lock.rs:157-165). The first symbol lookup reads the binary's symbol and debug data, which can take hundreds of ms on a large binary, and a LibraryLock dropped on another thread (Drop at :340) blocks for that long.
   In shipped builds the backtraces show little. profile.dist sets debug=false, so Windows frames without a PDB are mostly bare addresses, and LTO plus inlining merge the frames that matter.
   Fix: keep the part that helps, a set of the tokens this process holds, so the InThisProcess check and message stay. Drop the stored backtraces, or capture them only when RUST_BACKTRACE / a debug switch asks. Capture only the second open's backtrace, at refusal time, outside the mutex. That keeps the diagnosis for #2683 and drops the per-lock cost.

3. The InThisProcess message is the same for every program. lock.rs:126.
   Scenario: lightcraft-cli or `mcp --library` hits it (CLI library_error, apps/lightcraft-cli/src/main.rs:152, wraps it). The text says "already open in this LightCraft … Quit LightCraft and start it again" while the process is lightcraft-cli. A process that opens the same library twice at launch (the #2683 report) would also do it again after a restart, so "start it again" is not sure to help. Fix: name the program the lock was taken for (Held.program is at hand) and say that the library is already open in this window or program, without promising that a restart fixes it.

Nits
- tests_lock.rs:178 spawn_holder repeats the spawn-and-wait loop of lock_held_by_another_process_is_released_when_it_dies (tests_lock.rs:127-140) instead of that test using it.
- Every lock taken logs at info with its token (lock.rs:241). The token is what vouches for a folder (#3240). It isn't secret, but it is now in log files people attach to issues. The folder path was already logged. Nothing else private was added: thread names, program and pid only.
- The PR body says "each refusal is logged with what is needed to find the cause next time". That holds only for the in-process path, and only with symbols (see 2).

Checked and fine
- Callers: EngineError::LibraryInUse wraps the error with to_string() (engine/src/library.rs:677, :1020), so the new variant flows through the app, CLI and MCP like InUse. No code matches on InUse outside the tests. The ui-egui tests look for "already open in another LightCraft" only in the other-process cases. The fixture rewrites the pid so those cases stay other-process.
- Races: the registry is pushed after try_lock and removed after unlock, so a refusal in between still finds the holder. Tokens are random per lock, so `mine` can't match another process's note. HELD uses lock().unwrap_or_else(PoisonError::into_inner). Every held lock is removed on Drop; the registry doesn't grow. A lock opened unprotected is never listed (token empty, held=false).
- Windows (LockFileEx per handle) and Unix flock both refuse a second handle in the same process, so InThisProcess is reached on all three. On Linux NFS, flock is emulated with POSIX locks, which a process does not conflict with itself on, so a second in-process open is not refused there at all. That is pre-existing and out of scope.
- wasm: lock.rs compiles for wasm32 (std::backtrace and Mutex are available), but the wasm check did not run (see below).
- No CRLF, no scratch files, no other vendors' names, no unrelated changes. whats-new is edited directly, as on main.

Out-of-scope follow-ups
- Leftover owner note when the holder's note write fails: lock.rs acquire (on main, the write_note call after try_lock). Scenario: the holder can lock but not write the note (for example a folder it can't write to), and the note of a crashed earlier session stays, naming a dead process as the holder. Remove the old note before writing, or on failure.
- host_name() is empty on macOS GUI launches: crates/catalog/src/lock.rs host_name on main. Scenario: the refusal can't say "on this computer" or name the other Mac on a shared library. It could use the OS host name call.
- NFS flock emulation: a second in-process open on NFS on Linux is not refused (see above).

Tests fail without the change: yes. With lock.rs reverted to main (InThisProcess stubbed so it compiles), second_opener_is_refused_until_the_first_lets_go and a_leftover_note_with_this_process_id_does_not_name_this_process fail; the other 13 lock tests pass. The new tests use serial() and their own temp dirs, and pass at RUST_TEST_THREADS=2. They assert relations.

Checks run (RUST_TEST_THREADS=2), all passed:
- cargo fmt --all -- --check
- cargo clippy -p lightcraft-catalog -p lightcraft-engine --all-targets -- -D warnings
- cargo test -p lightcraft-catalog --lib: 600 passed
- cargo test -p lightcraft-engine --lib -- library opened_folder trash: 416 passed
- cargo test -p lightcraft-ui-egui --lib -- library_problem launch_library: 61 passed
- the revert test above
Not run: clippy for lightcraft-ui-egui and the lightcraft apps, the full engine and ui-egui suites, the CLI integration tests, the wasm check (the wasm32 target isn't installed here), cargo xtask ci, Windows and macOS runs, and the app itself.
