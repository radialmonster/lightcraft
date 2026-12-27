# PR #6935, step d7 (thumbnail cache folder, issue #903)

Branch: claude/6935-d7
Base: claude/6935-d6 2fb01c67b12fe27a0233120ec4ec7b213275d86f, then upstream main 189649f6b merged as its own commit (28c404db0)
Head: 7dfaea033 (three commits on the merge: the fix 0bf737610; 656ca5329, reads opened right after a change, a regression my own diff review found in the first commit; 7dfaea033, two tests made stricter after half-right versions passed them. The brief asked for one; the first was pushed as soon as it compiled, and no force-push is allowed)

Merge: conflicts in crates/engine/src/activity.rs (activity kind list: both `camera` and `thumbnailFolder` kept),
crates/engine/src/lib.rs (start_waiting: settle_thumbs_job kept beside main's line_up_follow_ups and
apply_smart_whites, each with its wasm cfg), crates/ui-egui/src/control.rs (both the thumbnail-folder and main's
immich intercepts kept), docs/background-tasks.md, docs/parity-checklist.md, docs/whats-new.md (both sides' lines
kept). No catalog format, look version or render cache number is touched by this pull request.

## Root cause

Symptoms (review of d6): (1) Delete or Move of the folder in use removed another library's thumbnail: a library whose
chosen folder was missing at open, then another library made at that path (probed: handled 1, the other library's
thumbnail gone). (2) A chosen folder that appeared after a look found it away was read, and an undecodable file in it
deleted, before anything was asked. (3) Discard and library.info listed and deleted a chosen folder on the window's
thread. (4) The check tagged a folder before the change was accepted.

Why (1) and (2), step by step:
- previews.rs (d6) 2389 allowed Move/Discard when `s.thumbs_refusal()` was empty; that is the cache's last stored
  answer, and an appearance not yet looked at has none.
- disk.rs (d6) 262: `shut` started open, and look() left it open for a folder found away (366), so reads went by a
  flag that said "nothing known against it".
- Why were they built so? The question every path asked was "does anything say this folder is somebody else's?"
  (a rule about paths: relative, inside a library, asked again when an identity changed). A path that did not ask
  (the change check, reads, get's delete) got "no" by default. Every round since d1 found one more such path and
  added the question to it (writes, then listings, then reads after a refusal, then appearances, then identities
  off Unix). The decision in the code is: absence of a refusal means permission.
- The same cause gives symptoms nobody had reported yet: a drive swapped at one letter where the file system gives
  no creation time (d6 nit: same identity, so the other drive's folder was used); a prefs.json edited to name another
  library's folder while that folder was offline (no look, no refusal, then used and pruned); the job's
  OpenedFolder binding taking a byte copy of the folder for ours or not depending on inode reuse.

The fix changes the question, not the paths: "is this folder proven ours?". Choosing a folder writes an owner file
(`.lightcraft-thumbs-owner`) holding the library's word, also saved in prefs.json (`thumbsOwner`). One function,
`disk::is_ours(dir, word)`, answers it (one small read); `DiskCache::look` publishes it, starting CLOSED
(`shut: true` in `chosen()`) and shutting again on any look that finds the folder away or not marked. Reads (shut
flag), writes, prune, size, clear (writable()/listed() both go through look), get's touch and delete (writable()),
the status probe, the low-disk read, the change check for Move/Delete/"any thumbnails?", and the job's gate (checked
every 256 files) all go by it. A path that forgets to ask now gets "no", never "yes".

Rules this made needless, REMOVED:
- the per-appearance rule (`Admit`, `set_admit`, `thumbs_admit`: canonicalize plus up to 64 ancestor stats on every
  appearance), and the "came back inside a library" handling;
- identity by creation time and asking per appearance (`dir_id`, `FolderId::Path(_, created)`, `Seen.appearance`,
  `Seen.asking`, `Seen.answer`, `Look::Checking`, the "has just appeared and is being checked" answers);
- the session's `thumbs_refused`, `thumbs_refusal()`, `detach_disk_cache` (a refused folder stays attached and closed,
  so it is used again as soon as it is ours: one state, not two);
