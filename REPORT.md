Reviewed: 9f29387d105f46d6c12cb8e8cd5f086ac3c62c95
Verdict: CLEAN

PR #7012 (issue #2683) as a whole, six commits on merge base ed55d2f8 (upstream main). Focus: the new commit 9f29387d1 (identity match decides only when the owner note agrees or tells nothing), and the answers to the d5r regression review, threads/7012.md and mrev/7012.md.

Neighbour list (made before reading the author's report)
- acquire's WouldBlock arm: the only caller of own_lock and refusal. It runs under HELD.
- acquire's Ok arm: Held is built there, and now beside/note_left is set there too, under HELD. It also covers write_note failing part-way, where create_staging has already replaced the old note.
- Drop: removes the note and the HELD entry by token, under HELD. A failed unlock leaves an OS lock that HELD no longer lists.
- The unlocked path (try_lock Error, refused entry): no note and no HELD entry.
- Engine: lock_in (library.rs:677), the check_library probe (:1020), reusing the lock on reopen (:1068), close_library and TrashLease keeping the lock (trash_job.rs:54/69), release_library_lock. The CLI, MCP and UI pass the error on as text.
- Note sources: our own note, a stale note from a crash, a note from an older version (no token), a copied folder, a folder synced by a cloud service, a note that can't be read (a folder at its name), a note another process is writing or removing at that moment.
- Identity sources: Unix dev/ino, Windows volume + file ID, macOS msdos/exfat synthesized numbers, sector clones, NFS flock emulation, no identity (web and other targets).
- Tests: the ui-egui fixture that holds the lock in a child process (an --exact path through the tests_fixtures alias), the catalog spawn_holder, thread-local test hooks at RUST_TEST_THREADS=2.
The author's list covers all of these except sync and the window while a note is being written, discussed below.

Regression pass (whole diff vs main, inputs whose result differs)
1. Allow/refuse: no input changes outcome. Ok, WouldBlock, Error, refused entry and unlocked open or refuse as on main. Drop releases the same lock. Note removal is unchanged (remove_own_note now runs under HELD).
2. This process holds the library (any path, same identity), and the note is its own, missing, tokenless or the stale note it recorded: InThisProcess. Main named this pid, the crashed program or "another LightCraft". Intended (#2683).
3. The same while close_library or a TrashLease keeps the lock: InThisProcess, a warning, a backtrace only at debug. Intended. This answers the d5r nit.
4. Holder with no note, and no match: "a program that can't be identified". Main said "another LightCraft program". Intended (whats-new).
5. The note names this pid and host, and no held lock agrees: InUse(None). Main named this process. Intended.
6. Unknown identity, and the note carries one of this process's tokens (a copy too): InThisProcess. Intended and documented.
7. One file reached under two identities: InUse(None). Main was right here. Documented, rare.
8. Shared identity (FAT/exFAT on macOS, clones), and another process holds B with a note: named as on main again (d5r finding 1 is fixed). With no note at B: InThisProcess. Main said "another LightCraft program" (nit 1).
9. HELD now also covers note_left's read when the note write fails. This is on the Ok path only, after a failure. The same class as the d5r concurrency note, not counted.

Findings
None.

The d5r finding 1 is settled at its root. A lock records at take time which notes its folder can hold (Beside). While the OS lock is held, only that lock's holder can write a note there, so a later note with another token belongs to another file. Checked:
- note_left reads after a failed write. A partial note left by create_staging becomes Stale(""), which matches what the refusal later reads.
- A folder check that fails gives Unknown.
- Old tokenless notes let the identity decide.
- Two of this process's locks sharing an identity pick the lock the note agrees with.
Replies checked against the code and true: warning instead of error, and backtrace only at debug (lock.rs refusal). The host condition is tested (a_lock_of_unknown_identity_is_told_by_its_note_s_token). CLI library_error is reached only on a session's first open. The doc sentence is gone. Both CodeRabbit threads are addressed at head: the note is read and removed under HELD, and the copied-note test branches on whether identity is known (tests_lock.rs:194-208).

Nits
1. lock.rs refusal (by_id with token None) and tests_lock.rs:613-622: on a volume that gives distinct files one number, a holder that wrote no note is called this process. Examples: a holder that isn't LightCraft, a LightCraft whose note write failed, or the moment between its try_lock and its write_note. This needs this process to hold some library on that volume. Main said "another LightCraft program". It affects the message only, never allow/refuse, and the test codifies it on purpose. A fix that removes it: treat a zero-length lock file on msdos/exfat (statfs f_fstypename) as unknown identity, so only the note's token decides there.
2. lock.rs module doc ("which no holder of that same file could do"): a folder synced by a cloud service can bring another computer's note into a library this process holds. The answer then names that computer, as on main, so this costs nothing over main, but the sentence is stronger than the facts. Say "no LightCraft holding that same file could do".
3. whats-new: "it holds also when the library's owner note is missing". This is true only where the system can tell a file's identity (not on the web or other targets). Minor.

Out-of-scope follow-ups
- NFS flock emulated as per-process POSIX locks (Linux): a second open in the same process can succeed on a file HELD already lists. On main too (earlier review's follow-up; lock.rs acquire Ok arm, crates/catalog/src/lock.rs on main ~line 150).

Checks run (RUST_TEST_THREADS=2, worktree at 9f29387d1)
- cargo fmt --all --check: ok.
- cargo clippy -p lightcraft-catalog --all-targets -D warnings: clean.
- cargo test -p lightcraft-catalog --lib lock: 28 passed, 0 failed, 1 ignored.
- cargo test -p lightcraft-engine --lib library: 257 passed, 0 failed, 1 ignored.
- Mutation: a missing note no longer decides (is_none_or to is_some_and). 3 tests fail (the shared-identity end-to-end test, a_lock_without_its_note..., and the matrix test).
- Mutation: note_left without the folder check. a_lock_that_could_not_write_its_note_records_the_note_already_there fails.
Not run
- ui-egui tests (the author ran the launch/switch/problem filters; I only read the fixture and its --exact path), and ui-egui and engine clippy.
- The wasm check (no shared non-test code beyond catalog lock.rs changed in d6; the author ran it).
- cargo xtask ci.
- Windows, macOS, and real FAT, exFAT, NFS and SMB volumes.

Root cause
Answer: the fixes remove the cause. Verdict unchanged (CLEAN).

The cause, found before reading the author's report or the earlier review: on main, a refused open (crates/catalog/src/lock.rs on ed55d2f8, the WouldBlock arm of LibraryLock::acquire) decides who holds the lock from the owner note alone. It knows nothing about the locks this process holds. This process holds a library's lock after leaving it in two ways, both on purpose: close_library keeps it, and a trash lease keeps an Arc of it (crates/engine/src/trash_job.rs:54/69). Opening that library again then hits WouldBlock, and the note, written by this process, is reported as another program. Probe on main (a throwaway test, not committed): the second acquire in one process gives "already open in LightCraft 0.24.0 (process <own pid> on this computer)", and after removing the note it gives "another LightCraft program". The cause is therefore missing information at the place that decides. A message tweak (such as "if the note's pid is mine") would have been a symptom fix: it fails when the note is missing, stale or copied.

What the pull request does at that place: it keeps a process-wide list of held locks (HELD), keyed by the locked file's identity (device and inode, or volume and file ID). The list is changed under one mutex together with taking the lock and writing its note, and with removing the note and unlocking. The refusal consults this list first. The note is used only to tell apart files that share one number (Beside, may_have) and, where identity is unknown, to recognise this process's lock by its token. These are not special cases at one caller. They are the only extra information there is on systems whose numbers are not unique. Every caller goes through LibraryLock::acquire: lock_in (engine library.rs:677), the check_library probe (library.rs:1020) and the CLI, so no path keeps the old answer.

Other paths and orders that reach the same fault, all probed on the head with a throwaway test:
- Second acquire in the same thread, note present: InThisProcess.
- Note deleted while held: InThisProcess (main: "another LightCraft program").
- catalog.lock hard-linked into a second folder that has no note: InThisProcess (same file, truthful).
- Lock held by another thread, refused on the main thread, then released: InThisProcess while held, and the acquire succeeds after the release (no entry left behind).
- The lock lives on after the session (trash lease, close_library): covered by the engine test release_library_lock_removes_the_owner_note, which now expects InThisProcess.
- Two threads racing take and refuse: the HELD mutex covers take, note write, push, and the refusal's lookup and note read. A refusal cannot see a lock half taken.
- Another process: tests use a real child process (fixtures lock_as_another_process), and the refusal names it. The earlier in-process stand-ins would now be told as this process, which is correct.

Not removed, and why that is acceptable:
- If an unlock fails while a spawning child still has a copy of the descriptor, the entry leaves HELD but the OS still holds the lock. The refusal then says "can't be identified". Main says "another LightCraft program" here, so nothing gets worse. The leftover copy is the #680 case and is outside this issue.
- A sync service that drops another computer's note into a library this process holds: the refusal names that computer, as on main (the earlier review's nit 2). The other computer really does have the library open there.
- NFS on Linux emulates flock with per-process POSIX locks. A second acquire in the same process then succeeds instead of being refused, so the library opens twice in one process, and the first unlock drops the lock for both. This is a different fault from #2683: nothing is refused and nothing is misnamed. Main does the same, and the pull request's change to the Ok arm (pushing to HELD) does not change what it does. Follow-up, already listed: in acquire's Ok arm (crates/catalog/src/lock.rs, Ok(()) of try_lock), a HELD entry with the same identity means the OS let a per-process lock through. Refuse with InThisProcess and release. HELD now carries the data needed for that. Not verified here: there is no NFS mount.

Checks for this section: cargo test -p lightcraft-catalog --lib lock on 9f29387d1 (28 passed, 1 ignored helper). Throwaway probe tests on main ed55d2f8 and on the head, as described above. Not run: Windows, macOS, real FAT/exFAT/NFS/SMB volumes, and the ui-egui suites.
