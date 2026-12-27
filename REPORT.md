Reviewed: 59a55e0d86d0e0487418a685cb2a6f9ced35486e
Verdict: NOT CLEAN

PR #7012 as a whole at claude/7012-d7, against merge base ed55d2f8d (upstream main).

Neighbour list (mine, made before reading the author's report)
- LibraryLock::acquire: open/create of catalog.lock, the Ok, WouldBlock and Error arms, the note write, note_left, vouch.
- LibraryLock::drop: note removal, unlock, failed unlock, a panic inside it.
- Engine: lock_in on library open (runs on the window's thread from library_open::run_pending), switch and close_library (window's thread), check_library probe (window's thread, settings/libraries.rs:85), Arc lease kept by Trash jobs and dropped on their worker, Trash lock_for_retry, release_library_lock before exit.
- CLI --library and headless MCP: pass the error text only.
- Identity kinds: known (Unix dev+ino; Windows full file ID), shared (empty files on FAT/exFAT on macOS, sector clones), unknown (Windows volumes or shares that give neither FileIdInfo nor a non-zero file index, safe_file.rs:964-969; fstat failure; non-Unix/Windows targets).
- Web/wasm (no OS lock), NFS per-process flock, older notes without token, copied folders, stale notes.
- UI tests that stood in for another program, now a child process (tests/fixtures.rs).
Compared with the author's: the author says unknown identity "happens only on targets without file identity, which also have no OS lock, or when fstat fails". That misses Windows volumes and shares with no file ID (open_file_id returns None for a zero index, and the code base already treats that case elsewhere: safe_file.rs:975-992, 1231-1238). Those do take LockFileEx locks. Finding 1 comes from that gap.

Findings

1. Medium. Libraries of unknown identity still all wait on one another, without end, including on the window's thread.
crates/catalog/src/lock.rs:242 (Step::begin: e.lock.file == lock.file is true for None == None), documented at :198 ("Locks of unknown identity count as one file here").
Scenario: Windows, library A on one share and library B on another, both without file IDs (file_id None). A Trash job's lease on A is dropped on its worker after the user switched away, and A's share stops answering in remove_own_note. The user then opens or closes B (run_pending / close_library on the window's thread): Step::begin waits on STEP_ENDED until A's share answers, so the window freezes. On main nothing waits. Probe (scratch test, not pushed): two folders, UNKNOWN_IDENTITY set on both threads, A held at TestStep::RemoveNote; B's acquire on the other thread did not finish in 5 s and finished once A was let go (test failed as predicted).
This is the reported P2 (PRRT_kwDOU1ac_M7JQZHx: "keep transitions coordinated per lock identity or canonical path") still present for one identity kind, and it makes the thread reply, the module doc (lock.rs:46-50, "a library on a share that doesn't answer holds up no other library") and the draft PR body untrue on such shares. The new slow-step test only runs with known identities, so a fix that keeps a global order for unknown ones passes it (a test that proves less than it says).
Fix at the cause: an unknown identity must not collapse to one shared key. Order steps of unknown identity by their folder (the OpenedFolder, or the canonical lock path), as the thread offered. For those locks the refusal is already decided by the note's token, so the only thing lost is a momentary "can't be identified" message when two different paths to one unidentifiable folder race a release; that is a message, a freeze is not. Add the probe above (B in another folder, unknown identity, A stuck at each of the four steps) to the slow-step test's loop.

Regression pass (inputs whose result differs from main)
- WouldBlock, this process holds a lock of the same known identity, note missing/unreadable/tokenless/ours/stale-as-recorded: InThisProcess (main: InUse(note), naming this process as another LightCraft). Intended (#2683).
- WouldBlock, same identity but the note was written after our lock (shared identity, other file): InUse(note), as main. Intended.
- WouldBlock, unknown identity, note token equals one of our unknown-identity locks: InThisProcess (main: InUse). Intended; a copied note in a copied folder on such systems is also taken for ours (documented, message only).
- WouldBlock, note names this pid on this host but no lock of ours matches: InUse(None), "can't be identified" (main: InUse naming this process). Intended.
- WouldBlock, no note and no own lock: message "a program that can't be identified" (main: "another LightCraft program"). Intended, in What's New.
- Acquire while another step on the same known identity runs in this process: waits for it, then refused or granted (main: answered at once by try_lock). Intended; the wait is on the same file's disk.
- Acquire or drop while a step on any other unknown-identity lock runs: waits (main: no wait). Not intended: finding 1.
- Drop with a failed unlock: handle closed inside drop (main: closed right after by field drop). Same effect.
- Ok arm, vouch, note bytes, note_left, refused_entry, unlocked fallback: same results as main.
No path grants a lock main would refuse or loses a note main would keep.

Root cause
Cause of the reported symptom (my own reading before the author's): d6 used the one HELD mutex both to guard the list and to order the steps of one library, and held it across disk work, so any slow step stalled every library. The new commit separates the two: a memory-only mutex plus a per-entry state, with waits keyed by file identity. For known and shared identities that removes the cause, not a symptom: I found no other path (lock call, refusal note read, note write, note removal, unlock, a refused attempt) that holds the mutex across I/O, and the condvar loop re-checks under the mutex after every notify, with notify after each state change, so no wakeup is lost. Waits: a step waits only before it lists itself and never while listed, so no cycle between steps; no step takes another LibraryLock while listed, so no thread waits for its own step; a refusal and a release of the same identity are ordered (the release waits for the refusal's Taking entry to go, or the attempt waits for the release); a failure, early return or panic removes the entry and notifies. For unknown identity the same cause remains: the order key is one value for every library, so unrelated libraries still share one order (finding 1). The author's reason (two paths to one file can't be told apart) only protects a message, so it does not justify keeping the cause there.

Nits
- lock.rs:46-50 and the draft PR body: the "holds up no other library" sentence needs the unknown-identity case once finding 1 is fixed, or to be true.
- d6-review nits 1-3 are still open (author lists them).
- Same-library known-identity wait on the window's thread (check_library or open while a Trash worker releases the same library): bounded by that library's disk, which the open itself has just touched; acceptable, note only.

Follow-ups (outside this pull request)
- NFS per-process flock lets a second open in one process succeed: lock.rs acquire Ok arm, same as main.

Checks run (RUST_TEST_THREADS=2)
- cargo test -p lightcraft-catalog --lib: 611 passed, 3 ignored (probe skipped); lock filter: 30 passed.
- Probe test for finding 1: fails as described (B waits); removed afterwards.
- cargo clippy -p lightcraft-catalog --all-targets -- -D warnings: clean.
- cargo fmt --all --check: clean. No CRLF, no other vendors' names in the diff or commit messages.
Not run: the author's mutations (M0-M4) not repeated; engine, CLI and ui-egui tests and clippy; the child-process UI fixture; wasm check; cargo xtask ci; Windows, macOS, real SMB/NFS/FAT/exFAT volumes.
