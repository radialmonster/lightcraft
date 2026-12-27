# 7030-d7 report

Branch: claude/7030-d7, head 72a7cab3fb979bee49cd836bed8a35a55a074d4c (one commit on claude/7030-d6 5a760706f1e3ed3f43800f7b53cfd340643af3d5).
PR merge base with upstream main: 1052e8cf2 (main not merged in, as briefed).

## Root cause
Symptom (PRRT_kwDOU1ac_M7JQZ4r, PRRT_kwDOU1ac_M7JGWe2): a Move worker unlinks an original while its copy has just gone
to the system Trash, or been erased, so neither is left in place.
- Why can the worker unlink then? Its last look at the change feed and its stamp recheck happen before the unlink
  (import/commit.rs remove_compared: heard.take(), then claim.removing(), then remove_source's changed_since). Anything
  that moves the copy after the recheck and that the worker can't see is missed.
- Why can't it see the Trash? The Trash job moves or erases files first (trash_job.rs work_from_paths, run by
  ResolvedTrashPlan::work_real on a thread or TrashPlan::work inline) and tells the catalog only afterwards
  (TrashWork::finish -> Session::commit). The feed report comes with that commit.
- Why is that not covered by the reservation d6 added? d6's rule is "a change reserves, before its first disk action
  and until its commit is reported, the names it might lead to". d6 applied it at apply_through, apply_file_plans,
  apply_with_files, Convert to DNG and commit_batch, the places that touch files; TrashPlan::new took only its own
  TrashLease (trash_job.rs TrashLease::take: trash_busy), so the Trash was the one change that does disk work before
  its commit without a reservation. The next "why" (why reservations are by name, why the window can't look at the
  drive) leaves this change: that is d6's design.
Other symptoms of the same cause, all through TrashPlan::new and fixed by the one change: Empty Recently Deleted with
files "trash" (cmd/library/specs.rs trash_files), Recently Deleted retryOf erase, the window's Move to Trash and its
later Erase question (ui-egui trash_run.rs start -> TrashPlan::new), headless photo.trashFiles with noTrash "delete".
Rounds: d1..d6 each found one more path where a photo's file changes before the worker hears of it; d6 made one rule
(reserve before the first disk action, release after the report). This round applies that rule to the last path that
does disk work before its commit, and puts the reservation in the object that already lives exactly that long: the
Trash lease (taken in TrashPlan::new, carried through Moved into TrashWork, dropped after the commit or after
Moved::drop puts files back). No new mechanism, flag or wait; the worker side is unchanged.
Simpler design considered: reserve inside work() (shorter hold). Not taken: work_real runs without the session, and
the reservation needs the catalog and the waiting set; TrashPlan::new already holds the lease from the same moment.

## What changed
- trash_job.rs: TrashLease gains `moves: Option<MoveReservation>`; TrashPlan::new sets it with
  Session::reserve_move_photos(named photos) right after taking the lease, before the survey. Err ("An import is
  removing an original file this change involves. Try again in a moment.") while one of those names is being removed
  at that moment: nothing surveyed, moved or catalogued. Otherwise the worker passes over those originals until the
  Trash is committed (feed report sent under apply_through) or its files are put back, then decides with the photo's
  removal in its feed. Memory lookups only: the window never waits.
- lib.rs: doc of reserve_move_photos names the Trash. docs/whats-new.md: the Move entry names moving to the Trash.
- Reserved names: the same as Convert to DNG uses, the photo's current file name (unless it is a copy the import
  wrote) and its waiting original's name.

## Neighbour list (everything that touches a photo's file before the catalog knows, or sends files to the Trash)
- Move Files to Trash, window (ui-egui trash_run.rs start/start_work/received -> TrashPlan::new, work_real,
  finish_trash): changed (reserved in TrashPlan::new, held across survey, work and finish; a library switch puts the
  files back, then the reservation drops).
- photo.trashFiles headless/control channel/MCP (cmd/trash.rs trash_files): changed (same TrashPlan::new).
- Erase on a disk without a Trash (noTrash "delete", retryOf, the window's Erase question): changed (same path;
  tested).
