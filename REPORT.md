Reviews of claude/7012-c1 (PR #7012, issue #2683) and claude/6852-r3 (issue #6852)

(a) claude/7012-c1 at b0f34eb9b (one commit on PR head eec6242d8)
Report read: claude/report-7012-c1; threads/7012.md.

Verdict (a): CLEAN

Both threads are settled at the root. Ownership is now decided by the identity of the refused file itself (crates/catalog/src/lock.rs:159-175, :248), not by folder equivalence or the note's token, so a copied note gives InUse(None). OpenedFolder::same_folder is untouched for folder recovery; the removed OpenedFolder::identified was added by the PR and has no other caller.

Critical section (lock.rs:240-251 acquire, :346-354 Drop):
- No deadlock: HELD is the only lock taken, never inside another and never recursively (refusal() now takes the result, :180). fstat, the note read, the backtrace, host_name and the note write/removal all run outside it. Poisoning is handled (:154).
- Under it: only try_lock / unlock and Vec push/find/retain, plus a log::warn and a handle close on a failed unlock.
- Drop: note removed before HELD is taken (a concurrent refusal still finds the listed entry, so InThisProcess), then unlock and retain in one step; nothing in it can panic.
- Failed unlock: the handle is closed under HELD and the entry removed. See nit 1.
- Windows identity, by reading: winapi_util::file::information (GetFileInformationByHandle) on the open lock handle, (volume serial, file index), index 0 treated as unknown; winapi-util is already a cfg(windows) dependency of the catalog (Cargo.toml:37) and safe_file.rs:1226 uses the same call. LockFileEx locks are per handle, so a second handle in the same process gets WouldBlock and is matched; the held handle keeps its MFT record (or FAT directory slot) allocated, so no other live file shares the id meanwhile. Not compiled or run on Windows here.

Findings: none.

Nits
1. lock.rs:347-354: when unlock fails the handle is closed and the HELD entry removed, but on Unix a child between fork and exec still holds the flock; a refusal in that window finds no entry and the note already removed, so it says "a program that can't be identified". Only on a failed LOCK_UN (practically never); acceptable.
2. lock.rs:168 and :248: where the file system gives no file index (Windows index 0, some shares) a genuine second open in this process now falls back to the note and gets InUse(None) ("can't be identified"), where the PR head matched the token. Main said "LightCraft (process N)". Matching the token only against held entries whose file is None would restore it there at the cost of the copied-note case on those file systems; either is defensible, the report could say which was chosen.
3. lock.rs:350: log::warn runs inside the critical section (only on a failed unlock).
4. The report's follow-up stands: on a hung network share try_lock/unlock now hold HELD while they wait, so another thread's open or release waits too (lock.rs:242, :348). Open() before try_lock usually hangs first, outside the mutex.

Out-of-scope follow-up
- Windows file identity from the 64-bit file index: on ReFS the id is 128-bit and the 64-bit index is not guaranteed unique (FILE_ID_INFO). Same on main in crates/catalog/src/safe_file.rs:1226 (windows_file_id). Scenario: two distinct files on one ReFS volume sharing a 64-bit index; here one held and the other refused would be called this process's. Use GetFileInformationByHandleEx(FileIdInfo) in both places.

Hygiene: no CRLF, no scratch files, no unrelated changes, no other vendor names in added prose; commit message and the report's PR body match the diff. Thread replies match what changed.

Checks (a), RUST_TEST_THREADS=2
Ran: cargo fmt --check -p lightcraft-catalog ok; cargo clippy -p lightcraft-catalog --all-targets -D warnings ok; cargo test -p lightcraft-catalog --lib tests_lock 18 passed, 1 ignored.
Revert: lock.rs and opened_folder.rs back to eec6242d8 with the new tests: a_copied_note_does_not_make_another_library_this_process_s and a_refusal_while_another_thread_takes_or_releases_the_lock_names_this_process both fail (tests_lock.rs:201, :234); restored after. Tests hold serial(), so no race at 2 threads.
Not run: Windows and macOS builds/tests, wasm check (catalog only, fixer ran it), engine and ui-egui suites, cargo xtask ci.

(b) claude/6852-r3: in progress, appended below.
