Reviewed: f4950bf81bd152af5686c3abc1ed22b438eb7b62
Verdict: NOT CLEAN

Review of pull request #6935 (thumbnail cache folder per library, issue #903) at claude/6935-d8, against its merge base with upstream main d646a0da8. Whole diff reviewed, newest commits 910441b54 and f4950bf81 read closely.

## Neighbour list (made before reading the author's report)
- Library open, switch, reopen of the same library (prefs read, cache attach, tidy, refresh_preview_sizes, the job of the library before).
- Cache reads and writes: render workers (get/put), grid, loupe on the frame (dims through view_render_kept), prune, size count, Library Info, Settings > Performance, low-disk check.
- library.thumbnailCacheLocation: Settings, control channel (status and change), CLI, MCP in process, MCP --connect through the control channel.
- library.clearPreviews: menu, shortcut, Settings, control channel, CLI, MCP; with and without a chosen folder.
- Thumbnail folder jobs: move, delete, Discard; stop by the row, by another library opening, by the app quitting; one job at a time; a switch away and back while one runs.
- The move itself: same drive rename, cross-device copy (what is read into memory), destination full, read-only, missing, on a share that hangs; shared or linked shards; temp files.
- Prepared-preview records (preview sizes saved with the library) after a full, partial, stopped move.
- Owner file and claim: two libraries on one folder (copied prefs), another drive at the path, two app processes on one library (prefs.json last writer).
- wasm (no chosen folder), Windows/macOS folder identity (canonical path vs dev/ino), Unix-only tests.
Compared with the author's list: the author's has no entry for the cross-device copy's memory use, nor for a Discard that keeps running after the library is left; both give findings below.

## Findings

1. P2, maintainer's review finding still open, not answered in the author's report. A cross-device move reads a whole cache entry into memory with no bound. crates/preview/src/disk.rs:1486 (move_one: std::fs::read(src)); the listing (disk.rs:782, scan_noting) takes any regular file with a cache name, whatever its size; the cache's own reader has the bound (read_regular, disk.rs:245, MAX_ENTRY_BYTES 2 GiB) but the move does not use it.
   Probe (run here, preview crate, throwaway test, not committed): an entry of 3 GiB (sparse) in a cache folder on /dev/shm, moved to a folder on the disk (another device, so rename fails and the copy path runs). move_all reported done=1, failed=[], and the process's peak memory rose from 4 MB to 3.15 GB. A larger entry (a damaged or planted file on a removable drive) aborts the app on allocation failure during a move the person started; the file is also moved although the cache would never read it. The same open also follows a link and blocks on a FIFO put in place of the file after the listing (std::fs::read has no O_NONBLOCK and no is_file check), and the job can then never end, which keeps every later change and Discard of that library refused (thumbs_busy) until the app quits.
   Cause: move_one does its own read instead of going through the cache's one bounded entry opener. Fix there: open the source with open_entry, require is_file and len <= MAX_ENTRY_BYTES (else a failure, source left), stream it into the temp file with io::copy over take(MAX_ENTRY_BYTES + 1), check the length copied, then rename and remove the source. Test: an entry past the bound across devices (or with the rename forced to fail) is left in place as a failure.

