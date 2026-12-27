Reviewed: eb178b64af3207c2d814f9f97d5ccbccd6a2ab1d
Verdict: CLEAN

Review of PR #6935 (thumbnail cache folder per library, #903), last round: only commit eb178b64a since the d8 review's head f4950bf81, judged against the three d8 findings.

## Root cause
Finding 1's cause was that move_one opened the source itself instead of through the cache's bounded entry opener; copy_across now opens with open_entry (O_NONBLOCK on Unix), requires a regular file within MAX_ENTRY_BYTES, and streams through take(MAX+1) with a count check, so the memory, link-to-FIFO and endless-job symptoms all go with it. Findings 2 and 3 came from ThumbsJob.stop being an Option that was None for Discard, so leaving a library could only forget a Discard; stop is now always present, created by start_thumbs_job, the row is always Cancel::Flag, leave_thumbs_job stops whatever job it takes, and Discard deletes through DiskCache::clear_until(stop). That removes the cause (one rule: leaving a library stops its job) rather than adding a special case, and the "stop it" texts are now true for every job.

## Neighbour list (changed lines and their direct callers)
- copy_across: only caller move_one (same-drive rename path unchanged); the oversize/non-regular source stays as a failure, temp removed. Windows: open without O_NONBLOCK, std opens with FILE_SHARE_DELETE so remove_file(src) while the handle is open works.
- clear_until: Discard of a chosen folder; clear() = clear_until(never) for PreviewCache::clear and every other caller, unchanged.
- start_thumbs_job: discard_chosen and make_change (stop now taken from the job: same flag as before for moves/deletes); the in-module panic test. No uses under cfg(windows)/macos/wasm32 (searched).
- leave_thumbs_job: only open_library (library.rs:1387), every open path.
- Activity row: Discard is now cancellable, so Quit lists it among tasks it would cut short (activity.rs running_cancellable); before, Quit cut it short silently. Nothing is lost on either: undeleted thumbnails stay valid.

## Regression pass (eb178b64a vs f4950bf81)
Differs only for: a cross-drive move of a non-regular or >2 GiB entry (now left in place, counted failed); a Discard of a chosen folder stopped by its row or by an open (now ends early, answer is the not-cleared error naming "stopped"); Quit while such a Discard runs (now asks). Each intended. Libraries without a chosen folder, same-drive moves, CLI/MCP in-place runs: unchanged.

## Findings
None.

## Notes
- A Discard stopped before its first file says "...: stopped, so nothing there was deleted (drive disconnected?)." (previews.rs:2546): the drive hint is wrong for a stop by the person or by opening another library. Text only; the author lists it too.
- The preview test makes a sparse 2 GiB+1 file; on a Windows CI disk without sparse support it allocates lazily but may be slow. Not blocking.
- A Discard stopped by an open after forget_preview_sizes leaves thumbnails on disk with the prepared-size records forgotten; they are counted again, nothing wrong is shown.

## New issues
None new beyond those the author already lists (wrong drive hint above; a move stopped by an open never settled; status starting a worker per request).

## Checks
Ran: cargo fmt --all --check (clean); cargo +stable clippy -p lightcraft-preview -p lightcraft-engine --all-targets -D warnings with rustc 1.101.0 (clean); preview lib tests 70 passed; engine lib filter thumb 71 passed (RUST_TEST_THREADS=2); engine test a_discard_left_by_a_switch_away_and_back... with Discard's clear() put back: fails (import.rs:11089), restored after.
Not run: ui-egui tests and clippy (no ui-egui change in this commit), wasm check, full suites, Windows/macOS, the app by hand, a revert run of the preview test (the author reports it).
