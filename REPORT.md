# PR #6935, step d9 (thumbnail cache folder per library, issue #903): the three findings of the d8 review
Head: eb178b64af3207c2d814f9f97d5ccbccd6a2ab1d (branch claude/6935-d9, from claude/6935-d8 f4950bf81). Merge base with upstream main: d646a0da8. Main not merged.

## Root cause
1. A cross-drive move read a whole entry into memory, followed links and blocked on a FIFO. Why: move_one's copy (disk.rs, was std::fs::read(src)) opened the source itself instead of through the cache's one bounded opener (open_entry + regular file + MAX_ENTRY_BYTES, as read_regular and reads_whole do). Fixed there: copy_across opens with open_entry, refuses a non-regular file or one past the bound (a failure, the source stays), streams with io::copy over take(MAX+1) and checks the count. Other symptoms of that cause (FIFO wait, moving a file the cache would never read, an endless job keeping every later change refused) go with it.
2 and 3. After a switch away and back, a second Discard or a change ran beside the first Discard's deletion; the refusal text offered a stop Discard lacked. Why: a ThumbsJob's stop was Option, None for Discard (previews.rs start_thumbs_job "clear", None), so leave_thumbs_job could only forget a Discard, and DiskCache::clear had no way to be stopped. Both findings come from that one Option. Fixed by making the wrong state impossible: ThumbsJob.stop is a plain Arc<AtomicBool> made by start_thumbs_job for every job, the row is always Cancel::Flag, leave_thumbs_job stops whatever job it takes, and Discard deletes through DiskCache::clear_until(stop) (asked before the listing and between files; clear() is clear_until(never), unchanged for every other caller). No process-wide list. With every job stoppable, "stop it" in both messages (previews.rs discard_chosen and thumbs_change_job) is now true; the texts are unchanged.
Earlier rounds in common: the job slot belongs to the open library while the job's life did not; d8 tied moves to it by a stop, this step ties the last kind (Discard) the same way, so the rule is one: leaving a library stops its job.

## Neighbour list
- move_one callers: move_all only (changed through copy_across). Same-drive rename path: not affected (no read). reads_whole, read_regular: already bounded (covered).
- DiskCache::clear callers: PreviewCache::clear (lib.rs:270) not affected (clear() = never stop); Discard of a chosen folder: changed.
- ThumbsJob builders: start_thumbs_job (Discard and change), the panic test in previews.rs: changed. Whole-repo search for ThumbsJob, start_thumbs_job, leave_thumbs_job, DiskCache::clear, copy_across, including cfg(windows)/macos/wasm32: no other uses; discard_chosen and ThumbsJob are cfg(not wasm32); clear_until compiles on wasm (wasm check ran).
- Window (menu, shortcut, Settings), control channel: Discard rest runs on a worker, now stoppable from its row and by an open. CLI, MCP: rest runs in place, no open in between: not affected.
- Quit: a Discard row is now Cancel::Flag, so Quit should treat it as other stoppable tasks (as docs/background-tasks.md says for moves; not checked in the app).
- Stopped Discard: answer is the not-cleared error with "stopped"; folder size marked unknown and counted again (as for any incomplete clear).

## What changed
- preview/disk.rs: copy_across (bounded, streamed) used by move_one; DiskCache::clear_until.
- engine/cmd/previews.rs: ThumbsJob.stop not optional; start_thumbs_job makes it; Discard uses clear_until; leave_thumbs_job stops any job.
- docs/whats-new.md:27 "are each refused while the other runs"; docs/background-tasks.md Discard row: Cancel::Flag, stopped by another library opening.

## Tests (fail without the change: run reverted)
- preview a_move_across_drives_leaves_an_entry_past_the_bound_in_place: copy_across of a sparse entry one byte past the bound fails, source stays, no temp file; one within the bound moves. With main's unbounded read put back: fails (the copy succeeds). Half-right versions: metadata length check only, or take/count check only: each alone still fails the oversize entry, so the test passes; both are kept because a file can grow after the check.
- engine a_discard_left_by_a_switch_away_and_back_deletes_nothing_beside_the_next_one: Discard pending, open another library, open it again, second Discard accepted; the first deletion then answers stopped and leaves the thumbnail; the second deletes it. With Discard's clear not stopped (clear() put back): fails (first answers ok and deletes).

## Checks
Ran: cargo fmt --all --check clean; cargo +stable clippy -p lightcraft-preview -p lightcraft-engine -p lightcraft-ui-egui --all-targets -D warnings with rustc 1.101.0 (rustup update stable: unchanged, already newest): clean; preview lib 70 passed; engine lib filter thumb 71 passed; ui-egui lib filter thumbs_folder 7 passed (RUST_TEST_THREADS=2); cargo xtask wasm: passed (after adding the wasm32 target to the 1.98 toolchain; a first run failed only because it was missing).
Not run: full suites, mcp tests, cargo xtask ci, Windows and macOS builds, the app by hand.
Regression over changed lines: results differ from d8 only for (a) a cross-drive move of a non-regular or >2 GiB entry (now a failure, left in place; d8 moved it), (b) a Discard of a chosen folder when its row is stopped or another library opens (now stops; d8 ran to its end), (c) Quit during such a Discard (expected to ask, as for other stoppable tasks; not checked). Libraries without a chosen folder: unchanged.

