# PR #6935, step d5 (thumbnail cache folder, issue #903)

Branch: claude/6935-d5
Base: claude/6935-d4 4dd6fde0225f7a8ea49b44ed37a6b528a0d0b8b2 (merge base with upstream main cc863a3bb; no merge of main)
Head: edc20cf63bbb95972f41339f52b8e2a7a1a06205 (one commit on the base)

## Root causes
1. (review finding 1) The rule for a chosen folder was asked once, by the open, of the path as it was then. The
   chosen cache itself (which resumes writing when its folder is there again) never asked it, so a folder missing at
   open that came back inside another library, or a path that later led to another library's folder (another drive
   mounted there), was written, pruned and cleared. Deeper: the cache had no notion of "which folder did I last see
   at this path", so nothing could tell an appearance from the folder it had all along.
2. (finding 2) d4 made "a listing missed something" mean "no total", so with one unlistable shard every put, and
   every library.info `bytes`, listed the whole folder again. The total did two jobs: accounting (put/prune need only
   a floor) and what is shown (must say unknown). Now they are separate: the partial sum is kept for accounting, and a
   `partial` mark makes the shown size unknown.
3. (finding 3) The removal thread did its file system work while holding the pending-removal list's lock, and the
   claim compared names (same_file, a stat) under it; the window's push took the same lock.
4. (finding 4) The status test did not hold the probe, so it could not tell a probe on the frame from one on a worker.

