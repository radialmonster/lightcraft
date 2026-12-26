# PR #6935, second step (thumbnail cache folder, issue #903)

Branch: claude/6935-d2
Base: claude/6935-d1 59ed338c7dd87f4ce5b465215f57625030aa51d7 (PR head cc6acf394 plus three commits)
Head: e11e3a007f210c297bd6c30aeb4e084bc59a6e9d (one commit on the base)

## What changed, per point of claude/report-6935-d1-review

1. Finding 1 (no frame waits on the DiskCache size lock), crates/preview/src/disk.rs
   - `known_size()` never locks. It reads an AtomicU64 mirror (`shown`, u64::MAX = not known). Every place that
     stores `total` goes through a new `store()`, which also updates the mirror: put, prune, clear, forget,
     forget_size and size.
   - `size()` returns the mirror when known. Otherwise it lists the folder without the lock, then locks only to
     store the count. A `changes` counter is bumped by every store, including forget/forget_size and a stopped
     clear. The count is stored only when nothing changed while it was made and `total` is still unknown;
     otherwise it is returned once and the next look counts again. If a write stored a count meanwhile, that
     count is returned.
   - `put` still holds the lock across its scan and write (the lock serializes the replacement and its
     accounting), but nothing on a frame takes that lock now. Settings' "In use" row and `thumbs_status_job`'s
     `bytes` use `known_size`.
   - Test hook: `DiskCache::set_hold` (doc hidden, set once, never used by the app). It is called after a listing
     ("scan") and inside a write before its file is made ("write"), so a test can hold the cache where a slow
     share would.
2. Finding 2 / maintainer thread PRRT_kwDOU1ac_M7JK9Sb (a shared shard), crates/preview/src/disk.rs
   - New `ShardCheck`, used by both `move_all` (against `to`) and `remove_all` (against `in_use`). Right before
     the first file of each shard is worked on, it compares `folder_id(shard)` with
     `folder_id(in_use/<same name>)`. On Unix the identity is device and inode through links, which sees a bind
     mount and a link either way. Elsewhere it is the canonical path, which sees links and junctions.
   - A shared shard is never touched. Its thumbnails are counted in a new `Handled::kept` and progress moves past
     them. A shard whose identity can't be read counts as shared. No shard of that name in the folder in use, or
     the old shard gone, counts as not shared.
   - The engine reports `kept` in the job JSON and in the `wait` reply. The command help says what it means.
     Settings shows its "left in …" hint when `kept > 0`.
   - Injected identity for tests: a `#[cfg(test)]` thread-local `FOLDER_ID` (per thread, so no race at
     RUST_TEST_THREADS=2).