## New issues (not touched)
- A Discard stopped before its first file answers "...: stopped, so nothing there was deleted (drive disconnected?)." (previews.rs not_cleared, first branch): the drive hint is wrong for a stop. Main has no such path (new in this PR).
- The d8 review's nits other than the two texts stay open: a move stopped by another library opening is never settled (previews.rs leave_thumbs_job vs settle_thumbs_job); control-channel status starts one worker per request.

## Thread lines
The ten d8 thread replies are still true. REVIEW line, changed: add "A move across drives now opens each thumbnail as the cache does and streams it: a file that is not a regular file within the cache's size limit is left in place as a failure (the maintainer's memory finding). Discard Preview Cache can be stopped like a move or delete, and opening another library stops it, so a Discard or change started after switching back never runs beside it."

## Pull request (whole text)
Title: Choose the thumbnail cache folder per library

Body:
Fixes #903

The thumbnail cache can now live outside the library: Settings > Performance > Preview cache > Choose Folder..., saved with the library in prefs.json. This helps when the library is on a network share or a slow disk. Use Library Folder goes back to `thumbs` in the library. Automation, the command line and MCP use `library.thumbnailCacheLocation {path?, reset?, existing?: move|leave|discard, wait?}`; with no `path` or `reset` it reports where the folder is, whether it is available (and if not, why), whether it holds thumbnails, their size when known, and the last thumbnail folder job. The web version keeps thumbnails in the browser and has no such setting.

Choosing a folder
- Only absolute folders are accepted, never one inside a library's folder (this library's or another's, however it is named), nor one inside the folder in use. The folder in use named another way (a link, `..`, letter case) is recognised as that folder.
- Choosing a folder marks it as the library's: an owner file (`.lightcraft-thumbs-owner`) holds a word that is also saved in prefs.json. A folder marked by another library can't be chosen. A folder with no mark (new, emptied by hand, restored from a backup without it) is marked after the change is made, by the first look at it, and only while it is still the folder the change checked (same identity and creation time): if it is gone by then, or another folder is at its path, nothing is written and the person is asked to choose it again.
- The new folder is used at once. The thumbnails already cached can be left, or moved or deleted in the background (a move across drives streams each file and leaves one that is not a regular file within the cache's size limit in place, as a failure), with a row in the activity stack that can stop it. A shard folder that is also part of the new folder (a link or a mount) is left and reported as kept. What a stopped or failed move does not handle stays in the old folder; opening another library stops it.
- From Settings and the control channel both folders are checked on a worker and the change is made without waiting on either folder; the answer comes when the change is made, and the job says when its move or delete ends. From the command line and MCP, `wait` holds the answer until then.
- A folder made for a change that is then refused stays, empty, with nothing written in it, and the refusal says so.

Only a folder proven the library's is used
- Every read, write, prune, count, Discard, move and delete of a chosen folder goes by one question: does its owner file hold the library's word now? Each cache starts closed and closes again whenever a look finds the folder away or without the mark. So another drive mounted at the same path, a folder that came back as another library's, or a prefs.json naming another library's folder never has its files read, written or deleted. A move or delete asks again before its first file and every 256 files.
- Two libraries share a folder only when one's preferences were copied from the other's (same word). Each keeps within its own size limit, and a Delete or Discard in one empties it for both; each renders what it needs again.
- A chosen folder is never made by the cache. While it is missing, thumbnails stay in memory only and nothing is written to the library's drive instead; Settings says "folder not available" on its In use row.

Opening, switching, changing, Discard and status never wait on a chosen folder
- Opening or switching a library does no work on its chosen folder on the calling thread: the cache is attached closed, and the cache used before is retired and the new one's first look made on a thread of their own. Whatever a look finds (missing, or not the library's) is said once through the library's notices, when the library opens or later. Until the folder is proven the library's, nothing is read from it.
- Settings counts the folder on a worker, and a status request over the control channel looks at it on a worker. The low-disk notice does not measure a folder that is missing or not the library's.

Discard Preview Cache
- It discards the previews in memory at once. With a chosen folder, its thumbnails are deleted on a worker with an activity row, answered when that ends, with how many it deleted, could not delete or could not list, and why it stopped. Like a move or delete, it can be stopped from its activity row, and opening another library stops it before its next file. One thumbnail folder job runs at a time: Discard is refused while a change's move or delete runs, and a change while Discard runs. A library that keeps its thumbnails in its own folder discards them in place and is answered as before.

Tests
Preview, engine and UI tests cover every path (read, write, prune, count, clear, move, delete, status, open, switch) against every state of the folder (the library's, away, another library's mark, no mark, replaced at its path with no look in between); a claim bound to the folder checked (away at the first look, another folder at the path); opening and switching to a library whose folder never answers (the look held by a gate: the opening thread is free, nothing is read or said until it answers); one job at a time both ways; Discard without a chosen folder as before; moves and deletes with shared shards, failures, stops and temp files; a move across drives of an entry past the size limit; a Discard left by a switch away and back; and frames that keep running while a write, a count, a check or a status look is held.

Checks run: fmt; clippy -D warnings --all-targets on preview, engine and ui-egui (stable 1.101); the wasm check; preview lib tests; engine tests filtered to thumb; UI tests filtered to thumbs_folder; earlier rounds also ran library, clear, previews, preferences, smart previews and disk space engine filters, Settings performance UI tests and MCP lib tests. Not run: full suites, Windows and macOS test runs.
