Report for claude/6934-c3 (PR #6934, round c3)

Branch: claude/6934-c3, head b15aec6b1e179742d58cffa732bcc86e0f10d79d, base 52e153a9405aadf6af770e7717712624de0a5ad6 (PR head). One commit.

Root cause
- recover (crates/engine/src/smart.rs) used is_valid(name), which turns open and read errors into "not complete". A complete preview under the name that couldn't be read (mode 000, an I/O error) was then replaced by the preview set aside, during Existing::Leave as well.
- The name was checked before the aside preview was read. The window in which another process could publish a newer preview before the rename therefore included the whole aside validation.

What changed
- New is_complete(path) -> io::Result<bool>: Ok(false) for content that is not a complete preview (including a file shorter than its header says), Err for open and read errors. recover propagates the error, so both files stay and migrate reports it.
- recover checks the aside preview first and the name last, immediately before the rename. A complete preview published meanwhile is kept and the aside copy is removed as a spare. Crash placeholders (empty file, or a hard link to the aside file) still recover.
- No cross-process lock was added, as the brief asks. Only the moment between the last check and the rename is still open. The doc comment says so.

Tests
- New: a_preview_published_during_recovery_is_kept. A test hook, BEFORE_NAME_CHECK, publishes a different complete preview after the aside check.
- New: an_unreadable_name_is_never_replaced (unix). It makes the name mode 000 and skips when the process can still open it, as root can. This container runs as root, so the test was also run as user nobody through runuser.
- Both fail with the old recover body restored, run both ways: smart/tests.rs:1226 (the newer preview is overwritten) and :1252 (no failure is reported and the name is replaced, run as nobody).
- The existing recovery tests still pass (crash placeholder, same file, damaged on both sides).

Checks
- Ran: rustfmt --check on the changed files (clean). cargo test -p lightcraft-engine --lib smart::, RUST_TEST_THREADS=2: 43 passed. The unreadable test as nobody: passed. Both revert runs above. Clippy -D warnings --all-targets on the changed crate: clean.
- Not run: wasm check, cargo xtask ci, the full engine suite.

Replies
PRRT_kwDOU1ac_M7JFx2J: Fixed. Recovery now uses a fallible check (is_complete). If the named file can't be opened or read, nothing is replaced, both files stay and the error is reported. Test: an_unreadable_name_is_never_replaced.
PRRT_kwDOU1ac_M7JFx2L: Narrowed without a lock that spans processes. The name is checked last, immediately before the rename, after the preview set aside has been validated. A preview another session publishes while that runs is kept, and the aside copy is removed as a spare. Recovery of crash placeholders is unchanged. Test: a_preview_published_during_recovery_is_kept.

Follow-ups
- None found.

Draft PR note (for the existing PR #6934, no new PR)
Smart Previews folder: recovering a preview set aside never replaces a named file that can't be read; it reports the error instead. The name is checked last, right before the rename, so a preview published meanwhile is kept.
