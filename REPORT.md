Review of claude/6934-r1 at 7de094187 (one commit on 4824afb28, PR #6934, fixes #6896)

Verdict: CLEAN

Findings: none.

What was weighed
- Lost or renamed previews: every step after the rename aside (open, rename back, remove) either keeps the preview under its name or reports it. A crash between the rename and the remove leaves it aside, and the next migrate puts it back. A destination that can't be checked (looping link, unreadable folder), a non-regular file, a FIFO (now opened non-blocking) and a taken aside name are all reported, and the preview stays.
- Ordinary move/delete between two real folders: Discard with nothing at mirror/dst returns NotFound, so it is a plain remove as on main. A Move rename that succeeds counts when src is NotFound, as on main. A rename that fails falls back to copy as before. Same work and same counts.
- Windows/shares: a missing file or path returns NotFound there, the same as on main. Every other error (sharing violation, access denied on a folder, invalid name, a network error) now keeps the preview and reports it. Before, exists() treated any error as "nothing there". An unreachable share that Windows reports as NotFound is treated as empty, as it was on main, so this is not a regression.
- Tests: no reliance on root or mkfifo. The FIFO case is added only when mkfifo succeeds. a_failed_recovery_is_reported checks only when the folder really is read-only (non-root). The 60 s recv_timeout comes into play only when the code is broken. A healthy run takes seconds. Temp dirs come from temp() with names unique to each test, so tests don't race at 2 threads.

Nits
- smart.rs:839 (recovery loop): if an aside preview's name is taken again, the preview stays aside with no report. In Leave mode, and when the later move succeeds, nothing ever mentions it. It is a stale copy of a preview that can be rebuilt, so nothing is lost. But the commit message says such a preview "is reported", and that holds only when a later remove_if_second_copy hits it.
- smart.rs:874: if the rename succeeds but src's status then fails with an error other than NotFound, the move is reported as failed even though it moved.

Out of scope follow-ups: none new.

Checks run
- cargo fmt --all --check: ok
- cargo clippy -p lightcraft-engine --all-targets -D warnings: ok
- engine lib tests, RUST_TEST_THREADS=2, filter smart: 131 passed (root) and 131 passed (non-root user). Filter previews: 57 passed (root) and 57 passed (non-root).
- Revert check (smart.rs back to 4824afb28, new tests kept): as root, an_unreadable_destination... fails (FIFO wait timed out at 60 s) and only_our_set_aside... fails. As non-root, those two and a_failed_recovery_is_reported fail.
- Diff hygiene: no CRLF, no other vendors' names.
Not run: wasm check (engine-only change, no shared API change), full xtask ci, Windows leg.
