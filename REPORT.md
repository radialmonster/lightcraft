Reviewed: 7dfaea03377038344c230e8822a815ddf1c5c9f6
Verdict: NOT CLEAN

PR #6935 (thumbnail cache folder per library, issue #903), whole diff against merge base 189649f6b, newest commits 0bf737610, 656ca5329, 7dfaea033 read closely.

Neighbour list (made before reading the author's report)
- DiskCache read/dims/get (touch, delete of an undecodable file), put/make_shard, prune, size/known_size/partly_counted, clear, needs_tidying/take_over_old.
- DiskCache::look / claim / finish_claim / take_refusal; disk::is_ours, mark, owner_word, tag.
- move_all / remove_all, ShardCheck, the job's gates (owner file for chosen ends, OpenedFolder + library gate for the library's own thumbs).
- thumbs_change_job / check / make / apply / ended, retire_later, ThumbsJob, settle_thumbs_job (prepared-preview sizes).
- Library open (prefs read, open_thumb_cache, tidy), switch, attach_thumb_cache, set_cache_mb / set_chosen_disk_cache_bytes, save_prefs (thumbsDir, thumbsOwner), prefs.json copied between libraries.
- take_library_notices (late refusals), notices panel kind ThumbnailFolder.
- Discard Preview Cache: engine in place (CLI, MCP), window menu/shortcut/Settings (discard_command), control channel (ask_discard), web (wasm wire.rs `cache.clear()`).
- library.info / cacheStats bytes, Settings > Performance (In use row, Folder row, probe every 2 s), control status (thumbs_folder::status), disk-space alert read.
- Two jobs on one folder (Discard worker vs. a change's Move/Delete), a library switch while a job, a claim or a waited reply is pending, a failed prefs save.
- Windows/macOS: folder::same_file / within / FolderId::Path (canonicalize), temp_of names; wasm cfgs.
The author's list covers all of these except: library open on the window's thread (listed by the author as a follow-up, see F1), a claim that outlives an Away look (F2), and Discard running while a change starts a Move (F4).

Findings, most severe first

F1 (P2) Opening a library looks at its chosen folder on the window's thread.
crates/engine/src/library.rs:985 (open_thumb_cache: d.look(), an is_dir plus an owner-file read) and library.rs:1414 (prefs read: same_file(d, &own), a metadata call on the chosen path) run inside Session::open_library, which the window calls in place (crates/ui-egui/src/dialogs/settings/libraries.rs:88 switch_library -> session.switch_library; also at launch). Scenario: a local library whose chosen thumbnail folder is on a NAS share that is asleep or unreachable; Open Recent Library freezes the window until the share's timeout (tens of seconds). On main, opening a library touches no folder outside the library. Every other path in this PR was moved off the frame for exactly this reason, and the author's report lists it as a follow-up of code this PR adds, which REVIEW.md counts as a finding. Root-cause fix: attach the chosen cache closed (it already starts shut) and make its first look on a worker (as retire_later does after a change); report Away as well as Refused through the late-notice path in take_library_notices (library.rs ~2381, which today only carries refusals), and compare the chosen path with the library's own `thumbs` lexically at prefs read (the change check already refuses a folder inside a library, and an unmarked own `thumbs` is refused by the look).

F2 (P2) A pending claim marks, tags and fills whatever unmarked folder later appears at the chosen path.
crates/preview/src/disk.rs:376-395 (look: a claim is consumed only when the mark is written; a look that finds the folder Away leaves it pending) with crates/engine/src/cmd/previews.rs:2849 (the claim is decided by path at the check) and retire_later / the job (the first look runs only after old.retire(), which waits for writes in flight to the old folder, possibly a sleeping share). Probe (run, then removed): chosen cache with claim(true); folder removed -> look() = Away; a new folder created at the same path holding the person's notes.txt -> look() = Usable, the library's owner file written, CACHEDIR.TAG written, put() = true. So a different drive mounted at the same path (USB stick swapped while the old folder's writes held the retire thread) is taken as the library's cache folder without anyone choosing it, and the cache tag tells backup programs to skip that folder, including the person's own files in it. This is the old cause ("permission by path") coming back through the one path that turns "not proven" into "proven". Fix at the claim: record the folder's identity at the check (dev/ino on Unix, file id or resolved path elsewhere; the check already looks at it) in ThumbsChecked, pass it to claim(), and in look() write the mark and tag only while the folder still has that identity; drop the claim (refused, "choose it again") on any look that finds it Away or different. Test: the probe above, asserting no owner file, no tag and put() = false.

F3 (P3) Settings and the command help still say libraries may share a folder by choice.
crates/ui-egui/src/dialogs/settings/performance.rs:685 hint ("Libraries may share a folder: each keeps it within its own size limit, and moving, deleting or discarding thumbnails there affects all of them") and the help of library.thumbnailCacheLocation at crates/engine/src/cmd/previews.rs:3301 (same sentence). Since 0bf737610 choosing a folder marked by another library is refused ("the thumbnail cache folder of another LightCraft library"), and What's New and the PR text say sharing happens only through copied preferences. Scenario: a person follows the hint, picks the folder another library uses, and is refused. Fix: say a folder belongs to one library (sharing only by copied settings), as What's New does.

F4 (P3) Discard of a chosen folder and a change's Move can run on one folder at once.
Discard's deletion runs as a window task (crates/ui-egui/src/thumbs_folder.rs:47, task DISCARD) that is not a ThumbsJob, so thumbs_change_job (previews.rs:2781, refuses only while s.thumbs_job runs) and thumbs_folder::change (checking(), thumbs_folder.rs:101, only the LABEL task) let a change with existing=move start while it runs. Scenario: Discard Preview Cache on a slow share, then Choose Folder... with Move them: the move carries part of the thumbnails the discard was deleting into the new folder (they come back after a discard the person asked for), and each file the discard removed first counts as a move failure, so Settings says "N thumbnail(s) were left in X" when none were. The reverse order is already refused (thumbs_moving_in). Fix: refuse the change while the discard task runs (the same busy rule as for a running job, also in Settings' busy flag), or run the discard as a ThumbsJob.

F5 (P3, regression for a library without a chosen folder) Discard Preview Cache can now fail for the library's own thumbs.
crates/engine/src/cmd/previews.rs:2478-2484 returns Err(not_cleared) when DiskCache::clear is incomplete, and crates/ui-egui/src/app.rs:883 shows it as an error toast. On main the command always answered ok. Inputs that differ from main for a library with no chosen folder: a shard that can't be listed, a file that can't be removed, and the library's gate closed (library folder replaced or offline, #3240: "the folder is not the one the library was opened with, or does not answer"). The author's regression pass says "none found". Reporting incomplete clears is reasonable, but it is outside issue #903 and the brief asked for main's behaviour without a chosen folder. Fix: keep main's answer for Place::Library (or move the reporting to its own change) and say which in the PR text.

Nits
- disk.rs:1389 and 1514: the job's gate runs before every file, and for chosen ends each is_ours is an open and read of the owner file, so a Move between two chosen folders reads two owner files per thumbnail. The author's report says "checked every 256 files"; the code checks every file. Cheap on a local disk, doubles the round trips on a share. Checking every N files (as may_go_on does) keeps the rule.
- disk.rs:428 DiskCache::refused() has no production caller.
- Settings probes the library's own thumbs every 2 s while the panel is open (performance.rs:728, disk::any lists the root and a shard), also for a library without a chosen folder; on main the count ran once (on the frame). Not harmful, worth noting for a library on a share.
- smart.rs check_writable now removes its own probe after a failed write: affects the smart previews location too; harmless, unrelated to the issue.

Root cause
- Owner-file rule (0bf737610): removes the cause the author names (absence of a refusal meant permission): reads start shut, every write/prune/count/clear/transfer asks is_ours. I tried to reach a not-proven folder by other orders: open with folder away then a foreign folder at the path (refused, not read, not written: author's test and code agree), swapped with no look between (write path looks first), prefs.json naming another library's folder (refused), Discard (clear's listing looks). The one path that still grants permission by path is the claim (F2): same cause, other path. Not settled at its root until the claim is bound to the chosen folder.
- Status-only control request on a worker (PRRT_..JORKE/JQZBG): fixed at the dispatch for that command; the same fault (window waits on the chosen folder) is still reachable by opening the library (F1). The control channel part is settled.
- Prepared-preview invalidation on kept thumbnails (PRRT_..JORJ8/JQZBN): settled at the one settle point; over-invalidates a bind-mounted shard (harmless). Test fails when `|| h.kept > 0` is removed (run).
- Delayed cleanup (PRRT_..JORJ-/JQZBL): cause removed (no cleanup exists any more, so nothing can race a retry); the empty folder left is said in the refusal.
- Temp file under an unknown shard (PRRT_..JORKA/JQZBP): handled at the ShardCheck decision for both kinds of file in remove_all; move_all lists only thumbnails, so it has no such case.
- Fixed frame count in the UI test (PRRT_..JORKI/JQZBR): replaced by a bounded wait on the condition.
- Waited reply built from the change's own status (bot): settled (status taken at make time, ThumbsEnded carries it).
Reply lines: true as written, except PRRT_..JORKE/JQZBG "the window does no file system work for it" is true for the status request but not for the library open (F1), and the report's "job's gate checked every 256 files" (nit 1).

Regression pass (whole diff, library without a chosen folder, against main)
- Discard Preview Cache: differs (F5): error instead of ok for unlistable shard, failed removal, closed gate; error also shown as a toast.
- Settings > Performance In use: main counted with size() on the frame; now known_size() on the frame and the count on a worker: "Counting..." until counted, "at least N MB" when a shard could not be listed (main showed the partial sum as the size). New Folder row and buttons for every library (the feature).
- DiskCache::size/put/prune with an unlistable shard: total kept, marked partial (known_size None); main stored it as the size. library.info/cacheStats still uses size(): same numbers as main.
- put temp names: tmp{pid}x{thread} instead of tmpThreadIdN: both match is_cache_file; old ones still cleaned.
- Library open, prefs write (thumbsDir/thumbsOwner skipped when None), take_library_notices, disk-space read, set_cache_mb, tidy, reads (shut never set for DiskCache::new), writes (gate as main): same as main.
- library.clearPreviews from the window and control channel: intercepts return None without a chosen folder: same path as main.
- Web: wire.rs `cache.clear()` ignores the new Cleared value: same behaviour.
- With a chosen folder (new code): trashed/hidden/duplicate items are not involved; range/batch/single do not apply.

Outside reader's pass: UI-thread folder work at library open (F1); two background jobs on one folder (F4); no success after partial work found (Discard and the job report counts); prefs value saved by the command and used at open is checked by the look; replies built from the job's own status; no delayed cleanup left; no fixed frame counts in the new UI tests.

Size (question 5): about 2,400 of the 5,150 added lines are tests (engine tests/import.rs 1,007, preview tests 915, UI 366 + 100). What could go without losing a rule: the partial-count machinery (partial/partly_counted/"at least" text, ~80 lines with tests) and Discard's incomplete-clear reporting for the library's own folder (F5) belong to other changes; the shared status look (thumbs_status_waiting, ~40 lines) can be one worker per request; `wait` from the control channel (ThumbsWork/Waiting/run_waited, ~100 lines + tests) can answer at once with the job id, as without wait; DiskCache::refused. The engine tests in tests/import.rs repeat the same set-up per case and could share one fixture.

Follow-ups (main's behaviour, not touched here)
- refresh_preview_sizes reads cached files' dims on the session thread (crates/engine/src/prep.rs:984): with a library on a share this already waits on the share on main.

Checks run (RUST_TEST_THREADS=2, on 7dfaea033)
- cargo test -p lightcraft-preview --lib: 69 passed (plus my probe for F2, run and removed).
- cargo test -p lightcraft-engine --lib filters thumb (70 passed), disk_space (11), prefs (24).
- Revert probe: without `|| h.kept > 0` in settle_thumbs_job, a_thumbnail_move_that_kept_a_shared_shard_forgets_what_was_prepared fails (run).
- cargo fmt --all -- --check: clean. git diff --check: clean. No CRLF. No other vendors' names in new prose or commit messages.
- cargo clippy -p lightcraft-preview -p lightcraft-engine --lib --tests -- -D warnings: clean.
Not run: lightcraft-ui-egui tests (memory), the wasm check, cargo xtask ci, Windows/macOS, the app by hand.
