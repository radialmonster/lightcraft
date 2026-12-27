Branch: claude/7034-d6
Head: b752d8494e02a6c7bd06670ed13556d4dd5dfecf. Base: claude/7034-d5 23a41f4da481dda48965b7b61f13d184fe816ce3 (PR #7034); merge base with main d4e7ea040. No merge of main.
Commits on d5: four, not one (b213d23e9 the change; c4a2c7d25 and 20e5b8cad tests; b752d8494 a lint split of collect). The first was pushed as soon as it compiled, as the brief asks; squashing afterwards would need a force-push, which the rules forbid. Squash them when the branch is applied to the pull request.

Root cause
- Symptoms of this PR's rounds: (thread on Preview) the loupe's queued stand-in survived the leave; (unsettled plan) leave skipped the work of a plan that did not settle; (failed stand-in) a failed neighbour stand-in was decoded again on every return; (review finding 1 of d5) a neighbour whose camera preview is unreadable was read again on every return.
- Why each: leave decided what to drop and what to ask again from per-slot marks and maps that each outcome cleared by its own rule: quick_tried (cleared by leave_detail only when a queued job was dropped, by drop_ahead_work only when pending, by leave_unreadable_preview always, by forget always, by settle_ahead on a key change), ahead_thumbnails, prefetched, ahead_cost, ahead_orphans; and leave reset the planner's made_for (d5 look_ahead.rs:272) so the return re-planned and re-asked everything those marks did not hold back. Evidence: d5 test 2 had to narrow its assertion to QuickAhead slots because ThumbQuick(3) was queued again on return (d5 report); the d5 review's probe; variant F below (d5's leave + no record) fails the new table test at the first return round (thumbnail_tests.rs:4006) and test 2 (:3913).
- The one decision underneath: the look-ahead had no record of its attempts. "What was asked and how it ended" was inferred from slot state the renderer and the grid also change, so every fix corrected one clearing rule (d4, d5) and the next round found another path (d5 review: the unreadable preview).
- Other symptoms of the same cause, now gone: look_ahead::clear gated on made_for (main's code) left a plan's queued work running when Detail lost its photo after an unsettled plan; a prepared decode running at the leave was let go and re-planned with a cost recorded in two maps.
- Third round and later: what the rounds had in common is a new clearing rule per finding. This change makes the wrong state impossible by giving the look-ahead one owner of its work: render/ahead.rs Attempts, one entry per job (work kind, photo, job key, slot, request, cost, outcome Pending{wanted, ours} / Done / Failed / Unreadable), plus the running jobs nobody waits for (memory only). The rules live in one place: leave drops the Pending entries (queued: dropped; running stand-in: detached, its memory counted until it ends; running decode or thumbnail: let go, its result still used); finished outcomes stay until the key changes (settle_ahead frees an unwanted key; a thumbnail's Unreadable matches its render key) or the photo leaves the plan (retain_ahead_thumbnails, settle_ahead). The planner asks for what has no entry: submit_ahead skips keys with an entry, the thumbnail loop skips an Unreadable key, prefetch_asked reads the entry.
- Removed: made_for reset from leave (the plan stays; the record's revision tells the planner its unfinished entries went), quick_tried for QuickAhead slots, prefetched, ahead_thumbnails, ahead_cost, ahead_orphans, orphan_ahead, the d5 special rules in drop_ahead_work, and main's made_for gate in look_ahead::clear.
- Not replaced, and why: quick_tried stays for the views' own slots (Preview, QuickFull, ThumbQuick, Import): those are the grid's and the loupe's requests, not the look-ahead's. ahead_fallback and quick_edge stay per slot: they describe the job in the slot and Preview reads quick_edge too. Queued vs running is not stored in the record but asked of the queue (is_queued): a stored copy goes stale the moment a worker takes the job. A thumbnail's Done/Failed are not kept in the record: the thumbnail texture and the renderer's failure map already are that fact, for every view, and keeping a second copy would block a re-ask after the grid evicts the texture.
- The simpler design (no revision counter, made_for reset on leave as before) does not work: the reset re-plans and re-requests everything, which is how d5 asked the unreadable preview again; and without any signal an unchanged plan returns early and never re-asks what leave dropped (variant B fails test 1 and the table test). The revision is owned by the record, bumped only when unfinished entries are dropped as a whole (leave, renderer reset).

Neighbour list
- Stand-ins (QuickAhead): request_quick (record replaces quick_tried), take_ahead and stand_in_slot (hand-over removes the entry), settle_ahead/submit_ahead (held = texture or entry), forget (detach), forget_all (clear, running ones keep memory): changed.
- Prepared decodes (Prefetch): prefetch, prefetch_asked, prefetch_slots_asked, retain_prefetches, note_ahead_cost, detail.rs prefetch_neighbours: changed (same behaviour, entry instead of prefetched + ahead_cost).
- Look-ahead thumbnails (Thumb/ThumbQuick shared with the grid): existing_thumbnails, remember_ahead_thumbnails (+ key), retain_ahead_thumbnails, ahead_thumbnail_excess, thumb_asked (adopt), supersede_ahead/settle_superseded (a view's request replacing ours), leave_unreadable_preview (kept: the grid still asks with the render), grid::request_thumb_with (now a wrapper of request_thumb_unless, same behaviour for every other caller): changed.
- Results: collect (ended/finished; outcome helper), drop_queued (one rule: a dropped queued job's entry goes), note_failure (unchanged: QuickAhead/Prefetch record nothing there): changed.
- Memory: ahead_held, ahead_orphaned, neighbours_pending now read the record; running jobs let go still counted (new gated test): changed.
- Planner: look_ahead::update (asked_at vs revision), leave, clear (ungated): changed. Unsettled-plan branch: unchanged (made_for reset there is the planner's own).
- leave_detail (Slot::only_in_detail): only the is_queued nit; not affected otherwise.
- Web worker wire / offload / stage retirement: not affected (no look-ahead state crosses the wire; offload queue covered by drop_queued's queue scan).
- CPU/GPU: not affected (record is UI-thread bookkeeping).
- Undo/redo, edits, Reload, presets, paste, sync: change the photo's key; covered by the table test (reload, edit).
- Library switch, display profile change, cleared previews: forget_all clears the record and bumps; covered (table test).
- Control channel / MCP ui.set view: same compare::prepare -> detail::leave path; covered by the same code.
- Step half way / photo switch: covered (table test step).
- Failure part way: a job dropped or failed leaves an entry only if finished; a stale online-only answer leaves none (asked again, as before).

What changed
- crates/ui-egui/src/render/ahead.rs (new): Attempts, Attempt, Work, Outcome; two unit tests.
- crates/ui-egui/src/render.rs: fields replaced by `ahead`; drop_ahead_work drops pending entries (stand-ins detached, decodes/thumbnails let go), keeps finished ones, bumps; drop_queued removes a dropped job's entry; collect records outcomes; quick_tried_key; leave_detail checks is_queued first (nit).
- crates/ui-egui/src/panels/detail/look_ahead.rs: leave no longer resets made_for; update replans when the record's revision moved and asks for what has no entry, skipping an Unreadable thumbnail key unless the plan gives it the render fallback; clear is unconditional (and pub(crate) for its test).
- crates/ui-egui/src/panels/grid.rs: request_thumb_unless (returns the thumbnail's render key, takes a skip check); request_thumb_with unchanged for its callers.
- docs/gpu-pipeline.md: the look-ahead record and what a return asks again.
- Tests: "CodeRabbit/AutoCraft on #7034" in test prose replaced by "review of #7034" (nit); test 2 asserts no look-ahead work at all for photo 3 (nit).

Tests (render/thumbnail_tests.rs)
- the_look_ahead_asks_again_only_for_what_did_not_finish_or_changed: outcome x event table on 9 photos with photo 3 unreadable. Queued: leave drops all, return asks exactly the same set. Done/failed/unreadable: two round trips ask nothing. Step: exactly the photos new to the plan, photo 3 only as another job (with the render fallback), never its unreadable preview; leave while those are queued and return asks exactly them again. Reload: exactly photo 3's stand-in and thumbnail. Edit: only photo 3. Library switch: every photo of the plan.
- a_stand_in_running_when_detail_is_left_keeps_its_memory_counted_until_it_ends: gated worker; the running stand-in's own request keeps its cost through the leave, nothing new is asked over it, its result is thrown away, then it is asked again.
- detail_with_no_photo_drops_the_work_of_a_plan_that_did_not_settle (look_ahead::clear).
- a_neighbour_stand_in_that_failed_is_not_made_again_on_return: now no look-ahead work at all for photo 3, and its thumbnail asked after the file changed.
- render::ahead unit tests (finished thumbnail keeps only Unreadable; let-go memory until the worker ends).
Variants run (each built and run; the tests named fail):
- A no Unreadable skip: table test fails (:4016, photo 3's preview asked at the step).
- B no revision check (plan unchanged, nothing re-asked; run on the first version of the tests): table test (:3999) and leaving_the_loupe_after_a_plan_that_did_not_settle (:3882) fail.
- C leave also forgets finished outcomes: table test (:4006) and a_neighbour_stand_in (:3913) fail.
- D clear gated as on main (first version of the tests): detail_with_no_photo fails (:4105).
- E running stand-in detached without its memory: gated test fails (:4090).
- F d5's design (leave resets made_for, no record of unreadable): table test (:4006) and a_neighbour_stand_in (:3913) fail.
A first version of the table test used a room where the plan gave every thumbnail its render fallback; A and C passed it, so the room was lowered to reach the unreadable path, and the gated test was made to check the stand-in's own request rather than all orphaned memory (E had passed). No fixed waits or frame counts beyond the existing gated pattern; no shared ids; RUST_TEST_THREADS=2.

Regression pass (inputs whose result differs from d5)
- Return to Detail with nothing pending at the leave: no replan at all (d5 re-planned and re-requested every planned thumbnail).
- Return after queued work was dropped: the same plan asks for exactly what has no entry (d5: everything not marked).
- An unreadable camera preview of a neighbour: not read again on return or step while its key stays and it stays in the plan's thumbnails (d5 and main: read again on every step). Asked again when the plan gives it the render, when the photo changes, or after it left the plan.
- A prepared decode running at the leave: let go and taken back on return (d5: the same via retain_prefetches(&[])); finished decodes stay recorded per slot as before.
- Detail with no photo after an unsettled plan: queued neighbour work now dropped (main kept it).
- Everything else read from the record gives the d5 values (existing 113 thumbnail tests, 25 memory tests, look_ahead, stand_in, preview_limit, loupe, second all pass unchanged).

Checks run
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft-ui-egui --lib -- -D warnings: clean.
- cargo clippy -p lightcraft-ui-egui --lib --tests -- -D warnings: fails only in files this change does not touch (widgets/icon_button_tests.rs, widgets/tests_text_button.rs, date_picker/interaction_tests.rs, right/history_sdk_action_tests.rs, edit/point_color_controls_tests.rs, right/red_eye_controls_flow_tests.rs; known on main).
- lightcraft-ui-egui lib tests at RUST_TEST_THREADS=2 on the head, filters: render::ahead 2, render::thumbnail_tests 114, render::thumbnail_memory_tests 25, look_ahead 15, stand_in 18, leaving_detail 7, leaving_the_loupe 5, a_neighbour 2, hidden_preview 2, prefetch 7, neighbour 9, second 50, loupe 129 (1 ignored), preview_limit 88 (1 ignored): all pass.
- lightcraft-web lib tests: 92 pass.
- cargo xtask wasm: passes; 13 warnings in lightcraft-ui-egui, none in changed files (same count as d5).
- The six variants above.
Checks not run
- Full ui-egui suite (memory), cargo xtask ci, a real desktop or browser run, measured memory.

Follow-ups
- Adopted thumbnail entries (a view took the request over) whose queued job the grid's scroll trim drops are swept only at the next remember_ahead_thumbnails (render.rs evict_thumbs_within drops by priority without telling the record); their estimate can stay in ahead_held until then. Same as ahead_cost before this change.
- Carried over: Renderer::memory counts only the map's stage caches; worker stage caches have no idle trim on the web.

Thread replies
PRRT_kwDOU1ac_M7JOkq0: Fixed in 9e988b402: leaving Detail drops the loupe's queued stand-in (Slot::Preview) and clears its mark only when the job was removed; a finished one stays for the return.
PRRT_kwDOU1ac_M7JOqFO: Fixed: leaving Detail now drops every unfinished look-ahead job from one record of its attempts, whatever the last plan did, so a plan that did not settle no longer leaves work queued; Detail with no photo does the same.
PRRT_kwDOU1ac_M7JOqFU: Fixed: the look-ahead keeps one record of its attempts with their outcome; leaving drops only queued and running ones, so a failed stand-in is not decoded again on return until its photo changes or leaves the plan.
PRRT_kwDOU1ac_M7JOqFX: Same case as the first thread, fixed in 9e988b402: the loupe's queued stand-in is dropped when Detail is left and asked for again on return.
PRRT_kwDOU1ac_M7JQZ99: Fixed in 9e988b402: the queued Slot::Preview job is dropped on leaving, its mark cleared only when the job was actually removed, and a finished texture kept.
PRRT_kwDOU1ac_M7JQZ-C: Fixed: leaving works from the renderer's record of the look-ahead's jobs, not from the plan key, so work kept by a plan that did not settle is dropped too; look_ahead::clear no longer depends on the plan key either.
PRRT_kwDOU1ac_M7JQZ-H: Fixed: only work that was queued or running when Detail was left is asked again; a finished attempt (failed stand-in, unreadable camera preview) stays recorded under its key.
REVIEW: Both P2s stay fixed (stage caches retired in the workers with an epoch check; a queued Main job goes with its stage cache). The three later notes are fixed at one cause: the look-ahead now keeps one record of its attempts in the renderer, so leaving and returning follow one rule instead of per-slot marks.

PR body (full draft)
Title: Free Detail's working images when another view is shown, keep its pictures

Leaving Detail (for the grid, Compare, Reference, Survey, Map or People) frees what only Detail uses, right away instead of after a minute of idle. That covers the stage caches of the loupe, its zoomed-in windows, Before and Hover, which are the intermediate images that make slider drags fast and are often over 100 MB. It also covers the queued renders of those views, of the loupe's stand-in and of the full-size camera preview, and the look-ahead's work. An edit that was not rendered yet is rendered when you come back, not in a view that does not show it. A render already running finishes and then lets go of its cache. If a newer request for that view was queued behind it, both are dropped and the edit renders on return. Which slots leaving Detail lets go of is decided by one match over every kind of slot, so a slot added later must be placed there.

Finished pictures are kept: the loupe, Before, Hover, the camera preview and the prepared neighbours. Going back to Detail shows them at once, and only the first edit there rebuilds the stages. The scopes, the histogram and the tone curve's histogram keep their caches, because their panels show in every view.

The look-ahead (the stand-ins, prepared decodes and thumbnails of the photos next to the open one) keeps one record in the renderer of what it asked for, by the job's key, with how each attempt ended and the memory it holds. Leaving Detail drops the queued and running entries as a whole, whatever the last plan did: queued jobs leave the queue, so the grid's thumbnails no longer wait behind them, and a job that is already running keeps its memory counted until it ends. Finished outcomes stay: a stand-in made, one that failed, and a camera preview that could not be read are not asked for again on return, or on a step, until the photo changes or leaves the plan. Back in Detail, the look-ahead asks only for what has no entry. Detail with no photo drops the look-ahead's work the same way.

In the browser, each render worker gets a retirement message for those views and drops its own stage caches. A job sent to a worker before that message renders without them, so it cannot fill them again. Zooming back to Fit does the same for the zoomed-in windows, and drops their queued renders. Every way a view's stage cache leaves the renderer goes through one place, so the workers are always told, once. Starting the renderer over (another library, a display profile change, cleared previews) also tells the workers to drop every view's stages. On the web the GPU device pool still shrinks only when idle.

Fixes #6792
