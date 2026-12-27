# 7030-d6 report

Branch: claude/7030-d6, head 5a760706f1e3ed3f43800f7b53cfd340643af3d5, one commit on claude/7030-d5 (base 4876d7f1c73a96ef7be962fa2b1f908903459e82).
PR merge base with upstream main: 1052e8cf2 (main not merged in, as briefed).

## Root cause
Every round found one more command that met the claim because the Move worker held one library-wide mutex from its
last look at the library's changes through the unlink, and any change that might matter (any relink or rename, any
same-named addition, any change to a waiting photo) had to take the same mutex with try_lock. So the claim covered
file system work on a slow drive, and everything that met it had to be refused, held back or waited for; commands that
move files first (rename, move to folder, undo/redo of file moves, convert) were refused only after they moved them.
Deeper: the claim mixed two things, the worker's exclusion window and the duplicate cleanup's main-era lock.

## Design (the brief's preferred one, taken)
- `MoveClaim` (engine lib.rs) holds a mutex over two small count maps, taken only for a few lookups in memory:
  `removing` (the lower-case file names of the originals being removed at this moment) and `reserved` (the names a
  library change under way has reserved). Never held during file system work, so taking it never waits on a drive.
- The worker (import/commit.rs `remove_compared`): compares the copy/backup (stamps) and resolves the original's
  identity with nothing held; reads the change feed; then enters the original's name in `removing` only if no
  reservation names it (else it goes on with the other originals and comes back, sleeping 2 ms between passes when
  every one left waits; on wasm32 it keeps it, the change there is the thread's own); checks `retired`; drains the feed
  again (the changes made before it entered were all reported by then); runs the existing identity/name checks and the
  stamp recheck; unlinks; leaves `removing`.
- A library change reserves, before its first disk action and until its commit or rollback has ended (and its feed
  report is sent), the names it might lead to (`Session::move_names`): the waiting original of a photo it takes away,
  relinks, renames or brings back; the name of the file a photo has now and the one it is given; the file an added
  photo has. A copy the import wrote and the copy of a waiting photo are no one's original (`MoveWaiting::placed`).
  If one of those names is in `removing` it is refused at once ("An import is removing an original file this change
  involves. Try again in a moment."), before anything is done. Every other change goes ahead at once and is reported to
  the worker as before. Nothing is computed while no Move worker is alive.
- Where reserved: `apply_through` (every catalog change), `apply_file_plans` (rename, move to folder; before the
  sidecar repair and the moves), `apply_with_files` (undo/redo; before any folder or file move), `photo.convertToDng`
  (the raws' current names before any DNG is written; the DNGs it writes are marked as new files for its commit),
  `commit_batch` (the import batch, before `prepare_additions` saves anything). The correcting commit after a failed
  move back names only files the reservation already holds, so it can't be refused.
- Not covered, stated: a change that reaches an original through a link of another name, or another mount under
  another file name, is not refused; if it lands between the worker's last look and the unlink it is not seen. The
  stamp recheck and byte comparison still protect the copy (the photo whose file is the original by such a link is the
  one at risk, as listed for additions since d3).

## What went
- Held-back batches (`Waiting`, `try_commit_batch`, `BatchCommit`), the 2 s wait (`CLAIM_WAIT`), `try_commit_prepared`,
  `PreparedCommit`, `HoldingClaim`, `cleanup_claim_held`, `never_wait_for_claim` and the app's setting of it, the claim
  parameter of `run_into`, the sync hold-back (`SyncCommit::apply` returns nothing again, `SyncRun::waiting` gone),
  refusing to open another library (it retires the claim and opens at once), taking back a busy batch's copies outside
  the one refusal left, `MoveWaiting::names`/`may_lead_to`.
- Duplicate cleanup keeps main's behaviour exactly: `cleanup_identity` is main's `Arc<Mutex<()>>` again, with main's
  try_lock in `apply_through` ("Duplicate cleanup is in progress"), main's `RedundantCopy::remove` and no retire; the
  d5 test of a retired duplicate claim went with it. engine sync.rs, ui-egui sync.rs and app.rs are back to main.

## Neighbour list (what uses the claim, the change feed or the waiting set)
- apply_through (every catalog change: commands, CLI, control channel, MCP, sync steps, import batches, undo/redo
  catalog part): changed (reserves; refusal only for a name being removed now; nothing while no Move worker lives).
- Rename Photos, Move to Folder (apply_file_plans), their failed-move corrections (record_file_correction): changed
  (reserved before the sidecar repair and any move; corrections name only reserved files).
- Undo/redo with file moves or a folder rename (apply_with_files): changed (reserved before any move).
- Convert to DNG (cmd/convert.rs): changed (reserved before writing; its new DNGs are no one's original).
- Import batch (commit_batch: window task, CLI, MCP, control channel, autoImportScan, browse, watched folders,
  other-catalog import's normal part, sync import steps): changed (one reservation before saving; on refusal Move
  placements and Copy outputs and backups the batch made are taken back, as a cancel does).
- commit_prepared (headless, control channel on the window thread, sync): changed back to one commit plus the
  batch's own removals run in place (MoveFiles::run; on that thread no reservation can be alive, so it never waits).
- Window import task (ui-egui task.rs): changed (held-back batches gone; Move worker unchanged but for the run_into
  signature); cancel flag, drop flag, panic counting unchanged.
- Synchronize Folder (engine sync.rs, ui-egui sync.rs): back to main; its relink/remove/import steps go through
  apply_through/commit_batch: refused only for a name being removed now (reported as failed "try again").
- Open/close library: changed (retire the Move claim and open/close at once; feeds and waiting set forgotten).
- Duplicate cleanup (RedundantCopy, ImportCleanup::job, cleanup_identity): main's behaviour exactly.
- Trash (move to Trash worker): not affected, because it takes neither claim on main or here; its catalog commit is a
  removal (reserves the original of a waiting photo) and the stamp recheck catches a copy trashed before it.
- Virtual copy, Edit in external editor, Find Missing/Relink, Restore, promote of browsed photos: covered through
  apply_through (relinks and additions reserve their names; a virtual copy of a moved photo names its copy, exempt).
- Web (wasm32): no threads; a Move runs in the tick; a reservation can't be alive then; a waiting original is kept
  rather than slept on (cfg'd).
- Library files, older versions, caches: nothing persisted changes (the claim, feed and set are in memory only).
- Failure part way: a refused change has done nothing; a change that fails after reserving drops the reservation with
  its scope; the worker's panic is caught per original as before (counts kept).

## Tests
New (engine crates/engine/src/tests/import_move.rs unless said):
- only_changes_that_name_the_original_being_removed_are_refused: a real worker held at the unlink of card/a.png (hook
  after every check, removal entered). Refused, with a file system that counts moves (0) and the library's holdings
  and commit count unchanged: undo of a rename that gave another photo the name a.png (undo_step_with), rename of the
  moved photo (apply_rename_with), then through the commands: undo, photo.rename, photo.moveToFolder, a browsed record
  of card/a.png, photo.convertToDng of a raw named A.PNG (no DNG written). Through at once: rename of another photo,
  its undo and redo, move to folder, an import of another folder, a conversion of another raw. After the release
  both originals go.
- a_change_under_way_when_the_worker_reaches_its_original_is_waited_for (the reverse): a file system that starts the
  worker at the rename's first move and lets the move go only once the worker has passed over a.png (a reservation
  names it); the rename commits, the worker comes back, hears of it and keeps a.png; b.png goes.
- a_refused_copy_batch_leaves_no_copies_behind: a Copy batch whose restore names a.png while it is being removed is
  refused, nothing catalogued, the destination empty; after the removal the same import restores and imports.
- tests/sync.rs a_synchronize_waits_for_no_move_worker_and_only_a_step_naming_its_original_is_refused: import, relink
  and remove steps through while a.png is being removed; a relink to a file named a.png refused (failed "Try again"),
  the photo left as it was; through after the release.
- ui-egui move_cancel_tests the_windows_commands_wait_for_no_worker_removing_an_original: app.run("library.import")
  of another folder goes in, of a folder with A.png is refused at once with nothing added; open_library opens.
Rewritten for the new design (same scenarios, the claim replaced by a worker held at its unlink or a reservation):
a_move_worker_removing_an_original_does_not_block_the_next_batch (now also: undo of the import refused, then through),
files_that_change_after_the_comparison_keep_the_original, a_later_batch_that_restores_or_promotes_goes_in_and_keeps_no_original,
a_waiting_original_a_new_photo_refers_to_stays, another_library_opens_while_an_original_is_removed_and_the_rest_stay
(the one under way goes, the other stays), the linked-folder, other-case and other-name relink tests (the last is no
longer refused, the worker still keeps the original), a_later_batch_named_like_an_original_being_removed_goes_in...,
a_virtual_copy_of_a_just_moved_photo_does_not_keep_its_original, a_later_batch_restoring_to_its_own_copy_goes_in...,
a_poisoned_claim_still_lets_the_library_and_the_move_worker_through (poisons the new state mutex).
Removed with the behaviour they tested: held-back batches (engine and ui-egui, five tests), the 2 s wait and give-up,
the window-thread import refusal, the retired duplicate claim, the sync hold-back (engine and ui-egui).

Without the change / half-right runs (one build with the parts switched off at run time, not committed; 58 Move and
sync tests per run; with nothing switched off all pass):
- worker enters an original whatever is reserved: the reverse test, files_that_change_after_the_comparison and the
  virtual-copy test fail (3).
- a change reserves the new name and the original but not the photo's current name: only_changes (the undo of the
  rename to a.png is not refused) and a_refused_copy_batch fail (2).
- names compared case-sensitively: only_changes (the A.PNG conversion), a_name_in_another_case and
  a_missing_file_given_to_another_photo fail (3).
- reservation only at the catalog commit (none before rename/move/undo/convert disk work): only_changes (4 files moved,
  then moved back) and the reverse test fail (2).
- refused batch keeps its copies: a_refused_copy_batch fails (1).
The new tests use the new API (worker hook, MoveClaim::removing), so they do not compile against d5; the switches
above stand for the reverted parts. The ui-egui window test was not run against a revert.

## Checks
Run on the final tree (the last code change, boxing an Err for clippy, was followed by the reruns marked *):
- cargo fmt --all --check: clean.*
- cargo clippy -p lightcraft-engine --all-targets -- -D warnings: clean.*
- cargo clippy -p lightcraft-ui-egui --all-targets -- -D warnings: fails only on clippy::drop_non_drop in untouched test
  files (icon_button_tests.rs, tests_text_button.rs, date_picker/interaction_tests.rs, history_sdk_action_tests.rs,
  point_color_controls_tests.rs; pre-existing, 20 errors); the library and this PR's files are clean.*
- cargo check --target wasm32-unknown-unknown -p lightcraft-engine -p lightcraft-ui-egui: passes; its warnings are in
  files this PR leaves as main has them.*
- Full cargo test -p lightcraft-engine --lib at RUST_TEST_THREADS=2: 4198 passed, 0 failed, 12 ignored (before the
  boxing change); after it, filtered tests::import_move tests::sync import::commit rename cmd::convert: 230 passed.*
- ui-egui lib tests filtered dialogs::import (incl. move_cancel_tests) and tests::sync at RUST_TEST_THREADS=2: 86
  passed.*
- The half-right runs above.
Not run: the full ui-egui suite (runs out of memory here), engine integration tests, cargo xtask ci (layers, assets,
parity), Windows/macOS builds, real FAT/exFAT/network volumes, the desktop app by hand.

## Regression pass (whole PR against main, conditions main already has)
- apply_through, duplicate claim: identical to main (same condition, same try_lock and message).
- apply_through, new reservation: no difference from main while no Move worker is alive (move_names returns nothing).
  With one alive: a change naming (by lower-case file name) the original being removed at that moment is refused;
  all other inputs (edits, removals of other photos, additions of fresh copies or other names, virtual copies of moved
  photos) unchanged.
- commit_batch: no difference without a Move worker. With one: refused only as above; then a Move's placements and the
  batch's Copy outputs and backups are taken back (main took back only Move placements on a failed commit; Copy
  outputs of other failed commits still stay, as on main). A Move's originals are removed by the worker after the
  commit instead of inline (intended, the issue).
- commit_prepared: as main, with the batch's own removals run in place by MoveFiles::run after the commit.
- RedundantCopy, ImportCleanup::job, sync.rs, ui sync.rs, app.rs: identical to main.
- open_library/close_library: a Move worker keeps originals it has not entered (intended); nothing else differs.
- rename/move to folder/undo/redo/convert: refused before work only when a name is being removed now; otherwise no
  difference. Convert's reservation covers only the raws it would convert (a PNG is skipped as on main, not refused).

## Outside reader's pass over my diff
- Work on the UI thread: move_names and the reservation are memory lookups; nothing waits for the worker (the worker
  waits for reservations, on its own thread). A control-channel Move import still compares its originals on the
  window's thread (MoveFiles::run inside commit_prepared), as main compared them there; stated in the PR body.
- Success after partial work: a refused change has done nothing and says "try again"; a refused import batch reports
  an error for the batch, never a success.
- Value saved by one path, used by another: none persisted.
- Reply from current state: none new.
- Delayed cleanup on something reused: a worker's original after a library switch: retired claim, or its Weak gone.
- Two jobs on one folder: two Move workers (window task, control channel) count names in `removing`, so both hold.
- Fixed waits in tests: none; every wait is a channel with a 60 s limit or a poll with a deadline.

## Follow-ups
- A Copy batch refused for another reason (or any failed commit) leaves its copies, as on main (commit.rs commit_batch
  error path after the reservation; import/job.rs Prepared::rollback).
- Source sidecars are compared then removed without a recheck (import_move.rs finish_sidecars), as on main.
- Trash takes no part in the reservation; a copy trashed between the recheck and the unlink is not caught (one trashed
  before is).
- ui-egui clippy --all-targets: drop_non_drop in untouched test files (pre-existing).

## Reply lines (threads/7030.md, written on 759a19987)
PRRT_kwDOU1ac_M7JGWez Done. The original, its copy and its backup are stamped (file identity, size, modification time, plus status change time on Unix or creation time elsewhere) around each comparison and checked again right before the unlink, with the original entered as being removed; any difference keeps the original. Removal is still by path, so this narrows the window rather than closing it.
PRRT_kwDOU1ac_M7JGWe2 Not in this PR. Trash does not take part in the Move's reservations. The recheck keeps the original when the copy was moved to the Trash before it; only the moment between the recheck and the unlink is left. Tracked as a follow-up.
PRRT_kwDOU1ac_M7JGWe4 Done. Additions, relinks, renames, restores and promotions are reported to the Move worker before the change's reservation ends, and the worker compares each reported file with the original by identity (through links) and by file name before every unlink. A change that names the original being removed at that moment (same file name, any folder, any case) is refused before it does anything; one that names it a moment earlier is waited for by the worker, which then hears of it. An addition through a link of another name is not refused; it is caught only if reported before the worker's last look (listed under Not covered).
PRRT_kwDOU1ac_M7JGWe7 Done, differently: opening another library or closing this one never waits. It marks the Move's shared state retired; a worker that enters an original after that keeps it, so nothing is removed for the old library except an original whose removal was already under way at that moment (its checks passed; its photo's record and copy are saved).
PRRT_kwDOU1ac_M7JGWe- Done. The Move worker reads the activity's own cancel flag (and the task's drop flag) before each original and again right before the unlink; a cancel seen in the tick where the import ends still counts as a cancel.
PRRT_kwDOU1ac_M7JHsoQ Done, and the lock is gone: the worker no longer holds anything across file system work. Changes reserve the file names they might lead to, in memory, and are refused only if an original of one of those names is being removed at that very moment; the import's own later batches (fresh copies, restores, promotions) go in at once otherwise, with no held-back batches and no waiting. A batch that is refused takes back what it wrote. Tests: a later batch restoring or promoting while an original is removed, and a Copy batch whose restore names it.
PRRT_kwDOU1ac_M7JHsoR Done, with the same recheck as the first thread: copy and backup identity, size and times are checked right before the unlink. Test files_that_change_after_the_comparison_keep_the_original removes or replaces the copy, removes the backup or replaces the original while the worker waits; each keeps the original.

