Reviewed: ba8b491cd5a6597dedc41986af4246175ce458a7
Verdict: CLEAN

Review of pull request #7030 at claude/7030-d9 (merge base with main 076d19650). d8 was reviewed CLEAN; new here are the merge of main (1b5ade7ea) and one small commit (ba8b491cd).

Neighbour list (made before reading the author's report)
- Every op that changes a photo's file or record and that main added or changed: Op::SetDeleted's new deleted_at field (delete_op, the Restore command, import restore_duplicate/restore_regenerated, the new undo inverse that is a Batch [restore, delete] when an undated deleted photo gets a date); physical Duplicate of a photo in Recently Deleted (writes the copy, then AddPhoto with a date); sidecar reloads / Read Metadata from File (reload_ops_held: SetContent, and Relink only when kind or format changes); Synchronize Folder's sidecar step (apply_sidecars); catalog-migration additions.
- Paths that change the catalog without apply_through: direct catalog.apply in non-test code (lib.rs auto versions SetVersions, library.rs keyword split SetKeyword/SetMeta, demo seeding): none touches a file name or a photo's presence.
- The merged commit_batch Ready arm (main's note_orientation beside the PR's written list), Session::new's field list, library open/close (main's preview follow-ups beside the PR's retire), ui-egui and mcp users of SetDeleted.
Compared with the author's list: same places; mine adds the Batch inverse of a dated SetDeleted and the Duplicate command's write-before-commit (see nits).

Merge check
git merge-tree of e01b2edad and 076d19650 compared with 1b5ade7ea: the result differs from the mechanical merge only in the three conflict hunks (commit.rs Ready arm: both sides kept, written.extend then note_orientation; lib.rs end of file: the MoveClaim block plus main's tests_upright module; whats-new.md: both sections) and the four SetDeleted patterns gaining "..". No other line of either side changed.

Findings
None.

Regression pass over the merge (inputs whose result differs from main)
- SetDeleted with any deleted_at (Some or None), deleted true or false: classified exactly as before the merge in move_names and track_cleanup_ownership; the date never changes which names are reserved. Same as d8, intended.
- The new undo inverse Batch [SetDeleted false, SetDeleted true]: move_names and apply_through both walk Batch members; the photo's original name and current file are reserved and the worker hears the id, so its original is kept (a conservative keep, no loss).
- Restore from Recently Deleted (specs.rs Restore, import restores): through commit -> apply_through -> reserve_move_names; unchanged from d8.
- Sidecar reload Relink of a waiting photo (kind/format changed): the worker keeps the original as "relinked": conservative.
- No main path writes, renames or removes a photo's file before its commit without a reservation, except Duplicate (nit 1).
- Everything else main added (preview builds, Upright, sync frames, develop-settings reads) takes neither the claim nor a reservation.

Small commit (ba8b491cd)
- The two doc comments are true: on a refused or failed batch, commit_batch hands placed and written (Copy copies and backups, ReadyFile.written from the transfer and back_up, commit.rs:261-320) to ImportCleanup::not_catalogued (commit.rs:1371), and commit_prepared runs cleanup.job after a failed commit (commit.rs:1107).
- The in-place test now proves the reserved original stays while an unreserved one of the same run is moved; a half-right fix that keeps every original after the first reserved one fails it (the author ran that probe; I did not repeat it). No fixed waits: the holder thread is released by a channel.

Root cause
The newest commits change no behaviour: one merge (mechanical, checked above) and comment/test changes. The cause the pull request treats stays where d8 found it: the comparison and removal of originals run off the window's thread, and library changes and removals are ordered by name reservations in one claim held only for in-memory lookups (lib.rs MoveClaim), with a run on the session's own thread never waiting (MoveThread::Session). I tried to reach the removal of an original through a path main added without a reservation: every main op that changes a photo's file or presence goes through apply_through, which reserves first, and the new SetDeleted date cannot change the classification. No symptom fix found.

Nits
1. cmd/convert.rs:1398-1417 (Duplicate, code on main): the file copy is written before s.commit, which can now be refused ("try again") by apply_through's reservation when a worker is at that instant removing an original whose lower-case file name equals the new "<stem>-copy-N" name; the copy then stays on disk unlisted. No user file is lost or overwritten, the clash is very unlikely, and a retry makes the next -copy-N. Fix if wanted: reserve before the copy, as Convert to DNG does (convert.rs:283-300).

Out-of-scope follow-ups
As in the d8 review (source sidecars without a recheck before unlink; the path-based unlink of #6848), unchanged.

Checks run
- cargo fmt --check (engine, ui-egui): clean.
- cargo clippy -p lightcraft-engine --all-targets -- -D warnings: clean.
- cargo test -p lightcraft-engine --lib with filters tests::import_move, recently_deleted, tests::sync, RUST_TEST_THREADS=2: 163 passed, 1 ignored, 0 failed.
- grep for SetDeleted patterns without the new field across crates and apps (cfg windows/macos/wasm32 code included): none.
- CRLF and other vendors' names in added lines: none.
Not run: ui-egui and mcp tests, the wasm check, the full engine suite, xtask ci, Windows/macOS builds, the desktop app, the revert probe of the strengthened test.
