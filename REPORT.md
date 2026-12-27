Reviewed: 23a41f4da481dda48965b7b61f13d184fe816ce3
Verdict: NOT CLEAN

Review of pull request #7034 as a whole (claude/7034-d5 against merge base d4e7ea040 with upstream main), newest commits 9e988b402 (d4) and 23a41f4da (d5) read closely.

Own neighbour list (made before the author's report)
- Every way Detail is left: docked view switch (compare::prepare, every frame outside Detail), ui.set view over the control channel / MCP (same path), full-screen preview (detail::show runs from frame.rs while the docked canvas is skipped, so no leave; on exit to Grid the next docked frame leaves), slideshow (Slide slots, untouched).
- Slots asked for only by Detail vs by other views: Main, Before, Hover, Region, RegionBefore, Preview, QuickFull (only detail.rs asks for them); Second/SecondTile, Compare/CompareRegion, Thumb/ThumbQuick, histograms/scopes (other views). Checked by grep: no other caller asks for a slot only_in_detail names.
- Every caller of release() (now also drops a queued job of a view that held stages): detail.rs:1078 Region/RegionBefore at zoom to Fit, compare.rs Compare/CompareRegion (no stages, unchanged), forget(), forget_all (queue already emptied there).
- Look-ahead state on leave and return: made_for, quick_tried, ahead_thumbnails, prefetched, ahead_cost, ahead_orphans, failed, leave_unreadable_preview; the unsettled-plan branch; look_ahead::clear.
- Grid's own thumbnail asks for a photo the look-ahead also asked for (prepare runs before grid::show in the same frame).
- Web: stage caches in WorkerCore, jobs sent before a retirement and waiting on storage, workers not ready / dead / respawned, inline fallback, message ordering, serde of the new field.
- Undo, edits, Reload (key change), library switch / renderer reset (epoch), running jobs whose results arrive after the leave.
The author's list covers the same ground. Nothing missing that has a real scenario, except the unreadable-preview path below, which the author found too.

Findings
1. Low (behaviour this PR added; same class as the maintainer's third P3) - an unreadable neighbour camera preview is read again at every return to Detail.
   crates/ui-egui/src/panels/detail/look_ahead.rs:272 (leave sets made_for = None) with look_ahead.rs:228-241 (a changed plan re-asks every plan thumbnail through request_thumb_with) and render.rs:1739-1742 (leave_unreadable_preview clears the mark on purpose).
   Scenario: in Detail on photo 2, photo 3's camera preview can't be read. Staying in Detail asks nothing more; G, then back to Detail, queues ThumbQuick(3) again; every round trip repeats it. On main the plan key is unchanged on return, so nothing is asked. Confirmed with a local probe (not pushed) built from the author's test 2: after the first plan settles, a second update in Detail leaves photo 3 un-asked; after compare::prepare in Grid and an update back in Detail, pending = [ThumbQuick(PhotoId(3))] (the probe's last assertion failed). Cost per return: one camera-preview read per such neighbour not shown in the grid, no raw decode.
   Root-cause fix: see "Root cause" below. The fix for thread 3 (drop_ahead_work pending-only) removed this fault for one form (QuickAhead) only.

Root cause
- Thread 1 (plan that did not settle): the cause was that leave read the plan key (made_for) to decide whether there is work to drop; plan and work are different things. Making leave unconditional removes that cause for leave. Settled. look_ahead::clear keeps the same gate, but that is main's code, untouched here (follow-up).
- Thread 3 (failed stand-in retried on return): the fault is "an attempt that already finished is asked for again after Detail is left". Its cause is one level deeper than drop_ahead_work: leave resets made_for so that the return re-plans and re-asks the work it dropped, and whether a re-ask happens is then decided by per-slot marks (quick_tried) that several outcomes clear with different rules (leave_detail: only when a queued job is dropped; drop_ahead_work: only when pending; leave_unreadable_preview: always; forget: always; settle_ahead: on a key change). d5 fixed the rule in one place. The same fault is reached by another path, the look-ahead thumbnail whose preview is unreadable (finding 1). So the fix treats the reported form, not the cause; NOT CLEAN on this point.
- Where "was tried" should live (brief point 2): in the renderer, as one record of the look-ahead's attempts keyed by the job's key (photo and look), with the outcome: queued, running, done (texture), failed, preview unreadable. Leaving Detail removes only the queued and running entries (cancel queued, orphan running memory), and keeps finished outcomes until the key changes. The plan then asks for what has no entry, so the return re-asks exactly the dropped work and nothing that finished; quick_tried for look-ahead slots, the made_for reset in leave and the separate "unreadable clears the mark" rule all follow from it. A view's own ask with the render fallback (the grid) is a different request and is not blocked by an "unreadable" outcome, which keeps leave_unreadable_preview's intent.
- Brief point 3 (made_for, quick_tried and calls on every frame outside Detail): the every-frame call is fine as a form (idempotent, cheap once empty, no transition to miss: full-screen exit and control-channel view changes both reach it). The flags are not the plainest form: made_for is reset from outside the planner, and the look-ahead's work is spread over pending, requests, quick_tried, ahead_thumbnails, prefetched, ahead_cost and ahead_orphans, each with its own clearing rule; the three findings of this round all came from those rules getting out of step. One owner of the look-ahead's work (the record above plus the requests and costs it holds), dropped as a whole except its finished outcomes, would remove the made_for reset and the special rules. Not required in this exact shape, but finding 1 needs the attempt record at least for the thumbnail form.
- Maintainer's earlier P2s (web worker stages; queued Main job holds the cache): at their root. Every way a stage cache leaves the renderer goes through drop_stages, which also drops that view's queued job and tells the offload; the worker's epoch check stops a job sent earlier from filling the cache again whether it resumes before or after the retire message.

Regression pass (inputs whose result differs from main, whole diff)
- Outside Detail: queued Main/Before/Hover/Region/RegionBefore/Preview/QuickFull jobs dropped, their stage caches dropped here and in web workers: intended (#6792).
- Running Main job with a newer request queued behind it at the leave: the queued one is dropped, requests is cleared, so the running result is discarded and the edit renders on return: intended, documented.
- Running jobs of those slots with nothing behind: finish and are kept (unchanged).
- Finished pictures (Main, Before, Hover, Preview, QuickFull, finished QuickAhead): kept (unchanged).
- Preview: queued -> dropped and mark cleared; running/finished/failed -> mark kept: intended (thread on Preview).
- release(Region/RegionBefore) at zoom to Fit inside Detail: a queued window render is now dropped instead of run: intended, documented in gpu-pipeline.md. release of Compare/CompareRegion/QuickFull: unchanged (no stages).
- forget_all: also sends retire to workers; queue already emptied there: no other difference.
- Look-ahead outside Detail: queued/running stand-ins, prefetches, thumbnails dropped every frame, also after an unsettled plan: intended. A look-ahead thumbnail the grid also wants: dropped before grid::show in the same frame, grid asks at its own priority: no lost frame.
- Return to Detail: plan rebuilt (PR design). Stand-ins done -> kept; failed -> not asked (d5); unreadable preview thumbnail -> asked again (finding 1); online-only stand-in (mark cleared on arrival) -> asked again, as main does on each step (cheap answer).
- Web: jobs carry stage_epoch (serde default 0, same-build wire): a job sent before a retirement renders without stages, same pixels (tested).

Nits
- render.rs leave_detail: drop_queued scans the pool queue under its lock every frame while a Detail job still runs outside Detail (pending but running); drop_stages checks is_queued first, leave_detail could too. Short-lived, small cost.
- thumbnail_tests.rs:3813 and :3840 (from 9e988b402) cite "CodeRabbit on #7034": a third-party product name in new prose; the repo has many such lines, but the lane rule asks for none in new ones.
- Test 2 (a_neighbour_stand_in_that_failed_is_not_made_again_on_return) narrows "nothing asked again" to QuickAhead slots, which hides finding 1; once fixed it should assert no look-ahead work at all for photo 3.

Thread / maintainer replies (notes by wanikhawar on 5746b4816, checked at 23a41f4da)
- PRRT_kwDOU1ac_M7JQZ99 (loupe's queued stand-in): settled. leave_detail drops the queued Slot::Preview job (Slot::only_in_detail), clears its mark only when drop_queued removed it, and keeps a finished texture. Reply: "Fixed in 9e988b402: the loupe's queued stand-in is dropped when Detail is left and its mark cleared only then; a finished one stays for the return."
- PRRT_kwDOU1ac_M7JQZ-C (plan that fails to settle): settled for leave. Reply: "Fixed in 23a41f4da: leaving Detail drops the look-ahead's queued and running work on every frame outside Detail, whatever the last plan did."
- PRRT_kwDOU1ac_M7JQZ-H (failed stand-ins retried): settled for stand-ins only; the same retry remains for look-ahead thumbnails whose camera preview is unreadable (finding 1). Reply once fixed: "Fixed: a finished attempt (failed stand-in, or a thumbnail whose camera preview was unreadable) is remembered by its key and not asked again on return; only work that was queued or running when Detail was left is asked again."

Follow-ups (code on main this PR does not touch)
- look_ahead::clear gates its cleanup on made_for (crates/ui-egui/src/panels/detail/look_ahead.rs:251 on main): Detail with no active photo after a plan that did not settle leaves queued neighbour work running.
- Renderer::memory counts only the map's stage caches; worker stage caches have no idle trim on the web.

Checks run
- cargo fmt --all --check: clean.
- CRLF in changed files: none.
- lightcraft-ui-egui lib tests, RUST_TEST_THREADS=2, filters: leaving_the_loupe 5, a_neighbour 2, leaving_detail 7, look_ahead 14, stand_in 17, preview_limit 88 (1 ignored): all pass.
- lightcraft-web lib tests: 92 pass (incl. the two retire tests).
- Local probe for finding 1: fails at this head as described (removed again, nothing pushed to the PR branch).
- cargo clippy -p lightcraft-ui-egui -p lightcraft-web --lib -- -D warnings: clean; lightcraft-web --lib --tests: clean. lightcraft-ui-egui --lib --tests: 21 errors, all in test files this pull request does not touch (drop_non_drop in widgets/icon_button_tests.rs, widgets/tests_text_button.rs, ...; one cognitive_complexity), known on main; none in changed files.
- cargo xtask wasm (after adding the wasm32 target): passes; warnings only, none on lines this pull request changes (two in detail.rs:1479, request_main, untouched).
Checks not run
- Reverting each fix to see the tests fail (author reports five variants failing; not repeated).
- Full lightcraft-ui-egui suite (memory), cargo xtask ci, a real desktop or browser run, measured memory.
