# PR #7012, round d7

Branch: claude/7012-d7
Head: 59a55e0d86d0e0487418a685cb2a6f9ced35486e (one commit on claude/7012-d6 at 9f29387d1, no merge of main; upstream merge base ed55d2f8d)

## Thread lines
PRRT_kwDOU1ac_M7JQZHx: True. Fixed in 59a55e0d8. The process-wide list's mutex now covers the list in memory only. The lock call, the note write, the note read of a refusal, and the note removal and unlock all run outside it. Steps on one library are ordered by that library's entry state (being taken, held, being released). Gated tests hold A's lock call, note write, note removal and unlock while B opens and closes.

REVIEW: claude/report-7012-d6-review (CLEAN). Its "Root cause" section is kept: the refusal is decided from this process's held locks by file identity, and the note decides only where identities are shared or unknown. This commit changes how the steps are ordered, not that decision. Its nits 1 to 3 are not addressed here (one commit, one note).

## Root cause
Symptom (the note): a worker opening or closing a library on a share that doesn't answer stops every other library's open and close in the process, including a close on the window's thread.
- Why do unrelated libraries wait? On d6, acquire holds HELD's mutex across file.try_lock(), write_note and note_left (lock.rs:329-354 at 9f29387d1). The refusal's read_note also runs under it (:346), and Drop runs remove_own_note and unlock under it (:459-468). One stuck disk call therefore holds the only mutex every open and close needs.
- Why was disk work under that mutex? The mutex did two jobs. It guarded the list, and it also kept the order of steps for one library: a refusal must not see this process's lock half taken (locked, note not yet written) or half released (note gone, still locked). The second job needs ordering only between steps on the same file. One global mutex gave it to every pair of files.
- Evidence: the mutation that restores the old design (one mutex held across a whole step) makes the new test fail. B's open never finishes while A is held at a step (failure after the 60 s guard). That is the reported symptom, reproduced.
Other symptoms of the same cause: a slow lock call (a share that hangs in flock) blocks others the same way, as does a slow refusal (read_note on a dead share by a second opener) and a slow close. All of these are steps under the same mutex, and all are fixed by the same change. The lock call is gated in the tests (TestStep::Lock). The refusal's note read now runs outside the mutex too, but has no gate of its own.
Earlier rounds: d5 moved the note write, read and removal under HELD to close the race where a refusal reads a note not yet written, which made the note worse. d6 left the ordering alone. What those rounds had in common was using the one mutex as the per-library order. This commit removes that: the order is a state on the library's own entry.

## Design
- HELD: Mutex<Vec<Entry>>, Entry { lock: Held, state: Taking | Held | Releasing }, plus one Condvar (STEP_ENDED). The mutex is never held across disk work.
- Step::begin(lock): waits on the Condvar while another entry with the same file identity is Taking or Releasing, then lists this one as Taking (new) or Releasing (already held). Step::hold(beside) makes it Held. Dropping a Step any other way (refusal, failed lock call, early return, panic, end of a release) removes the entry and notifies. So a panic or early return between states leaves no entry, and no waiter is left hanging.
- acquire: open file, file_id, then Step::begin, try_lock, then either write the note and note_left, then hold. A refusal reads the note and takes a snapshot of the Held entries while its own entry is still Taking, then leaves. A failed lock call drops the step.
- Drop: Step::begin (Releasing), remove_own_note, unlock, then the step ends and the entry goes.
What a second opener of the same library in this process is told:
- A is being taken: it waits for that step, on A's disk only. It is then refused as this process's (InThisProcess). If A's take failed, it proceeds as a fresh open.
- A is held: InThisProcess at once, with no wait. This is unchanged.
- A is being released: it waits for the release, then gets the lock.
Waiting is the only correct answer while a step is under way. With a shared identity (FAT and exFAT on macOS, sector clones), a step under way on the same number may be another file, so "this process" can't be answered then without the step's outcome. The wait is only ever on a file with the same identity: on Unix that means the same device, so the same disk.
Two paths that turn out to be one file: when the identity is known they share the key, so the steps are ordered (tested through a symlinked path to the folder). When the identity is unknown, every lock of unknown identity counts as one file. They wait on each other, because two paths to one file can't be told apart then. This happens only on targets without file identity, which also have no OS lock, or when fstat fails on an open file.
Simpler designs considered: (1) a per-path or per-identity mutex map. That is a second mechanism plus cleanup of the map, and a stuck holder blocks its own library's waiters the same way, so it gives no gain. (2) Answering "this process" at once for an entry under way, which is wrong under a shared identity. (3) Timeouts, which the brief rules out.
Fewer mechanisms: still one list and one mutex. The Condvar replaces holding the mutex. The step guard replaces the manual retain in Drop.

## NFS case (review's list)
Not fixed. It doesn't fall out for free. In the Ok arm, a Held entry with the same identity means either NFS let a per-process lock through (same file) or a shared identity on FAT/exFAT or a clone (another file, rightly Ok). Identity alone can't tell those apart, and refusing would lock users out of a second library on the same FAT volume. Follow-up as before: lock.rs acquire Ok arm. It would need the note in the folder: refuse only when that folder holds the same-identity lock's own note.

