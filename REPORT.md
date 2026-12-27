# PR #6935, step d6 (thumbnail cache folder, issue #903)

Branch: claude/6935-d6
Base: claude/6935-d5 edc20cf63bbb95972f41339f52b8e2a7a1a06205 (merge base with upstream main cc863a3bb; no merge of main)
Head: 2fb01c67b12fe27a0233120ec4ec7b213275d86f (one commit on the base)

## Root cause

Symptom (d5 review finding 1): the window's frame waits on a write's look at a chosen folder on a sleeping share.
- Why does the frame wait? take_library_notices -> DiskCache::take_refusal locks `seen` every frame (library.rs:2115,
  notices.rs:77); refused() locks it from the change check and the low-disk check.
- Why is `seen` held long? d5's DiskCache::look stat'ed the folder (dir_id) and ran the rule (thumbs_admit ->
  thumbs_refused: canonicalize plus up to 64 ancestor stats) with `seen` locked (d5 disk.rs:339-365).
- Why was it written that way? The lock was what made "asked once per appearance" true: the one lock both
  serialized the asking and published the answer. One mechanism did two jobs, and one of them (publishing to the
  window) must never wait.
- The same decision was made one round earlier in the pending-removal list (d4 finding 3: file system work under
  UNMAKING, which the window pushed to), fixed there in d5, and made again in look(). What the two rounds have in
  common: a lock the window reads was also used to order file system work. The fix sets the rule, not the place:
  what the window reads about a chosen folder is a small value published under a lock held only to copy it; whoever
  touches the disk works with nothing held, then publishes, and drops its result when the folder or the appearance
  changed meanwhile.
- Other symptoms of the same cause, all gone with it: concurrent thumbnail writers to a chosen folder serialized
  on one stat (review nit 3); refused() from the change check and low-disk check waiting on a hung look; a status
  probe on a worker holding every writer.

