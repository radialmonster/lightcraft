7012-d9: PR #7012, library lock (#2683). Nothing waits: the list of held locks only chooses the refusal's words.

Branch: claude/7012-d9
Head: 5f33148ba07ddaab2a98d002c39a1790e43eb099
Base: claude/7012-d8 6625e1e2746764a7852c704d18f7ad6c0e3a41d7, plus a merge of upstream main 51efa7e9b (own commit 9625b3476; docs/whats-new.md conflicted, both sides kept, ours first). Merge base with main is now 51efa7e9b.
Two commits on d8: the merge, then the one fix commit.

Root cause
Symptom (PRRT_kwDOU1ac_M7JQZHx, d7-review finding 1, d8-review finding 1): a library whose release or take is stuck on a dead disk holds up another library's open or close, also on the window's thread.
- Why does B wait? Step::begin (d8 lock.rs:268-274) waits on STEP_ENDED while another entry with an equal Order key is not Held.
- Why does an unrelated library have an equal key? d7 keyed by Option<FileId> (None == None for every unknown identity); d8 keyed unknown identities by a path resolved again (one path, two folders at two times). The d8 review's probe shows it.
- Why is there a key at all? So that a refusal never sees one of this process's locks half taken or half released.
- Why does that matter? Only for the words. The grant is the OS try_lock in every version (d8 lock.rs:479-503: Ok is the only arm that gives a lock; WouldBlock always returns Err). The wait changed no grant against main except that a second opener racing a release waited and then got the lock where main refuses it.
- The decision in the code that makes the symptom possible: ordering steps across threads at all, to make a message exact. Any key that tells two libraries apart where the system gives no identity can equal another library's key, so any wait can be on an unrelated disk. That is what rounds d6, d7 and d8 had in common: d6 one mutex over disk work, d7 one key for every unknown identity, d8 one path for two folders. Each round moved the wait; none asked whether to wait.
Other symptoms of the same cause: (1) a second opener of the SAME library on the window's thread waits for that library's stuck Trash-worker release (d7-review nit 3, still open at d8); (2) a known identity shared by two volumes (a sector clone on Windows, same serial) made one wait on the other (d8-review nit). Both go with the waits.
Fix at the cause: remove the waits. HELD is now Mutex<Vec<Held>>: a lock is pushed right after try_lock gives it (with Beside::Unknown until its note is written), its beside is settled after the note write, and it is removed after the unlock (by a drop guard, so a panic in the release can't leave it). A refusal reads the note, then the list once. No condvar, no State, no Step, no Order, no canonicalize.
Brief point 1 (unknown identity waits for nobody): yes, no step waits for anything. What a second opener in the same process can read: before the other's lock is listed (between its try_lock and the push), or for an unknown identity before its note is written or after it is removed, "This library is already open in a program that can't be identified". A stale note's owner if one was left from a crash and the race hits before the note is written (as main). No lock is granted or refused differently from main: the OS lock is the only grant.
Brief point 2 (known identities): the wait did nothing but choose words there too (and made a racing opener of a library being released wait, then get it). Compared:
- Present design (d8): lock.rs 323 non-test code lines (main 144), HELD of Entry{lock, order, state}, Order with canonicalize, State, Step with begin/hold/refused/Drop, Condvar.
- No-wait design (this commit): lock.rs 273 non-test code lines (-50 against d8; +129 against main, almost all of it the identity/note matching #2683 needs: Held, Beside, Own, own_lock, refusal, in_use_message, file_id).
Messages that can now come out wrong, known identity: a second opener in this process whose try_lock is refused (a) in the moment between the other thread's try_lock and its push into the list, or (b) just before the other's unlock but which reads the list after the other has unlisted it. Both get "can't be identified"; a retry is told correctly or granted. During take, while Beside::Unknown, a refusal of ANOTHER file sharing this identity (sector clone, held by another program) is told InThisProcess: two drives with the same numbers opened at the same microsecond. Likelihood for a person: needs two opens of one library within one disk call of each other; the churn tests (two threads doing nothing else, 3000 attempts) see it in 166-198 refusals for known identity and 1293-1449 for unknown. In use, a second open of one library follows a close or switch by at least a frame and usually seconds, and the common case (a Trash task still holding the lease) is the steady state, told correctly. None of these misleads someone into losing work: every wrong message is a refusal, the library stays protected by the OS lock, and the message tells nobody that it is safe to go ahead. So the one with less machinery was taken.
Brief point 3 (#2683): steady state holds: known identity by identity, also with the note missing (a_lock_without_its_note_is_still_this_process_s); unknown identity by the note's token (a_lock_of_unknown_identity_is_told_by_its_note_s_token); engine close_library test still expects InThisProcess; CLI test still names the other process. In the gated test, every step: known identity is told InThisProcess from the moment the lock is taken until it is released.
PRRT_kwDOU1ac_M7JQZHx: settled; nothing waits for another lock's step, and HELD's mutex covers memory only.

Neighbour list
- LibraryLock::acquire: OpenedFolder::at, open_or_create_regular, file_id, try_lock arms (Ok / WouldBlock / Error), note write, note_left, vouch: changed (listing and order only; arms decide as on main).
- LibraryLock::drop: remove_own_note, unlock, failed unlock: changed (no Step; Unlist guard after unlock).
- refusal, own_lock, Held, Beside, may_have: not affected (only that a lock being taken is now seen, with Beside::Unknown; covered by the gated test).
- Identity kinds known, shared (SHARED_IDENTITY tests), unknown: covered by tests in both identity modes.
- Callers on the window's thread: engine lock_in (library_open::run_pending), switch, close_library, check_library probe; Trash lease dropped on its worker; release_library_lock before exit: covered: none of them can wait on another library now; the canonicalize d8 added on the window's thread is gone.
- CLI --library and MCP: error text only, not affected (CLI test run).
- Web/wasm: no OS lock; file_id None; compiles (wasm check).
- NFS per-process flock: unchanged, as main (follow-up below). Not affected.
- Panic in a step: acquire constructs the LibraryLock right after try_lock, so its Drop unlocks and unlists; Drop's Unlist guard covers a panic in the release. Covered by a_failed_step_leaves_no_entry_behind.
- Test helpers: lock::listed now counts by identity (unknown: all unknown-identity entries; lock tests are serialised). changed.
- UI child-process fixture: not affected.

What changed (fix commit)
- crates/catalog/src/lock.rs: removed Entry, Order (and its canonicalize), State, Step, STEP_ENDED, TestStep::Wait. HELD is Mutex<Vec<Held>>; acquire lists a lock once try_lock gives it and settles its beside after the note; Drop removes it after the unlock through a small guard. Module and HELD docs say that nothing waits and what a racing second opener may read.
- crates/catalog/src/tests_lock.rs: churn tests now assert what stays true (one holder at a time; a refusal never names another program; counts of race refusals printed); the gated test is rewritten (below). Tests of the waits are gone.
- docs/whats-new.md: unchanged by the fix (it never described the waits); merge kept both sides.

Tests
- a_slow_step_on_one_library_holds_up_nothing_and_its_own_second_opener_is_answered_at_once: for known and unknown identity, A stopped at its lock call, note write, note removal and unlock; meanwhile B opens and closes; the review's probe (A's folder moved away and another folder made at A's path) opens (Unix); A's own second opener through a symlink is answered at once with what the design says (Lock: gets it, A is then refused as this process's; WriteNote: known InThisProcess, unknown can't be identified; RemoveNote: InThisProcess; Unlock: known InThisProcess, unknown can't be identified); no entry left.
- Half-right versions tried, each fails: d8's lock.rs with these tests (known: "the second opener of A didn't come"; with unknown first: "the other folder at A's path didn't come", the review's probe); listing only after the note is written (WriteNote, known, told can't be identified); unlisting before the unlock (Unlock, known); no drop guard in release (a_failed_step_leaves_no_entry_behind, panic at RemoveNote leaves an entry).
- Without the fix (d8 code) the new gated test fails, as above.

Regression pass (whole diff against main, inputs whose result differs)
- WouldBlock, this process holds a lock of the same known identity, note missing, unreadable, tokenless, ours, or stale as recorded: InThisProcess (main: InUse naming this process). Intended (#2683).
- Same identity, note written after our lock (shared identity): InUse(note), as main.
- Unknown identity, note token equals one of our locks: InThisProcess (main: InUse). Intended; copied note caveat documented.
- Note names this pid on this host, no lock of ours matches: InUse(None) (main: names this process). Intended.
- No note, no own lock: "a program that can't be identified" (main: "another LightCraft program"). Intended, in What's New.
- A refusal racing this process's own take or release: as listed above (InThisProcess or can't be identified); main gave InUse naming this process or "another LightCraft program". Intended.
- Grants, waits: none differ from main (d8 made racing openers wait; gone).
- acquire with a panic during the note write: the lock is now unlocked explicitly by Drop and unlisted; main closed the handle. Same effect.
- Drop with a failed unlock: handle closed inside drop (main: by field drop right after). Same effect.
Boundary cases of the new rule: a lock being taken (Beside::Unknown) matches any note in a refusal of the same identity; for a shared identity held by another program in that same instant it says InThisProcess (message only, documented above).

Outside reader's pass: no work or probe added on the window's thread (d8's canonicalize removed); no success message after partial work; the list is removed by the lock's own token (unique per lock), so no cleanup touches a reused entry; no fixed waits in tests (soon() is a 60 s hang guard).

Line count, non-test code of crates/catalog/src/lock.rs (no comments or blank lines): main 144, d8 323, d9 273.

Threads
PRRT_kwDOU1ac_M7JQZHx: Fixed in 5f33148ba07ddaab2a98d002c39a1790e43eb099 by removing the waits altogether: HELD's mutex covers memory only and no open or close waits for another lock's step, known identity or not, so a share that doesn't answer holds up no other library. Test: a_slow_step_on_one_library_holds_up_nothing_and_its_own_second_opener_is_answered_at_once holds A at its lock call, note write, note removal and unlock while B opens and closes and another folder at A's old path opens.
REVIEW: d8-review finding 1 (one path, two folders) is gone with the path key; its probe is in the gated test and passes. d8-review nit (sector clone on Windows waits) and d7-review nit 3 (same-library wait on the window's thread) are gone too. d6-review nit 1 (zero-length lock file on FAT/exFAT taken as one identity) stays as documented: a note decides.

Checks run (RUST_TEST_THREADS=2, CARGO_TARGET_DIR=target/agent-a)
- cargo fmt --all --check: ok.
- cargo clippy -p lightcraft-catalog --all-targets -- -D warnings: clean.
- cargo test -p lightcraft-catalog --lib: 633 passed, 5 ignored.
- cargo test -p lightcraft-engine --lib -- lock library trash: 486 passed, 2 ignored.
- cargo test -p lightcraft-cli --test it -- a_library_open_in_another_process_is_refused: passed.
- cargo test -p lightcraft-ui-egui --lib -- library: 260 passed, 2 ignored.
- cargo check -p lightcraft-catalog --target wasm32-unknown-unknown: ok.
- Mutation runs listed under Tests.
Not run: clippy of engine, CLI and ui-egui (only catalog changed); catalog integration targets other than --lib; cargo xtask ci; Windows, macOS, real SMB/NFS/FAT/exFAT volumes.

Follow-ups
- NFS on Linux emulates flock per process, so a second open of one library in one process can succeed there (lock.rs acquire, Ok arm). Same as main; it doesn't fall out of this design.

Draft PR title
Library lock: a library this process already holds is told as this process's, not another LightCraft

Draft PR body
Fixes #2683

When a library can't be opened because this same program already holds its lock, the message used to name "another LightCraft" with this program's own process number, or, when the owner note was missing, "another LightCraft program". This happens after closing or switching away from a library while a task on it is still finishing: close_library and a Trash lease keep the lock on purpose.

What changes
- This process keeps a list of the locks it holds, with the lock file's identity (device and inode on Unix, volume and full file ID on Windows). A refused open is checked against that list. A match gives "This library is already open in this LightCraft (or was, and a task on it hasn't finished), so it can't be opened a second time."
- Some systems give distinct files one number (empty files on FAT and exFAT volumes on macOS, or a sector copy of a drive). So a match counts only when the owner note in that folder agrees with the lock or tells nothing. A note written after the lock was taken names who has the library open, as before.
- Where the system can't tell a file's identity (Windows volumes and shares that give no file ID, among others), the owner note's token tells this process's lock.
- When no one can tell who holds the lock, the message says the program can't be identified, instead of calling it another LightCraft.
- Whether a lock is given is still decided by the system's lock call alone; the list chooses only the words. A lock is listed from the moment the system gives it until it has been released, and a refusal reads the list once. Nothing waits: the list's mutex covers memory only, so a library on a share that doesn't answer holds up no other library's open or close.
- Because nothing waits, a second open of the same library in this process that races the first's take or release can be told that a program that can't be identified has it (where the file's identity is unknown, also while the note is being written or removed). It is still refused, exactly as before this change, and a retry a moment later is told correctly or given the library.
- When this process refuses its own library, it logs a warning, with a backtrace only at debug level.
- The UI tests that need "another process" now hold the lock in a real child process.

Tests
- Unit tests for every identity and owner note pair, for shared and unknown identities, and for stale and copied notes.
- Two threads taking and releasing one library over and over: never two holders, and no refusal names another program.
- Gated tests, with known and with unknown file identity: A's lock call, note write, note removal and unlock are each held while another library opens and closes, another folder put at A's path opens, and A's own second opener is answered at once. A failure or panic in each step leaves no entry.
- End-to-end: a library held by another process is named by its note, also under a shared identity.

Not covered: on Linux, NFS emulates flock with per-process locks, so a second open of the same library in one process can succeed there. This is unchanged from before and left for a follow-up.
