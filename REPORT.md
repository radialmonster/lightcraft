Report 7012-d10 (pull request #7012, library lock, #2683)

Branch: claude/7012-d10
Head: 329948093 (fix), on 273b01adb (merge of upstream main 189649f6b into claude/7012-d9 5f33148ba)
Base for review: merge base with upstream main = 189649f6b

Merge: main conflicted only in docs/whats-new.md (two new sections at the top). Both are kept, this PR's section first, with a blank line between them. No catalog format, look version or render cache number is involved in this PR.

Thread lines
PRRT_kwDOU1ac_M7JQZHx: settled in an earlier round, and this round doesn't change it. Opening or closing one library never waits for another library's disk work. This round's change only affects which words a refusal uses, and it reads one value kept in memory. It takes no lock and does no disk work.
REVIEW (claude/report-7012-d9-review) finding 1: fixed in 329948093. A process id no longer decides whether this process wrote a note; the note's token alone does. Two Flatpak instances, or the Flatpak app and its lightcraft-cli, now see the other one named again, as on main. The review's other points were settled already.

Root cause
Symptom: two programs that each run in their own PID namespace on one computer (every `flatpak run` does) both have the same small process id. When one holds a library, the other is told "already open in a program that can't be identified", although the note names the holder.
Why 1: refusal() returned InUse(None) whenever the note's pid and host were this process's (lock.rs:330 at d9).
Why 2: that rule treats the pid (plus host) as proof that this process wrote the note. It was added so that a note of this process with no matching lock (a take or release racing in another thread) doesn't name this process as "another" program.
Why 3: a pid doesn't identify a process on one computer: PID namespaces repeat ids, and a stale note from a crashed process can carry a reused id. The one value that tells who wrote a note is its token, and before this change a token didn't say which process made it (16 hex digits of a per-lock hash).
The decision to change: "this process wrote this note" must be decided by the token alone. Fix: every token this process makes starts with a random key of this process's own (process_key, a OnceLock, the same for the whole life of the process), then a dash and the per-lock part as before. written_here(token) checks for that key. refusal() uses it in place of the pid and host test, and that was the only place where the pid was used to decide who wrote a note.
Other symptoms of the same cause, all now gone: (a) a stale note left by a crashed process whose pid this process reuses gave "can't be identified", where main named that process; (b) a note of a released version (16 hex digits or no token) carrying this process's pid did the same. Both now name the note's writer, as on main. With this, a refusal names nobody only when this process wrote the note itself: a racing take or release, or a copy of one of its notes in a copied folder.
Earlier rounds: this is the first finding against the pid rule; it's not a repeat. The present matching was looked at for removal: the pid and host comparison is removed completely (host_name stays only for describe()). by_id and by_note are kept. They need the exact lock (its program name, its identity and which note may be beside it), which the process key alone can't give. A copied note, whose token is ours but whose file identity differs, must not count as this process's lock.
Notes of released versions: 0.22 to 0.24 write a token of 16 hex digits with no dash; older versions write none. Neither can carry this process's key, so they are judged as on main: a refusal names their writer.

Neighbour list
- refusal() (lock.rs): changed; the only place where a note's pid decided authorship (grep "pid ==", "process::id" in crates/ apps/).
- lock_token / LockOwner::this_process: changed (token format). Every token is made here, so every lock this process takes carries the key.
- OpenedFolder::vouch and remove_own_note compare the note's bytes. They're not affected, because the token is still unique and only longer.
- Held/Beside (by_id, by_note, may_have): not affected. They compare whole tokens.
- read_note / note_left / serde of LockOwner: not affected. The token is still a string, and old notes still parse (test every_lock_writes_a_note_of_its_own).
- Notes written by released versions (16 hex, or tokenless): covered by the new test, and judged as on main.
- LockOwner::describe and host_name: not affected.
- Engine open_library, check_library, close_library and Trash lease; CLI --library; MCP; ui-egui library switch: not affected. They go through LibraryLock::acquire. No caller reads the token (grep lock_token, process_key, written_here, ".token" in crates/ and apps/).
- Windows, macOS and wasm: no cfg-specific code is touched. OnceLock and RandomState are already used on every target, and the wasm check was run (see Checks). No function signatures, types or fields changed, so there are no cfg(windows) or cfg(target_os) uses to check.
- Grant or refuse: not affected. try_lock is still the only grant, and the change only picks which LockError::InUse variant a refusal gets.

What changed
- crates/catalog/src/lock.rs: process_key(), the token format "<process key>-<per-lock>", written_here(), and refusal() decides "written here" by the token. Docs updated for the module and for LockOwner::token.
- crates/catalog/src/tests_lock.rs: the test that pinned the wrong case is turned around. Now a_note_with_this_process_id_written_elsewhere_names_its_writer: a child process holds the lock; its note, rewritten to carry this process's pid, names the child's program with that pid. The same holds for a released-version token (16 hex) and for a tokenless note. New test a_note_this_process_wrote_without_its_lock_names_no_one: a hand-written note with a token this process issued, but no lock listed, names no one. It uses this process's pid and the child's pid too, to show the pid doesn't matter. Older tests that faked "another process's" note from LockOwner::this_process now use a helper, written_elsewhere, which gives a token with another key.

Tests, and which fail without the change
- Both new tests fail on the d9 lock.rs (reverted, run: 0 passed, 2 failed).
- Half-right versions tried, each failing one of the two:
  H1 pid AND own token (keep the pid rule, add the key): fails names_no_one (the child-pid case).
  H2 pid OR own token: fails names_its_writer.
  H3 the key test also accepts released 16-hex tokens: fails names_its_writer.
  H4 "ours" only when a listed lock has exactly that token (no key): fails names_no_one.
- Two processes with the same id on one host, real: lock_holder_child run in `unshare -pfr --mount-proc` (pid 1, note pid 1, host "vm"), and a temporary probe test run in a second `unshare -pfr` (also pid 1). It printed InUse(Some(lightcraft-cli ... process 1 on this computer)). The d9-review got InUse(None) with the same probe. The probe was not committed.

Regression pass (inputs whose result differs from d9 / from main)
- No lock is granted or refused differently from main or d9: try_lock alone decides, untouched.
- Versus d9: a note with this pid and a foreign, released or missing token now names its writer (d9: no one). A note with this process's token, any pid, no matching lock, names no one (d9: named the writer when the pid differed, which is only possible for a copied note whose pid was edited). Both are the differences the finding asks for.
- Versus main: the only remaining difference in this path is that a note this process wrote, with no lock of it on the file, names no one. On main it named this process as "another" program. That's the #2683 fix.
- Ordinary cases just inside and outside the new rule: a token "<key>" with no dash, or "<key>x...", is not ours (strip_prefix then '-'). An empty token is not ours. No other process can produce our key except by a 64-bit random collision.

Checks run (RUST_TEST_THREADS=2)
- cargo fmt --all --check: ok.
- cargo clippy -p lightcraft-catalog -p lightcraft-engine --all-targets -D warnings: clean.
- cargo test -p lightcraft-catalog --lib: 639 passed, 5 ignored.
- cargo test -p lightcraft-engine --lib -- lock library: 334 passed, 2 ignored.
- cargo test -p lightcraft-cli --test it -- library: 2 passed (includes a_library_open_in_another_process_is_refused).
- cargo test -p lightcraft-ui-egui --lib -- library: 260 passed, 2 ignored.
- cargo xtask wasm: ok (the first attempt failed only because the wasm32 target wasn't installed on this machine; after installing it, the run passed).
- Two-PID-namespace probe with unshare, as above.
Not run: Windows and macOS builds (no cfg-specific code changed), a real Flatpak (the unshare probe stands in), real FAT/exFAT/SMB/NFS volumes, the full ui-egui suite (it runs out of memory here; the library filter ran).

Follow-ups
- NFS on Linux emulates flock per process, so a second open in one process is granted there (lock.rs acquire, Ok arm). It's the same on main and was already listed.

Draft PR title
Library lock: a library this process already holds is told as this process's, not another LightCraft

Draft PR body
Fixes #2683

When a library can't be opened because this same program already holds its lock, the message used to name "another LightCraft" with this program's own process number, or, when the owner note was missing, "another LightCraft program". This happens after closing or switching away from a library while a task on it is still finishing: close_library and a Trash lease keep the lock on purpose.

What changes
- This process keeps a list of the locks it holds, with the lock file's identity (device and inode on Unix, volume and full file ID on Windows). A refused open is checked against that list. A match gives "This library is already open in this LightCraft (or was, and a task on it hasn't finished), so it can't be opened a second time."
- Some systems give distinct files one number (empty files on FAT and exFAT volumes on macOS, or a sector copy of a drive). So a match counts only when the owner note in that folder agrees with the lock or tells nothing. A note written after the lock was taken names who has the library open, as before.
- Where the system can't tell a file's identity (Windows volumes and shares that give no file ID, among others), the owner note's token tells this process's lock.
- Only the token tells that this process wrote a note: every token starts with a random key of the process that made it, fixed for its life. A process id doesn't tell: programs in their own PID namespaces on one computer (each Flatpak run) share small ids. So a note from any other process, or from a released version, names its writer as before, whatever its process id. When this process wrote the note itself but holds no lock on that file, nobody can tell who holds the lock, and the message says the program can't be identified instead of calling it another LightCraft.
- Whether a lock is given is still decided by the system's lock call alone; the list chooses only the words. A lock is listed from the moment the system gives it until it has been released, and a refusal reads the list once. Nothing waits: the list's mutex covers memory only, so a library on a share that doesn't answer holds up no other library's open or close.
- Because nothing waits, a second open of the same library in this process that races the first's take or release can be told that a program that can't be identified has it (where the file's identity is unknown, also while the note is being written or removed). It is still refused, exactly as before this change, and a retry a moment later is told correctly or given the library.
- When this process refuses its own library, it logs a warning, with a backtrace only at debug level.
- The UI tests that need "another process" now hold the lock in a real child process.

Tests
- Unit tests for every identity and owner note pair, for shared and unknown identities, and for stale and copied notes.
- A note with this process's id written by another process (as in another PID namespace), by a released version or without a token names its writer; a note this process wrote with no lock of it on the file names no one, whatever its id.
- Two threads taking and releasing one library over and over: never two holders, and no refusal names another program.
- Gated tests, with known and with unknown file identity: A's lock call, note write, note removal and unlock are each held while another library opens and closes, another folder put at A's path opens, and A's own second opener is answered at once. A failure or panic in each step leaves no entry.
- End-to-end: a library held by another process is named by its note, also under a shared identity.

Not covered: on Linux, NFS emulates flock with per-process locks, so a second open of the same library in one process can succeed there. This is unchanged from before and left for a follow-up.