Symptom (finding 2): on Windows another drive mounted at the same letter is not seen as a new appearance. Why: the
identity off Unix was only the resolved path, which is the same for both drives (d5 disk.rs:968-979, and folder_id
1115 for the move's shard check). Fix at the identity: FolderId::Path now carries the folder's creation time
(Metadata::created) next to the resolved path, in both dir_id and folder_id. A file system that does not keep a
creation time gives None there, and the path alone tells folders apart, as before.

Design question (the plainer design): the pending-removal list (UNMAKING, claim_unmaking, UNMADE condvar,
UnmakeHold, unmake_thumbs_folder, unmake_folder_now, Session.thumbs_unmake_hold, ThumbsChecked.made/new_dir, the
refused closure) existed only to take away a folder the check made when the change was then refused. It is removed:
such a folder stays, empty and tagged, and the next change that picks it takes it as it is. The check's own failure
(check_writable) no longer removes the folder either. Docs say so (What's New). Nothing else in the PR exists only
to guard another part: the shared status look keeps the window from starting one worker per repeated request; the
partial-count mark serves Settings; the gates serve issue #3240 and the move.

## Every lock in the PR and what runs under it (after this change)
- DiskCache.seen (new in this PR; window takes it each frame via take_refusal, and refused()): held only to read or
  store Seen. No stat, listing, canonicalize, removal or rule call under it. look() stats, unlocks, asks, stats
  again, then stores.
- DiskCache.total (main's): held by a write across its file replacement and, on a first write, its listing (as on
  main). The window does not take it on a frame: known_size/partly_counted read atomics. It is taken on the window
  only by paths that already do file system work there on main: Discard (lists and deletes on the window) and
  library.info's size() (first count lists). Not changed here; follow-up.
- DiskCache.read (main's): a set insert/clone; no file system work.
- ThumbsJob.progress, ThumbsJob.result (new): copies only.
- run_waited's slot (ui-egui, new): taken only on the window thread to take a closure; no file system work.
- UNMAKING and UNMADE: removed.
- No other Mutex, RwLock or Condvar is added by the PR (grep of the diff).

How look() decides now: the folder at the path is stat'ed with no lock; if it differs from the stored one, the
appearance counter moves, the answer is cleared and reads are shut until it is answered. If no answer yet and no look
is asking, this look marks itself as asking and asks the rule with no lock held; other looks meanwhile get
Look::Checking (no write, no listing, no second ask). After the rule, the folder is stat'ed again; the answer is
stored only if the appearance counter is unchanged and the folder is the same; else it is dropped and the next look
asks about the folder there.

## Neighbour list
- make_shard (every write): changed, Checking -> no write.
- listed() (put's first count, prune, size, clear): changed, returns why it did not list; clear says "has just
  appeared and is being checked: try again" for Checking, the refusal for Refused, "not available" for Away.
- get/dims (reads): changed, shut while the appearance is not answered, as well as when refused.
- take_refusal/refused (window, change check, low-disk check, Move/Delete check via thumbs_refusal): changed, never
  wait on the folder.
- Status probe (engine thumbs_status_job, on a worker): changed, Checking -> not available with a reason.
- Library open (open_thumb_cache): covered, a fresh cache has nobody else asking; Checking falls to "not refused".
- attach_thumb_cache, set_chosen_disk_cache_bytes: covered (they make a new cache; same look()).
- Library's own folder: not affected, look() is Usable without any file system work.
- move_all/remove_all shard check (folder_id): changed only off Unix (creation time in the identity).
- Thumbnail folder change: changed, a made folder stays on refusal; no cleanup thread; a retry takes it.
- Status shared by later requests (ui-egui thumbs_folder::status): changed, rebuilt from the session when the look
  ends for the same library and folder (job, bytes as now); the first request's snapshot is used only if another
  library or folder is in use by then, since the look was of that folder.
- CLI/MCP: covered (same engine paths; status in place).
- Web: not affected (no chosen folder; wasm check run).
- Undo/redo: none of these commands are undoable. Library switch midway: a new cache is attached, the old one's
  answer is dropped with it.
- Stopped part way: a look dropped mid-ask stores nothing; the folder is asked about at the next look.

## Changed against d5
Production (non-test): engine previews.rs +14/-140, engine lib.rs -6, preview disk.rs +104/-47, ui-egui
thumbs_folder.rs +16/-5, ui-egui lib.rs and app.rs +2 (cfg), whats-new +2/-1. Whole commit: 10 files changed, 305 insertions(+), 264 deletions(-).

## Tests (RUST_TEST_THREADS=2)
New:
- preview a_look_held_on_a_share_holds_nobody_else: rule held on a writer thread; take_refusal, refused,
  known_size, a second put, look and reads answer within 5 s; no second ask; nothing written or read before the
  answer; refusal told after. FAILS at d5's disk.rs (waited 30 s).
- preview an_answer_for_a_folder_that_changed_while_it_was_asked_is_dropped: counted cache, drive swapped with no
  look between, swapped again while the rule is held; nothing made in the folder now there, which is asked about
  next. FAILS at d5's disk.rs ("written with the answer given for the folder before").
- engine the_library_s_notices_do_not_wait_on_a_look_at_its_thumbnail_folder: Session.take_library_notices while a
  write's rule hangs answers within 5 s, says the refusal after. FAILS at d5's disk.rs (waited 30.0 s).
- engine a_folder_made_for_a_refused_thumbnail_folder_change_stays_and_a_retry_uses_it (replaces the retry test).
Changed:
- ui-egui a_thumbnail_folder_status_request_looks_at_the_folder_on_a_worker: the folder is away while frames run
  and back, with a thumbnail, only while the worker's look is held, so the answer (available and thumbnails true) can
  only be the worker's; and the size is forgotten while held, so the answer must be the status as of its end.
  FAILS with d5's thumbs_folder.rs (bytes of the first request). FAILS with a half-right frame-side probe
  (disk::any on the frame at request time): thumbnails false.
- engine a_thumbnail_folder_change_that_cannot_be_saved_changes_nothing: no longer waits for the made folder to go.
Removed: engine a_hanging_removal_of_a_made_thumbnail_folder_holds_no_other_change and the d5 retry test (their code
is gone).
Half-right versions tried, each FAILED as expected: no re-stat after the rule (changed-folder test); no "someone is
asking" mark (held test: second write asks and hangs); reads not shut before the answer (held test: read a folder
not asked about). What the status test can't see: a frame-side probe whose result is thrown away (only a hook in std
could).
Existing: preview a_chosen_folder_is_asked_about_each_time_it_appears passes (it is also the drive swap on Unix,
and on the Windows CI leg it now passes by creation time: d5 would fail its third ask there by reading).

## After reading my own diff
Rule added: an unanswered appearance gives Checking. Ordinary cases now treated differently from d5: two writers at
the moment a folder appears (the second skips its write instead of waiting; the thumbnail stays in memory and is
written at its next render); a Discard or status request at that same moment says "being checked" instead of
waiting. Against main: none of this code exists on main (chosen folders are new); the library's own folder is
unchanged. A refused change now leaves an empty tagged folder (d5 removed it; main had no such change).

## Checks
Run: cargo test -p lightcraft-preview --lib (67 passed); cargo test -p lightcraft-engine --lib with filters thumb
(67), clear (55), disk_space (11), preview_cache (2), smart (123), plus the new notices test: all passed;
cargo test -p lightcraft-ui-egui --lib with filters thumbs_folder (5), clear_preview (14) passed; settings: 344
passed, 1 failed: tests::paste_feedback::selected_settings_refusal_keeps_choices_and_allows_retry_without_masks
(develop-settings paste of masks; nothing this PR touches); it fails the same way at d5's head edc20cf63 (checked), so it is not this change's. cargo fmt --check: clean. cargo clippy -p lightcraft-preview -p lightcraft-engine -p lightcraft-ui-egui --all-targets -- -D warnings: only the 20 known drop_non_drop errors in untouched ui-egui test files (icon_button_tests 10, tests_text_button 7, date_picker/interaction_tests, history_sdk_action_tests, point_color_controls_tests), nothing in preview, engine or touched files; after the last edit (two cfg attributes) cargo clippy -p lightcraft-ui-egui --lib -D warnings: clean. cargo check --target wasm32-unknown-unknown on the three crates: passes; it showed a dead-code warning for the PR's thumbs_status_waiting field (from d5), now gated to non-wasm like its module (lib.rs, app.rs); rechecked: gone. The ui-egui tests ran before that two-line cfg change (compile-checked after, native and wasm).
cargo check -p lightcraft-preview (lib and tests) --target x86_64-pc-windows-gnu: passes (the creation-time code
compiles; not run on Windows).
Not run: full suites, cargo xtask ci, Windows/macOS test runs, the app by hand.

## Follow-ups
- DiskCache.total is taken on the window by Discard and by library.info's first count (main's design: both do file
  system work there anyway): moving those to workers would leave no lock of the cache on the window at all.
- The Windows file system keeps a deleted folder's creation time for a new one of the same name made within seconds in the same parent
  (tunnelling); a different drive is not affected.
- Carried: two app instances on one library, last prefs.json writer wins (main).

## Thread lines
PRRT_kwDOU1ac_M7JORJ8: Fixed: a move that kept thumbnails in a shard shared with the new folder counts as incomplete, so what was prepared is forgotten and prepared again; shared shards are still left untouched.
PRRT_kwDOU1ac_M7JORJ-: Fixed by removing the cleanup: a folder made for a change that is then refused now stays, empty and tagged as a cache, and a retry takes it as it is. Nothing removes it later, so nothing can take it from under the change that uses it.
PRRT_kwDOU1ac_M7JORKA: Fixed: a temp file left because its shard's identity can't be read is recorded as a failure with the reason and is not counted as a thumbnail.
PRRT_kwDOU1ac_M7JORKE: Fixed: a status-only control request builds the status on the frame without touching the folder and looks at the folder on a worker; requests that come meanwhile share that look and get the status as it is when it ends. The test makes the folder visible only to the worker's look.
PRRT_kwDOU1ac_M7JORKI: Fixed: the test waits for the new folder to be in use with a bounded poll, checking that no answer arrives meanwhile.
PRRT_kwDOU1ac_M7JQZBG: Fixed: as PRRT_kwDOU1ac_M7JORKE (same point): the frame does no file system work for a status request; a worker looks, shared by later requests, each answered with the status as of the look's end.
PRRT_kwDOU1ac_M7JQZBL: Fixed by removing the cleanup, as PRRT_kwDOU1ac_M7JORJ-: a folder made for a refused change stays, empty and tagged; a retry uses it.
PRRT_kwDOU1ac_M7JQZBN: Fixed: as PRRT_kwDOU1ac_M7JORJ8, a move that kept thumbnails in a shared shard counts as incomplete.
PRRT_kwDOU1ac_M7JQZBP: Fixed: as PRRT_kwDOU1ac_M7JORKA, the left temp file is a failure with its reason.
PRRT_kwDOU1ac_M7JQZBR: Fixed: as PRRT_kwDOU1ac_M7JORKI, a bounded poll with no answer meanwhile.
REVIEW d5: The window no longer waits on a look at the chosen folder: the folder is looked at and the rule asked with no lock held, and the answer is published only if the same folder is still there; until then other writes skip the folder and nobody asks twice. On Windows a folder's identity now includes when it was made, so another drive at the same letter is asked about again. The pending-removal list is gone: a folder made for a refused change stays, empty and tagged. A shared status look answers with the status as of its end.

## PR body (final state)
Title: Choose a folder for the thumbnail cache, per library

Fixes #903

The thumbnail cache can now live outside the library: Settings > Performance > Preview cache > Choose Folder..., saved with the library in prefs.json. This helps when the library is on a network share or a slow disk. Use Library Folder goes back to `thumbs` in the library. Automation, the command line and MCP use `library.thumbnailCacheLocation {path?, reset?, existing?: move|leave|discard, wait?}`; with no `path` or `reset` it reports where the folder is, whether it is available (and if not, why), whether it holds thumbnails, and their size when known. The web version keeps thumbnails in the browser and has no such setting.

Choosing a folder
- Only absolute folders are accepted, never one inside a library's folder (this library's or another's, however it is named), nor one inside the folder in use. The folder in use named another way (a link, `..`, letter case) is recognised as that folder, and the library's own `thumbs` named by its path is the default.
- The new folder is used at once. The thumbnails already cached can be left, or moved or deleted in the background, with a row in the activity stack that can stop it. A shard folder that is also part of the new folder (a link or a mount, compared by identity) is left and reported as kept. What a stopped or failed move does not handle stays in the old folder.
- From Settings and the control channel both folders are checked on a worker, the change is made on the window's thread without waiting for writes in flight, and the old cache is retired by the background job before it touches a file. A change asked to `wait` is answered when its move or delete ends, with that change's own folders, even if another library was opened meanwhile.
- A folder made for a change that is then refused (it can't be written, the preferences can't be saved, the session changed) stays, empty and tagged as a cache; the next change that chooses it takes it as it is.

A chosen folder that is missing or not allowed
- A chosen folder is never made by the cache. While it is missing (drive unplugged, share not mounted) thumbnails stay in memory only and nothing is written to the library's drive instead. The library says so when it opens, Settings says "folder not available" on its In use row, and the cache never counts, prunes or clears the missing folder as empty.
- The rule a chosen folder must meet is checked when it is chosen and, by the cache itself, each time the folder appears: when the library opens, when it comes back after being away, and when its path leads to another folder than before (by device and inode on Unix; elsewhere by resolved path and the folder's creation time, so another drive given the same letter counts as another folder). A folder the rule refuses (one edited into prefs.json, copied from another library, or a missing folder that comes back inside a library) is reported with the reason and not used: nothing there is read, written, pruned, moved or deleted, and the status reply says why. A folder that comes back as one of its own is used again.
- The cache looks at the folder and asks the rule with no lock held, then publishes the answer, which is dropped if the folder changed meanwhile. Until the rule has answered for a folder that has just appeared, other writes skip it (the thumbnail stays in memory) and nobody asks twice.

Discard Preview Cache and the cache's size
- Discard Preview Cache reports success only when every cache file was listed and deleted. Otherwise it says how many files it deleted, could not delete or could not list, and why it stopped (the folder is missing, refused or still being checked, or the library folder is no longer the one it was opened from). The previews in memory are discarded either way. It is refused, with what to do, while thumbnails are being moved into the folder.
- When a folder of the cache can't be listed, what was found is kept for the cache's own accounting, so writes do not list the folder again each time, but the size is shown as unknown: Settings says "at least N MB".

The window never waits on the cache's folder
- Settings counts the folder on a worker; a status request over the control channel looks at it on a worker, and requests that come while one look runs share it and get the status as it is when the look ends. The window's notices read only what the cache has published: a look stuck on a sleeping share holds up only its own caller. The low-disk notice does not measure a folder that is missing or refused.

Tests
Preview, engine and UI tests cover: the rule at choice and at every appearance (missing at open and back inside another library; another library's folder at the same path; back as a folder of its own); a look whose rule hangs on a share (the library's notices, reads and other writes go on, nobody asks twice, nothing is written before the answer); a folder swapped while the rule is asked (the answer is dropped); prefs.json values the rule refuses; the own folder named by its path; moves and deletes with shared shards, failures, stops and temp files; Discard's report when a file can't be deleted or a folder can't be listed, and its refusal during a move in; a count that misses a folder (listings counted: one, as before this change); a folder made for a refused change, and its retry; waited replies when another library opens; frames that keep running while a write, a count, a check or a status look is held, with the folder visible only to the worker's look.

Checks run: fmt; clippy -D warnings on preview, engine and ui-egui (clean in the code this change touches; 20 known errors in untouched ui-egui test files, as on the base); the wasm check; preview lib tests; targeted engine and UI tests (thumbnail, clear, disk space, preview cache, smart previews, settings); a Windows type check of the preview crate. Not run: full suites, Windows and macOS test runs.

