Reviewed: df3125fc52f453aede286ddf3c296526ae7ea78a
Verdict: CLEAN

Review of PR #6935 (thumbnail cache folder per library, #903), step w1: only commit df3125fc5 since the d9 review's head eb178b64a, judged against thread PRRT_kwDOU1ac_M7Jf9ij (12-28, recheck ownership before each transfer mutation). The smart.rs write-probe thread is about main's conflict and is not judged here.

Neighbour list (mine, before the author's)
- move_all / remove_all: one caller, the thumbnail folder job (engine cmd/previews.rs), whose gate (previews.rs:3015-3018) is the old folder's owner check, the new folder's for a Move, and the library's folder gate; all are stat or one small read, no session lock, so asking per step costs I/O on a share but never holds the window.
- move_one / copy_across: every create_dir, rename, create_new and remove_file now goes through Guarded (disk.rs:1387-1429); the remaining plain fs calls are reads (symlink_metadata, open_entry, reads_whole) and the tag write outside the loop.
- DiskCache::may_go_on (disk.rs:498): clear_until (Discard), prune (also reached from put when over budget), take_over_old (library's own folder only; unchanged since owner is None).
- Platform uses: whole-repo grep for Guarded, copy_across, may_go_on, move_all/remove_all: no cfg(windows/macos/wasm32) uses; engine's move_to_share copy_across is a different function.

Findings
None that block.

Root cause
The cause was that the ownership proof was taken per pass (first file, then every 256) while the steps that change files inside a pass were plain fs calls nobody asked about, so a folder replaced between two proofs was changed. The commit removes that at the place it lives: Move and Delete can only change a folder through Guarded, which asks the gate right before each create/rename/unlink and refuses from then on, and Discard/prune of a chosen folder ask writable() (owner-file look) before each file. I tried other paths to the same fault (a stale-temp removal, publishing a cross-drive copy, unlinking its source, a shard folder creation, the library-folder cadence in take_over_old) and each is either guarded now or concerns the library's own folder, which keeps main's #3240 cadence by design.

Regression pass (this commit vs eb178b64a)
- Move/Delete of the library's own folder: gate asked per step instead of every 256 files; result differs only when the folder is replaced mid-pass (intended).
- A gate that closes mid-file: stops before the next step of that file (intended); a cross-drive copy refused at publishing leaves its temp file (the cache's own temp shape) and keeps the source; refused at the source unlink leaves source and published copy (a duplicate thumbnail, no loss).
- A listing where every file is skipped as kept: gate never asked (was asked once at n=0); nothing is changed either way.
- Discard of a chosen folder: first file now also looks (was free at done == 0); prune of a chosen folder: one owner-file read per removed file. Library-place passes unchanged.
- Messages: a refused step reports the gate's stop message, not a failure (Err(_) if guarded.closed() is matched before the failure arms in both loops).

Reply text check
The reply to PRRT_kwDOU1ac_M7Jf9ij is true of the code: every change of a Move or Delete goes through Guarded; Discard and prune of a chosen folder look before each file; the new test replaces the old folder, the new folder and the Discard folder between two files and checks the cross-drive publish and source unlink. The changed PR sentence and docs lines (background-tasks.md, whats-new.md) match the code.

Notes
- The copy_across part of the new test counts gate asks (2 then 3) to place the refusal; it will need adjusting if a step is added, but it does test the right steps.
- Prune is not covered by the new test (the code path is the same may_go_on as Discard, which is).
- whats-new.md line 14 is now longer than its neighbours' wrap width (cosmetic).

New issues
- A temp file left by a cross-drive copy refused at publishing stays in the destination folder; a later Delete removes it, a prune was not checked. New in this PR (author listed it), disk.rs:1578-1584. Not data loss.

Checks
Ran: cargo fmt --all --check clean; cargo +stable clippy -p lightcraft-preview --all-targets -D warnings with rustc 1.101.0: clean; lightcraft-preview lib tests 71 passed; revert check (Guarded::ask always yes, may_go_on back to the 256 cadence for chosen): a_folder_replaced_between_two_files_is_not_touched and a_closed_gate_stops_a_move_or_a_delete both fail, restored afterwards; lightcraft-engine lib tests filtered "thumb" at RUST_TEST_THREADS=2: 71 passed.
Not run: engine/ui-egui clippy (no code change there), full suites, cargo xtask ci, wasm check, Windows/macOS builds, the app by hand.
