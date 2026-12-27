# PR #6935, step d8 (thumbnail cache folder per library, issue #903)

Branch: claude/6935-d8
Base: claude/6935-d7 7dfaea03377038344c230e8822a815ddf1c5c9f6
Merge: e50c40a56 (upstream main d646a0da8 merged as its own commit). Conflicts: docs/parity-checklist.md (history table: both rows kept) and docs/whats-new.md (both sections kept, ours first). No catalog format, look version or render cache number is touched by this pull request.
Head: f4950bf81bd152af5686c3abc1ed22b438eb7b62 (two commits on the merge: 910441b54, the fix, pushed as soon as it compiled; then f4950bf81, a race that fix brought in and the tests found: a library switch has to stop a running move itself now that the old cache is retired off the opening thread, see F1. The brief asked for one; no force-push is allowed.)

## Root cause

Symptoms (review of d7):
- F1: opening or switching a library looked at its chosen folder on the calling thread (open_thumb_cache's d.look() and the prefs read's same_file), so a sleeping share froze the window.
- F2: a pending claim marked, tagged and filled whatever unmarked folder later appeared at the chosen path.
- F4: Discard of a chosen folder and a change's Move could run on one folder at once.
- F5: Discard for a library without a chosen folder could now fail.

Why, step by step (F1, the third round that finds a chosen folder touched on the window's thread):
- d7 library.rs:985 open_thumb_cache attached the cache and called d.look() in place, because it had to put a notice into the warnings the open returns (LoadReport, library.rs:1517 `.chain(thumbs_notice)`).
- Why a look at open at all: a chosen folder's state reached the person through two channels: the open's own warnings (needs an answer now) and the late notice of take_library_notices (d7 library.rs:2381), which carried only refusals, not "away". So the open had to look itself to say "away".
- And d7 media/cache.rs:152/165 attach_*_disk_cache retired the cache in use in place: retire() takes the generation write lock, which waits for writes in flight. With a chosen folder on a share that is the same wait, on the same thread, at every open, switch and change; the change path had worked round it alone (unhook_rendered + retire_later), the open and switch had not. Not reported yet, same cause.
- The decision in the code: there was no single owner of "who looks at a chosen folder, and when". Each caller that replaced the cache or wanted an answer did its own file work where it ran. Every round found one more such caller.
Fix at that point: MediaCache::replace_rendered (media/cache.rs) is now the one place a rendered cache is attached; when the old or the new cache keeps a chosen folder it retires the old one and makes the new one's first look on a thread of its own (between two caches of the library's own folder it is as on main). The new cache starts shut. Whatever any look finds (Away or Refused) is published once by the cache (DiskCache::take_notice, replacing take_refusal) and said by take_library_notices, the one channel; the open adds nothing to its warnings for the folder. So the open, the switch, a change, set_cache_mb and Discard cannot wait on the folder: none of them looks. The prefs read compares the own `thumbs` as text only (another spelling of it has no owner file and is refused by the look).
Other symptoms of the same cause, now removed: the switch waiting for writes in flight to the old chosen folder; refresh_preview_sizes at open (prep.rs:984) deciding on header reads of a chosen folder: it now waits (DiskCache::readable) until the folder is proven, and reads nothing while shut.

