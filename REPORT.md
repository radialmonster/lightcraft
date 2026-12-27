Reviewed: 32994809362ed6bec1794252b61b2e36cdc2877d
Verdict: CLEAN

Review of pull request #7012 (library lock, #2683) as a whole at claude/7012-d10, against its merge base 189649f6b with upstream main. Diff: 8 files (catalog lock.rs and tests_lock.rs, one engine test line, ui-egui test fixtures and three test files, whats-new.md). New since the d9 review: the merge 273b01adb and the fix 329948093.

Merge 273b01adb
For each of the 8 files, the change the merge brings equals main's own change 51efa7e9b..189649f6b (compared line by line): only engine/library.rs (+10 from main) and whats-new.md (main's two new sections) moved; lock.rs, tests_lock.rs and the ui-egui tests come through untouched. Main's changes in that range add no use of LockError, LibraryLock, InUse or catalog.lock. Nothing else from the merge appears in the diff against the merge base.

Neighbour list (made before reading the author's report)
- refusal(): the only place a note's authorship decides anything. Changed.
- lock_token / LockOwner::this_process: the token format. Changed. this_process is pub, but nothing outside lock.rs and its tests calls it (grep crates/ apps/).
- Token readers: OpenedFolder::vouch and remove_own_note compare the note's bytes; Held::may_have, by_id, by_note and Unlist compare whole tokens. A longer token changes none of them.
- Notes on disk: read_note (64 KiB cap, serde String), note_left / Beside::Stale; notes of released versions (0.22 to 0.24: 16 hex digits; 0.21 and older: no token, checked in the tags) and of other processes, other computers on a share, other PID namespaces (Flatpak app and its lightcraft-cli).
- describe(): still uses pid and host, for display only (as on main).
- Process key lifetime: one per process (OnceLock), first touched from any thread; a fork without exec isn't used (Command execs, so a child draws its own); wasm32 has a fixed hash seed but takes no locks (try_lock unsupported, opened unlocked as on main).
- Callers: engine open_library / check_library / close_library and the Trash lease, CLI --library, MCP, ui-egui switch: all through acquire, none read the token or match the variant. No signature, type or field changed, so no cfg(windows)/macos/wasm use needs rereading.
The author's list has every one of these.

Regression pass (whole diff, against main)
- Grant or refuse: no input differs from main. try_lock is still the only grant; the newest commit touches only which LockError a refusal returns, and the list/merge add no other branch around try_lock.
- Refused, a lock of this process on a file of the same identity, note missing/ours/tokenless/stale-as-recorded: InThisProcess (main: InUse naming this process as another). Intended (#2683).
- Refused, same identity, note written after that lock (shared identity): InUse(note), as main.
- Refused, unknown identity, note token is one of this process's held locks: InThisProcess. Intended.
- Refused, no note, no own lock: "a program that can't be identified" (main: "another LightCraft program"). Intended, in What's New.
- Refused, note token carries this process's key, no lock of ours matches: InUse(None) (main: names this process as another). Intended: a racing take/release or a copied note of ours.
- Refused, note with this process's pid (same host) but a foreign, released-version or empty token: now InUse(note), as main (d9: InUse(None), the d9 finding). Fixed.
Can two processes make the same token part? The key is 64 bits from a RandomState seeded by the OS random source per process, so only by a 2^-64 collision; within one process the per-lock part still differs per lock. No.

Findings
None.

Root cause
- d9 finding (pid as proof of authorship): I traced it before reading the author's account. The rule "note pid == this pid and host == this host means this process wrote it" took a value that does not identify a process on one computer (PID namespaces repeat ids; a crashed process's id is reused). The cause is that a token said nothing about which process made it. The fix gives every token a per-process random key and decides authorship by written_here(token) alone (lock.rs:153, used at lock.rs:350); the pid and host test is gone from refusal(), and nothing else in the repository used the pid for that (grep). This removes the cause, not a symptom: no new flag or special case, and the same fault can no longer be reached by the other paths I tried: a stale note whose pid this process reuses, a released-version note with this pid, a tokenless note with this pid, a hand-written note with this process's token and another pid. All give the intended answer (tests and probe below).
- Probe, real: lock_holder_child in `unshare -pfr --mount-proc` (pid 1, host "vm", note token "a04367a8fb9772f6-1781..."), then a second instance in another `unshare -pfr` (also pid 1) tried the same library. It got InUse(Some(lightcraft-cli 0.24.0, pid 1, that token)): the holder is named. The d9 review's same probe got InUse(None).
- Could the remaining matching (by_id, by_note) go? No: they must return the exact held lock (its program, its identity, which note may be beside it); the key alone would also take a copied note of ours for a lock. Kept rightly.
- The maintainer's thread PRRT_kwDOU1ac_M7JQZHx (note I/O under the process-wide mutex) stays settled at its root: the new code reads one OnceLock and takes no lock and does no disk work. The author's reply line is true.

Tests
- The two new/turned tests and the three older tests that now use written_elsewhere fail with d9's lock.rs under the head's tests (run here: 26 passed, 5 failed).
- Half-right fix, run here: a key per thread instead of per process. It is caught by both churn tests (a_refusal_while_another_thread_takes_or_releases_*), 3 runs out of 3. The author's other half-right variants (pid AND key, pid OR key, accept 16-hex tokens, exact listed token only) each fail one of the two new tests, by reading.
- Tests assert relations (who is named, that the pid doesn't matter), use serial() and a temp dir each; no race at RUST_TEST_THREADS=2.

Nits
- written_here accepts "<key>-" with an empty rest; harmless (only this process makes keyed tokens).
- describe() still says "process 1 on this computer" for a holder in another PID namespace; the id means little to the user there. Same as main, display only.

Out-of-scope follow-ups
- NFS on Linux emulates flock per process, so a second open in one process is granted there (lock.rs acquire, Ok arm). Same on main; already listed.

PR text: the author's draft title and body match the diff and the What's New lines; nothing to correct.

Checks run (RUST_TEST_THREADS=2)
- cargo fmt --all --check: ok.
- cargo clippy -p lightcraft-catalog --all-targets -- -D warnings: clean.
- cargo test -p lightcraft-catalog --lib: 639 passed, 5 ignored.
- Reverted lock.rs to d9 with the head's tests: 5 failed (listed above). Per-thread-key mutation: 2 churn tests fail, 3 of 3 runs.
- Two-PID-namespace probe with unshare, as above.
Not run: engine lock/library tests, CLI --library test, ui-egui library tests, wasm check (the newest commit changes only catalog lock.rs and its tests; the author reports all of them passing), Windows and macOS builds, a real Flatpak (unshare stands in), real FAT/exFAT/SMB/NFS volumes.
