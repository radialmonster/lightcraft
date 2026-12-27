Reviewed: 5f33148ba07ddaab2a98d002c39a1790e43eb099
Verdict: NOT CLEAN

Review of pull request #7012 (library lock, #2683) as a whole at claude/7012-d9, against merge base 51efa7e9b with upstream main. Diff: 8 files (lock.rs, tests_lock.rs, engine library.rs test, ui-egui fixtures and three test files, whats-new.md). The merge commit 9625b3476 brings in only main; nothing else from it shows in the diff against the merge base.

Neighbour list (made before reading the author's report)
- LibraryLock::acquire: OpenedFolder::at, open_or_create_regular, try_lock arms, note write, vouch. Checked.
- Drop: remove_own_note, unlock, a failed unlock, a descriptor copy kept by a child process that is still starting (#680). Checked.
- Callers: engine lock_in/open_library (library.rs:677), check_library probe (library.rs:1020; skips the open library), close_library and the Trash lease that keeps the lock, release_library_lock before exit, CLI library_error (main.rs:152, text only), MCP through the engine. No caller matches on the variant. Checked.
- Unlocked opens (no lock support, refused_entry): never listed. Checked.
- Identity kinds: known (dev/ino, volume+file ID), shared (empty files on FAT/exFAT on macOS, sector clones), unknown (wasm, Windows without ID). Checked.
- Copied folder (copied note), stale note after a crash, folder replaced or remounted (#3240). Checked.
- Two threads in one process (take/release race); two programs; two computers on a share (host check); PROCESSES IN SEPARATE PID NAMESPACES ON ONE COMPUTER (Flatpak, which this repo ships: packaging/linux/flatpak, both lightcraft and lightcraft-cli). The author's list has every row but the last.
- Web/wasm: file_id None, try_lock unsupported, so opened unlocked as on main.

Regression pass (inputs whose result differs from main)
- Grant/refuse: none differ. try_lock is still the only grant; file_id, LockOwner::this_process and the list push/unlist are memory work or best-effort and can't turn an Ok or WouldBlock into anything else. Failed unlock: handle closed inside drop instead of right after; same effect. I found no order of two threads or two programs where a lock is given or refused differently from main.
- Refused, this process holds same identity, note missing/ours/tokenless/stale-as-recorded: InThisProcess (main: InUse naming this process). Intended.
- Refused, same identity, note written later (shared identity): InUse(note), as main.
- Refused, unknown identity, note token is one of ours: InThisProcess. Intended (copied-note caveat documented).
- Refused, no note, no own lock: "a program that can't be identified" (main: "another LightCraft program"). Intended, in What's New.
- Refused, note pid == this pid and host == this host, no own lock: InUse(None) (main: InUse(note), naming the program). Intended for a stale note whose pid this process happens to reuse. NOT intended for another process in its own PID namespace: finding 1.
- Racing take/release in one process: InThisProcess or "can't be identified" instead of main's self-naming message. Intended; a race of one disk call.

Findings

1. Medium. Two Flatpak instances (or the Flatpak app and its lightcraft-cli) on one library: the refusal says "a program that can't be identified" where main named the program. crates/catalog/src/lock.rs:330-337 (rule added by this PR).
Scenario: every `flatpak run` gets its own PID namespace, so the app sees the same small pid in each instance, and the host name is the same. Instance 1 holds library L, and its note says pid N on this host. Instance 2 (also pid N) or `flatpak run --command=lightcraft-cli ... --library L` is refused. The note names pid N on this host, no lock of instance 2 matches, so refusal() returns InUse(None): "This library is already open in a program that can't be identified. Close that program first." The note correctly names the holder. Main says "already open in lightcraft-cli 0.24.0 (process N on this computer). Close it there first." The What's New line ("When no one can tell who has the library open") isn't true here either. An ordinary Flatpak user meets this every time they open a library twice.
Probe, run here with the head's catalog test binary: lock_holder_child in `unshare -pfr --mount-proc` (pid 1, note pid 1, host "vm"), then a probe acquire in a second `unshare -pfr` namespace (also pid 1). It printed InUse(None) "...in a program that can't be identified...". The same probe from the host pid namespace printed InUse(Some(lightcraft-cli, process 1)). The test a_note_with_this_process_id_that_it_did_not_write_names_no_one (tests_lock.rs:146) pins this wrong case as the intended one: its "stranger" note has this pid and a token this process never issued, which is exactly the other-namespace case.
Root cause: the rule uses the pid (plus host) as proof that this process wrote the note. A pid isn't unique on one computer across PID namespaces. The only proof of authorship is the token. Fix at that place: decide "this process wrote this note" by its token. Either remember every token lock_token() issued, or give tokens a per-process random prefix and test for it. A note with this process's token and no matching lock gives InUse(None), and that also covers the take/release race the rule was written for. A note with a foreign token gives InUse(note), as on main, whatever its pid. Turn the test around: a note with this pid but a foreign token names its writer, and a note with a token this process issued (written by hand, no lock listed) names no one.

Root cause
- #2683 itself: a refusal couldn't tell this process's own lock from another program's, because nothing recorded what this process holds, so the note (with this process's pid) was blamed on "another LightCraft". The registry of held locks keyed by file identity, with note-token fallback, removes that cause. It isn't a message patch at one caller: every acquire path (engine open, check_library, CLI, MCP) goes through refusal().
- The maintainer's thread (PRRT_kwDOU1ac_M7JQZHx): the cause was coordinating steps across threads so that the words would be exact, which made one library's disk I/O gate another's. The newest commit removes the coordination entirely, not just the shared key. HELD's mutex now covers only memory: the push at lock.rs:393, the beside update at :411, Unlist at :211, and the own_lock read at :386, whose guard is a temporary dropped before refusal(). I tried to reach a wait by another path: a slow read_note on a refusal, a slow note_left after a failed write, a slow remove or unlock in Drop. None of them holds HELD or waits on another lock. That's settled at the root. The test a_slow_step_on_one_library_holds_up_nothing... (tests_lock.rs:736) holds A's lock, note write, note removal and unlock while B opens and closes. It would hang, then fail through soon(), if the mutex covered any of those, so a half-right fix (mutex kept over note I/O only) fails it.
- The pid rule (finding 1) is a symptom fix inside this PR. It stops "this process blamed as another" by trusting the pid, a value that doesn't identify a process. The fix is above.
- Words in a race: a racing second opener in the same process can be told "can't be identified". That is a race of one disk call between two opens of one library in one process; the UI keeps one pending open (opening_library). Accepted, per the brief.

Is the maintainer's thread settled in full? Yes. The critical section is metadata-only, unrelated libraries don't serialize, and the requested two-library test exists and fails on the old design (the author's mutation run; my reading agrees). Their "coordinate per identity or path" was a means. Dropping coordination meets the goal, and the reply line says so truthfully. The bot's five low points are addressed: docs at lock.rs:7, :140, :252, :360; unknown identity via token; UI tests moved to a real child process at all six places named; mutex no longer across syscalls; failed-unlock gap documented at :198 and :517.

Nits
- InThisProcess reads "already open in this lightcraft-cli (or was, ...)" for the CLI; fine, just lower case.
- The lock_holder_child helper is duplicated in catalog tests_lock.rs:312 and ui-egui fixtures.rs:155 (different crates; acceptable).

Out of scope follow-ups
- NFS on Linux emulates flock per process, so a second open in one process is granted (lock.rs acquire Ok arm; main the same). Already listed by the author.

Checks run (RUST_TEST_THREADS=2)
- cargo fmt --all --check: ok.
- cargo clippy -p lightcraft-catalog --all-targets -D warnings: clean.
- cargo test -p lightcraft-catalog --lib: 633 passed, 5 ignored.
- PID-namespace probe (temporary ignored test, not pushed), as in finding 1.
- cargo test -p lightcraft-engine --lib -- lock: 63 passed, 1 ignored (includes the close_library InThisProcess test).
Not run: ui-egui tests (lock_as_another_process users; the author reports 260 passed with the library filter), CLI integration test, wasm check (no change to shared code since the author's wasm check), Windows, macOS, real FAT/exFAT/SMB/NFS volumes, a real Flatpak (the namespace probe stands in for it).
