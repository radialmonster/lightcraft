Reviewed: 12878029722d5bed83ff1d353ccdf64655f07580
Verdict: CLEAN

Review of pull request #7029 as a whole: claude/7029-d6 against its merge base with upstream main (51efa7e9b). The newest commits were read closely: 65a9cc758 (merge of main) and 128780297 (the profiles flag decided by what each read was asked, and the plan's look-ups as hash sets).

Neighbour list (mine, made before reading the author's report)
- Every reader of Reads.profiled / Measured::profiled: Unchanged::check from PasteRun::apply, ConvertRun::apply and RollRun::apply; the AI-mask hand-over (Pending.profiles, checked at the active and the queued mask commit).
- Both read passes of MeasurePlan::run (scans, then Auto reads), and Convert's and Roll's single pass, all through read_batches.
- Every kind of read FrameRead can hold: a raw decode in memory (Loaded), a thumbnail fitted from one (Fit), a raw from its file, a JPEG/TIFF from file or memory, a raw with only an embedded preview (preview_only), a smart preview of an offline raw, a demo scene, a photo gone from the catalog (None), a read with another camera profile than the photo's.
- Every way a read can end: loaded with the current key, loaded stale (decode stamped before a change), a file decode that the change catches mid-way, failed (file gone, decode error), stopped.
- The cache side: follow_profiles on lookup and insert (a stale decode cannot be picked at the plan), learn_from_reads and still_hold.
- Ordinary cases that must not change: a plain paste or sync with no conversion (UI and in place), a paste whose targets are already measured (frames 0), TIFF/JPEG/demo pastes and conversions with a profiles change, no profiles change at all, wait:true, CLI, headless MCP, web.
- The merge: run.rs dispatch order (Find Film Defects vs the negative/paste dispatch), the docs table, the segment::paste tests, and main's look-decode, from_proxy and per-selection model key changes in media/session.rs, lib.rs and segment/paste.rs.
- The plan's look-ups (measured set, found index): duplicates and order.
The author's list covers all of these. It has one wrong line (smart preview, see nits).

Findings
None.

Nits
1. The author's report (Root cause and Regression pass) says an offline raw served from its smart preview now refuses the write on a profiles change. The code does the opposite, and the code is right: FrameRead::profiled returns false for SourceRef::Smart (crates/engine/src/media/session.rs:1411), as a smart preview is not developed with the camera profiles (from_proxy: developed_with is None, source.rs:256). Only the report is wrong; the PR body draft and docs don't make the claim. The Smart arm is also the one kind the new unit test (media/tests.rs a_read_depends_on_the_camera_profiles_by_what_it_was_asked) leaves out. A sixth photo with a smart preview and its original offline would pin it.
2. docs/background-tasks.md, Convert/Roll row: "a frame read from a decode made with other camera profiles is not measured" is now true only when the profiles key came back to the plan's value (a profile added and removed during the run); otherwise the whole run is refused. It isn't wrong, but it reads as the normal outcome.

Regression pass (whole diff against main; inputs whose result differs)
The d5 review's whole-PR list still holds: the background split and its activity row, the refusal while another paste measures (with a toast), journal record/forget (kept on NotSaved), the write checks (library, undo/redo count, profiles, file identity, target settings), a pure AI-mask paste refused after an undo or redo, Auto of targets read on the worker from Session::auto_wb_reads, a failed Auto read kept as autoWbKept. All intended.
New in this round, all under a camera profiles change between plan and write:
- A raw read refused as stale (decode in memory, or a file decode stamped before the change): the write is now refused. On d5 it was written unmeasured. Intended; this was finding 1 of d5.
- A raw read that failed for another reason (file gone, decode error): now refused, where d5 wrote it. The toast says to try again, and a retry does what an unchanged run does. Intended.
- A TIFF/JPEG/PNG, demo, embedded-preview raw or smart preview read: not refused, same as d5.
- The AI-mask paste: Pending.profiles is now recorded whenever a raw read was asked, loaded or not, so its delayed commit refuses on a change in the same cases. Intended.
- With no profiles change: no difference. The found_at map and measured set give the same results as the linear scans, because `asked` holds each item index once (built from enumerate).
- The merge: no conflict changed behaviour. run.rs runs Find Film Defects first, then the negative/paste dispatch with the PR's ids. The docs table keeps both rows. Both tests are kept in segment/paste/tests.rs. Main's other changes in the shared files (look decodes, from_proxy in LearnedFacts, per-selection model key) don't touch the source choice for Auto, read_batches or the profiles check.
Plain paste or sync without a negative: unchanged from main.
- In the app, negative_task::paste runs check_interaction_param (read-only, lib.rs:1336), then PastePlan::may_measure: What::of, which clones the clipboard and lists targets, no reads. It is false, so the call goes to the engine as on main, with no plan built and no wait.
- In the engine the in-place path has MeasurePlan::none, so there are no reads and profiled is false. Unchanged::check runs right after the plan on the same thread, so it can't refuse.
- A paste refused by the engine (an ended interaction, disabled) is answered by the engine with its own error, as on main.

Root cause
- d5 finding 1 (a raw read refused as stale let the paste through). My own cause before reading the author's: "this run depends on the camera profiles" was derived from how reads ended (Ok and developed_with) rather than from what was asked, so an Err path, which is exactly the stale path, dropped the dependence. 128780297 moves the decision to the read as planned (FrameRead::profiled, an exhaustive match over SourceRef), and read_batches takes it before loading. It is one place for scans and Auto reads, and for paste, Convert and Roll. That is the cause, not a layer above it. The File arm uses Photo::develops_raw, the rule main already uses to decide whether a photo's keys depend on the profiles key (media/session.rs:25), so it adds no second rule.
  - Probes for the same fault by other paths: a decode stale already at the plan can't be picked, because get_source and insert_source call follow_profiles and evict it (media/cache.rs:183, :360, :469). A file decode caught mid-way is stamped with the old key and refused, and the run is profiled by the File arm. An Auto-only raw read is case 2 of the new test.
  - The only remaining way to write an unmeasured frame after a stale read is a key that returns to the plan's value (a profile added and removed during the run). There the profiles the write sees are those of the plan, so writing is correct.
- PRRT_kwDOU1ac_M7JQZKV (Auto depends on which source is cached): settled at the root in c95ef18 (one source choice, Session::auto_wb_reads, used by refresh_auto_wb, every commit and the paste plan). 128780297 doesn't touch it. The test a_measuring_paste_reads_auto_white_balance_where_refresh_auto_wb_reads_it passes on this head.
- PRRT_kwDOU1ac_M7JQZKX (mixed paste reads at the commit): settled at the root (auto_reads_alike compares only what Auto reads, and the commit takes only the WB). I re-ran the maintainer's scenario end to end on this head with a scratch probe (not pushed). The steps: PastePlan of a conversion plus AI masks onto a raw target on Auto, with its raw scan in memory; run; apply, which gives pending; answer the selection in flight and complete the masks; for the second variant, replace the target's Thumb and Preview in memory with a very different picture; then segment_poll. Both variants write the worker's Auto (8537/98) with the decoy in memory or not, the target is measured, and its new masks are kept. So the commit read no file.
- No new flag, retry, wait or special case was added by this round. One per-load tuple field was removed, and one function was added.

Reply lines (checked)
- PRRT_kwDOU1ac_M7JQZKV line: true on this head (test passes; source choice unchanged by 128780297).
- PRRT_kwDOU1ac_M7JQZKX line: true on this head (probe above). It says "Covered by the segment::paste tests". an_ai_mask_paste_commits_the_auto_white_balance_its_worker_worked_out covers the commit with hand-built WorkedWb. The end-to-end path was confirmed by my probe, not by a committed test.
- REVIEW line: true. Its claim that the tests "fail without the fix" was confirmed (below).

Out-of-scope follow-ups
- Lens database reload during a background paste: the decoded raw depends on the lens profile (media/quick.rs:229-233), and nothing checks lens_profiles::generation between plan and write. Main's media cache doesn't evict decoded sources on a lens reload either, so main's in-place paste measures on the same pre-reload decode. The gap is the cache's (main), not this PR's window. Title: "Decoded sources are not dropped on a lens database reload", crates/engine/src/media/cache.rs:183 (follow_profiles covers camera profiles only).
- An imported camera profile re-imported with other bytes under the same id during a run (dcp_profiles.rs:146) is checked nowhere by Unchanged (it compares the profile id). Rare, and main's Convert batch has the same window.

Checks run (RUST_TEST_THREADS=2, at 12878029)
- cargo fmt --all --check: clean. git diff --check over the PR: clean. No CRLF. No other vendors' names in the commit messages. No scratch files in the diff.
- lightcraft-engine lib (built with sam and denoise, as the app builds it): negative 168, paste 60, auto_wb 45, journal 6, media::tests 45, all pass. This includes the sam tests for both threads and the new tests.
- lightcraft-ui-egui lib: tests::negative 36 and kept_profile 9 pass.
- Revert check: with read_batches back to d5 (profiled from loads that succeeded) and the File arm false, both new tests fail. The stale test fails at case 1 (the raw scan) and the unit test fails at the gone raw file ([false, …] vs [true, …]). Restored after.
- Scratch probe for PRRT_kwDOU1ac_M7JQZKX: passes as described. Removed, not pushed.
- cargo clippy -p lightcraft-engine --features sam --lib --tests -D warnings: clean (only the workspace's unused-patch notices).
Not run: cargo xtask ci, cargo xtask wasm (only engine-internal logic changed in 128780297; the author reports it passing), the full engine and ui-egui suites, ui-egui clippy, GPU tests, desktop control-channel or MCP runs, the author's half-right builds (taken from their report).
