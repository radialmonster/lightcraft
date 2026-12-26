Reviewed: 3ee9980d2cea3ad664d676d4dcf4bc1fa784ffb5
Verdict: NOT CLEAN

PR #7030 (issue #5353), claude/7030-d3, reviewed against merge base 1052e8cf2. Read most closely: 3ee9980d2 (d3) and 19e1bd87f.

Neighbour list (made before reading the author's report)
- Catalog ops that can take a waiting photo away or give a photo a waiting original: AddPhoto (import, Local browse, redo), RemovePhoto (undo, remove), SetDeleted both ways (delete, restore, undo), SetLocal both ways (promotion), Relink and SetFile (relink, rename, find missing, convert), nested Op::Batch; direct catalog.apply outside apply_through (browse forget_gone, forget_local: Local records only, not relevant).
- The import's own later batches: copies, restores of deleted duplicates (to its copy or to the incoming file), promotions, purges, "already inside the destination" items.
- Other entry points: CLI/MCP commit_prepared (runs the worker inline), library.browse, auto import (waits for app.import), control channel library.import while the UI task runs.
- Library open/close/replace, app quit, task drop, cancel (activity flag vs task flag), poisoned claim, duplicate-cleanup worker sharing the claim.
- Files: copy, backup, sidecars (stem shared with a JPEG), symlinks, hard links, another mount, case-insensitive card, non-Unix FileId (size+mtime; copies keep mtime), ctime on Unix.
- The Trash worker, wasm (worker runs inline).
The author's list covers all of these except the two cases below.

Findings

1. Medium (new rule changes an ordinary case). crates/engine/src/import/commit.rs:1591-1593 with lib.rs:1612-1614. Every restore (SetDeleted false), promotion and non-fresh addition anywhere in the library is reported to the Move worker, and one reported file that cannot be looked at keeps every remaining original of the run ("reported" lives for the whole run). Scenario, reproduced with a scratch engine test: Move of card/a.png and card/b.png committed; the user restores from Recently Deleted any unrelated photo whose file is missing (drive unplugged, file gone); the worker then keeps both originals with "a file another photo in the library was given could not be looked at". Result moved=0 kept=2; expected 2 and 0. On a real card every original after that point stays, so the card is not cleared. Fix: a path whose lookup ends in NotFound leads to no file now, so it cannot be an existing original: treat it as not matching (keep the rule only for other errors such as permission or I/O on an offline share), or keep only originals whose name matches the unreadable path's name. Add the test above.

2. Medium (thread PRRT_kwDOU1ac_M7JHsoQ not settled; d3 widened it). lib.rs:1601-1608, commit.rs:1430-1432 (may_lead_to). Since d3 every Relink while an original waits takes the claim. The import's own later batch restores a deleted duplicate whose file is missing by relinking it to the incoming card file (commit.rs:716), which is not in "placing", so that whole batch now fails with "Try again in a moment" whenever the worker holds the claim; the UI counts all its photos as failed and rolls back their copies (ui-egui task.rs commit_batch Err arm). Reproduced with a scratch test: committed_move, a Copy-imported c.png deleted and its file removed, a later Move batch of card2/c.png with the claim held -> Err. With may_lead_to set back to the by-name rule of 19e1bd87f the same test commits (restored=[3]). The default for deleted duplicates is Restore, so re-importing a card some of whose photos were deleted from disk hits this. docs/whats-new.md ("the import's own later photos, and photos restored to them, go in without waiting") and the PR body's claim that the import's later batches do not fail are then too broad. Fix at the root: the import's own commit must not fail on a transient claim. Either retry try_lock for a bounded short time in the batch commit (the worker holds it only across a few stats and one unlink), or have the UI keep the prepared batch and commit it on a later tick instead of counting it failed. Then the relink can keep taking the claim.

Nits
- library.rs:1741-1745 close_library: when the claim is held it is not marked retired. Another worker that upgraded the old Arc before close (e.g. a duplicate-cleanup job still holding a strong ref) can let a Move worker upgrade and lock it unretired and remove an original after the library closed. Copy is verified and saved, so no loss; a separate AtomicBool retired flag set without the lock would close it.
- The reply line for PRRT_kwDOU1ac_M7JHsoQ says "Done"; given finding 2 it should say the restore-to-incoming-file case still fails the batch.

Reply lines checked against code: PRRT_kwDOU1ac_M7JGWez, PRRT_kwDOU1ac_M7JGWe2 (follow-up, honest), PRRT_kwDOU1ac_M7JGWe4 (true; the residual alias-of-another-name addition race is listed under Not covered), PRRT_kwDOU1ac_M7JGWe7, PRRT_kwDOU1ac_M7JGWe- and PRRT_kwDOU1ac_M7JHsoR are true. PRRT_kwDOU1ac_M7JHsoQ: see finding 2.

Not a finding: auto import can name a pre-existing file as "stored" (watch.rs:142), which "fresh" would treat as new, but auto import never runs while app.import holds a Move task, so no waiting original can be affected.

Out-of-scope follow-ups (already listed by the author)
- Trash worker does not take the claim (commit.rs MoveFiles::run).
- Source sidecars removed without a stamp recheck (import_move.rs finish_sidecars).

Hygiene: no CRLF, no scratch files, no unrelated changes, no other vendors' names in the diff, commit messages or whats-new.

Checks run (container, Linux, RUST_TEST_THREADS=2)
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft-engine --all-targets -- -D warnings: clean.
- cargo test -p lightcraft-engine --lib tests::import_move: 52 passed, 1 ignored.
- Two scratch tests (not pushed) reproducing findings 1 and 2: both fail on the head; finding 2's passes with the d2 relink rule.
Not run: full engine lib suite, ui-egui tests (move_cancel_tests) and clippy, wasm check, engine integration tests, cargo xtask ci, macOS/Windows builds, real FAT/exFAT/network volumes. Did not revert-test the author's d3 tests.
