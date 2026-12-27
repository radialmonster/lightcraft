# PR #6935, step d3 (thumbnail cache folder, issue #903)

Branch: claude/6935-d3
Base: claude/6935-d2 e11e3a007f210c297bd6c30aeb4e084bc59a6e9d (merge base with upstream main: cc863a3bb, no merge of main)
Head: 43913c25ec7bcc9f4b161855eaa41b4f6e38e4cf (one commit on the base)

## Root cause (finding 1 of claude/report-6935-d2-review)
The rule "a chosen folder that is not there is not empty" lived only in DiskCache::size(). Every other place that
lists the folder went through scan(), which lists a missing folder as empty (scan_noting returns an empty list on
NotFound). So clear() stored Some(0) and reported nothing, prune() stored Some(0), and put() could store 0 for a
folder gone between making its shard and counting. Clear Cache then said it succeeded although nothing on the
unplugged drive was deleted, and the 0 stayed until the next forget.

Deeper look: the listing itself could not say "not there", and DiskCache::clear / PreviewCache::clear returned
nothing, so no surface could report it. Both are fixed at that level.

## Neighbour list
DiskCache places that list, count, prune, clear or store a total:
- listed() (new): the one rule. None when the cache is chosen and its folder is missing before or after the listing.
- put (count when the total is unknown): changed, goes through listed(); a folder gone meanwhile skips the write.
- prune: changed, goes through listed(); a missing chosen folder is left as it is, its bytes as known.
- size: changed, goes through listed() (its own check is gone); returns 0 and stores nothing while away.
- clear: changed, goes through listed() and returns false when away; a drive gone while files are removed stores
  "unknown", not 0, and returns false.
- forget, forget_size, known_size, store: not affected, they do not list.
- take_over_old (scan_until): not affected, it runs only on the library's own folder (needs_tidying requires it),
  where a missing folder is empty.
- get's "dropping unreadable" removal: not affected, it does not list (the old follow-up stands).
- Free functions stats / any / thumbnails_until (probe, jobs): not affected, they store no total; move_all and
  remove_all already stop with "is not available any more" when the folder is missing before or after listing.
- PreviewCache::clear: changed, returns the disk's answer (a retired cache owns no folder: true).
Surfaces of Clear Cache (library.clearPreviews):
- Engine command: changed. It clears memory and sources and forgets sizes as before, then returns an error that names
  the folder and says its thumbnails were not deleted.
- GUI: File > Discard Preview Cache and Settings > Clear Cache both run the command through app.run: changed, the
  error goes to the status line and, for this command, to a toast (Settings covers the status bar). The success
  toast stays only for Ok.
- CLI, MCP, control channel: the same command, so the same error (and a non-zero exit from the CLI).
- Web: the wire's cache.clear() ignores the answer; the web has no chosen folder (cfg'd out), so it never returns
  false there.
Other readers of the total:
- library.info `bytes` (d.size()): not affected, 0 while away is not kept (follow-up below for saying "not available").
- Low-disk alert (disk_space.rs, d.size()): not affected, 0 while away is not kept, and a missing chosen folder's
  drive is not read (existing test).
- thumbs_status_job `bytes` (known_size): not affected, still the last known bytes; `available: false` says why.
- Settings "In use": changed (nit 2).
Nit 1 (ShardCheck): move_all and remove_all both changed (one helper, Handled::leave). settle_thumbs_job: unchanged
code; a failure now makes the move incomplete, so prepared sizes are forgotten. Settings: the "left in" hint already
shows on failedCount > 0. The `kept` help text ("a bind mount or a link") is now accurate.
Nit 3: set_hold is used only by preview's own tests and ui-egui's tests/thumbs_folder.rs (grep); engine tests do not
use it.
Undo/redo: Clear Cache is not undoable. Library switch midway: the command uses the cache in use; a retired one says
true. Stopped part way (gate closed): unchanged, see follow-ups.

## What changed
- crates/preview/src/disk.rs: away() + listed(); put, prune, size, clear use listed(); clear() -> bool.
  ShardCheck::check returns Shard { Apart, Shared, Unknown(why) }; an unknown identity (of the old shard or of its
  namesake in the folder in use) is left as it is and counted as a failure with its reason, via Handled::leave.
  set_hold, Hold, the hold field and held() exist only under cfg(any(test, feature = "test-support")); held() is
  an empty function otherwise.