3. Finding 3 (`wait: true` over the control channel)
   - crates/engine/src/cmd/previews.rs: `thumbs_change_apply` is split.
     - `thumbs_change_make` returns `ThumbsApplied::Made(reply)`, or for a `wait` change with a move or delete,
       `ThumbsApplied::Waiting(ThumbsWork)`.
     - `ThumbsWork::run()` runs the move on any thread. `thumbs_change_ended(s, ended)` settles the job and gives
       the same reply as before (`thumbs_job_reply`, factored out).
     - A `ThumbsWork` dropped unrun ends its job as stopped (a `ThumbsJobEnd` guard), so later changes are never
       refused for it.
     - `thumbs_change_apply` (CLI, MCP, scripts, Settings) is `make` plus running the work in place. Its reply is
       unchanged.
   - crates/ui-egui/src/thumbs_folder.rs: on the control channel a `Waiting` result runs on a worker
     (`tasks::spawn`, `guard::catch`, task "Thumbnail Cache Move"; the activity row is the job's own). The caller
     is answered when the move ends. `done` sits in a slot, so the caller gets exactly one answer, also when no
     worker can be started (then the error says the folder changed but its thumbnails were not moved or deleted).
   - Docs: docs/background-tasks.md row, command help.
4. Nits
   - The folder made by `check_writable` is taken away when the write test fails (thumbs_change_check, `made`).
     Next to it in crates/engine/src/smart.rs, `check_writable` now removes its probe file when it was made but
     could not be written. Otherwise the made folder would not be empty and could not be removed. The same helper
     serves smart previews: there it only stops a stray probe file from being left.
   - `unmake_thumbs_folder` and the new direct undo share `unmake_folder_now`. It does nothing unless
     `symlink_metadata(dir).is_dir()`, so a link put in the folder's place is never followed.
   - "Checking the folders…" is a label with a polite live region (as Denoise's "Checking…" is).
   - The other nits stay as they are (the Quit one, the A→B→A leftover, the three commits).
5. Docs: What's New says a part of the old folder that is also part of the new one is left as it is.

## Tests (new or changed) and which fail without the change

Reverted runs: I undid the production fix (old locking in size/known_size, the shard check disabled, the waited
move run inline on the window's thread) with the tests kept, and built and ran them once.
- preview `the_known_size_never_waits_on_a_count_or_a_write`: holds a count of the folder, then a write inside the
  cache with its lock held, and checks that `known_size` answers within 10 s each time, and that the stored count
  equals the bytes on disk. FAILED reverted.
- preview `a_count_made_while_the_files_changed_is_not_kept`: a count held after listing, then a write and a
  forget_size land, and the stored count must equal the disk. This one passes with the old code (the old size held
  the lock, so the write waited). It targets the new "nothing changed meanwhile" check: with only that check
  disabled it FAILED.
- preview `a_shard_shared_with_the_folder_in_use_is_never_emptied` (Unix: the folder in use's shard is a link to
  the old one): delete and move keep it (`kept` 1) and handle the other shard. FAILED reverted.
- preview `a_shard_of_the_same_or_an_unknown_identity_is_kept` (every platform, injected identities): the same
  identity and an unreadable identity are both kept by delete and move; other identities are handled. FAILED
  reverted.
- preview `a_cache_folder_named_another_way_is_never_emptied`: changed assertion. A destination shard linked back
  into the source used to count as a failure (`failed_count >= 1`); it is now kept (`kept >= 1`), as the finding
  asks. The thumbnail-stays assertion is unchanged. FAILED reverted (on the kept count).
- ui-egui `tests::thumbs_folder::settings_draws_while_the_thumbnail_cache_in_use_is_counted_or_written`: Settings
  ▸ Performance is open while a write into the cache in use is held inside its lock and the Settings probe's count
  is held. 23 frames must each return within 5 s, and the count is right after release. FAILED reverted (a frame
  waited).
- ui-egui `tests::thumbs_folder::a_waited_thumbnail_move_runs_off_the_window`: `{reset, existing: move, wait:
  true}` over the control channel while a write to the old folder is held. 40 frames return within 5 s with no
  answer yet; after release the answer comes with handled >= 1, stopped null, job not running. FAILED reverted (a
  frame waited about 30 s, in retire).
- The nits have no test: the check_writable failure can't be made here (tests run as root), and the link swap and
  the live region were checked by reading.

## Checks
All with RUST_TEST_THREADS=2.
- cargo test -p lightcraft-preview --lib: 58 passed.
- cargo test -p lightcraft-engine --lib -- thumb disk_space free_space low_disk preview_cache missing smart: 291
  passed.
- cargo test -p lightcraft-ui-egui --lib -- thumb settings_draws: 208 passed.
- cargo fmt --check on the three crates: clean (after cargo fmt).
- cargo clippy -p lightcraft-preview -p lightcraft-engine -p lightcraft-ui-egui --lib --tests -- -D warnings: only
  the 20 known drop_non_drop errors in untouched ui-egui test files; nothing in the changed files.
- cargo check --target wasm32-unknown-unknown on the three crates: passes. The warnings are in files and lines
  this change does not touch.
- git diff --check: clean.
Not run: the full engine and ui-egui suites, cargo xtask ci, the app by hand. Windows and macOS were not run;
there the shard identity is the canonical path, covered only by the injected-identity test run here on Linux.

## Thread replies
PRRT_kwDOU1ac_M7JItvt: Fixed: the folder checks run on a worker (Settings and the control channel), the old-folder probe is skipped when existing is given, the old cache is retired off the window's thread, and the reply skips the probe; the cache's size is now read without its lock and counted without holding it, so no frame waits on a count or a write stuck on a share, and a control-channel change with wait runs its move on a worker too. Tests hold a write to the old folder, a count and a write in the new cache, and a waited move, and check that frames still return.
PRRT_kwDOU1ac_M7JItvx: Fixed: existing and every refusal come before the folder is made or tagged, and a folder the check made is taken away again when its write test fails or the change is refused later (save failed, session changed), never through a link; the refusals test checks that no folder is left.
PRRT_kwDOU1ac_M7JItv1: Fixed: a folder change now only marks a running free-space read stale and reads the new drive soon (DiskAlertState::folder_changed); raised and pending stay.
PRRT_kwDOU1ac_M7JItv4: Fixed: a drop guard in the worker ends the job as stopped ("ended unexpectedly") if it unwinds without a result, and a waited move that never starts ends its job the same way.
PRRT_kwDOU1ac_M7JItv6: Fixed: an explicit move or discard of a relative folder in use is refused with an error naming it; leave still works.
PRRT_kwDOU1ac_M7JItv7: Fixed: remove_all stops with "is not available any more" when the folder is gone, as move_all does.
PRRT_kwDOU1ac_M7JItv9: Fixed: the label and its measured width go through tr, here and in the smart-previews row.
PRRT_kwDOU1ac_M7JItwA: Fixed: the 2 s between probes now count from the frame the answer landed.
PRRT_kwDOU1ac_M7JK9Sb: Fixed: before a move or delete works on a shard, it compares the shard with the shard of the same name in the folder in use by identity (device and inode on Unix, so a bind mount or a link is seen; the resolved path elsewhere); a shared shard, or one whose identity can't be read, is left as it is and counted as kept, and Settings says thumbnails were left. Tests cover a linked shard on Unix and injected identities on every platform.
REVIEW: The Settings freeze is fixed: changing the folder checks both folders on a worker, skips the old-folder probe when Move/Leave/Delete is given, never waits on a write to either folder (the move or delete retires the old cache first on its own worker, and the size shown is read without the cache's lock), and a waited change from the control channel runs its move on a worker; regressions hold a write to the old folder, a count and a write in the new cache, and a waited move while frames keep running. A chosen folder that is missing is no longer counted as 0 bytes for good, and a move or delete never touches a shard folder shared with the folder in use.

## Corrected PR body paragraphs
Replace the draft sentence of the last round with these two paragraphs, after the description of the Settings row:

"Changing the folder from Settings, or from the app's control channel, checks the old and new folders on a worker.
The window never waits on a write to either folder in flight, and the size Settings shows is read without waiting
on a count or a write, so a sleeping share can't freeze the window. The background move or delete retires the old
cache before it touches a file. A change asked to wait over the control channel runs its move or delete on a worker
and is answered when it ends; the command line and MCP run it in place and answer as before."

"A move or delete never touches a shard folder that is also the folder of that name in the folder in use (a bind
mount or a link, compared by identity). Its thumbnails stay where they are and are reported as kept."

The title is unchanged. What's New gained one sentence (in this commit).

## Follow-ups
- crates/engine/src/cmd/library/specs.rs:2024: the library stats command calls `d.size()` on the command's
  thread. It no longer waits on the lock, but it still lists a folder whose size is not known yet. Over the
  control channel that is a frame: a library on a sleeping share, after a move (forget_size).
- crates/preview/src/disk.rs `get` (the "dropping unreadable" branch): it removes a damaged entry without taking
  its bytes off `total`, so the stored count stays a little high until the next prune. This predates the PR.
- Carried over: library.smartPreviewsLocation still changes folders on the window's thread from Settings;
  a status query of library.thumbnailCacheLocation over the control channel probes on the UI thread
  (control.rs, thumbs_location_json).
