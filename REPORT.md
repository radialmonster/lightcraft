# 6933-w5 report

Branch claude/6933-w5, head 780dfb54b715a41bc828bcdaed6c1d151ff995d2, base (PR head) d30a11426697f4a6f5913ae7adcd737ba533961a. One commit, no merge of main.

## Finding confirmed
startup_stages.rs:611-624 (PR head) `remove_stale_new` removed any old, lockable file named `<pid>-<16 hex>.new` without reading it. Confirmed with the new test: with the fix reverted it fails at "holds someone else's bytes and stays".

## Root cause
Symptom: a correctly named `.new` with foreign bytes is deleted.
Why: `take_leftovers` sends `.new` names to `remove_stale_new` (startup_stages.rs:555), which checks name, age and lock only.
Why: the ownership-by-contents rule lived inline in the `.marker` branch of the scan (PR head :566-584), so the `.new` path, added separately, never got it. Two paths to removal, one ownership rule written in only one of them.
Fix: the rule moves into one function, `read_own(&mut File) -> Option<Vec<u8>>`, which reads through the locked handle and says whether the bytes are the journal's. Both removal paths use it; no file of the journal's name shape is removed anywhere else (grep: only `take_leftovers` and `remove_stale_new` call `remove_file` on scanned paths; `create_marker` removes only the `.new` it just made itself with create_new).
Other symptoms of the same cause: none left. Every removal of a scanned file now goes through read_own.

Rule (one, for both): empty; or at most 1024 bytes, valid UTF-8, and either starting with "lightcraft-startup " or being a start of that word. The last part is the cut-off own write: a `.new` gets its header by one write_all, so a kill can leave any prefix of the header, also one shorter than the word. Longer cuts already start with the word.

Inputs whose result differs from the PR head:
- An old `.new` with the journal's name shape and bytes that are not the journal's: now stays (the finding).
- A `.marker` holding only a non-empty start of the word (e.g. "lightcr"): now removed, unreported (was left forever). Our writer can leave this only if a crash loses unflushed data after the rename; it is the same rule applied to both, as the brief asked.
Nothing else changes: empty and whole-header `.new` files are still removed; marker handling for every other byte pattern is identical.

## Neighbour list
- `.marker` scan (take_leftovers): changed, now calls read_own; same result except the prefix case above.
- `.new` cleanup (remove_stale_new): changed.
- `create_marker` error path removing its own staging file: not affected, it removes the file it just created with create_new and still holds.
- `clear_marker` (finish): not affected, removes this process's own locked marker.
- No-lock file systems (`without_locks_…` test): not affected, lock fails first, nothing read.
- Windows: reading goes through the locked handle (same as the marker scan already did). macOS/wasm: this file is the desktop app only, no cfg branches touched; no signatures changed outside the file.
- CLI/MCP/control/web: do not use the startup journal.

## Tests
New: `a_stale_new_file_is_removed_only_with_the_journals_bytes` — old `.new` files with empty, whole-header and every cut of the header are removed; foreign text, a "lightcraft-notes" look-alike, over-size text, an over-size file starting with the header and binary bytes stay with contents unchanged.
Fails without the fix (reverted the read_own call: fails). Half-right versions tried, each fails the test: no prefix rule (cut-off short header kept); no size cap (over-size file deleted).
Existing 24 startup_stages tests pass unchanged.

## Checks
Ran: cargo test -p lightcraft --bin lightcraft startup_stages (25 passed, RUST_TEST_THREADS=2); cargo fmt --check -p lightcraft; cargo clippy -p lightcraft --all-targets -D warnings — all with rustc 1.101.0 stable, all green (only workspace-manifest warnings from cargo, not code).
Not run: wasm check (no shared crate changed), full ui-egui suite, xtask ci, Windows/macOS builds.

## Threads
PRRT_kwDOU1ac_M7J6VHK: A stale `.new` file is now read through its locked handle and removed only when its bytes pass the same ownership rule as markers (one function, `read_own`: empty, or under 1 KiB of text that starts with the journal's word or is a cut-off start of it); a regression test covers a correctly named `.new` with foreign bytes, own bytes and every cut-off header.

## PR text that changes
Replace any sentence saying old `.new` files are cleared by name/age with: "A `.new` file a copy died with is removed only when it is old, its lock can be had and its contents are the journal's own (empty, a header, or a header cut short); anything else in the folder stays."

## New issues
None found.
