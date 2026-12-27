Reviewed: a8cd2bd21eebd7f37e89936ad13d395cce9ea58b
Verdict: NOT CLEAN

Review of pull request #7029 as a whole (claude/7029-d4 against merge base 1052e8cf with upstream main), newest commits a2b2a99 and a8cd2bd read closely.

Neighbour list (mine, made before reading the author's report)
- The three commands from every app entry point: Cmd+V and Cmd+Alt+V, the menu bar, the grid context menu, the bottom bar button, the Paste Selected Settings dialog, the control channel and mcp --connect (all through run_ui_command), and the CLI, headless MCP and web, which run in place through run_here.
- Journal: record at start, forget_call matched by value, the NotSaved path, a worker that dies, a library switch while measuring, the journal's 10 000 entry trim, an identical call journaled in between.
- Undo and redo: the new rewinds counter at every write: paste apply, Pending activation and finish, Convert and Roll apply.
- Pending AI-mask pastes, active and queued, with and without a measured conversion; a pure AI-mask paste as on main.
- Camera profiles: a cached decode with old profiles, a change between plan and write, JPEG and TIFF scans that use no camera profile.
- File identity: Recently Deleted, relink, a content change at the same path, a first hash learned during the run.
- Auto white balance: worked out on the worker versus what refresh_auto_wb reads. That is the Thumb level: a cached Thumb source first, else a fit of a cached Preview or Full, else the file. Also photos whose read failed, targets that already had a measurement, and the AI path.
- The cache: the decoded scans are no longer stored, so the loupe decodes again.
- Kept-profile notes, notMeasured, the `from` of Paste from Previous, empty targets, Sync without AI, the interaction serial.
- Convert Negative of a selection and the roll, which share Unchanged and read_batches.
The author's list covers all of these except the Thumb-level source in memory, which is where the finding below is.

Findings
1. Medium, regression. The pasted Auto white balance is not the photo's own Auto when a thumbnail-level source is in memory. See crates/engine/src/cmd/negative.rs:514 (the worker always fits the scan) with :470, and crates/engine/src/lib.rs:2784 (the commit takes those numbers and skips its read).
   On main, the commit's refresh_auto_wb_in reads sources_with(Thumb), the same read refresh_auto_wb and every other Auto use. In source_ref_plain, a cached Thumb source comes first, and a fit of a cached Preview only when there is none. The worker here always works Auto out on src.fit(Thumb) of the Preview scan. Then commit_with_worked_out_wb stores those numbers without reading.
   An ordinary case: the target was set to Auto earlier in the session. That read stored its Thumb source (sources_with stores, media/session.rs:1170). Paste a conversion without its measurement onto it: the stored temp and tint differ from what Auto gives on that photo afterwards, and from what main stored.
   Checked with a scratch test, not pushed. It is a copy of a_measured_paste_works_out_auto_white_balance_on_the_scan_it_read (tests/negative.rs:2488) that also inserts a different Thumb source, then runs an in-place develop.paste. Result: pasted (6637, -6), refresh_auto_wb (5813, 2). The author's test inserts only a Preview, so it cannot see this. The replies to PRRT_kwDOU1ac_M7JGjMn and PRRT_kwDOU1ac_M7JHxlR ("the same number the commit would get by reading") are not true in this case.
   Fix at the root: in MeasurePlan::new, for each photo on Auto, resolve the Thumb read as refresh would (self.media.source_ref with the photo's new settings at SourceLevel::Thumb). If it is a cached Thumb source (SourceRef::Loaded), hand that DecodedSource to the worker and work Auto out on it. Otherwise fit the scan as now. Extend the test with a cached Thumb source that differs from the scan, and assert equality with refresh_auto_wb.

Nits
- The reply lines overclaim. "Writing the paste therefore reads no file" (body, and JHxlR) does not hold for two kinds of target, which the commit still reads on the UI thread as main does. One is a target whose scan failed to load on the worker (worked-out Auto is None, so refresh_auto_wb_in reads it again: an offline or slow volume blocks the window). The other is a target of the same paste that already had a measurement but needs a new Auto because the conversion changed. The REVIEW line "A paste that writes nothing ... leaves the journal" does not hold for an AI-mask paste that Pending refuses later: its call stays journaled, as on main.
- Unchanged::check refuses on any camera-profile change (cmd/negative.rs:722), also when every scan read was a JPEG or TIFF that uses no camera profile. Convert, Roll and paste of film scans then answer "try again" needlessly. Rare.
- The in-place paste no longer stores the decoded scans in the cache, as measure_each did. The loupe decodes each target again after a paste, as Convert already does on main.
- forget_call matches by value. After the 10 000 entry trim, an older identical call could be removed instead. Practically unreachable.

Regression pass (whole diff against main; inputs whose result differs)
- App paste, Paste from Previous and Sync that bring a conversion without its measurement onto unmeasured photos: they answer {pending, frames} and write later on the UI thread. Intended (issue).
- Any paste or sync in the app, wait:true included, while one measures: refused with a toast. Intended (design, tested).
- A call with an ended interaction serial: refused as on main. With a live serial: journaled without it, as dispatch does. Same as main.
- Journal: recorded at start, so calls made while it measures are listed after it. Removed when nothing is written. Kept on NotSaved. Intended, and tested.
- Convert, Roll and paste write checks: before, a commit count; now undo/redo count, profiles key, file identity and target settings. Differences: edits, ratings and imports of other photos now let the result through (intended, documented). An undo of any photo now refuses (main missed an undo of other photos). A profile change or a content change at the same path now refuses. The message now names the cause. Intended.
- A pure AI-mask paste (no conversion): an undo or redo while masks compute now refuses it and keeps the redo history. On main it committed and dropped the redo. This answers thread PRRT_kwDOU1ac_M7JGjMp: a change to code main has, outside the issue, but asked for in review and protective of data. Accepted.
- An AI paste with copied masks and no target settings: the model is now required earlier. Negligible.
- A stale-profile cached decode in Convert or Roll: listed as not measured. The write is then refused anyway. Intended.
- The Auto stored for a measured target on Auto: differs from main when a Thumb source is cached (finding 1). Same as main otherwise.
- Kept-profile notice, notMeasured, `from`, empty target lists, Sync ops and labels: same as main.

Outside reader's pass: no folder probe added on the UI thread (read_facts and frame_reads are cache lookups; profiles_key is the throttled key already used there). No success message after no work. The plan's values reach the delayed write (profiles, rewinds). Replies are built from the job's own run. No new delayed cleanup beyond forget_call (above). One job per kind. The tests wait on the task, with no fixed frame counts.

Out of scope follow-ups
- Convert Negative of a selection works Auto out on the UI thread at commit (cmd/negative.rs, ConvertRun::apply through refresh_auto_wb_in, lib.rs on main around 2777). Scenario: convert 50 raws on Auto, and the window stalls after the row ends.
- A target whose read failed or was offline is read again on the UI thread by refresh_auto_wb_in on main too (lib.rs refresh_auto_wb_in). Scenario: paste onto raws on a disconnected network share.

Checks run (RUST_TEST_THREADS=2, at a8cd2bd)
- cargo fmt --all --check: clean. git diff --check: clean. No CRLF.
- cargo clippy -p lightcraft-engine --lib --tests --features sam -D warnings: clean. cargo clippy -p lightcraft-ui-egui --lib -D warnings: clean.
- lightcraft-engine lib, default features: negative 162, paste 56, auto_wb 42, journal 6, all pass. With --features sam: segment::paste 32 (the four new AI-path tests included), negative 162, auto_wb 42, all pass.
- lightcraft-ui-egui lib: tests::negative 36 pass, kept_profile 9 pass.
- The scratch test for finding 1: fails as described (it was not pushed).
Not run: cargo xtask wasm (no wasm32 target here), the full engine and ui-egui suites, ui-egui clippy --tests, GPU tests, desktop control-channel and MCP runs, a build of main for finding 1 (settled by reading: main's commit and refresh_auto_wb both read sources_with(Thumb)).