- Empty Recently Deleted with files "trash" (cmd/library/specs.rs:1023): changed (trash_files). Without files: catalog
  only, through apply_through: covered by d6.
- Undo/redo of a Move to Trash (lib.rs trash_step, HistoryFiles): not affected, because its catalog step is applied
  first through apply_with_files (reserved, reported) and the files move only afterwards; the worker has either heard
  the photo leave or the step was refused.
- library.retryTrashRestores (put files back from the Trash): not affected, because it only brings files back.
- Convert to DNG: covered by d6 (reserves; keeps the raw originals, removes only its own failed DNG, convert.rs:672).
- Rename, Move to Folder, undo/redo of file moves, import batches, Synchronize Folder: covered by d6.
- Duplicate cleanup (RedundantCopy::remove): not affected, because it removes only Copy outputs (commit.rs:555 needs
  ready.placed is none); a Move placement that is a duplicate is rolled back before its commit and has no waiting
  original. Main's duplicate claim unchanged.
- Rewriting a photo's file in place (metadata written into the file, external editor saving over it): not affected,
  because the copy's stamp changes and the recheck keeps the original.
- Merge, export, external editor's new file: new files, no one's original (an addition reserves its name, d6).
- Web (wasm32): the Trash is unavailable there (works_here false); nothing to reserve.
- Caches, library files, older versions: nothing persisted; the reservation is in memory.
- Failure part way: refused before the lease is used (the lease drops with the Err); a Trash dropped half way puts the
  files back in Moved::drop before its fields (the reservation) drop.

## Tests (engine crates/engine/src/tests/import_move.rs)
- trash_of_a_photo_whose_original_is_being_removed_is_refused_and_another_goes (trash and erase): worker held right
  before unlinking card/a.png; photo.trashFiles of its photo is refused ("Try again"), no file offered to the Trash,
  copies in place, no commit; an unrelated photo goes to the Trash (or is erased) at once; after the release both
  originals go and the photo can then be trashed.
- a_trash_under_way_when_the_worker_reaches_its_original_is_waited_for (trash and erase): a Trash that starts the
  worker right before it takes out/a.png and takes it once the worker has compared a.png; the worker waits (not at
  its unlink), removes b.png, and after the commit keeps a.png ("removed"); the copy is in the Trash or erased, the
  original stays.
- a_linked_copy_removed_after_the_comparison_keeps_the_original (unix): the d6 recheck with copies placed as hard
  links (asked in PRRT_kwDOU1ac_M7JQZ4V: "cover both link and copy"); passes on d6 as well, it adds coverage.
Without the change (the reservation line removed, same tests): both Trash tests fail. The refusal test: the Trash goes
through while the original is being removed. The reverse test: the worker reaches its unlink while the Trash is under
way (stage Unlink instead of Waiting). In that test the original still survives because the test's hold point sits
before the stamp recheck, which then sees the copy gone; the window between the recheck and the unlink cannot be held
from a test, and the reservation is what closes it.
Half-right versions tried: reservation without the refusal (worker never at unlink while held): covered by the
refusal test; reservation released before the commit: the worker then sees the copy gone by the stamp recheck and
still keeps the original, so the reverse test only partly separates it (reason may read "changed" instead of
"removed"; it asserts "removed", which would fail most runs); erase not covered: both tests run erase too. Reserving
the original only, not the photo's current name: not separated by a test (the current name matters only for a photo
whose file is a backup or a link of the original's name); kept for parity with Convert to DNG.

## Checks
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft-engine --all-targets -- -D warnings: clean.
- cargo test -p lightcraft-engine --lib (RUST_TEST_THREADS=2) filters tests::import_move tests::trash tests::sync
  import::commit: 260 passed, 0 failed, 1 ignored.
- cargo test -p lightcraft-ui-egui --lib (RUST_TEST_THREADS=2) filters dialogs::import tests::trash trash_run
  tests::sync: 113 passed, 0 failed.
- cargo check --target wasm32-unknown-unknown -p lightcraft-engine: passes (warnings only in files this commit
  leaves alone: import/job.rs, devices.rs, disk_space.rs, face_download.rs, preview pool.rs).
