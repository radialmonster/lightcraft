# Report 7012-c1 (PR #7012, issue #2683)

Branch claude/7012-c1, head b0f34eb9ba53773d32cfaa3e198816032101922d, base = PR head eec6242d833070bbc7f1508faabc3528dbd76245 (one commit, not rebased).

## Decisions
Both CodeRabbit threads are real.

- PRRT_kwDOU1ac_M7JFJjl (copied note): Held::locks compared folders with OpenedFolder::same_folder, which accepts a folder holding a copy of this process's note, and on Windows compared the note's token. A library copied while open and locked by another program before it wrote its own note was called "already open in this LightCraft". Now the check compares the locked file itself: the refused handle's (dev, ino) on Unix, (volume serial, file index) on Windows via winapi-util (already a catalog dependency), against the identity of each lock this process holds. A held file stays allocated, so no other file has its number meanwhile. Unknown identity (wasm, index 0) proves nothing and falls back to the note, where a note naming this process gives InUse(None). This also settles the remount nit from report-2683-6262-review (a volume mounted again has another device number). Held no longer keeps the folder; OpenedFolder::identified (added by the PR, now unused) is removed; same_folder is untouched for folder recovery.
- PRRT_kwDOU1ac_M7JFJjo (transition windows): try_lock plus the push to HELD, and the WouldBlock classification, now run in one critical section on HELD; Drop does unlock plus retain in one too (on a failed unlock the handle is closed inside it). refusal() no longer takes the mutex (it gets the result), so there is no recursive lock. Only the try_lock/unlock syscalls and Vec operations run under the mutex: the file identity (fstat), the note read, the backtrace and the note removal stay outside. A refusal never waits on anything but another thread's try_lock/unlock; no lock is taken inside another, so no deadlock.

## Tests (crates/catalog/src/tests_lock.rs)
- a_copied_note_does_not_make_another_library_this_process_s: A locked here, a child process locks B, A's note copied into B; opening B must be InUse(None). Fails on the PR head (InThisProcess).
- a_refusal_while_another_thread_takes_or_releases_the_lock_names_this_process: two threads take and drop the same library 1500 times each; every refusal must be InThisProcess. Fails on the PR head in 4 of 4 runs (InUse(None) refusals); passes with the fix.
- Existing #2683 tests pass unchanged (only a comment on the Unix-only no-note test updated).

## Checks
Ran: cargo fmt; cargo clippy -p lightcraft-catalog --all-targets -D warnings (clean); cargo test -p lightcraft-catalog --lib tests_lock (18 pass); cargo test -p lightcraft-engine --lib library (257 pass, includes resolve_tests' InThisProcess check); cargo check -p lightcraft-catalog --target wasm32-unknown-unknown (clean).
Not run: Windows build/tests (the Windows file-identity path compiles only there; same winapi-util calls as safe_file.rs), cargo xtask ci, ui-egui suite, macOS.

## Follow-ups
- On a hung network share, try_lock or unlock now holds HELD while it waits, so another thread's library open or lock release in this process waits too (lock.rs acquire / Drop). Before, only that thread waited; the open() before try_lock would usually hang first.

## Thread replies
- PRRT_kwDOU1ac_M7JFJjl: Fixed. Ownership is now decided by the locked file itself (device and inode on Unix, volume and file index on Windows) against the locks this process holds, not by folder equivalence or the note's token. A copied note with no held lock on that file gives the unidentified-holder refusal. New test covers the copied-folder case.
- PRRT_kwDOU1ac_M7JFJjo: Fixed. try_lock with the HELD push, the WouldBlock classification, and unlock with the HELD removal each run in one critical section on HELD; refusal() gets the result instead of locking again. A stress test with two threads taking and dropping the same library fails before and passes now.

## PR body change
Replace the paragraph that says ownership is decided from folders with:

The process keeps the locks it holds, each with the identity of its locked file (device and inode on Unix, volume serial number and file index on Windows). A refused open whose file is one of them gives LockError::InThisProcess, which names the program that holds it. This is decided from the locked file, not the folder or the owner note, so it holds while the note is missing and a copy of the folder with a copy of the note is not mistaken for it. Taking a lock, releasing it and classifying a refusal happen under one mutex, so a refusal never sees a lock half taken or half released. A note naming this process without such a lock names no one, and the message says the holder can't be identified.

Full new body:

A refused library lock named whatever process id the owner note held, so a second open in this process said the library was open in "LightCraft (process N)" with this window's own number.

The process keeps the locks it holds, each with the identity of its locked file (device and inode on Unix, volume serial number and file index on Windows). A refused open whose file is one of them gives LockError::InThisProcess, which names the program that holds it. This is decided from the locked file, not the folder or the owner note, so it holds while the note is missing and a copy of the folder with a copy of the note is not mistaken for it. Taking a lock, releasing it and classifying a refusal happen under one mutex, so a refusal never sees a lock half taken or half released. A note naming this process without such a lock names no one, and the message says the holder can't be identified instead of calling it another LightCraft. Only the second open's backtrace is logged.

Fixes #2683
