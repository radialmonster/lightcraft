Reviewed: 780dfb54b715a41bc828bcdaed6c1d151ff995d2
Verdict: CLEAN

Pull request #6933 (#260 startup stages), branch claude/6933-w5. I judged only commit 780dfb54b against its parent d30a11426 (the PR head the maintainer passed on 2026-12-27). It answers the maintainer's open thread: "check the contents of nonempty `.new` files before removing them, through the locked handle, with a regression case for a correctly named `.new` with foreign bytes."

Neighbour list (mine, made first)
- remove_stale_new (.new cleanup in the scan): changed.
- take_leftovers .marker branch: now uses the shared read_own, so its accept rule changed.
- create_marker's error path that removes its own staging file: it never calls read_own. It removes only a file it just made with create_new and still holds. Not affected.
- clear_marker / finish: removes this process's own locked marker. Not affected.
- Lock-less folders: the lock fails before anything is read. Not affected.
- Windows: the read goes through the locked handle, as the marker scan already did. There are no cfg branches and no signature changes outside the file. CLI, MCP, control channel and web do not use the journal.
The author's list matches mine.

Regression pass (inputs whose result differs from d30a11426)
- An old, lockable `<pid>-<16hex>.new` whose bytes are not the journal's (foreign text, binary, over 1 KiB): it was removed and now stays. The thread asks for this.
- An old `.new` whose bytes the journal could write (empty, the full header, any cut of the header): it is removed, as before. The header is ASCII only (clean() keeps is_ascii_graphic characters), so every cut is valid UTF-8.
- A `.marker` holding only a non-empty start of "lightcraft-startup " (e.g. "lightcr"): before, it stayed forever; now it is emptied and removed with nothing reported, because Leftover::parse fails. This is harmless and intended (one rule for both).
- An old `.new` that a power loss left as zeros (header length, NUL bytes): before, it was removed; now it stays. Note 1.
- Any other byte pattern on the marker path gives the same result as before.

Root cause
The `.new` path removed files by name and age only, because the ownership-by-contents rule was written inline in the `.marker` branch alone. There were two ways to remove a file and only one of them carried the rule. The commit moves the rule into one function, read_own, that both removal paths call. I grepped the file: the only remove_file calls on scanned paths are in take_leftovers and remove_stale_new, so no third path is left. This removes the cause, not one symptom.

Findings
None blocking.

Notes
1. A `.new` file that a crash left as zeros now stays in the startup folder forever. Before this commit it was removed after the stale time. Reaching this needs a power loss between write_all and the rename, plus a file system that zero-fills unflushed data. The result is one small inert file. It is never reported, never blocks a launch, and is not in the user's library. If wanted, read_own could also accept bytes that are all NUL (a pure-NUL `.marker` is then simply removed). This is not a blocker.
2. The `word.starts_with(&bytes)` branch accepts a one-byte "l" in a file named exactly `<digits>-<16 hex>.new`. That makes a collision with another program's file practically impossible. Wording only.
3. The reply text and the commit message match the code: there is one rule (read_own), it reads through the locked handle, and the regression case covers a correctly named `.new` with foreign bytes. The proposed PR sentence also matches.

New issues
None.

Checks run
- cargo test -p lightcraft --bin lightcraft startup_stages at RUST_TEST_THREADS=2: 25 passed.
- With the read_own check in remove_stale_new reverted, the new test a_stale_new_file_is_removed_only_with_the_journals_bytes fails (panics at the foreign-bytes assert, :882). With the fix restored, it passes.
- cargo fmt --check -p lightcraft: clean.
- cargo +stable clippy -p lightcraft --all-targets -- -D warnings with rustc 1.101.0 (2026-12-22): clean. The only warnings are cargo workspace-manifest warnings.
- No CRLF in the diff, one file changed, and no other vendor names.
Not run: wasm check (no shared crate changed), xtask ci, Windows and macOS builds, a real launch.
