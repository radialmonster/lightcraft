Reviewed: 4876d7f1c73a96ef7be962fa2b1f908903459e82
Verdict: NOT CLEAN

Review of PR #7030 (issue #5353) as a whole at claude/7030-d5, against merge base 1052e8cf2 with upstream main.

Neighbour list (made before reading the author's report)
- Window import task: batches, cancel (x), quit/drop, the Move worker, duplicate cleanup worker, summary toast.
- Control channel / MCP --connect library.import and autoImportScan (run on the window thread), other-catalog import
  (lightroom_job::commit_prepared on the window thread), headless CLI/MCP import, watched-folder import.
- Folder synchronize: its import, relink, remove and sidecar steps; window run and the engine's synchronous run.
- Every other catalog change that now meets the claim: undo/redo of the import, Remove, Trash (incl. erase), Restore,
  promote of browsed photos, virtual copy, Rename Photos, Move to Folder, undo/redo of file moves, Relink/Find Missing,
  Convert to DNG, Edit in external editor.
- Library open/close/switch, app quit, poisoned claim, wasm (no threads).
- Files that change between comparison and unlink (copy, backup, original), other processes, FAT/exFAT/SMB stamps.
The author's list covers the import, sync-import and library paths; it does not cover the file-moving commands
(rename, move to folder, convert) or sync's relink/remove steps, which is where the findings are.

Findings (most severe first)

1. Medium: file-moving commands are refused only after they moved the files, for the whole life of a Move worker.
   crates/engine/src/lib.rs:1617-1624 (track_cleanup_ownership: any Relink/SetFile takes the claim while
   move_waiting.names is non-empty, via MoveWaiting::may_lead_to, import/commit.rs:1580) with lib.rs:1775-1786
   (try_lock, "Try again"). Rename Photos (rename/plan.rs:237-246), Move to Folder (same apply_file_plans),
   undo/redo of a rename (lib.rs:2532-2563, apply_with_files) and Convert to DNG move or write files first and commit
   after. Scenario: a Move import of a large card is removing originals (minutes); the user renames 200 unrelated
   photos; the files are renamed on disk, the commit meets the worker's claim, everything is moved back and the
   user gets "An import is removing files it no longer needs. Try again in a moment." If a move back fails part way,
   the correcting commit (record_file_correction, rename/plan.rs:354) goes through apply_through too, is refused the
   same way, and the library no longer follows the files (photos shown missing). On main this only happened while a
   duplicate cleanup ran; now it is any rename while any original waits (and until every Weak of the claim is gone:
   move_waiting is never pruned as originals finish). Confirmed with a local probe test (not pushed): after
   committed_move, add an unrelated photo other/x.png, hold the claim on the test thread, apply_rename -> Err("An
   import is removing files ... Try again"), x.png back in place.
   Fix at the root: decide the claim before touching the disk. Commands whose ops would take it (rename, move to
   folder, history steps with file moves, convert) take it with try_lock up front and hold it through the disk work
   and the commit (the HoldingClaim / cleanup_claim_held pattern the import already uses), refusing before any move;
   the correction commit must then not need it again. Add a test: rename while the claim is held is refused with no
   file moved (count moves through a MoveFs), and succeeds without waiting when free.

2. Medium: Synchronize Folder's relink and remove steps are refused, not held back, while a worker holds the claim,
   contrary to the PR text. crates/engine/src/sync.rs:1108-1134: SyncStep::Relink commits Relink ops (always need the
   claim while an original waits) and SyncStep::Remove commits SetDeleted (needs it for a waiting photo); both go to
   report.failed with "Try again". Only SyncStep::Import comes back (sync.rs:1091-1097, ui-egui sync.rs poll_run).
   Scenario: a Move import's worker is removing originals; the user synchronizes a folder in which files were moved;
   the frame that meets the claim reports those relinks as failed and the photos stay pointed at the old paths.
   whats-new.md says "Imports and Synchronize Folder never fail for it" and the PR body says the window never fails
   sync for the claim. Fix: hold back Relink and Remove steps the same way as Import steps (try_lock first on
   never_wait_for_claim, return the step), or at least correct the text; add a sync test with a relink step while the
   claim is held.

3. Low: a control-channel Copy import refused for a worker's claim leaves its copies at the destination.
   import/commit.rs:998-1008 (window commit_prepared -> Busy -> Prepared::rollback, which takes back only a Move's
   placements). The refusal on the window thread for a Move worker's claim is new in this PR; a retry copies again
   under new names, so the destination gains orphaned duplicates. The author lists it as a follow-up, but it is
   behaviour the PR adds. Fix: have the Busy path remove the batch's own Copy outputs too (they are new files the
   batch wrote, Prepared knows them), or keep the batch for retry.

Nits
- whats-new.md: "browsing a folder that adds photos asks you to try again": on native, browse goes through the import
  task and waits its turn instead (author's own note); only the web/engine path could refuse, and there the claim is
  never held.
- MoveWaiting (import/commit.rs:1556) is only cleared when every Weak of the claim is gone; names of originals already
  removed or kept keep making same-named restores/additions and every relink take the claim. Pruning per finished
  MoveFiles would shrink findings 1 and 2.
- A control-channel Move import still compares every original on the window thread (finish_prepared ->
  run_into(claim_held = true)), now while holding the claim. Same as main (the copy itself runs there too), so not a
  regression, but the PR title/body say the comparison moved off the UI thread without that exception.

Regression pass (whole diff vs main; inputs whose result differs)
- apply_through claim (lib.rs:1775): now taken for removal/trash/make-local of a photo whose original waits; for any
  Relink/SetFile while any original waits (findings 1, 2); for restore/promote/add of a file named like a waiting
  original (any folder, any case); not taken inside an import batch that holds the claim (before: the batch's own
  restore/promote ops could fail "Duplicate cleanup is in progress"). Message text changed. Unrelated adds, edits,
  removals of other photos: unchanged.
- Poisoned claim: apply_through, RedundantCopy and the Move worker now recover it (before: duplicate kept / error).
- Window import: Move originals removed on a worker after each batch; batches held back while a worker holds the
  claim (in order, taken back on drop); x before the import ends is a cancel (same as main), x after it stops only the
  removals (intended); summary waits for the removals.
- commit_batch headless: waits up to 2 s for the claim, then takes back a Move's placements and fails.
- commit_prepared on the window thread (control channel import, autoImportScan, other-catalog import's normal part):
  refused at once while any worker holds the claim (finding 3 for Copy); its own removals run under its claim.
- open_library refused while a worker holds the claim; close_library and open_library retire the claim; a duplicate
  cleanup or Move worker that takes a retired claim keeps its files (intended).
- Sync: import steps held back on the window (intended); relink/remove steps refused (finding 2); engine synchronous
  run with the flag set reports a held import step as failed.
- Move removal: original, copy and backup stamped around their comparison and rechecked before the unlink (intended,
  answers both recheck threads).
- Trash, Relink/Find Missing, Restore, virtual copy, Edit externally: catalog side unchanged except the claim above.

Reply lines checked
- PRRT_...GWez and ...HsoR (recheck before unlink): true; files_that_change_after_the_comparison_keep_the_original
  covers copy removed, copy replaced, backup removed and original replaced, so a recheck of only one file fails it.
- PRRT_...GWe2 (Trash): reply accurate; the recheck catches a copy trashed before it, leaving only the stat-to-unlink
  gap, no wider than main's compare-then-unlink.
- PRRT_...GWe4 (new references): true for the import and named cases; the claim/feeds design serializes them.
- PRRT_...GWe7 (library switch): true, including the stated exception for a removal already under way.
- PRRT_...GWe- (cancel flag): true (worker reads run.cancel before each original and under the claim).
- PRRT_...JHsoQ (later batches): true for import batches; the general "nothing on the window fails for it" wording
  is not true for sync relinks/removals (finding 2) or file-moving commands (finding 1).
- Bot point 4 (poisoned claim in RedundantCopy): fixed.

Out-of-scope follow-ups (main behaves the same)
- Photos already in the library before a Move that reference the original under another path are not checked by the
  worker (main's synchronous finish did not check either). import/commit.rs MoveFiles::run_into.
- Source sidecars compared then unlinked without a recheck (import_move.rs finish_sidecars), as on main.

Checks run
- cargo fmt --all --check: clean.
- cargo test -p lightcraft-engine --lib at RUST_TEST_THREADS=2, filters tests::import_move tests::sync import::commit:
  137 passed, 0 failed.
- Local probe test for finding 1 (added, run, removed; not pushed).
- cargo test -p lightcraft-ui-egui --lib at RUST_TEST_THREADS=2, filters move_cancel_tests tests::sync: 50 passed, 0 failed.
Not run: clippy, the full engine and ui-egui suites, engine integration tests, wasm check, cargo xtask ci, revert
runs of the author's tests (their report lists them), Windows/macOS, real FAT/exFAT/network volumes, the desktop app.