REVIEW (d2..d6, since 759a19987): The worker now holds no lock across file system work; the window never waits or holds back batches; only a change naming the original being removed at that moment is refused, before it touches the disk (rename, move to folder, undo/redo, convert, import batches, sync steps), and a refused Copy batch leaves no copies; duplicate cleanup is main's again.

## Draft PR
Title: Compare moved originals on a worker, not the UI thread (#5353)

Body:

An import with Move compared each original with its copy (and its backup) on the UI thread before removing it, so large raws on a slow card or a network drive froze the window. The comparison and the removal now run on a background worker after the batch is committed and the library saved.

What the worker does, for each original:
- Compares the copy, and the backup when one was requested, with the original byte for byte. Each file is stamped (identity, size, modification time, plus status change time on Unix or creation time elsewhere) before and after its comparison; a change during it keeps the original.
- Reads the changes the library reported since the commit, and keeps the original if its photo was undone, removed, relinked or renamed, or if another photo was given the same file. "The same file" is decided by file identity (through links), and a file with the original's name counts as the same unless it can be read and differs in size or modification time; so a linked folder, another mount of the same share or a name in another case is caught. A file that is not there counts only by its name; one that cannot be looked at for another reason keeps the original. A virtual copy of the photo itself does not.
- Enters the original as being removed, reads the changes again, and right before the unlink checks the original, copy and backup against their stamps; any difference keeps the original. Removal is by path, so this narrows the window rather than closing it.
- Stops before the next original when the import is cancelled (the activity's own cancel flag), when the library is closed or another one is opened, or when the app quits. Every original that stays is listed in the import report with the reason. If the worker panics, the originals it removed before still count as moved and the rest as kept.

How the worker and the library's changes meet, without waiting for each other:
- They share two small sets, held only for a few lookups in memory, never during file work: the file names (in lower case) of the originals being removed at this moment, and the names that changes under way have reserved.
- A change reserves, before it touches the disk and until it is committed or taken back and reported to the worker, the names it might lead to: the original of a moved photo it removes, relinks, renames or restores, the file a photo has now and the one it is given, the file an added photo has. Copies the import wrote are no one's original. While an original of one of those names is being removed, the change is refused at once ("try again"), before any file is moved or anything is catalogued. This covers rename, move to folder, undo and redo of file moves, Convert to DNG, relinks, restores, imports (including the import's own later batches) and Synchronize Folder's steps. Every other change goes ahead at once.
- The worker passes over an original whose name a change has reserved, does the others, and comes back once that change is done; it then hears of the change before it decides.
- A refused import batch takes back what it wrote, as a cancelled import does: a Move's placed files, a Copy's copies and the backup copies it made.
- Opening another library or closing this one never waits: the worker keeps every original it has not yet entered; one whose removal is already under way at that moment still goes.
- Duplicate cleanup after an import works exactly as before.

Not covered:
- A change that reaches an original through a link of another name, or another mount under another file name, is not refused; if it lands between the worker's last look at the changes and the unlink, it is not seen. The byte comparison and the stamp recheck still protect the copy.
- The Trash worker takes no part; a copy moved to the Trash between the final recheck and the unlink is not caught (one moved earlier is).
- Source sidecars are still compared and then removed without an identity recheck.
- On systems without inode numbers the file identity is size plus modification time, and a file with the original's name, size and modification time counts as the same everywhere, so some originals stay that could have gone.
- On Linux, FAT and exFAT cards get inode numbers when a file is loaded; if the system drops and reloads a card file between its comparison and the recheck, the original is kept as "changed after it was compared".
- An import asked through the control channel still compares its originals on the window's thread, as before.

Tests: engine tests in crates/engine/src/tests/import_move.rs cover the worker on every way out (cancel, changed or missing copy, missing backup, quit, closed session), undo, removal and relink before the worker, another photo relinked or added for an original (directly, through a linked folder, through a link of another name, by a name in another case, and by a file with its name, size and time), missing and unreadable files given to other photos, a virtual copy of a moved photo, files changed after the comparison, a poisoned shared state, and later batches that restore, promote or copy a same-named file while an original is removed. With a real worker held right before an unlink: rename, move to folder, undo and redo, imports and Convert to DNG go through at once unless they name that original, and those that do are refused with no file moved (counted) and nothing catalogued; a refused Copy batch leaves no copies; opening another library goes through and keeps the originals not yet reached. The reverse: a rename under way when the worker reaches the photo's original is waited for, and the original is kept. A sync test covers import, relink and remove steps while an original is removed, and a ui-egui test the control channel's import and opening a library. Each new test was checked against the change with one part left out at a time.

Checks run: cargo fmt; clippy -D warnings --all-targets for lightcraft-engine; clippy -D warnings for the lightcraft-ui-egui library; the full lightcraft-engine lib suite; the ui-egui import dialog and sync tests; cargo check for wasm32 of lightcraft-engine and lightcraft-ui-egui. Not run: the full ui-egui suite, engine integration tests, cargo xtask ci, Windows and macOS builds, and real exFAT, network or slow drives.

Fixes #5353