- the job's OpenedFolder binding for a chosen end (the owner file binds it).
Kept, because the owner file can't do it: the choice-time rule `thumbs_refused` (relative path; inside a library's
folder: a person must not be able to make a library's own folder a cache by choosing it, and an unmarked folder is
marked by the choice); the library gate (#3240) and OpenedFolder for the library's own `thumbs` (it has no owner
file); ShardCheck's identity (a shard shared by a link inside one transfer); `same_file` at the choice.

Cases asked about:
- The word can't be written (claim): the look answers Refused("could not be marked ...: error"), the library says so
  once, nothing is used; every later look tries again (the claim stays pending).
- The word can't be read: Refused("whose thumbnail cache folder it is can't be read: error"), said once, retried.
- prefs.json copied (same word): both libraries use the folder, each within its own budget. Either may Delete or
  Discard; that empties it for both, and only cache-named files are touched, so the other renders what it needs
  again. Nothing tells them apart, and nothing is lost but cached thumbnails. (What's New says so.)
- Two people choose one folder on purpose: the second choice is refused ("the thumbnail cache folder of another
  LightCraft library"). No sharing by choice.
- Chosen folder inside a library's own folder: refused at the choice (kept rule); named in prefs.json by hand, it
  has no mark, so it is reported and never used or made.
- Backup restored without the owner file: reported ("has no mark ... choose it again"); choosing it again in
  Settings marks it (same word) and its thumbnails are used again (test choosing_a_folder_again_marks_it_as_the_library_s).
- An exact copy of the folder including the owner file is the library's folder by this rule (as a restored backup
  is). The swap test now copies without the mark.
- A prefs.json with thumbsDir and no word (hand-edited): no folder is ever proven ours ("no mark"); choosing a folder
  gives the library a word.

Finding 3 (Discard and library.info on the window): the cause is that the command ran its file system work in place
on whatever thread called it, and the window calls in place. Fix as the window does for the change itself: the
engine splits Discard (`clear_previews_job`): memory is cleared at once (`PreviewCache::clear_memory`, which takes
only the memory lock, never the generation lock a read or write of a share holds), and for a chosen folder the rest
(`PreviewCache::clear`: generation, memory, folder) is a closure with an activity row (kind `thumbnailFolder`). The
CLI and MCP run it in place; the window's menu, shortcut and Settings (run_ui_command) and the control channel
(on_worker) run it on a worker and answer (toast, or the caller) when it ends. The library's own `thumbs` keeps main's
in-place path. library.info reports `known_size()` (null until counted) for a chosen folder instead of listing it.

Finding 4: the check makes the folder only to test it can be written; the tag and the owner file are written by the
new cache's first look after the change is accepted (claim, then a look on the retire thread, or at the start
of the move or delete). A refusal after the folder was made says "(PATH was made for it and is left as it is, empty)".

Non-test lines (git numstat against the merge, crates only, tests excluded): 584 added, 311 removed. The additions
are mostly the Discard worker split (finding 3: engine job, three small window functions, docs) and the owner file
functions with their doc comments; the removals are the per-appearance machinery listed above. The simpler design
without a second Discard path (run DiskCache::clear on the frame) is the one the review found blocking.