F2: the claim was a flag about a path (d7 disk.rs Owner.claim AtomicU8), consumed only when the mark was written, so any later look at any folder at that path could write it. The rule in one place now: a Claim (disk.rs) holds the identity and creation time of the folder the change checked (taken by the check, on its worker), is shared by the caches of that folder (Claimed, so Discard's fresh cache takes it over instead of a finish_claim), and is made or dropped by the first look, whatever it finds. Writing the mark at acceptance instead was not possible without file work on the window's thread (acceptance, the prefs save, is on the session's thread), and a worker started there would race the cache's own first look; the first look already runs on a worker, so the claim is made there.

F4: two job mechanisms: ThumbsJob for a change, a window task for Discard; each refused only its own kind. Now Discard of a chosen folder is a ThumbsJob (action "clear") and one rule, thumbs_busy, is asked by the change (at its start and again when made), by Discard, and is what Settings' status shows.

F5: d7 made DiskCache::clear report, and clear_previews_job turned an incomplete clear into an error for every folder. The library's own folder is cleared in place and answered as on main again.

Third round: d6 and d7 each found one more path that touched a chosen folder without asking or on the window's thread; they changed the paths. This change removes the reason a path would look (one attach point that never looks on the caller's thread, one channel for what a look finds) instead of moving another call.

## Neighbour list (every use of a chosen path or of the cache attach, with its thread)
- Session::open_library / switch (session thread): prefs read, text comparison only (changed); attach via replace_rendered, no file work (changed); tidy: needs_tidying is false for a chosen cache before any file call (covered); refresh_preview_sizes waits for readable() (changed); leave_thumbs_job stops a running move of the library before (changed).
- set_cache_mb -> set_chosen_disk_cache_bytes (session thread): set_budget, or attach (no file work) (covered).
- fit_disk_cache, take_library_notices, library.info (known_size), ui.inspect perf (atomics): no file work (covered).
- check_disk_space: its read and look on a worker (not affected).
- library.thumbnailCacheLocation: status on the caller (CLI/MCP in place; window: probe on a worker, one per request now); change: check on a worker, make on the session thread without file work (changed: attach does the retire and look).
- library.clearPreviews: memory now, deletion as a ThumbsJob on a worker (window) or in place (CLI/MCP); own folder in place as main (changed).
- Settings > Performance: known_size on the frame, probe on a worker every 2 s (covered; "at least" text removed).
- Render workers' get/put/dims: shut until proven (covered).
- Loupe: Session::view_render_kept reads a file header through dims each frame, on the frame, for whatever folder the cache uses (main does the same for the library's own folder): follow-up below.
- Web/wasm: no chosen folder; attach_thumb_cache and thumbs_busy are cfg'd off; replace_rendered never spawns there (both caches are the library's or memory). Not affected.
- Windows/macOS: Claim identity uses folder_id (dev/ino on Unix, canonical path elsewhere) plus creation time, which Windows and macOS keep, so a drive swapped at the same letter differs. Searched all uses of the changed items (attach_chosen_disk_cache, attach_thumb_cache, DiskCache::chosen/claim/finish_claim/refused/take_refusal/partly_counted, unhook_rendered, ThumbsApplied/ThumbsWork/thumbs_change_ended, ThumbsJob fields) across the repo incl. cfg(windows), cfg(target_os = "macos") and wasm code: only the places changed here.

## What changed
- preview/disk.rs: Claim + Claimed (identity-bound, one-shot, shared); look() publishes Away and Refused once (take_notice); readable(), is_chosen(), with_claim(), claimed(); removed claim(), finish_claim(), refused(), take_refusal(), partial/partly_counted/store_listed, Listing::complete; the transfer's gate is looked at before the first file and every 256 files; test hook hold_caches_of, has_looked (test-support only).
- engine/media/cache.rs: replace_rendered (the one attach point); attach_chosen_disk_cache takes the claim; unhook_rendered removed.
- engine/library.rs: open attaches without looking, prefs compared as text, open_thumb_cache removed; take_library_notices says Away and Refused; attach_thumb_cache takes a claim.
- engine/cmd/previews.rs: thumbs_busy (one rule), Discard of a chosen folder as a ThumbsJob, own folder as main; the check takes the Claim; make_change (window: never waits; CLI/MCP: wait in place); ThumbsApplied/ThumbsWork/ThumbsEnded/thumbs_change_ended/retire_later/thumbs_moving_in removed; a job never started still ends (guard made before the closure); leave_thumbs_job; command help text (F3).
- engine/prep.rs: refresh_preview_sizes waits for a readable cache.
- ui-egui: thumbs_folder.rs without the waited reply and the shared status look; app/lib without thumbs_status_waiting; Settings: hint text (F3), no "at least".
- docs: What's New, background-tasks, parity row.

Removed, as the review listed:
- partial-count machinery: gone (no rule needs it; a count that missed a shard is kept, as on main).
- reporting for the library's own folder: gone (F5).
- shared status look: gone (one worker per request).
- waited reply from the control channel: gone (no maintainer thread asked for it; the threads on the waited test were about its fixed frame count). `wait` still holds the answer from the CLI and MCP.
- DiskCache::refused: gone.
- smart.rs check_writable's change: kept, because the refusal says a folder made for a change "is left as it is, empty"; a probe left behind after a failed write would make that false.
- owner-file check per file in the job: now every 256 files (first file included).
- engine tests' set-up: the new tests share one fixture (Thumbs in tests/import.rs, with notices_once_looked); the older tests keep thumbs_session, which Thumbs uses.

Lines (crates, numstat, "tests" in the path counted as test): this step +413 / -474 non-test, +267 / -186 test. Pull request against main: before (d7) non-test +2835 -91, test +2287 -3; after (d8) non-test +2774 -91, test +2368 -3.

## Tests (run on this head) and which fail without the change
- preview a_claim_is_for_the_folder_that_was_checked (the review's F2 probe, both ways: away at the first look then the same folder back; another folder at the path before the first look): fails with the identity check removed (line 1956, the other folder is marked) and with the claim kept on an Away look, d7's rule (line 1946).
- preview caches_of_one_folder_share_its_claim; a_chosen_folder_is_used_only_while_it_is_proven_ours (now also: away is told once); a_closed_gate_stops_a_move_or_a_delete (fails with the gate asked at every file: asked 515 times, 1 moved).
- engine opening_a_library_whose_chosen_thumbnail_folder_never_answers_waits_for_nothing (ours / another word / away; a gate holds every look until let go, no sleeping; asserts the look ran on another thread, nothing read or said meanwhile, Library Info answers, then the notice): fails when the open looks in place ("ours: the opening thread looked at the chosen folder").
- engine thumbnail_folder_jobs_run_one_at_a_time_discard_included (F4 both ways; the other way round by discarding_previews_while_thumbnails_move_in_is_refused; also a Discard dropped unrun ends its job): fails when the change does not refuse during a Discard.
- engine discarding_previews_without_a_chosen_thumbnail_folder_answers_as_before (F5, the library gate closed): fails with d7's error for an incomplete clear.
- ui-egui a_thumbnail_move_asked_to_wait_from_the_window_is_answered_at_once; a_thumbnail_folder_status_request_looks_at_the_folder_on_a_worker (one look per request).
- thumbnail_cache_move_runs_in_the_background failed 2 of 3 runs before leave_thumbs_job (the switch's retire is now off-thread); 4 of 4 after.
Half-right versions tried: listed above with each test; all failed.

## Checks
Run (RUST_TEST_THREADS=2):
- lightcraft-preview lib: 69 passed.
- lightcraft-engine lib, filters thumb library: 347 passed, 1 ignored (4 runs); clear previews prefs smart disk_space: 266 passed.
- lightcraft-ui-egui lib, filters thumbs_folder performance: 28 passed.
- lightcraft-mcp lib: 116 passed, 1 ignored.
- cargo fmt --all: clean.
- cargo clippy -D warnings: preview, engine, mcp --lib --tests and ui-egui --lib clean; ui-egui --tests stops at the 20 known drop_non_drop errors in untouched test files (as on main).
- cargo check --target wasm32-unknown-unknown -p lightcraft-preview -p lightcraft-engine -p lightcraft-ui-egui: builds; one dead-code warning this change brought (not_cleared) fixed in f4950bf81; the others are in files or lines this change does not touch.
- Half-right versions: the preview ones and the three engine ones listed under Tests were built and run (each failed); git diff --check clean.
Not run: cargo xtask ci, the full ui-egui suite (memory), the mcp e2e tests under crates/mcp/tests, Windows and macOS builds, the app by hand.

## Regression pass (whole diff against main, library without a chosen folder)
- Open/switch: attach_disk_cache, retired in place, tidy as main; no notice; refresh_preview_sizes as main (readable is always true).
- library.clearPreviews from the menu, shortcut, Settings, control channel, CLI, MCP: run in place (the window's intercepts return None without a chosen folder), answer null as main, so no error toast.
- library.info / cacheStats: size() as main. set_cache_mb, fit_disk_cache, disk-space read: as main.
- DiskCache with an unlistable shard: total kept as what was listed, as main (the "at least" state is gone); clear returns Cleared, which the engine ignores for this folder.
- Settings > Performance In use: differs: known_size on the frame and the count on the probe's worker ("Counting…" until counted; main counted on the frame), and the probe looks at the library's own thumbs every 2 s while the panel is open. Kept: counting on the frame is what the window must not do for any folder on a share; new Folder row and buttons (the feature).
- put temp names tmp{pid}x{thread} (both shapes still cleaned).

## Outside reader's pass
- File work on the window's thread: none for a chosen folder at open, switch, change, Discard, status, size change (list above). The loupe's per-frame header read is main's and is a follow-up.
- Two jobs on one folder: one rule (thumbs_busy), Discard included, both ways, also when a change was checked before a Discard started.
- Success after partial work: Discard of a chosen folder says what it could not delete or list; a job never started ends as stopped.
- Saved state read back: thumbsDir compared as text, thumbsOwner checked by every look.
- Replies from the job's own status; no waits with fixed frame counts in the changed UI tests.
- A switch while a move runs: the move stops at once (leave_thumbs_job), not when the retire thread gets to it.

## Follow-ups (not touched)
- Session::view_render_kept (crates/engine/src/media/session.rs:801) reads a cached file's header on the frame through dims, every frame the loupe asks, for whatever folder the cache uses; with the library on a slow share this already waits on main. Scenario: loupe open, cache folder on a sleeping share: frames wait for the header read.
- refresh_preview_sizes (crates/engine/src/prep.rs:976) reads headers on the session thread once the cache is readable (after a prune or a finished preparation); same as main for the library's own folder.

## Thread replies
PRRT_kwDOU1ac_M7JORJ8: A move that leaves any thumbnail behind in a shard shared with the new folder counts as incomplete, so what the background preparation prepared is forgotten and prepared again into the new folder (settle_thumbs_job; test a_thumbnail_move_that_kept_a_shared_shard_forgets_what_was_prepared).
PRRT_kwDOU1ac_M7JORJ-: There is no delayed cleanup to race a retry: a folder made for a refused change stays, empty, and the refusal names it; it is marked as the library's only by the first look after a change is made, and only if it is still the folder that change checked.
PRRT_kwDOU1ac_M7JORKA: A temp file left in a shard whose identity can't be read is reported as a failure with the reason and not counted as a thumbnail (remove_all; test a_temp_file_left_in_a_shard_of_unknown_identity_is_a_failure).
PRRT_kwDOU1ac_M7JORKE: A status-only request from the control channel is answered by a worker that looks at the folder; the window does no file work for it, and opening or switching a library no longer looks at the folder on the window's thread either (test a_thumbnail_folder_status_request_looks_at_the_folder_on_a_worker).
PRRT_kwDOU1ac_M7JORKI: The fixed frame count is gone: the window now answers a change as soon as it is made, also with wait, and the test waits for that answer and then for the move's end, each with a bound (a_thumbnail_move_asked_to_wait_from_the_window_is_answered_at_once).
PRRT_kwDOU1ac_M7JQZBG: Fixed: the status request runs its look on a worker and is answered when it ends, one look per request; the folder is also never looked at on the window's thread when a library opens (tests a_thumbnail_folder_status_request_looks_at_the_folder_on_a_worker and opening_a_library_whose_chosen_thumbnail_folder_never_answers_waits_for_nothing).
PRRT_kwDOU1ac_M7JQZBL: The cleanup is gone rather than serialized: a folder made for a refused change is kept as it is, empty and named in the refusal, so nothing can remove it under a retry; it is marked only once a change is made, and only while it is the folder that change checked.
PRRT_kwDOU1ac_M7JQZBN: Fixed: any kept thumbnail makes the move incomplete, so the prepared-preview records are forgotten; the engine test with a shard linked into the old folder checks that state.
PRRT_kwDOU1ac_M7JQZBP: Fixed: a temp file left because its shard's identity can't be read is a failure with why, and is not counted in the thumbnail totals or the progress.
PRRT_kwDOU1ac_M7JQZBR: Fixed by removing the race: the window answers a change once it is made, and the test waits for that answer and then for the move to end, each with a bound, instead of counting frames.
REVIEW: Since the last review: opening or switching a library never looks at or waits on a chosen thumbnail folder on its thread (the first look runs on a worker and what it finds, missing or not the library's, is said through the library's notices); the mark is written only into the folder the change checked; Discard Preview Cache of a chosen folder and a change's move or delete run one at a time, both ways; a library without a chosen folder discards as before; Settings and the command help no longer say libraries may share a folder by choice; and the partial-count text, the waited control-channel reply and the shared status look are gone.

## Pull request

Title: Choose the thumbnail cache folder per library

Body:
Fixes #903

The thumbnail cache can now live outside the library: Settings > Performance > Preview cache > Choose Folder..., saved with the library in prefs.json. This helps when the library is on a network share or a slow disk. Use Library Folder goes back to `thumbs` in the library. Automation, the command line and MCP use `library.thumbnailCacheLocation {path?, reset?, existing?: move|leave|discard, wait?}`; with no `path` or `reset` it reports where the folder is, whether it is available (and if not, why), whether it holds thumbnails, their size when known, and the last thumbnail folder job. The web version keeps thumbnails in the browser and has no such setting.

Choosing a folder
- Only absolute folders are accepted, never one inside a library's folder (this library's or another's, however it is named), nor one inside the folder in use. The folder in use named another way (a link, `..`, letter case) is recognised as that folder.
- Choosing a folder marks it as the library's: an owner file (`.lightcraft-thumbs-owner`) holds a word that is also saved in prefs.json. A folder marked by another library can't be chosen. A folder with no mark (new, emptied by hand, restored from a backup without it) is marked after the change is made, by the first look at it, and only while it is still the folder the change checked (same identity and creation time): if it is gone by then, or another folder is at its path, nothing is written and the person is asked to choose it again.
- The new folder is used at once. The thumbnails already cached can be left, or moved or deleted in the background, with a row in the activity stack that can stop it. A shard folder that is also part of the new folder (a link or a mount) is left and reported as kept. What a stopped or failed move does not handle stays in the old folder; opening another library stops it.
- From Settings and the control channel both folders are checked on a worker and the change is made without waiting on either folder; the answer comes when the change is made, and the job says when its move or delete ends. From the command line and MCP, `wait` holds the answer until then.
- A folder made for a change that is then refused stays, empty, with nothing written in it, and the refusal says so.

Only a folder proven the library's is used
- Every read, write, prune, count, Discard, move and delete of a chosen folder goes by one question: does its owner file hold the library's word now? Each cache starts closed and closes again whenever a look finds the folder away or without the mark. So another drive mounted at the same path, a folder that came back as another library's, or a prefs.json naming another library's folder never has its files read, written or deleted. A move or delete asks again before its first file and every 256 files.
- Two libraries share a folder only when one's preferences were copied from the other's (same word). Each keeps within its own size limit, and a Delete or Discard in one empties it for both; each renders what it needs again.
- A chosen folder is never made by the cache. While it is missing, thumbnails stay in memory only and nothing is written to the library's drive instead; Settings says "folder not available" on its In use row.

The window never waits on a chosen folder
- Opening or switching a library does no work on its chosen folder on the calling thread: the cache is attached closed, and the cache used before is retired and the new one's first look made on a thread of their own. Whatever a look finds (missing, or not the library's) is said once through the library's notices, when the library opens or later. Until the folder is proven the library's, nothing is read from it.
- Settings counts the folder on a worker, and a status request over the control channel looks at it on a worker. The low-disk notice does not measure a folder that is missing or not the library's.

Discard Preview Cache
- It discards the previews in memory at once. With a chosen folder, its thumbnails are deleted on a worker with an activity row, answered when that ends, with how many it deleted, could not delete or could not list, and why it stopped. One thumbnail folder job runs at a time: Discard is refused while a change's move or delete runs, and a change while Discard runs. A library that keeps its thumbnails in its own folder discards them in place and is answered as before.

Tests
Preview, engine and UI tests cover every path (read, write, prune, count, clear, move, delete, status, open, switch) against every state of the folder (the library's, away, another library's mark, no mark, replaced at its path with no look in between); a claim bound to the folder checked (away at the first look, another folder at the path); opening and switching to a library whose folder never answers (the look held by a gate: the opening thread is free, nothing is read or said until it answers); one job at a time both ways; Discard without a chosen folder as before; moves and deletes with shared shards, failures, stops and temp files; and frames that keep running while a write, a count, a check or a status look is held.

Checks run: fmt; clippy -D warnings on preview, engine, ui-egui and mcp; the wasm check; preview lib tests; targeted engine tests (thumbnail, library, clear, previews, preferences, smart previews, disk space), UI tests (thumbnail folder, Settings performance) and MCP lib tests. Not run: full suites, Windows and macOS test runs.
