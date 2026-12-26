# PR #6935 review round d1 (thumbnail cache folder, issue #903)

Branch: claude/6935-d1
Base (PR head): cc6acf3942b3f18d6e3404ea8f25dece0492f945
Head: 59ed338c7dd87f4ce5b465215f57625030aa51d7
Note: the branch has THREE commits on the PR head, not one: 1eba64a33 (the change), d0a34d47a (a two-line fix-up of
the size() change after a disk-space test caught it) and 59ed338c7 (a test made race-free after the revert check). I
pushed the first before the tests ran and did not force-push; squash them if one commit is wanted.

## What changed, per finding

Maintainer P2 / bot 1 (Settings freezes when the folder changes):
- `library.thumbnailCacheLocation` with path/reset is now three parts (crates/engine/src/cmd/previews.rs):
  `thumbs_change_job` reads the request and session with no file-system work; the check it returns does every folder
  look (same-folder test, library/inside-folder refusals, the old-folder probe, check_writable, cache tag, transfer
  gates) on any thread; `thumbs_change_apply` makes the change on the session thread after re-checking that nothing
  changed meanwhile (library, folder in use, setting, a running move).
- The old-folder probe (`disk::any`) runs only when `existing` is not given.
- Apply takes the old cache off the session without retiring it (`MediaCache::unhook_rendered`), so attaching the new
  one waits on no lock. A move or delete retires the old cache on its own worker before it touches a file (so a write
  in flight still lands first and is carried with the rest, and none comes after). Leave and same-folder retire it on a
  short thread.
- Apply's reply skips the synchronous probe; the plain command (CLI, MCP, scripts) still adds it after apply, so its
  reply is unchanged.
- Window: new crates/ui-egui/src/thumbs_folder.rs runs the check on a worker (tasks::spawn, guard::catch) and applies
  it when it ends. Settings' Choose Folder… / Use Library Folder use it, show "Checking the folders…" and keep the
  buttons disabled meanwhile; the control channel routes `library.thumbnailCacheLocation` changes through it
  (control.rs on_worker) and answers when the change is made or refused. An error found by the check is toasted in
  Settings and sent to the control caller; when the caller stopped waiting it is toasted.
- "In use" shows `known_size()` (or "Counting…"); the Settings probe worker counts the cache when it is not known.
- Not changed: saving prefs.json still happens on the UI thread in apply, as every other library preference does (the
  library folder, not the cache folder).

Bot 3 (missing chosen folder counted as 0 for good): `DiskCache::size` does not remember a scan of a chosen folder that
is not there (crates/preview/src/disk.rs). A library's own `thumbs` that does not exist yet is still counted as 0 (it
is made on the first write; the disk-space test relies on that).

Bot 2 (refused change leaves a tagged folder): `existing` is parsed before anything is looked at; availability of the new
place, the library/inside refusals and the "pass existing" refusal all come before check_writable and the tag. A change
refused after the folder was made (prefs.json save failed, or the session changed during the check) removes the tag
and the folder if empty, on a short thread.

Bot 4 (low-disk alert reset): new `DiskAlertState::folder_changed` marks a running read stale and clears `checked_at`,
keeping `raised` and `pending`.

Bot 5 (panicking worker stays running): `ThumbsJobEnd` drop guard in the worker stores "ended unexpectedly" when no
result was stored.

Bot 6 (relative folder from prefs.json): an explicit move or discard of a relative folder in use is refused with an error
naming it; leave still works.

Bot 7 (delete of a gone folder reports a clean finish): `remove_all` stops with "is not available any more" when the
folder is gone after listing, as `move_all` does.

Bot 8 ("(library default)" not translated): goes through `tr` in the thumbnail row and, the same mistake next to it, in
the smart-previews row (both the label and its measured width).

Bot 9 (slow probe restarted at once): the 2 s count from the frame the answer landed (`landed` flag).

Docs: docs/background-tasks.md row; the command's help says a control-channel change answers with available/thumbnails
null.

## Tests (new or extended) and which fail without the change
Run with all production changes reverted to the PR head (tests kept, a no-op ThumbsJobEnd stub for the guard test);
every one failed:
- preview: a_missing_chosen_folder_is_counted_once_it_is_back (bot 3), deleting_from_a_missing_folder_is_not_a_clean_finish (bot 7)
- engine: a_thumbnail_folder_change_waits_for_no_write_in_flight (main finding: the change waited for the held write; it
  also asserts the move carries the late write and that the low-space alert stays, bot 4),
  thumbnails_of_a_relative_folder_are_never_moved_or_deleted (bot 6), a_thumbnail_job_whose_worker_panics_ends (bot 5),
  thumbnail_cache_folder_is_chosen_per_library via thumbnail_cache_refusals (bot 2: "a refused change makes no folder"),
  a_thumbnail_folder_change_that_cannot_be_saved_changes_nothing (bot 2: the folder made for an unsaved change is gone)