Not run: the full engine lib suite, the full ui-egui suite (out of memory here), cargo xtask ci, engine integration
tests, Windows/macOS builds, the desktop app by hand. ui-egui clippy not rerun (no ui-egui change).

## The five other notes of the maintainer, on this head
- PRRT_kwDOU1ac_M7JQZ4V (recheck identities before the unlink, link and copy): settled in d6 (import_move.rs
  Compared::around, remove_source checks changed_since under the entered removal); copy covered by
  files_that_change_after_the_comparison_keep_the_original, link by the new linked test.
- PRRT_kwDOU1ac_M7JQZ4g (Local add of a pending source): settled in d6: an AddPhoto reserves its file name and is
  reported to the worker (lib.rs move_names, track_cleanup_ownership); a_waiting_original_a_new_photo_refers_to_stays,
  and the browsed record refused in only_changes_that_name_the_original_being_removed_are_refused.
- PRRT_kwDOU1ac_M7JQZ4k (later batch restore/promote/purge refused by try_lock): settled in d6: no lock is held across
  file work; such a batch goes in unless it names the original being removed at that moment (then refused before it
  saves anything, its copies taken back); a_later_batch_that_restores_or_promotes_goes_in_and_keeps_no_original,
  a_refused_copy_batch_leaves_no_copies_behind.
- PRRT_kwDOU1ac_M7JQZ4u (cancel reaches the worker only on a tick): settled in d6: ui-egui task.rs `stopped` reads the
  activity's own cancel flag before each original and before the unlink; the_move_worker_stops_on_the_imports_own_cancel.
- PRRT_kwDOU1ac_M7JQZ4w (library switch while an unlink is under way): settled differently in d6, not as asked: the
  switch never waits or is refused; the claim is retired and every original not yet entered stays, but one already
  entered (its checks passed) still goes after the switch. Serializing it (retire under the state lock, refused while
  `removing` is not empty) is possible; left for the maintainer since d6 chose that the switch never fails.

## Thread lines
PRRT_kwDOU1ac_M7JGWez Done in d6: the original, copy and backup are stamped around each comparison and checked again right before the unlink; any difference keeps the original. Removal is by path, so this narrows the window.
PRRT_kwDOU1ac_M7JGWe2 Done: Move Files to Trash now reserves, before it touches a file and until its commit or put-back, the names of its photos' files and waiting originals; it is refused while one is being removed, otherwise the worker waits and then sees the photo leave. Trash and erase both tested.
PRRT_kwDOU1ac_M7JGWe4 Done in d6: additions (Local included) reserve their file name and are reported to the worker, which keeps an original another photo now uses.
PRRT_kwDOU1ac_M7JGWe7 Done differently in d6: opening another library never waits; it retires the claim, and originals not yet entered stay. One whose removal already passed its checks still goes.
PRRT_kwDOU1ac_M7JGWe- Done in d6: the worker reads the activity's own cancel flag before each original and before the unlink.
PRRT_kwDOU1ac_M7JHsoQ Done in d6: no lock across file work; the import's later batches go in at once unless they name the original being removed at that moment.
PRRT_kwDOU1ac_M7JHsoR Done in d6: copy and backup are rechecked right before the unlink (identity, size, times).
PRRT_kwDOU1ac_M7JQZ4V Done in d6, with a hard-link variant of the recheck test added here.
PRRT_kwDOU1ac_M7JQZ4g Done in d6 (see PRRT_kwDOU1ac_M7JGWe4).
PRRT_kwDOU1ac_M7JQZ4k Done in d6 (see PRRT_kwDOU1ac_M7JHsoQ); a refused batch takes back its copies.
PRRT_kwDOU1ac_M7JQZ4r Done here (see PRRT_kwDOU1ac_M7JGWe2).
PRRT_kwDOU1ac_M7JQZ4u Done in d6 (see PRRT_kwDOU1ac_M7JGWe-).
PRRT_kwDOU1ac_M7JQZ4w Partly: the switch never waits; an unlink already past its checks still completes after it. Serializing it would make a switch refusable; left open for a decision.

REVIEW (d7): one change, the Trash job's lease now holds a Move reservation from TrashPlan::new to its commit or put-back; the worker side is unchanged. Check that every Trash entry goes through TrashPlan::new and that Moved::drop puts files back before the lease's fields drop.