## Neighbour list
Chosen folder rule (one owner now: the chosen DiskCache asks the engine's rule, thumbs_admit -> thumbs_refused):
- DiskCache::look (new): asked by make_shard (every write, replaces its is_dir: one stat either way) and listed()
  (put's first count, prune, size, clear): changed. Identity by device+inode on Unix (resolved path elsewhere); the
  rule is asked when the folder is first seen, after it was seen away, and when its identity changed with no look
  while away; once per appearance (asked under the cache's own lock).
- Reads (get, dims): changed, a refused folder is not read (an atomic, no file system work).
- Library open: changed, attaches the chosen cache and makes its first look; Refused -> reported and detached as in
  d4; Away -> path-only rule as in d4 (a path inside a library is refused at once), else asked when it appears.
- attach_thumb_cache (after a change) and set_cache_mb (set_chosen_disk_cache_bytes): changed, pass the rule.
- Late refusal: take_library_notices (window each frame; CLI/MCP print warnings) drains it once as the same
  ThumbnailFolder warning as at open: changed.
- Session::thumbs_refusal (new: open refusal or the cache's): used by the status probe, the Move/Delete check
  (ThumbsFrom.refused: a late-refused folder's files are never moved or deleted) and the low-disk check: changed.
- Status probe (Settings In use row, control channel, CLI/MCP): changed, the cache in use looks (on the worker),
  and the reply has `reason` when not available.
- Back as a folder of its own: the next look admits it, writes and reads resume; the earlier notice stays in the
  notice list as it does today for a folder that comes back.
- Library's own folder (Place::Library): not affected, look() is Usable without any file system work.
- Web: not affected (no chosen folder; preview/engine/ui-egui wasm check passes).
- prefs.json: not affected; the library's own thumbs written as an absolute path is now the default at open (nit 2).
Partial count (DiskCache total/shown/partial):
- put: changed, a partial first listing is stored as the floor (no listing on later puts, as on main).
- prune: changed, stores what it found with the partial mark.
- size(): changed, returns the stored count (complete or floor) without listing; library.info `bytes` and the
  low-disk worker get the floor, never a listing per call.
- known_size(): changed, None while partial (Settings, status `bytes`); partly_counted() (new) gives the floor;
  Settings In use row says "at least N MB (some of its folders could not be read)".
- clear(): changed only in that a complete clear also clears the mark; an incomplete one forgets the total (one
  listing at the next write), and its report is its own listing's, as in d4.
- forget_size, forget: covered (forget keeps the mark, forget_size clears it).
- take_over_old, stats/any/thumbnails, move_all/remove_all: not affected (no stored total).
Pending removal list (UNMAKING): push (window's thread, thumbs_change_make), removal thread, claim (check worker,
or the CLI/MCP thread): changed; no file system work under the lock; a claim of a folder being removed waits on a
condvar off the window's thread; the d4 retry test (hold before the removal) still passes.
Status-only control request: changed, one look per (library, folder) at a time; later requests wait for it.
Undo/redo: none of these commands are undoable. Library switch midway: the late refusal is per cache; a new
library attaches a new cache (the old one's news is dropped with it); a status waiter is keyed by library.
Stopped part way / failed: a refused folder is never written, so nothing to undo; a failing rule (path cannot be
resolved) falls back to the path as before.

## Answers to the brief
1. Done. Missing at open and back inside another library: not written, reported as at open, status says why, Move
   or Delete refused. There at open, gone, back as another library's folder with no look between: the identity
   changed, the rule is asked again, refused. Back as a normal folder: used again (written and read). Cost on the
   window: none added (reads check an atomic; Settings/status look on their worker; library.info's size() already
   lists the folder, and on a first sight it also asks the rule, path-only).
2. Done. Partial sum for accounting plus a separate mark; known_size unknown, Settings says "at least", Discard's
   report is its own listing's (unlisted counted). Listings counted in a test over 13 puts with one unlistable
   shard: 1, as on main (d4: one per put), for a chosen folder and for the library's own; size() three times: no
   listing.
3. Done. The lock is never held during file system work; the push never waits; a claim of a folder being removed
   waits for that removal (condvar), a claim of another folder does not.
4. Done. The test holds the look in the cache and checks it ran on another thread than the frame's, that 20 frames
   return within the bound with no answer, that a second request shares the look (one task, one look) and that
   both get the answer once it is let go.
5. Nits: What's New fixed ("is refused while thumbnails are being moved into the folder", and the missing folder
   that comes back inside a library); own thumbs as absolute path is the default at open (test added); a running
   status task is reused (test above); the status reply has `reason` (refused or not there).

## Tests and which fail without the change (RUST_TEST_THREADS=2)
New:
- preview a_count_that_missed_a_shard_is_not_made_again_by_every_write (chosen and library folder).
- preview a_chosen_folder_is_asked_about_each_time_it_appears.
- engine a_chosen_thumbnail_folder_is_asked_about_each_time_it_appears (the three cases of the brief).
- engine the_library_s_own_thumbs_named_in_its_prefs_is_its_default.
- engine a_hanging_removal_of_a_made_thumbnail_folder_holds_no_other_change.
Changed: ui-egui a_thumbnail_folder_status_request_looks_at_the_folder_on_a_worker (holds the look; second request);
engine a_retried_thumbnail_folder_... (hold is a struct now, same behaviour).
Reverted and half-right versions run, each FAILED as expected:
- d4's accounting (a partial listing stored as no total): partial-count test FAILED.
- Half-right: partial total kept for writes but size() lists again while partial: FAILED (listing count).
- Half-right: the rule asked again only after the folder was seen away (no identity check): preview look test
  FAILED (another folder at its path with no look between).
- Half-right: refused folder not written but still read: preview look test FAILED.
- Late refusal not reported (engine drain left out): engine appear test FAILED ("said as when it opens").
- d4's removal (file system work with the list's lock held): engine hanging-removal test FAILED (the other change
  waited: Timeout).
- Half-right status: the task looks on a worker but the frame looks too: ui-egui status test FAILED (the look ran on
  the frame's thread).
Not tried as a separate run: the own-thumbs default test without the mapping (the open would report the folder as
"in the LightCraft library", as the d4 review describes); the reuse of the status task alone (the d4 code starts a
second task and fails the one-task assertion by reading).

## After reading my own diff (inputs that now differ from main / from d4)
- Library's own thumbs folder (every user): main stored a short total after a listing that missed something and
  showed it as the size; now the same total is kept and used the same way (same listings as main), but shown as
  unknown / "at least N MB", and status/known_size `bytes` is null. With everything listed: identical to main.
- Library's own thumbs, clear: as d4 (error with counts when not complete; main said success).
- prefs.json naming the library's own thumbs by its absolute path (hand edit): main ignored thumbsDir; d4 refused
  it; now it is the default, as main effectively did. A different spelling of it (link) is the default too.
- Chosen folder present at open and allowed: one stat per write as before (identity instead of is_dir); the rule is
  asked once at open. Missing at open with a path inside a library: refused at open as in d4. Missing at open
  elsewhere: asked when it appears (new).
- Status reply: new `reason` field (null when available).

## Regression pass, whole diff against main (library's own folder first)
- Own folder: put/prune/size listings as main; shown size unknown only after an incomplete listing (wanted, review
  d4 finding 2); clear reports partial work as an error (wanted, item 3 of d3); clear refused while a Move into the
  folder runs (wanted); low-disk check unchanged; reads unchanged (shut is never set for it); library.info `bytes`
  the stored count, as main.
- Opening a library: main never read thumbsDir; now absolute folders outside any library are used, inside one
  refused, relative refused, the own thumbs by path is the default; a missing one is reported and kept memory-only.
- library.clearPreviews from every entry point: as d4.
- DiskCache::chosen (new in this PR): only for chosen folders.
- Settings In use row: "at least" text only when partial; otherwise as d4.
Outside reader's pass: UI-thread work: reads check an atomic; the window's push to the removal list never waits;
the status look is on a worker and shared; library.info size() no longer lists per call (it may ask the rule once at
a first sight of a chosen folder: path-only); Discard from the window lists and deletes there (main's behaviour,
known limit). Success after partial work: none (clear and move as d4). A value saved by one path and used
unchecked by another: the chosen folder is now checked by the cache itself whenever it appears, whoever saved it.
Reply built from current state: the waited reply as d4; the shared status reply is keyed by library and folder.
Delayed cleanup acting on a reused folder: as d4, now without holding the lock. Two background jobs on one folder:
as d4. Fixed waits in tests: the new tests use bounded waits on events; fixed frame counts only assert absence.

## Checks
Run (RUST_TEST_THREADS=2):
- cargo test -p lightcraft-preview --lib: 65 passed (final preview code).
- cargo test -p lightcraft-engine --lib -- thumb discarding clear disk_space missing preview_cache smart: 354 passed,
  at the final head (after the clippy refactor) and before it.
- cargo test -p lightcraft-ui-egui --lib -- thumbs_folder clear_preview settings_draws settings_says thumb_cache:
  19 passed, run before the last change (open_thumb_cache split out of the library open for clippy's complexity
  limit, no change in behaviour; the engine tests above were rerun after it). Not rerun at the final head.
- Mutation and reverted runs listed under Tests: each failed as expected.
- cargo clippy -p lightcraft-preview -p lightcraft-engine -p lightcraft-ui-egui --all-targets -- -D warnings at the
  final head: only the 20 known drop_non_drop errors in untouched ui-egui test files (icon_button_tests.rs 10,
  tests_text_button.rs 7, date_picker/interaction_tests.rs, history_sdk_action_tests.rs,
  point_color_controls_tests.rs); nothing in preview, engine or the files this PR touches. (A first run found the
  library open's cognitive complexity over the limit; fixed by the split above.)
- cargo check --target wasm32-unknown-unknown on the three crates: passes (only existing dead-code warnings);
  run before the clippy split, which touches code compiled on every target the same way.
- cargo fmt --check on the three crates: clean. git diff --check: clean. No CRLF, no other vendors' names added.
Not run: the full engine and ui-egui suites (out of memory here), cargo xtask ci, the app by hand, Windows and macOS.

## Follow-ups (not this PR's code, or out of scope)
- On Windows a folder's identity is its resolved path: another drive mounted at the same path with no look while
  the first was away is not seen as a new appearance (on Unix it is, by device and inode). Mapped drive letters make
  this rare; a volume serial would close it.
- Carried from d4: library.clearPreviews from the menu lists and deletes on the window's thread (main's behaviour);
  opening a library retires the previous cache on the opening thread (main's attach_disk_cache does the same); prune
  overwrites a concurrent write's accounting; get's dropped entry is not taken off the total;
  library.smartPreviewsLocation changes folders on the window's thread.
- Two app instances on one library: the last prefs.json writer wins (main, untouched code).

## Thread replies (final state)
PRRT_kwDOU1ac_M7JORJ8: Fixed: a move that kept thumbnails in a shard shared with the new folder now counts as incomplete, so what was prepared is forgotten and prepared again; shared shards are still left untouched. A test moves with one linked shard and checks it.
PRRT_kwDOU1ac_M7JORJ-: Fixed: a folder made for a refused change is listed as pending removal, and a later change that takes the same folder (same path or same identity) claims it first, so the removal skips it; the claiming change then owns it and takes it away if it is refused too. A claim of a folder whose removal is already working waits for it to end; the list is never locked during file system work, so the window adding a folder never waits on a share. Tests hold the removal before it starts (retry) and while it works (another change goes on).
PRRT_kwDOU1ac_M7JORKA: Fixed: a temp file left because its shard's identity can't be read is recorded as a failure with the reason; it is not counted as a thumbnail or in the progress. Test added.
PRRT_kwDOU1ac_M7JORKE: Fixed: a status-only request from the control channel is answered by a task whose worker looks at the folder (through the cache in use, which also applies the folder rule when the folder has appeared again); the frame builds only the status without file system work. Requests that come while a look runs share it. CLI and MCP run in place. The test holds the look and checks frames go on, unanswered, and that the look ran off the frame.
PRRT_kwDOU1ac_M7JORKI: Fixed: the test now waits for the folder change with a bounded poll (each frame within 5 s, no answer meanwhile); the Settings test's fixed frame count before the probe started is a bounded poll too.
REVIEW d4: Opening a library now applies the same rule as the command (absolute, not in any library's folder), and a saved folder it refuses is reported with why and never used, not even by a cache size change; its files are never moved or deleted, and Use Library Folder works from there. Discard Preview Cache reports success only when every cache file was listed and removed; otherwise it says how many files it deleted, could not delete or could not list, and why it stopped. While thumbnails are being moved into the folder, Discard is refused with what to do. A waited reply is built from the change's own status, never from the library open when the move ends.
REVIEW d5: The rule is now the chosen cache's own and is asked each time its folder appears, not only at open: a folder missing at open that comes back inside another library, or a path that later leads to another library's folder, is not written, read, pruned or cleared, and the library says why as it does at open; back as a folder of its own it is used again. A count that could not list a folder is kept for the cache's accounting, so writes and library.info no longer list the folder again each time, while the shown size says it is not known ("at least N MB"). The pending-removal list is never locked during file system work. The status reply says why a folder is not available.

## PR body (final state)
Title: Choose a folder for the thumbnail cache, per library

Fixes #903

The thumbnail cache can now live outside the library: Settings > Performance > Preview cache > Choose Folder..., saved with the library in prefs.json. This helps when the library is on a network share or a slow disk. Use Library Folder goes back to `thumbs` in the library. Automation, the command line and MCP use `library.thumbnailCacheLocation {path?, reset?, existing?: move|leave|discard, wait?}`; with no `path` or `reset` it reports where the folder is, whether it is available (and if not, why), whether it holds thumbnails, and their size when known. The web version keeps thumbnails in the browser and has no such setting.

Choosing a folder
- Only absolute folders are accepted, never one inside a library's folder (this library's or another's, however it is named), nor one inside the folder in use. The folder in use named another way (a link, `..`, letter case) is recognised as that folder, and the library's own `thumbs` named by its path is the default.
- The new folder is used at once. The thumbnails already cached can be left, or moved or deleted in the background, with a row in the activity stack that can stop it. A shard folder that is also part of the new folder (a link or a mount, compared by identity) is left and reported as kept. What a stopped or failed move does not handle stays in the old folder.
- From Settings and the control channel both folders are checked on a worker, the change is made on the window's thread without waiting for writes in flight, and the old cache is retired by the background job before it touches a file. A change asked to `wait` is answered when its move or delete ends, with that change's own folders, even if another library was opened meanwhile.
- A folder made for a change that is then refused (the preferences could not be saved, the session changed) is taken away again on a thread of its own. A later change that takes the same folder claims it first, so the cleanup never removes a folder in use; the window never waits on that cleanup.

A chosen folder that is missing or not allowed
- A chosen folder is never made by the cache. While it is missing (drive unplugged, share not mounted) thumbnails stay in memory only and nothing is written to the library's drive instead. The library says so when it opens, Settings says "folder not available" on its In use row, and the cache never counts, prunes or clears the missing folder as empty.
- The rule a chosen folder must meet is checked when it is chosen and, by the cache itself, each time the folder appears: when the library opens, when it comes back after being away, and when its path leads to another folder than before. A folder the rule refuses (one edited into prefs.json, copied from another library, or a missing folder that comes back inside a library) is reported with the reason and not used: nothing there is read, written, pruned, moved or deleted, and the status reply says why. A folder that comes back as one of its own is used again.

Discard Preview Cache and the cache's size
- Discard Preview Cache reports success only when every cache file was listed and deleted. Otherwise it says how many files it deleted, could not delete or could not list, and why it stopped (the folder is missing or refused, or the library folder is no longer the one it was opened from). The previews in memory are discarded either way. It is refused, with what to do, while thumbnails are being moved into the folder.
- When a folder of the cache can't be listed, what was found is kept for the cache's own accounting, so writes do not list the folder again each time, but the size is shown as unknown: Settings says "at least N MB".
- The window never waits on the cache's folder: Settings counts it on a worker, and a status request over the control channel looks at it on a worker (requests that come while one look runs share it). The low-disk notice does not measure a folder that is missing or refused.

Tests
Preview, engine and UI tests cover: the rule at choice and at every appearance (missing at open and back inside another library; another library's folder at the same path; back as a folder of its own); prefs.json values the rule refuses; the own folder named by its path; moves and deletes with shared shards, failures, stops and temp files; Discard's report when a file can't be deleted or a folder can't be listed, and its refusal during a move in; a count that misses a folder (listings counted: one, as before this change); the cleanup of a refused change, including a retry and a cleanup that hangs; waited replies when another library opens; frames that keep running while a write, a count, a check or a status look is held.

Checks run: fmt, clippy -D warnings --all-targets (only the known drop_non_drop errors in untouched ui-egui test files), the preview lib tests, the engine and ui-egui thumbnail, clear-cache, settings and disk-space tests, and the wasm check. Not run: the full engine and ui-egui suites, Windows and macOS.

Known limits
- Discard Preview Cache from the window lists and deletes on the window's thread, as it does today for the library's own folder.
- On Windows a folder's identity is its resolved path, so another drive mounted at the same path while nothing looked is not noticed until the folder is seen away (on Linux and macOS it is noticed by device and inode).
- Libraries may share a chosen folder; each keeps to its own size limit, and moving, deleting or discarding there affects all of them.
- Opening a library retires the previous cache on the opening thread, as before.

