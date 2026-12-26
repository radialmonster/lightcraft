Reviewed: bcf1d14fd3120d1fa35f7415ed6fa15d0ab2d45e
Verdict: NOT CLEAN

Regression pass over PR #7012 (issue #2683), all five commits, merge base ed55d2f8 on upstream main. This pass covers every way to open, switch, close, reopen or fail to open a library: in one process and in two, and on file systems with and without locks or file identities. It does not repeat claude/report-7012-d5-review (CLEAN).

Neighbour list
- Entry points to LibraryLock::acquire: engine lock_in (library.rs:677) from open_library, reused when the same folder is reopened (library.rs:1068-1076); check_library probe (library.rs:1020; Settings > Libraries, launch rows), skipped for the current library; CLI and MCP --library through open_library; the error goes to EngineError::LibraryInUse as text everywhere and no caller matches on the variant.
- Holders of the lock past the library's life: Arc<LibraryLock> in Library.lock, TrashLease.library_lock (trash_job.rs:54/69, kept on purpose until moves finish), close_library (keeps the lock), release_library_lock, Session drop, restart after GPU loss (lock released before spawn).
- File systems: local with inode/file ID; Linux vfat/exfat (iunique numbers, stable while open); macOS msdos/exfat (synthesized numbers); NFS (flock emulated as POSIX on Linux); SMB (server file IDs); no-lock FS (unlocked path); refused entry (link at catalog.lock); web (no identity, no OS lock).
- Failure points: try_lock Error, note write failure, note unreadable/old note without token, failed unlock with a forked child's descriptor copy.

Regression list (inputs whose result differs from main)
1. Same process, same file, any path: refused on main and here. Main said "already open in LightCraft x (process <own pid> on this computer)". Now it says InThisProcess and logs an error with a backtrace. Intended.
2. Same as 1 with the note missing or unwritable: main said "another LightCraft program", now InThisProcess. Intended.
3. Another process holds it and wrote a note: same message as main. Unchanged, unless the identities collide (finding 1).
4. Another holder with no note (a crash before the write, a note it couldn't write, a program other than LightCraft): main said "another LightCraft program", now "a program that can't be identified". Intended (whats-new).
5. Note names this pid and host, but no held lock matches (stale note after pid reuse, a copied folder whose copy someone else locked): main described this process, now InUse(None). Intended.
6. Same file reached under two identities in one process (for example Windows C:\Lib and \\localhost\share\Lib, where the SMB file ID can differ): main named this process, which was correct. Now "a program that can't be identified. Close that program first." The module doc accepts this. Listed, not counted.
7. Reopening a library while a trash move started there still holds its lock (TrashLease): refused as on main. Now the message says the program "tried to open it a second time", and an error-level log with a backtrace treats a designed state as a bug (see nits).
8. Allow/refuse: no input changes outcome. The Ok, WouldBlock, Error, refused-entry and unlocked paths open or refuse exactly as main does. Drop on a failed unlock closes the handle, earlier but under the same step, with the same OS result.
9. Concurrency: HELD is now process-global around try_lock, the note write and read, and the note removal. On main, a hang in note I/O on a dead share hung only that thread. Now it also blocks any other open or drop of a library lock in the process (another thread's check_library probe, or a TrashLease drop). Only the window between the open succeeding and the note I/O is new, so it is not counted.

Findings
1. (medium, message only) crates/catalog/src/lock.rs:206-211 (own_lock) with :221-233 (refusal). This change trusts an identity match without asking the note. Identity is wrong where the system gives distinct files one number. catalog.lock is always empty, and macOS gives every empty file one shared inode: 999999999 on FAT and 1 on exFAT. On such a volume every library's catalog.lock has the same (dev, ino).
   Scenario: a FAT32 or exFAT portable drive on macOS holds libraries A and B. The app has A open, and `lightcraft-cli mcp --library B` (or a second app) has B. Opening B in the app, or probing it in Settings > Libraries, is refused. On main it said "already open in lightcraft-cli x (process 123 on this computer). Close it there first." Now own_lock matches A's entry, so the user reads "This library is already open in this LightCraft, which tried to open it a second time", and an error with a backtrace is logged. The user is no longer told which program to close.
   The module doc's claim at lock.rs:32 ("a held file keeps its number, so no other file has it meanwhile") is false there. The same applies to the volume-clone nit of the earlier review.
   Root-cause fix: let an identity match decide only when the note agrees or is silent. If a readable note at the refused folder names another pid, or a token that is not one of HELD's, answer InUse(note). Alternatively, treat a file whose identity can't be trusted (zero length on msdos/exfat) as unknown identity, so the note-token path applies.
   Test: a refusal unit test with a Held whose id equals the refused file's id, and a note naming another pid and token, must return InUse(Some(note)).

Nits
- lock.rs:226-231: an error-level log with a forced backtrace for every InThisProcess also fires in the designed cases (TrashLease holding the lock past a switch, close_library keeping it), where nothing is a bug. Warn without a backtrace there, or say "still in use by this program (finishing a task)".

Out-of-scope follow-ups
- None beyond the earlier review's NFS one.

Checks run
- cargo fmt --all --check: ok.
- cargo test -p lightcraft-catalog --lib lock, RUST_TEST_THREADS=2: 24 passed, 0 failed, 1 ignored.
- cargo test -p lightcraft-engine --lib library, RUST_TEST_THREADS=2: 257 passed, 0 failed, 1 ignored.
- macOS FAT/exFAT empty-file inode behaviour: from public reports (Apple developer forum thread 695071; gocryptfs quirks_darwin.go), not reproduced here.
Not run
- macOS, Windows, FAT/exFAT and network volumes; clippy; wasm; ui-egui suites (covered by the earlier review at this head); revert runs (no code change was reviewed for a fix here).
