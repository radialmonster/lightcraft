# PR #7012, round d8

Branch: claude/7012-d8
Head: 6625e1e2746764a7852c704d18f7ad6c0e3a41d7 (one commit on claude/7012-d7 at 59a55e0d8, no merge of main; upstream merge base ed55d2f8d)

## Thread lines
PRRT_kwDOU1ac_M7JQZHx: True. Fixed in 59a55e0d8 for files whose identity is known, and in 6625e1e27 for the rest. The list's mutex covers memory only. Steps on one library wait only for steps on the same lock file, keyed by its identity, or by the lock file's resolved path when the system gives no identity (Windows volumes and shares without file IDs). Gated tests hold A's lock call, note write, note removal and unlock while B, in another folder, opens and closes, with known and with unknown identities.

REVIEW: claude/report-7012-d7-review (NOT CLEAN, finding 1). Finding 1 is fixed here at its cause. Its Root cause section (one mutex no longer orders every library; the refusal is still decided from held locks by identity, and by the note's token where identity is unknown) is kept.

## Root cause
Symptom (review finding 1): on Windows, library A on a share without file IDs is stuck in a step (a Trash lease dropped on its worker, the share stops answering in the note removal). The user then opens or closes library B, also without file IDs, on the window's thread. B waits until A's share answers, so the window freezes.
- Why does B wait? Step::begin waits while any other step under way has e.lock.file == lock.file (lock.rs:242 at 59a55e0d8). For unknown identity both sides are None, and None == None, so every unknown-identity step matches every other.
- Why is the key None for both? The order key was the file identity itself, Option<FileId>, and the doc at lock.rs:197-198 chose "locks of unknown identity count as one file", on the belief that unknown identity occurs only on targets without OS locks or when fstat fails. That belief is wrong: safe_file.rs open_file_id returns None for Windows volumes and shares that give no FileIdInfo and a zero file index, and those take LockFileEx locks.
- The one decision: the order key had no value of its own for "unknown". The design question, "which steps are on the same lock file?", was answered with the identity type, which has no answer for one of its cases. The fix gives the key its own type, Order { File(FileId), Path(PathBuf) }, and an unknown identity is keyed by the lock file's resolved path.
- Evidence: the review's probe is now the unknown-identity half of the slow-step test. On d7's lock.rs (new test, d7 code) it fails: "B's open and close didn't come" after the 60 s guard. With this commit it passes.
Other symptoms of the same cause, all fixed by the same change: a slow lock call (TestStep::Lock), a slow note write, a slow note removal and a slow unlock on one unknown-identity library each held up every other unknown-identity library's open, close, check_library probe and Trash release, on any thread. A slow refusal (read_note on a dead share) of an unknown-identity library did too, since its Taking entry is listed during the read. I can name no symptom of this cause that the change leaves: every wait goes through the one condition in Step::begin, which now compares Order.
Earlier rounds: d5 used one mutex for every library; d6 kept that; d7 separated the list from the order but took the order key from the identity, so unknown identity kept one global order. What d5 to d7 had in common: the "same library?" question for ordering was answered by a value that is shared by unrelated libraries in some cases (one mutex, then None). This commit makes that impossible by type: the key is never empty. A known identity keys by identity; an unknown one keys by path, so two unrelated libraries can only share a key if they share an identity (the documented FAT/exFAT and sector-copy cases, which are on one volume, so the wait is on the same disk).
Simpler designs considered: (1) skip ordering for unknown identity entirely. That loses the "refusal never sees half taken" guarantee for the common same-path second opener (the slow-step test's A-again case), so it is not simpler for users. (2) The opened folder (OpenedFolder) as key. It has no identity on Windows, and its path is the path as given, so it is no better than the lock path and needs canonicalisation the same way. (3) A key from the path as given, without resolving. It fails the test: a second opener through a symlink does not wait.

## Working out the key (brief point 2)
Order::of runs in acquire after the lock file is opened and before Step::begin, so outside HELD's mutex. With known identity it does no I/O. With unknown identity it resolves the lock file's path (std::fs::canonicalize). That touches only this library's own disk, which the open has just touched, and holds no shared state while it does. It cannot fail: if the path can't be resolved, it is taken as std::path::absolute gives it, else as given. The key is stored in the entry, so Drop reads it from memory and does no I/O to find it.

## Two paths to one unidentifiable folder (brief point 3)
If both paths resolve to one path (a symlink, a relative path, ".."), they share a key and are ordered as with a known identity (tested through a symlink). If they don't (two share names for one server folder, or resolution failed for one of them), they are not ordered against each other. Then, while P1 releases and P2 opens:
- P1 still locked (note being removed, or removed but not yet unlocked): P2's try_lock gives WouldBlock. P2 reads the note. If P1's note is still there, its token matches no Held entry (P1 is Releasing), so the note names this process on this computer without a held lock: "This library is already open in a program that can't be identified." If the note is gone: the same message. Main says "already open in LightCraft ... (process <own pid>)" or "another LightCraft program" here. Both are refusals.
- P1 unlocked: P2's try_lock succeeds and P2 gets the lock, as on main.
- P1 taking while P2 opens: P2 is refused (WouldBlock), naming the note there then (a stale one, or none: can't be identified), as on main.
No lock is granted that main would refuse: acquire grants a held lock only in the Ok arm of the OS's try_lock, the same call and arm as on main. The list never turns WouldBlock into a grant (that arm always returns Err), and Order only decides how long a step waits before the OS call, never its result. Ordering changes timing and which refusal message is given, nothing else.

## Neighbour list
- Step::begin's wait condition: changed (compares Order).
- acquire: changed (computes Order before Step::begin). Ok, WouldBlock and Error arms: not affected.
- LibraryLock::drop: changed (reads the entry's Order from memory).
- Step::hold, Step::refused, Step's Drop, own_lock, refusal, may_have, Beside, note_left: not affected; they match by token or identity, not by order key.
- Known identity (Unix dev+ino, Windows file ID): not affected; Order::File(id) equals exactly when the ids did.
- Shared identity (FAT/exFAT on macOS, sector clones): not affected; still one key per number, same volume.
- Unknown identity: Windows volumes and shares without file IDs, fstat failure, other targets: changed (keyed by resolved path).
- Web/wasm: no OS lock; canonicalize and absolute return errors there, so the key is the path as given; compiles (std only). wasm check not run.
- Engine lock_in, check_library probe, close_library, TrashLease, release_library_lock: not affected in result; they wait only on their own library now in all identity kinds. Engine tests ran (see checks).
- CLI, MCP, UI: pass the error text; not affected.
- Panic or early return between states: covered by the Step guard as before (a_failed_step_leaves_no_entry_behind passes).
- Test helper lock::listed: now counts by Order (it counted by identity, which for unknown identity counted every unknown entry).

## What changed
crates/catalog/src/lock.rs: Order (File or Path) and Order::of; Entry carries it; Step::begin takes it and waits only on the same Order; acquire computes it before the mutex; Drop reads it from the entry. Docs: module doc, HELD, Step::begin and file_id now say unknown identity is a normal case on Windows volumes and shares without file IDs; d6-review nit 2 ("no LightCraft holding that same file").
crates/catalog/src/tests_lock.rs: the slow-step test runs for known and unknown identity.
docs/whats-new.md: d6-review nit 3 (the missing-note case holds where the system can tell the lock file's identity).

## Tests
- a_slow_step_on_one_library_holds_up_no_other_and_its_own_second_opener_is_told_after_it now loops over identity known and unknown x A stuck at Lock, WriteNote, RemoveNote, Unlock. B is in another folder and must open and close; A's second opener goes through a symlink, must reach the wait, and is told after the step.
Without the fix and half-right versions (each run, then restored):
- d7's lock.rs with the new test: fails, "B's open and close didn't come" (the review's probe).
- Half-right 1, a global key kept for unknown identity (Order::Path(PathBuf::new())): fails the same way.
- Half-right 2, the path as given, not resolved: fails, "the second opener of A waiting for A's step didn't come" (a symlinked path is another key).

## Nits
- d7-review nit 1 (doc sentence "holds up no other library"): settled, now true and says so for unknown identity.
- d6-review nit 2 (module doc "no holder of that same file could do"): settled.
- d6-review nit 3 (whats-new "holds also when the owner note is missing"): settled.
- d6-review nit 1 (zero-length lock file on msdos/exfat treated as unknown identity): stays; it changes the decision on those volumes and needs a file-system type probe, more than a line.
- d7-review nit 3 (same-library wait on the window's thread while a Trash worker releases that library): stays as noted; bounded by that library's own disk.

## Checks run (RUST_TEST_THREADS=2)
- cargo fmt --all --check: ok.
- cargo clippy -p lightcraft-catalog --all-targets -- -D warnings: clean.
- cargo test -p lightcraft-catalog --lib: 611 passed, 3 ignored; lock filter after the last doc edit: 30 passed, 1 ignored.
- cargo test -p lightcraft-engine --lib -- lock library: 309 passed, 2 ignored.
- The three failing runs listed under Tests (d7 code, global key, unresolved path).
Not run: clippy for engine/CLI/ui-egui (no change there); the CLI and ui-egui tests; the wasm check; cargo xtask ci; Windows, macOS, real SMB/NFS/FAT/exFAT volumes, so the Windows share case is tested only through the unknown-identity test hook.

## Follow-ups
- NFS per-process flock (lock.rs acquire Ok arm): unchanged, as before.
- d6-review nit 1 above.

## Draft PR title
Library lock: a library this process already holds is told as this process's, not another LightCraft

## Draft PR body
Fixes #2683

When a library can't be opened because this same program already holds its lock, the message used to name "another LightCraft" with this program's own process number. Or, when the owner note was missing, it named another LightCraft program. This happens after closing or switching away from a library while a task on it is still finishing: close_library and a trash lease keep the lock on purpose.

What changes
- This process keeps a list of the locks it holds, keyed by the lock file's identity (device and inode on Unix, volume and full file ID on Windows). A refused open is checked against that list first. A match gives "This library is already open in this LightCraft (or was, and a task on it hasn't finished), so it can't be opened a second time."
- Some systems give distinct files one number (empty files on FAT and exFAT volumes on macOS, or a sector copy of a drive). So a match counts only when the owner note in that folder agrees with the lock or tells nothing. A note written after the lock was taken names who has the library open, as before.
- Where the system can't tell a file's identity (Windows volumes and shares that give no file ID, among others), the owner note's token tells this process's lock.
- When no one can tell who holds the lock, the message says the program can't be identified, instead of calling it another LightCraft.
- Taking a lock and writing its note, and removing the note and releasing the lock, are each one step, listed while under way. The list's mutex covers memory only. A step waits only for another step on the same lock file: one with the same identity, or, where the identity is unknown, the same resolved path. So a library on a share that doesn't answer holds up no other library's open or close, whether the system gives file identities or not. A refusal never sees one of this process's locks half taken or half released. A second opener of a library being taken waits for that step and is then refused as this process's. One of a library being released waits and then gets the lock. A failure, early return or panic in a step leaves no entry behind.
- Whether a lock is given is still decided by the system's lock call alone; the list changes only waits and messages.
- When this process refuses its own library, it logs a warning, with a backtrace only at debug level.
- The UI tests that need "another process" now hold the lock in a real child process.

Tests
- Unit tests for every identity and owner note pair, for shared and unknown identities, and for stale and copied notes.
- Two threads taking and releasing one library over and over: every refusal names this process.
- Gated tests, with known and with unknown file identity: A's lock call, note write, note removal and unlock are each held while another library opens and closes, and A's own second opener, through another path, is told correctly after each step. A failure or panic in each step leaves no entry.
- End-to-end: a library held by another process is named by its note, also under a shared identity.

Not covered: on Linux, NFS emulates flock with per-process locks, so a second open of the same library in one process can succeed there. This is unchanged from before and is left for a follow-up. Two share names for one folder without file IDs are not ordered against each other; a racing open there gets "can't be identified" instead of "this LightCraft", and is still refused.