- ui-egui: tests::thumbs_folder::the_window_runs_while_the_old_thumbnail_folder_holds_a_write (main finding: a control
  change runs frames and is answered while a write to the old folder is held; then a check error reaches the control
  caller, and is toasted when the caller stopped waiting)
- ui-egui: a_slow_thumbnail_folder_probe_is_not_asked_again_at_once (bot 9) passed in the first revert run because the
  restarted probe finished before the assertion; made it hold the probe, then it fails with only the landed fix
  removed and passes with it.
Not covered by a test: the skipped old-folder probe when existing is given (a few lines, read), the "In use" row using
known_size, and the translation of "(library default)".

## Checks
All with RUST_TEST_THREADS=2.
- cargo test -p lightcraft-preview --lib: 54 passed (before the size() fix-up); after it, the preview tests matching
  thumb/disk_space/free_space/low_disk/preview_cache/missing: 7 passed.
- cargo test -p lightcraft-engine --lib, filters thumb/disk_space/free_space/low_disk/preview_cache/missing: 172 passed
  (the first run, before the fix-up, had disk_space::tests::the_preview_cache_is_counted_off_the_ui_thread failing;
  fixed by d0a34d47a).
- cargo test -p lightcraft-ui-egui --lib -- thumb: 206 passed (final state).
- cargo fmt --check on the three crates: clean.
- cargo clippy -p lightcraft-preview -p lightcraft-engine -p lightcraft-ui-egui --lib --tests -D warnings: engine and
  preview clean; ui-egui lib test fails only with the 20 known drop_non_drop errors in untouched test files, nothing in
  changed files. Clippy ran before the last commit (a test-only change of a few lines).
- cargo check --target wasm32-unknown-unknown -p lightcraft-preview -p lightcraft-engine -p lightcraft-ui-egui: passes;
  only warnings already on the PR head.
Not run: full engine and ui-egui suites (ui-egui full runs out of memory here), cargo xtask ci, the app by hand.

## Thread replies
PRRT_kwDOU1ac_M7JItvt: Fixed: the change's folder checks now run on a worker (Settings and the control channel), the old-folder probe is skipped when existing is given, the old cache is retired off the UI thread (by the move itself before it touches a file), the reply skips the probe, and In use shows known_size; a test holds a write to the old folder while the window changes folders and keeps drawing frames.
PRRT_kwDOU1ac_M7JItvx: Fixed: existing and every refusal come before the folder is made or tagged, and a change refused after that (save failed, session changed) removes the folder it made; the refusals test now checks no folder is left.
PRRT_kwDOU1ac_M7JItv1: Fixed: a folder change now only marks a running free-space read stale and reads the new drive soon (DiskAlertState::folder_changed); raised and pending stay.
PRRT_kwDOU1ac_M7JItv4: Fixed: a drop guard in the worker ends the job as stopped ("ended unexpectedly") if it unwinds without a result.
PRRT_kwDOU1ac_M7JItv6: Fixed: an explicit move or discard of a relative folder in use is refused with an error naming it; leave still works.
PRRT_kwDOU1ac_M7JItv7: Fixed: remove_all stops with "is not available any more" when the folder is gone, as move_all does.
PRRT_kwDOU1ac_M7JItv9: Fixed: the label and its measured width go through tr, here and in the smart-previews row.
PRRT_kwDOU1ac_M7JItwA: Fixed: the 2 s between probes now count from the frame the answer landed.
REVIEW: The Settings freeze is fixed: changing the folder checks both folders on a worker, skips the old-folder probe when Move/Leave/Delete is given, and no longer waits on the retirement lock on the UI thread (the move or delete retires the old cache first on its own worker); errors from the check reach the toast and the control caller, with a regression that holds a write to the old folder while the window changes folders. The missing-folder size count is also fixed (a chosen folder that is not there is not remembered as 0 bytes).

## Follow-ups
- crates/engine/src/cmd/previews.rs thumbs_change_apply: saving prefs.json stays on the UI thread (as for every library preference); a library folder on a sleeping share would still hold that frame.
- crates/ui-egui/src/control.rs: a control status query of library.thumbnailCacheLocation (no path/reset) still runs its probe synchronously on the UI thread (thumbs_location_json); the window's own Settings row uses the worker probe.
- Smart previews location (library.smartPreviewsLocation) still changes folders synchronously from Settings, the same shape of freeze for that folder.

## Draft PR text
No change to the title or What's New is needed. Add to the body, after the description of the Settings row:
"Changing the folder from Settings (or the app's control channel) looks at the old and new folders on a worker and never
waits on a write to the old folder in flight, so a sleeping share can't freeze the window; the background move or
delete retires the old cache first."
