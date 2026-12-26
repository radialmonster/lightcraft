Reviewed: 7c3fa1feeafa7524c7cc1fb799c59fcd7d97290e
Verdict: NOT CLEAN

Review of PR #7029 at claude/7029-d2 (c24e923, b7c4b73, 7c3fa1f) against merge base 1052e8cf2. The newest commit, 7c3fa1f, got the closest reading.

Neighbour list (made before reading the author's report)
- Entry points for Paste, Paste from Previous and Sync: the menu bar, shortcuts, the grid context menu, the bottom bar, the Paste Selected Settings dialog, the control channel and mcp --connect (pending answer), the CLI and headless MCP (in place, run_here), and the web build (wasm job runs at once, done is polled later).
- The AI-mask pending paste (sam feature): Pending::new/finish, check_current, the queue check after the measurement.
- Code shared with Convert Negative of a selection and with the roll: Unchanged (library, rewinds, camera profiles, files, settings) and read_batches (the per-frame profile check).
- Undo and redo (also one that fails part way), library switch, remove, move and relink, a camera profile change.
- The journal: record at start, forget on stop or refusal, NotSaved kept, a worker that dies, the 10,000-entry drain, replay order.
- Auto white balance: needs_own_auto, refresh_auto_wb_in, auto_wb_kept, later edits, the thumbnail level fitted from a cached preview against one decoded from the file.
- Kept-profile notes across commands, the interaction serial, paste_feedback for pending answers and refusals.
The author's lists cover the same ground except a worker that dies (finding 2). The AI-mask path is on their list, but the Auto handoff there does not work (finding 1).

Findings

1. Medium. An AI-mask paste never uses the worker's Auto white balance, so its commit still reads every Auto target on the UI thread.
   crates/engine/src/lib.rs:2772-2786 uses the worked-out settings only when they equal the op's settings apart from wb (`same == **d`). For an AI-mask paste, the worker's settings come from PasteItems with every Object/Describe `seg` set to None (prepare_paste_partial; Pending::new, segment/paste.rs:298/305). The recompute then writes `seg = Some(result)` into the target's settings (segment/paste.rs:436). Pending::finish builds its ops from those settings (segment/paste.rs:461-468), so the equality is always false. Every needy target falls through to sources_with(Thumb) on the session's thread. The plumbing `pending.auto_wb = paste.auto_wb` (segment/paste.rs:105) is dead.
   Scenario: copy Convert Negative (without Negative Measurement) together with a Describe mask. Paste onto 50 unmeasured raws on Auto white balance. The scans are measured on the worker, and the AI masks are recomputed. When the batch commits, the window decodes 50 thumbnails with no progress, which is the cost threads PRRT_kwDOU1ac_M7JGjMn and PRRT_kwDOU1ac_M7JHxlR asked to remove. The reply lines ("the commit reads no file", "Writing the paste therefore reads no file") and docs/background-tasks.md:105 and docs/convert-negative.md:99-100 say the opposite. A throwaway probe confirmed that the plain paste does match, an old-style mask included: the stored Auto equals the scan's after the cached scan was swapped for the demo scene. The AI path was established by reading; a sam build was not run.
   Root-cause fix: match on what Auto reads, not on the whole DevelopSettings. Either compare only the inputs of work_out_auto_wb (what negative::positive and auto_wb read: the conversion through cmd::converts_alike, infrared, crop and orientation, profile, wb scale), or let Pending carry each target's worked numbers and check them against the target's pre-recompute settings. Add a sam-feature test like a_measured_paste_works_out_auto_white_balance_on_the_scan_it_read that pastes an AI mask with the conversion and swaps the cached scan before finish.

2. Low. A paste whose measuring worker dies stays in the journal although it wrote nothing.
   crates/ui-egui/src/negative_task.rs:138 records the call when the job starts; only `done` takes it out (lines 127, 131). If the worker thread panics (a hostile raw escaping the decoder's guards), tasks.rs:149-152 drops the task on Disconnected without calling `done`. The journal then lists a develop.paste that changed nothing, and a replay would paste and measure it. Fix: on a worker that dies, run the stop path, for example by catching the unwind in `work` and returning None, so `done` takes the `_ =>` branch and forgets the call. The same applies to any future frontend-journaled task.

3. Low (test proves less than the reply says). The apply-time refusal when the camera profiles change between plan and write (Unchanged::check, crates/engine/src/cmd/negative.rs:716) has no test. Only the per-frame check in read_batches is tested (a_frame_decoded_with_other_camera_profiles_is_not_measured). The reply to PRRT_kwDOU1ac_M7JGjMl claims both parts, and the REVIEW reply says the stale-profile case is "tested and fails without its fix". By reading, no test reaches that branch, so removing it would leave every test green. Fix: a test that plans, changes the profiles key before apply, and expects the "camera profiles changed" refusal with the settings unchanged.

Nits
- lib.rs:2774: `worked_out.iter().find` for each needy photo is O(n x m) over a paste's targets. A HashMap by PhotoId fits a 10,000-photo sync better. Negligible for typical rolls.
- docs/convert-negative.md, paste paragraph: "has it worked out in the background too" should name the AI-mask exception, or the fix in finding 1 should remove the exception.

Checked and holding
- The d2 rule: needs_own_auto still decides which photos get a new Auto (pasting_the_same_conversion_again... covers d1's over-application). The worker's Lanczos fit through DecodedSource::fit is identical to SourceRef::Fit. ReadFacts gives the same info as sources_with. A frame that did not load gets no worked entry and takes the read path. Order in read_batches and Measured::fill is preserved.
- Journal: NotSaved keeps the entry (test verified). interaction is checked first and stripped for record_call and forget_call alike. A refused second paste toasts. Kept-profile notes are re-added inside the writing command.
- Unchanged: rewinds count failed undos too. Relink, move and remove compare the catalog Source and deleted flag. Edits of other photos pass, as documented. profiles_key is content-based and cached, with no test races: the env overrides are set only in subprocess tests.
- No catalog or look version change. No CRLF, scratch files or other vendors' names in the diff or the commit messages.

Follow-ups (out of scope)
- Convert Negative of a selection still works out Auto on the UI thread at commit (cmd/negative.rs ConvertRun::apply through refresh_auto_wb_in), as the author notes. Scenario: convert 50 raws on Auto, and the window stalls after the activity row ends.

Checks
Ran (RUST_TEST_THREADS=2, at 7c3fa1f):
- cargo fmt --all --check: clean.
- lightcraft-engine lib tests, filters negative (160 passed), paste (51 passed), auto_wb (42 passed).
- lightcraft-ui-egui lib tests, filter tests::negative: 35 passed.
- A throwaway engine probe (not committed): a plain paste and one with an old-style mask both commit the worker's Auto without a read.
- cargo clippy -p lightcraft-engine -p lightcraft-ui-egui --lib --tests -- -D warnings: the engine is clean. ui-egui fails only on the 20 known drop_non_drop errors, all in test files this PR does not touch (icon_button_tests, tests_text_button, point_color_controls_tests, history_sdk_action_tests, date_picker/interaction_tests).
Not run: the sam-feature build (finding 1 is by reading), GPU tests, the wasm check, the full suites, cargo xtask ci, desktop control-channel and MCP runs, and reverting the author's fixes to re-run their tests (the author reports doing so).