## Follow-ups
- Library switch during an unlink already under way (PRRT_kwDOU1ac_M7JQZ4w), as above.
- Source sidecars are compared then removed without a recheck (import_move.rs finish_sidecars), as on main.
- A Trash of a photo whose file reaches the copy through a link of another name is not reserved (same as d6's "Not
  covered").
- ui-egui clippy --all-targets: drop_non_drop in untouched test files (pre-existing, from d6's report).

## Draft PR
Title: Compare moved originals on a worker, not the UI thread (#5353)

Body:
An import with Move compared each original with its copy (and its backup) on the UI thread before removing it, so large raws on a slow card or a network drive froze the window. The comparison and the removal now run on a background worker after each batch is committed and the library saved.

For each original, the worker:
- compares the copy, and the backup when one was requested, byte for byte, and stamps each file (identity, size, times) around the comparison;
- reads the changes the library reported since the commit and keeps the original if its photo was undone, removed, relinked, renamed or moved to the Trash, or if another photo now uses the same file (by file identity through links, or by a file of the same name that can't be told apart);
- marks the original as being removed, reads the changes again, and right before the unlink checks the original, copy and backup against their stamps; any difference keeps it. Removal is by path, so this narrows the window rather than closing it;
- stops before the next original on cancel (the activity's own flag), when the library is closed or another opened, or when the app quits. Every original that stays is listed in the import report with the reason.

How the worker and the library's changes meet without waiting for each other:
- They share two small sets, locked only for lookups in memory, never during file work: the file names (lower case) of the originals being removed right now, and the names that changes under way have reserved.
- A change reserves, before it touches any file and until it is committed (or undone) and reported to the worker, the names it might lead to: the original of a moved photo it removes, relinks, renames, restores or moves to the Trash, the file a photo has now and the one it is given, and the file of an added photo. This covers rename, move to folder, undo/redo of file moves, Convert to DNG, Move Files to Trash (including erasing on disks without a Trash and Empty Recently Deleted), relinks, restores, imports (also the import's own later batches) and Synchronize Folder.
- If one of those names is being removed at that moment, the change is refused at once ("try again in a moment") before anything is done; a refused import batch takes back the copies it wrote. Otherwise it goes ahead at once.
- The worker skips an original whose name is reserved, does the others, and comes back after that change, which it then sees.
- Opening another library or closing this one never waits: originals not yet reached stay.
- Duplicate cleanup after an import works as before.

Not covered:
- A change that reaches an original through a link of another name, or another mount under another name, is not refused; the stamp recheck still protects the copy.
- An original whose removal has already passed its checks when another library is opened still goes.
- Source sidecars are still compared and then removed without an identity recheck.
- Without inode numbers, file identity is size plus modification time, so some originals stay that could have gone. On Linux, FAT/exFAT cards may get new inode numbers if a file is reloaded between comparison and recheck; the original is then kept.
- An import asked through the control channel still compares its originals on the window's thread, as before.

Tests (engine, crates/engine/src/tests/import_move.rs, plus sync and ui-egui import tests): the worker on every way out; undo, removal, relink and addition before the worker, including through a linked folder, a link of another name, another case and a same-named file; files changed or removed after the comparison (copy, hard-linked copy, backup, original); later batches that restore, promote or copy while an original is removed. With a real worker held right before an unlink: rename, move to folder, undo/redo, imports, Convert to DNG and Move Files to Trash (also erase) go through at once unless they name that original, and those that do are refused with no file touched and nothing catalogued; an unrelated photo goes to the Trash at once. The reverse order: a rename or a Trash under way when the worker reaches the photo's original is waited for, and the original is kept. Each new test was checked against the change with its part left out.

Checks run: cargo fmt; clippy -D warnings --all-targets for lightcraft-engine; the lightcraft-engine lib tests for import_move, trash, sync and import::commit; the ui-egui import, trash and sync tests; the wasm32 check. Not run: the full ui-egui suite, engine integration tests, cargo xtask ci, Windows and macOS builds, real exFAT, network or slow drives.

Fixes #5353