## Neighbour list
- acquire's Ok, WouldBlock and Error arms: changed (step listed, note work outside the mutex).
- Drop: changed (Releasing step, entry removed by the step guard; unlock failure still closes the handle).
- refusal, own_lock, may_have, Beside, note_left: not affected. The refusal is given a snapshot of Held entries only, so a Taking or Releasing entry, including the refused attempt's own, is never matched. The mutation that counts them fails 5 tests.
- vouch and OpenedFolder: not affected (memory, after the step).
- Engine lock_in (library.rs:677), check_library probe, reuse on reopen, close_library and TrashLease keeping the lock, release_library_lock: not affected in result. A close (Drop) now waits only for steps on its own library. Engine library and trash tests pass.
- CLI, MCP and UI pass the error text: not affected. The CLI library tests pass.
- Web and other targets: no OS lock, identity None. The code compiles for wasm (see checks). Their locks share the unknown key.
- Older versions' notes, copied folders, stale notes: unchanged decision logic.
- A panic or early return between states: covered by the Step guard and tested. A panic in LibraryLock::drop still drops the File (releasing the OS lock) and the guard removes the entry (tested).
- Thread hooks: tests use thread-local hooks only (STEP_HOOK), so there is no global race at RUST_TEST_THREADS=2.

## What changed
crates/catalog/src/lock.rs: Entry, State, Step (begin, hold, refused, Drop), STEP_ENDED. acquire and Drop use them. Module and HELD docs rewritten. Test-only STEP_HOOK, TestStep and listed().
crates/catalog/src/tests_lock.rs: two tests.

## Tests
- a_slow_step_on_one_library_holds_up_no_other_and_its_own_second_opener_is_told_after_it: for each of the lock call, the note write, the note removal and the unlock, A's thread is held at that step by a gate. B opens and closes and must finish. A's second opener, through a symlinked path, must reach the wait (a hook signal, not a sleep), and after the gate opens it is refused as this process's (taking) or given the lock (releasing). No entry for A is left at the end. The only timer is a 60 s guard that turns a hang into a failure.
- a_failed_step_leaves_no_entry_behind: a failed lock call, a note that can't be written (held, then gone), a refusal, a failed note removal, a failed unlock, and a panic in each of the four steps. Each leaves no entry, and the library reopens.
Without the fix and half-right versions (each run, then restored):
- M0, the old design (one mutex held across the whole step): the slow-step test fails (B never finishes).
- M1, waiting only for Taking, not Releasing: the slow-step test and both churn tests fail.
- M2, states listed but no wait: the slow-step test and both churn tests fail.
- M3, the step guard keeps the entry on early return: the suite hangs (a refusal's entry stays Taking, so later openers wait) and was killed by the 600 s timeout. That counts as a failure.
- M4, the refusal counts entries under way (its own too): 5 tests fail.

## Checks run (RUST_TEST_THREADS=2)
- cargo fmt --all --check: ok.
- cargo clippy -p lightcraft-catalog --all-targets -- -D warnings: clean.
- cargo test -p lightcraft-catalog --lib: 611 passed, 3 ignored.
- cargo test -p lightcraft-engine --lib -- library trash: 415 passed, 1 ignored.
- cargo test -p lightcraft-cli --test it -- library: 2 passed.
- cargo xtask wasm: ok (after installing the missing wasm32 target; ui-egui's existing warnings only).
Not run: clippy for engine, CLI and ui-egui (no change there); ui-egui tests; cargo xtask ci; Windows and macOS; real NFS, SMB, FAT and exFAT volumes.

## Follow-ups
- NFS per-process flock (above): lock.rs acquire Ok arm.
- d6 review nits 1 to 3 (msdos/exfat zero-length lock file as unknown identity; module doc sentence "no holder of that same file could do"; whats-new "holds also when the note is missing" only where identity is known).

## Draft PR title
Library lock: a library this process already holds is told as this process's, not another LightCraft

## Draft PR body
Fixes #2683

When a library can't be opened because this same program already holds its lock, the message used to name "another LightCraft" with this program's own process number. Or, when the owner note was missing, it named another LightCraft program. This happens after closing or switching away from a library while a task on it is still finishing: close_library and a trash lease keep the lock on purpose.

What changes
- This process keeps a list of the locks it holds, keyed by the lock file's identity (device and inode on Unix, volume and full file ID on Windows). A refused open is checked against that list first. A match gives "This library is already open in this LightCraft (or was, and a task on it hasn't finished), so it can't be opened a second time."
- Some systems give distinct files one number (empty files on FAT and exFAT volumes on macOS, or a sector copy of a drive). So a match counts only when the owner note in that folder agrees with the lock or tells nothing. A note written after the lock was taken names who has the library open, as before.
- Where the system can't tell a file's identity, the owner note's token tells this process's lock.
- When no one can tell who holds the lock, the message says the program can't be identified, instead of calling it another LightCraft.
- Taking a lock and writing its note, and removing the note and releasing the lock, are each one step, listed in the list while under way. The list's mutex covers memory only. A step waits only for another step on a file with the same identity, so a library on a share that doesn't answer holds up no other library's open or close. A refusal never sees one of this process's locks half taken or half released. A second opener of a library being taken waits for that step and is then refused as this process's. One of a library being released waits and then gets the lock. A failure, early return or panic in a step leaves no entry behind.
- When this process refuses its own library, it logs a warning, with a backtrace only at debug level.
- The UI tests that need "another process" now hold the lock in a real child process.

Tests
- Unit tests for every identity and owner note pair, for shared and unknown identities, and for stale and copied notes.
- Two threads taking and releasing one library over and over: every refusal names this process.
- Gated tests: A's lock call, note write, note removal and unlock are each held while another library opens and closes, and A's own second opener is told correctly after each step. A failure or panic in each step leaves no entry.
- End-to-end: a library held by another process is named by its note, also under a shared identity.

Not covered: on Linux, NFS emulates flock with per-process locks, so a second open of the same library in one process can succeed there. This is unchanged from before and is left for a follow-up.