- crates/preview/Cargo.toml: feature `test-support` (as the catalog's `fault-injection`).
  crates/ui-egui/Cargo.toml: dev-dependency on lightcraft-preview with that feature. Release builds don't get it
  (dev-dependency features are not unified into normal builds with resolver 3).
- crates/preview/src/lib.rs: PreviewCache::clear() -> bool.
- crates/engine/src/cmd/library/specs.rs: library.clearPreviews returns the error after clearing what it can.
- crates/ui-egui/src/app.rs: an error from library.clearPreviews is also a toast.
- crates/ui-egui/src/dialogs/settings/performance.rs: the folder probe part of thumb_cache_folder is
  thumbs_location(), run before the "In use" row; the row says "folder not available" when the probe found the folder
  missing, whether its size was known or not.
- docs/whats-new.md, docs/parity-checklist.md (LR-PREF-LOCALSTORAGE): one sentence each.

## Tests and which fail without the change (RUST_TEST_THREADS=2)
- preview clearing_a_missing_chosen_folder_is_said_and_forgets_nothing (new): FAILED with the fix reverted.
- preview a_chosen_folder_gone_while_it_is_listed_is_not_counted (new): FAILED reverted.
- preview a_missing_chosen_folder_is_counted_once_it_is_back (existing): FAILED reverted (its check moved into listed).
- preview a_shard_of_the_same_identity_is_kept_and_an_unknown_one_fails (was ..._or_an_unknown_identity_is_kept;
  now also an unknown identity of the shard in the folder in use, and the failure's text): FAILED with the old rule.
- engine discarding_previews_with_the_chosen_thumbnail_folder_away_says_so (new): FAILED with the command still
  answering ok.
- ui-egui tests::thumbs_folder::settings_says_when_the_chosen_thumbnail_folder_is_away (new): FAILED with each
  half-right version below.
Half-right versions tried, each fails a test:
- listed() without the check after the listing (clear's own end check kept): the gone-while-listed test fails.
- prune() still on scan(): the clearing test fails (known size became 0).
- unknown identity counted as shared (old rule): the shard test fails; only the old shard's identity handled (the
  namesake in the folder in use unknown counted as apart): the shard test fails.
- engine: DiskCache fixed but the command still ok: the engine test fails.
- Settings: "not available" only when the size is not known: the UI test fails; no toast for the error: the UI test
  fails.
After reading my own diff: the library's own missing folder is still empty (existing engine test, "missing" filter);
a chosen folder that is there but empty clears to 0 (in the clearing test); a link to a folder counts as there
(is_dir follows it).

## Checks
- cargo test -p lightcraft-preview --lib: 60 passed (final state).
- cargo test -p lightcraft-engine --lib -- thumb disk_space free_space low_disk preview_cache missing smart
  discarding clear: 347 passed.
- cargo test -p lightcraft-ui-egui --lib -- thumb settings_draws clear_preview settings_says: 223 passed.
- cargo fmt --check on the three crates: clean.
- cargo clippy -p lightcraft-preview -p lightcraft-engine -p lightcraft-ui-egui --all-targets -- -D warnings: only the
  20 known drop_non_drop errors in untouched ui-egui test files (widgets/tests_text_button.rs, icon_button_tests.rs,
  date_picker/interaction_tests.rs, history_sdk_action_tests.rs, point_color_controls_tests.rs). --lib for all three,
  and preview --all-targets alone (without the feature): clean.
- cargo check --target wasm32-unknown-unknown on the three crates: passes; the warnings (1 in preview, 4 in engine, 13 in ui-egui) are the same counts as on the base, none from this change.
- git diff --check: clean.
Not run: the full engine and ui-egui suites, cargo xtask ci, the app by hand, Windows and macOS.
The preview tests were last run after removing an unused helper; the engine and ui-egui test runs were before that
removal (it touched no code they use; cargo check of their tests passed after it).

## Follow-ups
- crates/preview/src/disk.rs clear(): when the write gate is closed (a share mounted over the library, #3240) it
  removes nothing and still answers true, so Clear Cache says it succeeded. Predates the PR.
- crates/engine/src/cmd/library/specs.rs library.info: `bytes` is 0 while a chosen folder is away; it could say not
  available.
- Carried over: prune overwrites a concurrent write's accounting; opening a library retires the cache on the UI
  thread; library.info lists the folder on the command thread; get's dropped entry is not taken off the total;
  library.smartPreviewsLocation changes folders on the window's thread; a status query of
  library.thumbnailCacheLocation over the control channel probes on the UI thread.

## Thread replies (final state)
PRRT_kwDOU1ac_M7JItvt: Fixed: the folder checks run on a worker (Settings and the control channel), the old-folder probe is skipped when existing is given, the old cache is retired off the window's thread, and the reply skips the probe; the cache's size is read without its lock and counted without holding it, so no frame waits on a count or a write stuck on a share, and a control-channel change with wait runs its move on a worker too. Tests hold a write to the old folder, a count and a write in the new cache, and a waited move, and check that frames still return.
PRRT_kwDOU1ac_M7JItvx: Fixed: existing and every refusal come before the folder is made or tagged, and a folder the check made is taken away again when its write test fails or the change is refused later (save failed, session changed), never through a link; the refusals test checks that no folder is left.
PRRT_kwDOU1ac_M7JItv1: Fixed: a folder change now only marks a running free-space read stale and reads the new drive soon (DiskAlertState::folder_changed); raised and pending stay.
PRRT_kwDOU1ac_M7JItv4: Fixed: a drop guard in the worker ends the job as stopped ("ended unexpectedly") if it unwinds without a result, and a waited move that never starts ends its job the same way.
PRRT_kwDOU1ac_M7JItv6: Fixed: an explicit move or discard of a relative folder in use is refused with an error naming it; leave still works.
PRRT_kwDOU1ac_M7JItv7: Fixed: remove_all stops with "is not available any more" when the folder is gone, as move_all does.
PRRT_kwDOU1ac_M7JItv9: Fixed: the label and its measured width go through tr, here and in the smart-previews row.
PRRT_kwDOU1ac_M7JItwA: Fixed: the 2 s between probes now count from the frame the answer landed.
PRRT_kwDOU1ac_M7JK9Sb: Fixed: before a move or delete works on a shard, it compares the shard with the shard of the same name in the folder in use by identity (device and inode on Unix, so a bind mount or a link is seen; the resolved path elsewhere); a shared shard is left as it is and counted as kept, and one whose identity can't be read is left too but counted as a failure with that reason; Settings says thumbnails were left. Tests cover a linked shard on Unix and injected identities on every platform.
REVIEW: The Settings freeze is fixed: changing the folder checks both folders on a worker, skips the old-folder probe when Move/Leave/Delete is given, never waits on a write to either folder (the move or delete retires the old cache first on its own worker, and the size shown is read without the cache's lock), and a waited change from the control channel runs its move on a worker. A chosen folder that is missing is never counted, pruned or cleared as an empty one (one rule in the disk cache): Settings says it is not available, and Discard Preview Cache clears what it can and says the folder's thumbnails were not deleted, in the app, the CLI, MCP and the control channel. A move or delete never touches a shard folder shared with the folder in use, and one it can't identify is left and reported as a failure.

## Corrected PR body paragraphs (final form)
Replace the draft sentence of the earlier round with these two paragraphs, after the description of the Settings row:

"Changing the folder from Settings, or from the app's control channel, checks the old and new folders on a worker.
The window never waits on a write to either folder in flight, and the size Settings shows is read without waiting
on a count or a write, so a sleeping share can't freeze the window. The background move or delete retires the old
cache before it touches a file. A change asked to wait over the control channel runs its move or delete on a worker
and is answered when it ends; the command line and MCP run it in place and answer as before."

"A move or delete never touches a shard folder that is also the folder of that name in the folder in use (a bind
mount or a link, compared by identity). Its thumbnails stay where they are and are reported as kept; a shard whose
identity can't be read is left too and reported as a failure with that reason. While a chosen folder is missing,
the cache never counts, prunes or clears it as an empty folder: Settings shows it as not available, and Discard
Preview Cache clears the previews in memory and reports that the folder's thumbnails were not deleted."

The title is unchanged. What's New gained one sentence (in this commit).