## Neighbour list (everything that touches a chosen folder or the answer about it)
- DiskCache::get/dims/read: changed (shut until proven; get's touch/delete via writable(), which looks).
- DiskCache::put/make_shard/listed/prune/size/clear: changed (one look via writable()/listed()).
- needs_tidying/take_over_old: not affected (chosen folders are never tidied).
- DiskCache::look/take_refusal/refused: changed (owner check, said once, no lock across file work).
- move_all/remove_all and the job gate: changed (chosen ends bound by the owner file; library end unchanged).
- thumbs_change_job/check/make/apply/ended, ThumbsChecked: changed (word, claim, made; Move/Delete/any ask is_ours).
- thumbs_status_job probe (Settings, control, CLI): changed (Checking gone; reason from the look).
- open_thumb_cache, attach_thumb_cache, set_cache_mb, prefs read/write: changed (word passed; no detach).
- take_library_notices: covered (takes the cache's refusal; no file system work).
- disk_space read (worker): changed (measures a chosen folder only when the cache's look proves it ours).
- library.clearPreviews (menu, shortcut, Settings, control, CLI, MCP): changed (finding 3).
- library.info (control, bug report, CLI, MCP): changed for a chosen folder (bytes as known, or null).
- Web/wasm: not affected (no chosen folder; the new functions are cfg'd off or plain).
- Library switch or close midway: the job stops when its cache is retired (unchanged); a claim not yet made is made by
  any later look of that cache, or not at all once it is retired (the next open then says "no mark": choose again).
- Undo/redo: none of these commands are undoable. Copy/paste, sync, presets: do not touch the cache folder.

## Tests (each run with the fix, and reverted where said)
Preview crate:
- a_chosen_folder_is_used_only_while_it_is_proven_ours: the table: read, size read, write, read's delete of an
  undecodable file, count, prune, clear, refusal told once, against ours / away / another word / no word / came
  back as another; then proven again, used again.
- reads_stay_shut_until_a_look_proves_the_folder_ours: the review's second probe (look -> away, then a folder with
  another cache's thumbnail and an undecodable file: not read, not deleted, rule asked 0 times), and a fresh cache's
  reads shut until its first look.
- only_a_claim_marks_a_folder_and_never_over_another_mark; a_look_held_on_a_share_holds_nobody_else (rewritten).
Engine:
- a_chosen_thumbnail_folder_is_used_only_while_it_is_proven_the_library_s: the review's first probe (missing at
  open, another library made at the path: Delete and Move refused, its thumbnail stays), swap with no look in
  between, back again, status and Discard reasons, choosing another library's folder refused.
- thumbnail_folders_not_proven_the_library_s_are_not_used_when_it_opens (another library's thumbs, a folder marked
  by another library, a missing folder in the library): reported, unused, not chosen again, never moved, deleted or
  discarded, Use Library Folder works.
- choosing_a_folder_again_marks_it_as_the_library_s; a_folder_made_for_a_refused_thumbnail_folder_change_stays_and_a_retry_uses_it
  (now: nothing written in it before acceptance, the refusal names it); a_thumbnail_move_stops_when_a_chosen_folder_was_replaced
  (now on every platform, the copy without the mark); the_library_s_notices_do_not_wait_on_a_look_at_its_thumbnail_folder.
Window:
- discarding_previews_in_a_chosen_folder_runs_off_the_window (control channel; memory cleared at once; frames run
  while the folder's look is held; library.info answers meanwhile with bytes null; answered when the files are gone).
- settings_says_when_the_chosen_thumbnail_folder_is_away (Discard from Settings: answered by a toast when the worker ends).

## Half-right versions tried (each failed the tests named; each part also reverted alone)
- Preview: reads open when a chosen cache is made -> reads_stay_shut... fails ("read before any look"). A look that finds the folder away leaves reads open -> fails ("read before it was asked about"); this is the review's second probe run against the old rule. get's delete asks only the library gate -> the table fails ("came back as another: an unreadable file removed by a read"). A claim that writes over another mark -> only_a_claim... fails. A refusal told at every look -> the table PASSED at first; made stricter (a look between the two takes) -> fails ("another word: told once").
- Engine: the change check not asking whether the folder in use is the library's (the review's first probe against d6's rule) -> a_chosen_thumbnail_folder_is_used_only_while... and thumbnail_folders_not_proven... fail: the request is accepted (the job's own gate then stopped it, so even this version deleted nothing). The folder tagged in the check -> the retry test fails ("nothing written in it").
- Window: Discard run in place on the frame (both window intercepts removed) -> discarding_previews_in_a_chosen_folder_runs_off_the_window fails ("a frame waited 30 s"), and settings_says... fails. No look after a change -> the new test PASSED at first, because the low-disk read looks at the folder too; made stricter (the alert already given this session) -> fails.


## Checks
Run (RUST_TEST_PRRT_kwDOU1ac_M7JORJ8: A move that leaves any thumbnail behind in a shard shared with the new folder now counts as incomplete, so what the background preparation prepared is forgotten and prepared again into the new folder (settle_thumbs_job in crates/engine/src/cmd/previews.rs; test a_thumbnail_move_that_kept_a_shared_shard_forgets_what_was_prepared).
PRRT_kwDOU1ac_M7JORJ-: There is no delayed cleanup any more: a folder made for a change that is then refused stays, empty and with nothing written in it, and the refusal names it; a retry takes it as it is, and it is marked as the library's only when a change is made (test a_folder_made_for_a_refused_thumbnail_folder_change_stays_and_a_retry_uses_it).
PRRT_kwDOU1ac_M7JORKA: A temp file kept in a shard whose identity can't be read is now reported as a failure with the reason, and is not counted as a thumbnail (remove_all and move_all in crates/preview/src/disk.rs; test a_temp_file_left_in_a_shard_of_unknown_identity_is_a_failure).
PRRT_kwDOU1ac_M7JORKE: A control-channel request that only asks where the folder is now gets its answer from a look on a worker, and requests that arrive while it runs share that look; the window does no file system work for it (thumbs_folder::ask and status in crates/ui-egui/src/thumbs_folder.rs; test a_thumbnail_folder_status_request_looks_at_the_folder_on_a_worker). The command line and MCP still answer in place.
PRRT_kwDOU1ac_M7JORKI: The test now waits, with a bound, until the new folder is in use, and only then checks that the move is still waiting and that no answer came early (a_waited_thumbnail_move_runs_off_the_window).
PRRT_kwDOU1ac_M7JQZBG: Fixed: a status-only request from the control channel no longer runs the command on the frame; a worker looks at the folder and the caller is answered when it ends, with one shared look for repeated requests (test a_thumbnail_folder_status_request_looks_at_the_folder_on_a_worker holds that look and checks the frames keep running).
PRRT_kwDOU1ac_M7JQZBL: The cleanup is gone rather than serialized: a folder made for a refused change is kept as it is (empty, nothing written in it, named in the refusal), so nothing can remove it under a retry, and it is marked as the library's only once a change is accepted.
PRRT_kwDOU1ac_M7JQZBN: Fixed: any kept thumbnail makes the move count as incomplete, so the prepared-preview records are forgotten; the engine test with a shard linked into the old folder checks exactly that state.
PRRT_kwDOU1ac_M7JQZBP: Fixed: a temp file left because its shard's identity can't be read is reported as a failure with why, and does not add to the thumbnail totals or progress.
PRRT_kwDOU1ac_M7JQZBR: Fixed: the fixed frame count is replaced by a bounded wait for the new folder to be in use, still asserting each frame returns quickly and no reply comes early.=2), on the final code unless said:
- cargo test -p lightcraft-preview --lib: 68 passed.
- cargo test -p lightcraft-engine --lib with filters thumb (70), clear (57), previews (69), prefs (24), smart (137): all passed (prefs and smart on the first commit; thumb, clear, previews again after the second).
- cargo test -p lightcraft-ui-egui --lib thumbs_folder (7) and performance (21): all passed.
- cargo test -p lightcraft-mcp (lib and its test targets): 116 + 10 passed, 1 ignored (on the first commit; the later commits do not touch what MCP runs).
- cargo fmt --all -- --check: clean. git diff --check: clean.
- cargo clippy --keep-going -p lightcraft-preview -p lightcraft-engine -p lightcraft-ui-egui -p lightcraft-mcp --lib --tests -- -D warnings: only the 20 known drop_non_drop errors in untouched ui-egui test files (icon_button_tests, tests_text_button, interaction_tests, history_sdk_action_tests, point_color_controls_tests); preview clippy re-run on the last commit: clean.
- wasm: cargo check --target wasm32-unknown-unknown --keep-going -p lightcraft-preview -p lightcraft-engine -p lightcraft-ui-egui -p lightcraft-web: passes (two warnings in files this change does not touch: preview pool.rs DROP_WAIT, engine face_download.rs).
- cargo xtask parity: OK (every command, control and path the checklist cites exists).
Not run: full test suites (the ui-egui one runs out of memory here: its first build was killed alongside the engine's), cargo xtask ci, layers and assets, Windows and macOS runs, the app by hand.

## Regression pass (whole diff against main) and the outside reader's pass
- A library with no chosen folder: DiskCache::new has no owner, so look() is Usable with no file system work, reads are never shut, writable() is the library gate as on main, clear() checks the same gate first. Discard goes through the engine command in place (the window intercepts return None without a chosen folder), library.info counts with size() as on main, the low-disk read is unchanged, prefs.json gains no field (thumbsOwner is skipped when empty). Inputs whose result differs from main: none found for such a library.
- With a chosen folder (new in this pull request) the differences against d6: a folder without the library's mark is not used (d6 used any folder the path rule allowed); library.info gives null bytes until counted; Discard answers from a worker in the window; a folder made for a refused change is no longer tagged.
- Outside reader: a maintainer reading prefs.json sees thumbsDir and thumbsOwner; reading the folder sees .lightcraft-thumbs-owner with the word and a line saying what it is. The refusal texts say what is wrong and what to do (choose a folder in Settings). What's New and the parity row say the same.


## Follow-ups
- A claim not yet made when its cache is retired (another change or library switch within the same moment) leaves
  the folder unmarked; the next open says "no mark" and the person chooses it again. previews.rs retire_later and discard_chosen.
- A retry of a refused change into a folder the first try made does not tag it (the retry did not make it):
  previews.rs thumbs_change_check `made`.
- Library open still makes the first look on the window (by design of the open; d6 nit), now one small read.

## Replies, one per thread of threads/6935.md (checked on this head)
PRRT_kwDOU1ac_M7JORJ8: A move that leaves any thumbnail behind in a shard shared with the new folder now counts as incomplete, so what the background preparation prepared is forgotten and prepared again into the new folder (settle_thumbs_job in crates/engine/src/cmd/previews.rs; test a_thumbnail_move_that_kept_a_shared_shard_forgets_what_was_prepared).
PRRT_kwDOU1ac_M7JORJ-: There is no delayed cleanup any more: a folder made for a change that is then refused stays, empty and with nothing written in it, and the refusal names it; a retry takes it as it is, and it is marked as the library's only when a change is made (test a_folder_made_for_a_refused_thumbnail_folder_change_stays_and_a_retry_uses_it).
PRRT_kwDOU1ac_M7JORKA: A temp file kept in a shard whose identity can't be read is now reported as a failure with the reason, and is not counted as a thumbnail (remove_all and move_all in crates/preview/src/disk.rs; test a_temp_file_left_in_a_shard_of_unknown_identity_is_a_failure).
PRRT_kwDOU1ac_M7JORKE: A control-channel request that only asks where the folder is now gets its answer from a look on a worker, and requests that arrive while it runs share that look; the window does no file system work for it (thumbs_folder::ask and status in crates/ui-egui/src/thumbs_folder.rs; test a_thumbnail_folder_status_request_looks_at_the_folder_on_a_worker). The command line and MCP still answer in place.
PRRT_kwDOU1ac_M7JORKI: The test now waits, with a bound, until the new folder is in use, and only then checks that the move is still waiting and that no answer came early (a_waited_thumbnail_move_runs_off_the_window).
PRRT_kwDOU1ac_M7JQZBG: Fixed: a status-only request from the control channel no longer runs the command on the frame; a worker looks at the folder and the caller is answered when it ends, with one shared look for repeated requests (test a_thumbnail_folder_status_request_looks_at_the_folder_on_a_worker holds that look and checks the frames keep running).
PRRT_kwDOU1ac_M7JQZBL: The cleanup is gone rather than serialized: a folder made for a refused change is kept as it is (empty, nothing written in it, named in the refusal), so nothing can remove it under a retry, and it is marked as the library's only once a change is accepted.
PRRT_kwDOU1ac_M7JQZBN: Fixed: any kept thumbnail makes the move count as incomplete, so the prepared-preview records are forgotten; the engine test with a shard linked into the old folder checks exactly that state.
PRRT_kwDOU1ac_M7JQZBP: Fixed: a temp file left because its shard's identity can't be read is reported as a failure with why, and does not add to the thumbnail totals or progress.
PRRT_kwDOU1ac_M7JQZBR: Fixed: the fixed frame count is replaced by a bounded wait for the new folder to be in use, still asserting each frame returns quickly and no reply comes early.

REVIEW: The four architecture findings: a library opening with an edited or copied preference that names another library's folder no longer uses it, because a chosen folder is read, written, pruned, moved or deleted only while its owner file holds this library's word (tests thumbnail_folders_not_proven_the_library_s_are_not_used_when_it_opens and a_chosen_thumbnail_folder_is_used_only_while_it_is_proven_the_library_s); Discard is refused while thumbnails are being moved into the folder; Discard says how many files it deleted, could not delete or could not list and never reports an incomplete clear as success or as zero bytes; a waited reply is built from the change's own library and folders, whatever is open when the move ends.

## Pull request text
Title: Choose a folder for the thumbnail cache, per library

Fixes #903

The thumbnail cache can now live outside the library: Settings > Performance > Preview cache > Choose Folder..., saved with the library in prefs.json. This helps when the library is on a network share or a slow disk. Use Library Folder goes back to `thumbs` in the library. Automation, the command line and MCP use `library.thumbnailCacheLocation {path?, reset?, existing?: move|leave|discard, wait?}`; with no `path` or `reset` it reports where the folder is, whether it is available (and if not, why), whether it holds thumbnails, and their size when known. The web version keeps thumbnails in the browser and has no such setting.

Choosing a folder
- Only absolute folders are accepted, never one inside a library's folder (this library's or another's, however it is named), nor one inside the folder in use. The folder in use named another way (a link, `..`, letter case) is recognised as that folder, and the library's own `thumbs` named by its path is the default.
- Choosing a folder marks it as the library's: an owner file (`.lightcraft-thumbs-owner`) holds a word that is also saved in the library's prefs.json. A folder already marked by another library can't be chosen. A folder with no mark (new, emptied by hand, restored from a backup without it) is marked when the change is made, never before.
- The new folder is used at once. The thumbnails already cached can be left, or moved or deleted in the background, with a row in the activity stack that can stop it. A shard folder that is also part of the new folder (a link or a mount) is left and reported as kept. What a stopped or failed move does not handle stays in the old folder.
- From Settings and the control channel both folders are checked on a worker, the change is made on the window's thread without waiting for writes in flight, and the old cache is retired by the background job before it touches a file. A change asked to `wait` is answered when its move or delete ends, with that change's own folders, even if another library was opened meanwhile.
- A folder made for a change that is then refused (the preferences can't be saved, the session changed) stays, empty, with nothing written in it, and the refusal says so.

Only a folder proven the library's is used
- Every read, write, prune, count, Discard, move and delete of a chosen folder goes by one question: does its owner file hold the library's word now? It starts closed for every cache and closes again whenever the folder is found away or without the mark. So another drive mounted at the same path, a folder that came back as another library's, or a prefs.json naming another library's folder never has its files read, written or deleted.
- Two libraries share a folder only when one's preferences were copied from the other's (same word). Each keeps within its own size limit, and a Delete or Discard in one empties it for both; each renders what it needs again.
- A chosen folder is never made by the cache. While it is missing thumbnails stay in memory only and nothing is written to the library's drive instead. The library says so when it opens, Settings says "folder not available" on its In use row, and the cache never counts, prunes or clears the missing folder as empty. A folder that is there but not marked as the library's is reported with why, once, and used again as soon as it is (or after the person chooses it again).

Discard Preview Cache and the cache's size
- Discard Preview Cache discards the previews in memory at once. With a chosen folder, its thumbnails are deleted on a worker with an activity row, and the menu, Settings and the control channel are answered when that ends; the library's own folder is cleared as before. It reports success only when every cache file was listed and deleted, otherwise how many it deleted, could not delete or could not list, and why it stopped. It is refused while thumbnails are being moved into the folder.
- When a folder of the cache can't be listed, what was found is kept for the cache's own accounting, but the size is shown as unknown: Settings says "at least N MB". Library Info gives a chosen folder's size only when it is already counted.

The window never waits on the cache's folder
- Settings counts the folder on a worker; a status request over the control channel looks at it on a worker, and requests that come while one look runs share it. The window's notices read only what the cache has published: a look stuck on a sleeping share holds up only its own caller. The low-disk notice does not measure a folder that is missing or not the library's.

Tests
Preview, engine and UI tests cover every path (read, write, prune, count, clear, move, delete, status, open, switch) against every state of the folder (the library's, away, another library's mark, no mark, replaced at its path with no look in between), the mark written only by a choice and never over another, reads closed until a look proves the folder, Move and Delete refused for a folder at the path that is not the library's (another library made there while it was away), choosing a folder again to mark it, a folder made for a refused change, Discard of a chosen folder on a worker while a write is held, moves and deletes with shared shards, failures, stops and temp files, and frames that keep running while a write, a count, a check or a status look is held.

Checks run: fmt; clippy -D warnings on preview, engine, ui-egui and mcp (clean in the code this change touches; 20 known errors in untouched ui-egui test files, as on main); the wasm check; parity; preview lib tests; targeted engine tests (thumbnail, clear, previews, preferences, smart previews), UI tests (thumbnail folder, Settings performance) and MCP tests. Not run: full suites, Windows and macOS test runs.