2. P2, introduced in this pull request (910441b54 drops the job when a library opens; f4950bf81 keeps that for Discard and stops only moves and deletes). Opening another library forgets a running Discard Preview Cache job that cannot be stopped, so going back to the library lets a second job run on the same folder while the first still deletes there. crates/engine/src/cmd/previews.rs:2687-2691 (leave_thumbs_job takes the job out of the session; only a change's move or delete has a stop flag; a "clear" job has none, start_thumbs_job with None at previews.rs:2509) and previews.rs:2516 (the clear calls DiskCache::clear on its own cache directly, so the retirement of that cache by the open, which PreviewCache::clear would honour, does not stop it).
   Probe (engine, throwaway test using the Thumbs fixture, not committed): choose a folder with one thumbnail, start Discard (clear_previews_job, its deletion not yet run). A second Discard is refused ("still being deleted"). Then open another library and the first one again: the status shows job null, a second Discard is accepted, and a change (reset, leave) is accepted, all while the first Discard's deletion is still to run; that deletion then runs and answers ok. On a slow share this is the ordinary sequence: Discard, look at another library, come back, Move to a new folder: the Move and the old Discard work on one folder at once; the Move reports as failures the files the Discard removed (wrong counts in its answer and row) and the Discard removes thumbnails the reopened library has just written again. The pull request body and What's New promise one such job at a time.
   Cause: the one-job rule is kept in the session's slot of the library that is open, while a job's life is not tied to that slot: the open drops the job but only a move or delete is stopped. Fix at that place: keep jobs that have not ended where thumbs_busy sees them across opens (a process-wide list keyed by folder, asked by thumbs_busy for the folders a change or Discard touches), or give Discard a stop flag and have DiskCache::clear end when its cache is retired, so leave_thumbs_job stops every kind of job; a test: Discard pending, switch away and back, change and Discard refused until it ends.

3. P3, wrong text. A change refused during a Discard tells the person to stop it, but a Discard has no stop: previews.rs:2849 "wait for it, or stop it (activity.cancel)" and previews.rs:2501 "or stop it in the activity list" for any running job, while the Discard row is Cancel::No (activity.cancel on it is refused). With a share that hangs mid-Discard, Use Library Folder is refused until the app restarts and the message points to a stop that does not exist. Fix: say "stop it" only when the job has a stop (job.stop is Some), or make Discard stoppable (see 2).

## Nits
- A move stopped because another library opened is never settled (leave_thumbs_job takes the job before settle_thumbs_job sees its end, previews.rs:2687 vs 2697), so the library left keeps its saved prepared-preview records although part of its thumbnails stayed in the old folder. still_prepared (prep.rs:903) samples a spread of photos before trusting a record, so the cost is a delayed re-preparation, not a wrong picture.
- docs/whats-new.md:27 "a change of folder and Discard Preview Cache each wait for the other to end": each is refused while the other runs; nothing waits or queues.
- Pull request body heading "The window never waits on a chosen folder": the loupe still reads a file header of the cache in use on the frame (panels/detail.rs:1412 -> media/session.rs:805 -> disk.rs:583 dims), now from a chosen folder too. The code is main's and the author lists it as a follow-up; the heading should be scoped to opening, switching, changing, Discard and status (as its bullets are), or the follow-up done.
- A status request over the control channel starts one worker per request; a script polling the status of a folder on a hung share piles up blocked threads (thumbs_folder.rs status()). Settings keeps one probe per folder; the control route could share it.

## Regression pass (whole diff against main; inputs whose result differs)
- library.clearPreviews without a chosen folder: in place, answer null, as main (checked in code and by the author's test). With a chosen folder: new path (job, answer when deleted). Intended.
- PreviewCache::clear now returns Cleared; every other caller ignores it; memory cleared and generation bumped as main.
- attach_disk_cache: main retired the old cache, then made the new one; now the new one is put in place first, then the old one retired, still on the calling thread when neither is chosen. Same result for a library without a chosen folder.
- library.info cache.disk.bytes: as main without a chosen folder; null until counted with one. Intended.
- check_disk_space: thumb_cache_dir() is the library's thumbs without a chosen folder (as main); a chosen folder not proven ours is not measured. Intended.
- set_cache_mb: as main without a chosen folder.
- smart.rs check_writable: a probe made but not written is now removed; other results unchanged.
- Settings > Performance In use: counted on a worker instead of the frame ("Counting..." first). Intended.
- open_library: prefs naming the library's own thumbs by its exact path read as no chosen folder; any other spelling is a chosen folder that is then refused by its look (no owner file). Only hand-edited prefs reach this.
- refresh_preview_sizes: waits for readable(), which is always true without a chosen folder.
Nothing else in main's conditions changes.

## Root cause
For each fix in the newest commits, found from the code before reading the author's account:
- Looks at a chosen folder on the opening/switching thread (910441b54): the cause was that each caller that replaced the cache did its own look and retire in place. MediaCache::replace_rendered is now the one attach point and never looks or retires on the caller's thread when a chosen folder is involved; what a look finds reaches the person through take_library_notices only. Tried other paths: open, switch, change, set_cache_mb, Discard, status from Settings and the control channel all go through it or through workers. The cause is removed. The per-frame dims read in the loupe is main's code (nit above).
- Claim written into whatever folder appeared at the path (910441b54): the claim now carries the identity and creation time of the folder that was checked and is made or dropped by the first look. Cause removed.
- Discard and a change's move at once (910441b54): one rule, thumbs_busy, asked by both. The rule is right, but where it is kept is not: f4950bf81's leave_thumbs_job forgets a job it cannot stop, so the rule is broken by switching away and back (finding 2). That part is not settled at its root.
- f4950bf81 itself (a move kept running after another library opened, now that retiring is off the opening thread): the explicit stop flag is a sound replacement for the stop by retirement for moves and deletes; for Discard the open neither stops it nor keeps it (finding 2).
- Kept thumbnails count as an incomplete move (PRRT_kwDOU1ac_M7JORJ8 / JQZBN): settle_thumbs_job treats kept > 0 as incomplete. Removes the reported cause; the stopped-by-open case skips the settle (nit).
- Temp file in a shard of unknown identity (PRRT_kwDOU1ac_M7JORKA / JQZBP): remove_all now records the failure. Cause removed.
- Cleanup racing a retry (PRRT_kwDOU1ac_M7JORJ- / JQZBL): the delayed cleanup is gone; a folder made for a refused change stays empty. Cause removed (nothing deletes it any more).
- Status on the frame (PRRT_kwDOU1ac_M7JORKE / JQZBG): the control route now starts a worker. Removed for that route.
- Not touched at all: the maintainer's cross-device memory finding (finding 1), which had no thread and is missing from the author's report and reply lines.

## Reply lines
The ten thread replies in the author's report match the code. The REVIEW line does not mention the maintainer's cross-device memory finding, which is still open (finding 1).

## Follow-ups (out of scope)
- Two app processes on one library: the second process's next prefs save writes back the thumbnail folder it loaded (prefs.json last writer wins, library.rs save_prefs). Main does the same for every library setting, smart previews folder included.

## Checks
Run (RUST_TEST_THREADS=2, toolchain 1.98 from the repository's setting unless noted):
- lightcraft-preview lib: 70 passed (69 plus the throwaway probe).
- lightcraft-engine lib, filter thumb: 71 passed; plus the throwaway probe for finding 2.
- lightcraft-ui-egui lib, filters thumbs_folder (7 passed) and performance (21 passed).
- Half-right versions, each reverted afterwards: settle without "kept > 0" fails a_thumbnail_move_that_kept_a_shared_shard_forgets_what_was_prepared; remove_all without the unknown-shard temp-file failure fails a_temp_file_left_in_a_shard_of_unknown_identity_is_a_failure.
- Probes for findings 1 and 2 as described (not committed).
- cargo fmt --all --check: clean. git diff --check style: no CRLF; no other vendor names in new prose or commit messages.
- cargo +stable clippy -p lightcraft-preview -p lightcraft-engine --all-targets -- -D warnings with rustc 1.101.0 (after rustup update stable): clean. ui-egui clippy not run.
Not run: full suites, lightcraft-mcp tests, the wasm check, cargo xtask ci, Windows and macOS builds, the app by hand, a real network share.
