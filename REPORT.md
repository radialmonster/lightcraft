Reviewed: c95ef1839c204a0a24249edc00b897b3a88c7cef
Verdict: NOT CLEAN

Review of pull request #7029 as a whole (claude/7029-d5 against merge base 1052e8cf with upstream main). The newest commit, c95ef18, was read closely.

Neighbour list (mine, made before reading the author's report)
- The three commands from every entry point: shortcuts, menu bar, grid menu, bottom bar, the Paste Selected Settings dialog, and the control channel / mcp --connect (run_ui_command). The CLI, headless MCP, web and wait:true run in place.
- Auto white balance: refresh_auto_wb (single photo, develop.wb auto, presets), refresh_auto_wb_in (every commit), Auto Sync's own_auto_wb, sources_with and its other callers. For each, what is in memory: an own Thumb beside a separate Preview, only a Preview, only a Full, nothing, a denoised picture, a smart preview.
- Which targets need an Auto: measured ones, ones that keep their measurement but whose conversion changes, ones the paste puts on Auto, failed reads.
- The AI-mask path (Pending active and queued): segments cleared at the plan and new ones added before the commit; the WorkedWb hand-over.
- Camera profiles: a change between plan, worker load and write; a cached decode taken at the plan that goes stale before the worker loads it; a file decode that the change catches mid-way; JPEG and TIFF scans.
- Unchanged::check for Convert, Roll and paste (the new `profiled` argument).
- Journal, undo/redo, library switch, removal and relink, a stop part way, a failed save: unchanged by c95ef18, covered by the d4 review.
- Cost on the UI thread at the plan: frame_reads, read_facts, candidate selection for large selections.
The author's list covers all of these except a stale decode refused on the worker, which is where finding 1 is.

Findings
1. Medium. This is a regression from the nit-3 change in c95ef18. When the camera profiles change during the run, a raw read refused as stale no longer stops the write. The targets are written unmeasured, and their Auto is kept.
   Where: crates/engine/src/cmd/negative.rs:832-838 (read_batches). A load that fails the fits_profiles check returns Err(PROFILES_CHANGED). `profiled` is set only on the Ok path (`source.developed_with().is_some()`). Unchanged::check (negative.rs:763) now looks at profiles_moved only when `profiled` is true. Callers: paste.rs:166 and :171, negative.rs ConvertRun::apply and RollRun::apply.
   Scenario: paste a conversion without its measurement onto raws on Auto whose previews and thumbnails are in memory (an ordinary state after browsing them). A camera profile is added to the profiles folder after the plan and before the worker loads them. The same thing happens when the change lands while a file decode runs, since the decode is stamped with the old key. Every such read fails with "the camera profiles changed while the photo was read: try again", and Reads.profiled stays false. apply passes the check, and the paste is written. Each target is converted from the preset's levels and listed in notMeasured, and its white balance is kept (autoWbKept). The other outcomes differ:
   - On d4 the whole paste was refused with the toast "the camera profiles changed".
   - On main the synchronous read re-reads it (read_fitting) and measures it properly.
   - A raw whose decode finished just before the change is refused at the write.
   So the same event gives opposite results depending on timing. The body and docs/convert-negative.md ("refuses the paste only when a raw was read") are not true here.
   Proved with a scratch unit probe (not pushed). It builds a MeasurePlan whose raw read carries another profiles key and runs it. found = Err("the camera profiles changed while the photo was read: try again"), and profiled() = false. So the check at apply skips the profiles test.
   Root-cause fix: `profiled` means "what this run made depends on the camera profiles". A read refused because its profiles are stale is the clearest case of that, so it must count. In read_batches, carry the flag with the error: for example, the stale branch returns its error together with `profiled = true`, and sink adds it to `made.profiled`. A test is needed: a stale raw read in a paste, a Convert and a Roll, each with profiles moved, must be refused. A half-right version that sets the flag only for scans and not for the Auto reads must fail it.

Nits
- MeasurePlan::new (negative.rs:486) runs `asked.iter().any(|(a, _)| a == i)` for every item on the UI thread, and run does `asked.iter().position` per Auto read. That is quadratic in the selection: about 10^8 comparisons for a 10 000 photo paste, on the window's thread at the plan. A HashSet of asked indexes fixes it.
- The in-place paste still stores neither its scans nor its Auto reads in the cache (as in d4). Not a regression of this round.

Regression pass (whole diff against main; inputs whose result differs)
- The d4 review's list still holds: the background split, the refusal while another paste measures, journal record and forget (kept on NotSaved), the write checks (undo/redo count, profiles, file identity, target settings), and a pure AI-mask paste refused after an undo or redo. All intended.
- New in c95ef18:
  - A target on Auto that has a thumbnail, a Full source or nothing in memory now gets its pasted Auto from the same source as refresh_auto_wb, where d4 used the scan's fit. On main the commit read sources_with(Thumb), so this is the same source as main, read at the plan instead of the write. Intended.
  - A target that keeps its measurement but whose conversion changes is read on the worker. Same numbers as main unless the cache changes in between, and then the plan's memory wins. Intended.
  - A failed Auto read ahead means the photo keeps its WB and is listed in autoWbKept, even if the file is back by the write. Main read it again at the write. Intended (no UI-thread read).
  - A profiles change with no raw read (TIFF, JPEG, demo, smart preview) no longer refuses Convert, Roll or paste. Intended. With a raw read that fails as stale it no longer refuses either: not intended (finding 1).
  - refresh_auto_wb, refresh_auto_wb_in in place and sources_with are rearranged: same source choice, same facts (read_facts equals the old inline match) and the same insert and learn order. No difference found. The early return for an empty needy list became a loop over no chunks: same result.
  - The activity row total counts the Auto reads, and the reply's `frames` counts scans only. Intended.

Root cause
- Thread PRRT_kwDOU1ac_M7JQZKV (Auto depends on which source is cached). Cause: two owners of "where Auto reads a photo". The worker copied one branch of source_ref_plain's Thumb choice (fit the Preview) instead of asking it. c95ef18 removes the copy. Session::auto_wb_reads (media/session.rs:1188) is frame_reads at Thumb level, and refresh_auto_wb, every commit (auto_wb_here) and the paste plan all call it. One fact source (read_facts) and one calculation (work_out_auto_wb) serve all three. That removes the cause, not the symptom. Probed other paths: the AI-mask commit (below), a target on Auto that keeps its measurement, a TIFF from file, nothing in memory. All agree with refresh_auto_wb at the plan's memory.
- Thread PRRT_kwDOU1ac_M7JQZKX (mixed paste reads at the commit). Cause: the commit compared whole settings, and the AI masks change them. Already moved to auto_reads_alike (lib.rs:602), which compares only what Auto reads: profile, infrared, hot pixels and conversion. A lens choice is not compared, but a mask stage cannot change it. c95ef18 keeps that and adds failures to the hand-over. At the root.
- Item 2 of d4 (the commit still read for kept-measurement and failed targets). Cause: the read-ahead covered only measured targets and dropped failures. Now candidates are measured targets or needs_own_auto (the commit's own rule), and failures are carried in WorkedWb.failed through one `settle`. At the root, checked by a half-right build (below).
- Nit 3 (profiles check counts reads that use no profile). The new `profiled` flag answers it, but it is derived from success rather than from dependence on the profiles. That is the layer above the cause and produces finding 1. Not settled at its root.

Reply lines
PRRT_kwDOU1ac_M7JQZKV: Checked on c95ef18. A target on Auto with its own cached Thumb beside a separately decoded Preview now gets the Auto that refresh_auto_wb gives from the plan's memory: the Thumb, not a fit of the Preview. The worker asks the same source choice (Session::auto_wb_reads) as refresh_auto_wb and every commit, and the test a_measuring_paste_reads_auto_white_balance_where_refresh_auto_wb_reads_it covers that case with the target on Auto before and with the paste bringing Auto, and checks a new measurement. It passes, and a decoy thumbnail in memory at the write changes nothing.
PRRT_kwDOU1ac_M7JQZKX: Checked on c95ef18 with the exact scenario: a paste of a conversion together with AI masks onto a raw target on Auto (own Thumb and Preview in memory), committed after the masks were computed, with a different thumbnail put in memory before the commit. The new segments are kept, the target is measured, and its Auto equals refresh_auto_wb on the plan's memory, not the decoy (13848/144 against 3862/23), so the commit read no file. The commit compares only what Auto reads (auto_reads_alike) and takes only the white balance.

Checks run (RUST_TEST_THREADS=2, at c95ef18)
- cargo fmt --all --check: clean. git diff --check over the PR: clean. No CRLF, no other vendors' names in added lines or commit messages, no scratch files.
- cargo clippy -p lightcraft-engine --features sam --lib --tests -D warnings: clean. cargo clippy -p lightcraft-engine --lib -D warnings: clean.
- lightcraft-engine lib --features sam: negative 166, paste 59, auto_wb 43, journal 6. All pass; the counts include my two scratch probes.
- lightcraft-ui-egui lib: tests::negative 36 and kept_profile 9 pass.
- Scratch probe for PRRT_kwDOU1ac_M7JQZKX (segment::paste, full PastePlan -> run -> apply -> Pending -> segment_poll, both with and without the paste bringing Auto): passes as described in the reply line.
- Scratch probe for finding 1: confirms profiled() is false for a raw read refused as stale.
- Half-right build: Auto planned only for measured targets. a_measuring_paste_reads_the_auto_of_a_target_that_keeps_its_measurement_on_the_worker fails there, as it should.
Not run: cargo xtask ci, cargo xtask wasm, the full engine and ui-egui suites, ui-egui clippy --tests, GPU tests, desktop control-channel or MCP runs, the author's other reverted runs (taken from their report).
