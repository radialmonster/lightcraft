# 7030-d1 report

Branch: claude/7030-d1 (head a2f0023912bb9e7b1fc19809da91dffd5bb0c159), one commit on top of PR #7030's head.
Base: 759a1998765df3f3d1027ea2ec4c4717a3a163e8 (PR #7030 head, fix/issue-5353).

## Root causes
- (a) The Move worker compared the original, its copy and its backup, then waited for the library's claim and
  resolved paths before unlinking the original. Nothing was looked at again under the claim, so a copy or backup
  removed or replaced in that gap (another program, or the app's own Trash worker moving the copy), or an original
  replaced, still led to the unlink.
- (b) `task.cancelled |= !finished` dropped a cancel first seen in the tick where the import's runner had already
  stopped (on native the runner usually stops at the cancel, so the next tick sees it end; on wasm `next_batches`
  returns None as soon as the flag is set).
- (c) Once a Move batch was handed on, every Relink, SetFile, RemovePhoto, SetLocal and SetDeleted (any value) took the
  claim with try_lock, so the import's own later batch that restores a deleted duplicate or promotes a browsed photo
  failed (and rolled back its copies) whenever the worker held the claim.
- (d) Additions were never reported to the Move worker, so a photo added for a waiting original (a Local import of
  the card file) lost its file. A library switch only replaced the claim's Arc, so a worker that had already upgraded
  it removed originals after the other library opened. The worker read its own stop flag, which the UI copied from
  the import's cancel flag only on a later tick. The duplicate cleanup still refused a poisoned claim.

## What changed
- import_move.rs: `Stamp` (file identity, size, mtime, and ctime on Unix) and `Compared`. `verify_copy` and the new
  `backup_compared` stamp each file before and after its comparison (a change during the comparison keeps the
  original). `remove_source` takes the `Compared` and, right before `remove_file`, keeps the original if any compared
  file is not the same file any more. Path-based: this narrows the window, it cannot close it.
- commit.rs `MoveFiles::run`: takes `&dyn Fn() -> bool`; resolves the original's canonical path before the claim;
  under the claim it only drains the change feed, and resolves newly named paths with the claim released (looping,
  at most 64 rounds, then keeps the original); then checks, rechecks the files and unlinks under the claim. A claim
  marked retired keeps the original.
- The claim is now `Arc<Mutex<bool>>` (`true` = retired). `open_stores` try_locks it before the switch: busy, the
  switch is refused with "try again in a moment" (the UI never waits for the drive); free, it marks it retired, then
  replaces it.
- lib.rs `track_cleanup_ownership`: the Move claim is taken only for a change that takes a waiting photo away
  (remove, delete, make browsed-only, relink, rename) or points a photo at a waiting original by name (add, relink,
  rename, restore, promote). Every add/relink/rename/restore/promote is still reported to the Move worker, which
  resolves aliases. Restores and promotions of other photos (the import's own later batches) take no claim. Session
  keeps the waiting photos and originals (`MoveWaiting`), cleared with the change feeds.
- RedundantCopy::remove: a poisoned claim is recovered like the other two lock sites; a retired one keeps the copy.
- task.rs: the Move worker reads the import's own cancel flag (plus the drop flag) before each original;
  `task.cancelled` is set for any cancel seen before `cleanup_started`.
- whats-new: the recheck, new references, and "try again" while an original is removed.

## Tests (all with a held claim unless noted)
- files_that_change_after_the_comparison_keep_the_original: copy removed, copy replaced with same bytes, backup
  removed, original replaced, each while the worker waits for the claim. Fails without the recheck.
- a_later_batch_that_restores_or_promotes_commits_while_the_move_worker_holds_the_claim: a later Move batch restores
  a deleted duplicate and an import promotes a browsed photo while the claim is held; the earlier originals still go.
  Fails without the narrowed claim.
- a_waiting_original_a_new_photo_refers_to_stays: a Local import of the waiting original waits while held, then
  commits, and the worker keeps that original. Fails without tracking additions.
- another_library_waits_for_a_held_claim_and_retires_it: the switch is refused while held; a worker that upgraded
  the old claim before the switch keeps both originals. Fails without the retire.
- a_move_worker_removing_an_original_does_not_block_the_next_batch (PR test, updated): undoing an unrelated addition
  no longer waits; undoing the Move batch still does.
- ui-egui move_cancel_tests::the_move_worker_stops_on_the_imports_own_cancel (no claim: the UI crate cannot reach it)
  and ::a_cancel_seen_in_the_tick_the_import_ends_is_a_cancel (no claim: (b) does not involve it). Both fail
  without their fixes.
- Each of the six new tests was run with its fix reverted and failed; all pass with it.
- Poisoned duplicate-cleanup claim: one-line change checked by reading, no dedicated test (building a duplicate
  cleanup with a poisoned claim needs a Convert-to-DNG duplicate fixture).

## Checks
- Ran: cargo fmt; cargo clippy -p lightcraft-engine -p lightcraft-ui-egui --all-targets -D warnings (engine clean;
  ui-egui lib-test target has 20 errors, all `drop` of a closure in five test files this change does not touch:
  point_color_controls_tests.rs, history_sdk_action_tests.rs, date_picker/interaction_tests.rs,
  icon_button_tests.rs, tests_text_button.rs, under rustc 1.98.1; not compared with main);
  cargo test -p lightcraft-engine --lib tests::import_move (43 passed, 1 ignored); cargo test -p lightcraft-ui-egui
  --lib move_cancel_tests kept_profile_tests (5 passed); full cargo test -p lightcraft-engine --lib (4183 passed,
  12 ignored); cargo check --target wasm32-unknown-unknown -p lightcraft-engine -p lightcraft-ui-egui
  -p lightcraft-web (passes; its warnings are all in files this change does not touch).
- Not run: the full ui-egui suite (out of memory here), engine integration tests, cargo xtask ci, layers/assets/parity, Windows (the non-Unix Stamp path
  compiles only through cfg reading, not a Windows build), and the desktop app on a slow drive.

## Uncertain, the original stays
- A relink or addition that names a waiting original through an alias (symlink, other mount, different case on a
  case-sensitive volume) is not caught on the UI side, so it takes no claim. It is still reported; if it lands between
  the worker's last drain and its unlink, the original can go. Any other gap keeps the original.
- The recheck is path-based: a swap after the recheck and before the unlink is not caught.

## Follow-ups
- Trash thread (commit.rs:1435): Trash still does not take the claim. With the recheck, a copy moved to the Trash
  before the recheck now keeps the original; only the window between recheck and unlink remains.
- Source sidecars: finish_sidecars (import_move.rs) still compares then unlinks with no identity recheck.
- A purge of a waiting photo in a later batch (on_deleted Fresh after the person deleted it mid-import) still takes
  the claim and can fail with "try again".

## Draft PR (update for #7030)
Title: Compare moved originals on a worker, not the UI thread (#5353)

Body addition:
Review follow-ups:
- Right before an original is removed, its copy, its backup and the original itself are checked again under the
  claim: each must be the same file with the same size and times as when it was compared, otherwise the original
  stays. This narrows the window, it cannot close it, since removal is by path.
- A cancel seen in the tick the import ends is reported as a cancel. The Move worker reads the import's own cancel
  flag before each original.
- Only changes that take a waiting photo away, or point a photo at a waiting original by name, wait for the claim.
  The import's later batches that restore or promote photos no longer fail while an original is removed. Adding a
  photo for a waiting original (a Local import) waits and then keeps that original.
- Opening another library while an original is being removed is refused with "try again", instead of waiting for the
  drive. A worker that already held on to the old library's claim keeps its originals.
- The duplicate cleanup recovers a poisoned claim like the other lock sites.
Not covered: aliases of an original that the UI cannot see without touching the drive; the Trash worker still does
not take the claim (the recheck catches a copy it moved before the check); source sidecars are still compared then
removed without a recheck.

Fixes #5353
