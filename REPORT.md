# PR #6935, step w1: recheck cache ownership before each transfer change (thread PRRT_kwDOU1ac_M7Jf9ij)
Head: df3125fc52f453aede286ddf3c296526ae7ea78a (branch claude/6935-w1 = eb178b64a + one commit). Merge base with upstream/main: d646a0da8f672cd97b7deb21e74e4579ed895307. Main not merged. The smart.rs write-probe thread is not part of this step.

## Finding confirmed
The new test a_folder_replaced_between_two_files_is_not_touched failed on eb178b64a: after one file, the old folder (or the new one) is replaced at its path by a folder with the same file names and no mark; Move went on moving out of, or writing into, the replacement, Delete deleted from it, and Discard (Cleared { removed: 5, stopped: None }) emptied it.

## Root cause
Symptom: Move, Delete and Discard of a chosen folder change files in a folder that is no longer the library's.
Why: they asked whether it was the library's only at the first file and then every 256 files (disk.rs move_all/remove_all "n.is_multiple_of(TIDY_GATE_EVERY) && !(ctl.gate)()", DiskCache::may_go_on for clear and prune), and the steps inside one file (make shard folder, rename, publish a cross-drive copy, remove the source) were plain std::fs calls nobody asked about.
Why: the cadence came from main's tidy of the library's own folder (#3240), where a missed look costs a few files; it was taken over for chosen folders, where the owner file is the one proof the folder is ours. The decision at the bottom: a mutation of a transfer could be made without passing the ownership question.
Other symptoms of the same cause: prune of a chosen folder (same may_go_on) removing files from a replacement; a Move writing into a replaced destination; a cross-drive copy published or its source unlinked after the gate closed. All are covered by this fix.
Fix, one place: every change move_all/remove_all make to a folder now goes through Guarded (disk.rs), whose remove_file/rename/create_dir/create_new ask the gate right before the call and refuse once it says no; the loop-level every-256 checks are removed. A DiskCache pass (clear, prune) over a chosen folder asks writable() (the owner-file look) before every file; the library's own folder keeps main's cadence. No new state beyond the closed flag that tells a refused step from a failed one.
Earlier rounds: d-rounds made the gate exist and bound it to the folders; this round makes it impossible to change a file without it.

## Neighbour list
- move_all/remove_all: one caller, engine previews.rs:3147-3148 (window, control channel, CLI and MCP all go through it): changed. Its gate (previews.rs:3016) composes the old folder's owner check, the new folder's owner check for a move, and the library gate: unchanged, now asked per step.
- copy_across: move_one only (plus tests): changed. engine tests/move_to_share.rs copy_across is another function: not affected.
- DiskCache::may_go_on: clear_until (Discard) and prune: changed for chosen folders only; take_over_old runs only for the library's own folder (needs_tidying requires no owner): not affected. Library-place passes: unchanged (main's #3240 tests still pass).
- Writes (put) and reads: put already asks writable() per write; reads change nothing: not affected.
- cfg(windows)/macos/wasm32: whole-repo grep for Guarded, copy_across, move_all, remove_all, may_go_on: no platform-specific uses; wasm check ran.
- Stopped part way: what is not handled stays where it was; a refused step is reported as stopped (gate message), not a failure. A temp file of a cross-drive copy refused before publishing is left (its removal is a change too), with the cache's own temp name.

## What changed
- crates/preview/src/disk.rs: Guarded; move_all, move_one, copy_across, remove_all go through it; may_go_on asks per file for chosen caches; Discard's test hold point moved before the check.
- crates/preview/src/tests.rs: a_closed_gate_stops_a_move_or_a_delete now expects a stop at the next file (was: once per 256); new test below; copy_across calls take a Guarded.
- docs/background-tasks.md, docs/whats-new.md: per-file wording.

## Tests
- a_folder_replaced_between_two_files_is_not_touched (old folder replaced during a Move, new folder replaced during a Move, Delete, Discard, and a cross-drive copy refused before publishing and before removing the source): fails on the PR head logic (reverted: Guarded always yes, may_go_on as before). Half-right versions tried, each fails the test: per-file guard for Move/Delete without the Discard/prune change (removed: 5); guard on the loop and copy start but plain publish/unlink in copy_across.
- a_closed_gate_stops_a_move_or_a_delete: fails with the old cadence.

## Checks
Ran: cargo fmt --all --check clean; cargo +stable clippy -p lightcraft-preview --all-targets -D warnings with rustc 1.101.0 (rustup update stable: already newest): clean; preview lib tests 71 passed; engine lib tests filtered "thumb" 71 passed (RUST_TEST_THREADS=2); cargo check -p lightcraft-preview --target wasm32-unknown-unknown: ok (one dead-code warning in pool.rs, also without this change).
Not run: engine/ui-egui clippy (no code change there), full suites, cargo xtask ci, Windows/macOS builds, the app by hand.
Differences from the head: a chosen folder's transfer, Discard or prune reads the owner file before every change (more small reads on a share, as asked); a move or delete from the library's own folder asks its folder check per step instead of every 256 files; a gate that closes mid-file now stops before the next step of that file.

## Thread replies
PRRT_kwDOU1ac_M7Jf9ij: Every change a Move or Delete makes (shard folder, rename, publishing a cross-drive copy, removing the source or a temp file) now goes through one guarded step that asks the ownership gate right before it, and Discard and prune of a chosen folder prove it is the library's before each file. A new test replaces the old folder, the new folder, or the Discard folder between two files and checks nothing in the replacement is touched, and that a cross-drive copy is neither published nor its source removed once the gate says no.

## Pull request text (changed sentence)
"A move or delete asks again before its first file and every 256 files." becomes "A move, delete or Discard asks again right before each file it changes (and a move across drives before publishing the copy and before removing the original)."
What's New line 13 now reads "...only while that file is there with that word (looked at again right before each file is moved or deleted), so another drive...".

## New issues
- A temp file of a cross-drive copy refused at publishing stays in the destination (by design: not removed from a folder not proven ours). Whether a later prune of that folder removes such temp files was not checked; a Delete does (remove_all removes temp files). New in this PR, not on main.
