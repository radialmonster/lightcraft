Branch: claude/7034-d5
Head: 23a41f4da481dda48965b7b61f13d184fe816ce3. Base: claude/7034-d4 9e988b402b9680350cf441a4997b74f836967e2c (PR #7034); merge base with main d4e7ea040. One commit, no merge of main.

Root causes
1 (AutoCraft 1, confirmed). look_ahead::leave ran drop_ahead_work and retain_ahead_thumbnails(&[]) only when made_for.take() was Some. A plan that does not settle within PLAN_PASSES sets made_for = None (look_ahead.rs, the `!settled` branch) after its passes already kept queued QuickAhead jobs (settle_ahead) and look-ahead thumbnails (retain_ahead_thumbnails). Leaving Detail on that frame, or any later one, skipped both, so that work ran ahead of the grid's thumbnails. Deeper: leave used made_for both as "was there a plan" and "is there work"; they differ. Fix: leave is unconditional (made_for = None, drop_ahead_work, retain_ahead_thumbnails(&[]), retain_prefetches(&[])).
Cost on every frame outside Detail: drop_ahead_work = AHEAD_SLOTS iterations of two hash lookups, no allocation; retain_ahead_thumbnails(&[]) = mem::take of an empty map once the work is gone; while a look-ahead thumbnail that was already running is still running, one drop_queued (pool queue scan) per such job per frame until it finishes (its orphaned cost is recorded once; ahead_cost is gone after the first frame); retain_prefetches already ran every frame (d1).
2 (AutoCraft 2, confirmed, regression of this PR). drop_ahead_work processed slots with pending OR quick_tried and no texture, and removed quick_tried. A failed QuickAhead keeps only its quick_tried mark (note_failure records nothing for QuickAhead; pending/requests go when the result arrives), so it was forgotten and, as leave also resets made_for, the rebuilt plan on return queued the same failing job again. Fix: drop_ahead_work touches only slots with a pending job (queued or running); a finished attempt keeps its mark.

Every state of a look-ahead slot (QuickAhead n) x leave / return / step
- Never asked (no pending, no mark, no texture). Leave: skipped. Return: plan rebuilt, asked if wanted. Step: plan changes, asked if wanted. Right: nothing to drop.
- Queued (pending, mark, in pool). Leave: drop_queued removes job, pending, requests; orphan_ahead records nothing (pending already gone), clears ahead_cost; mark cleared. Return: asked again (test 1). Step in Detail: settle_ahead keeps it (reprioritized) if wanted, drops it otherwise. Right: the grid must not wait behind it; the photo is still wanted on return.
- Running (pending, mark, not in pool). Leave: drop_queued false; orphan_ahead keeps its memory counted in ahead_orphans until the worker ends; mark, pending, requests cleared; its result is discarded on arrival ("no longer wanted"). Return: asked again. Step: settle_ahead as before (kept if wanted, or kept for the loupe while Preview waits on it). Right: as designed in d1 (no hidden stand-in outside the plan's budget); memory still counted.
- Done (texture). Leave: kept. Return: settle_ahead keeps it if wanted and big enough, else frees it. Step: same. Right: a quick return shows it with no render (existing test leaving_the_loupe_keeps_its_finished_stand_ins).
- Failed (mark, no pending, no texture). Leave: now kept (fix 2). Return: settle_ahead sees the mark's key still wanted, keeps it; submit_ahead calls request_quick, which returns at once (same key) -> not tried again (test 2, two round trips). File changed (Reload, Op::SetContent: content key) or the photo edited: the key changes, settle_ahead frees the slot and its mark, the new key is asked for (test 2, last part). Step away: the photo leaves the plan, mark freed, asked again if it comes back (as on main). Renderer reset: epoch in PlanKey, everything asked again (as on main). Right: matches main, where the unchanged plan never asked again.
- Handed over to the loupe (take_ahead or stand_in_slot moves the texture to Preview and clears the slot's mark). Leave: slot is empty -> skipped; Preview's finished texture is kept by leave_detail (d4). Return: Preview shown; the slot is free for the plan. Step: same.
- Kept for the loupe (running QuickAhead the loupe waits for, settle_ahead loupe_waits). Leave: leave_detail (runs first) drops Preview's own queued job and its mark (d4); drop_ahead_work then treats the slot as running (above). Return: Preview asked again; take_ahead finds a texture only if one was finished. Right: consistent with d4's Slot::Preview rule (queued/running lose the mark, finished keeps it).
- Slot::Preview with d4 + d5 together: leave_detail clears the mark only when a queued job was dropped; a failed Preview keeps its mark and failed entry, so it is not retried on return either. Consistent with rule 2.

Neighbour list
- look_ahead::clear (no active photo in Detail, look_ahead.rs clear): same made_for gate, same hole after a plan that did not settle. Not changed: the gate is on main (d4e7ea040 look_ahead.rs:251) and Detail stays shown there; follow-up.
- look_ahead::update's `!settled` branch: the source of the empty made_for; unchanged (leave no longer depends on it).
- settle_ahead / submit_ahead: read the mark as "held"; unchanged; a kept failed mark behaves as it does inside Detail.
- retain_ahead_thumbnails, retain_prefetches: now called every frame outside Detail; both no-ops once empty; covered.
- Slot::Preview / QuickFull (leave_detail, d4): same rule; covered, unchanged.
- Thumb/ThumbQuick of the grid, Second, Compare: not touched by drop_ahead_work (QuickAhead only) or retain_ahead_thumbnails (only the look-ahead's own requests); d4 test still checks Second and ThumbQuick stay.
- Web worker wire / offload: drop_ahead_work does not retire stages or talk to workers; not affected. CPU/GPU: not affected.
- Undo, photo switch, presets, copy/paste, sync: change the photo's key -> settle_ahead frees the mark. CLI/control/MCP: leaving Detail by ui.set view goes through compare::prepare -> detail::leave, same code.
- Library switch / forget_all: renderer epoch -> new PlanKey; marks cleared by forget_all; unchanged.

What changed
- look_ahead.rs: leave unconditional, doc says why and what it costs; test seam LookAhead::unsettle (cfg(test)).
- render.rs: drop_ahead_work skips slots without a pending job; doc says failed attempts keep their mark.
- docs/gpu-pipeline.md: still right (queued and running look-ahead work dropped, finished stand-ins kept); unchanged.

Tests (render/thumbnail_tests.rs)
- leaving_the_loupe_after_a_plan_that_did_not_settle_drops_its_queued_look_ahead: after a plan whose made_for is emptied as an unsettled plan leaves it, leaving drops all queued stand-ins and look-ahead thumbnails; a settled plan left and re-entered asks for the dropped stand-ins again.
- a_neighbour_stand_in_that_failed_is_not_made_again_on_return: photo 3's stand-in fails; two Grid->Detail round trips keep its mark and ask for no stand-in; after Op::SetContent changes its file, the old mark goes and the new key is asked for.
Without the fix and half-right versions (each run; each failed):
- A1 leave gated as in d4: test 1 fails (:3871, queued work left).
- A2 drop_ahead_work unconditional, thumbnails still gated: test 1 fails (:3871).
- A3 unconditional but made_for not reset: test 1 fails (:3882, not asked again on return).
- B1 d4 condition in drop_ahead_work: test 2 fails (:3911, failed stand-in asked again).
- B2 no mark cleared at all: test 1 fails (:3876, dropped stand-ins never asked again).
Limit of test 1: the unsettled state is set through the seam, not produced by 12 changing passes (hard to provoke deterministically). No fixed frame counts or waits (pool with no workers, run_inline until empty). No shared ids; run at RUST_TEST_THREADS=2.

Regression pass (inputs whose result differs; d4 report covers d1-d4's conditions, re-checked against this diff)
- Outside Detail after an unsettled plan: its queued work dropped (intended, thread 1).
- Every frame outside Detail: three calls instead of one; cost above (intended).
- Failed QuickAhead on leave: mark kept, not retried on return (intended, thread 2; same as main).
- Queued/running QuickAhead on leave: unchanged from d4 (dropped, asked again on return).
- quick_tried-only slots other than failures: take_ahead and stand_in_slot clear the mark with the texture, ONLINE_ONLY-stale clears it on arrival, so no other slot changes.
- Versus main, still different: returning to Detail rebuilds the plan (PR design).
Finding (behaviour this PR added, not fixed here): a look-ahead thumbnail asked without its render fallback whose camera preview is unreadable (leave_unreadable_preview clears its mark on purpose) is asked again on every return to Detail, because the rebuilt plan re-requests the plan's thumbnails (look_ahead.rs, the request_thumb_with loop). Seen in test 2 before narrowing its assertion: ThumbQuick(3) queued after each return. Cost: one camera-preview read per unreadable neighbour per return (no raw decode); on main the same retry happens on every step inside Detail. Needs a remembered "preview unreadable" per key; left for the next step or a follow-up the maintainer prefers.
Outside reader's pass over the whole diff: no work or folder probe added on the UI thread beyond the map scans above; no success message; no value saved by one path and read unchecked by another; no reply built from current state; no delayed cleanup acting on reused state (a discarded running result is matched by request id); no two background jobs on one folder; no fixed frame count or wait in tests. Nothing besides the finding above.

Checks run
- cargo fmt --all --check: clean (after cargo fmt).
- cargo clippy -p lightcraft-ui-egui --lib -- -D warnings: clean.
- lightcraft-ui-egui lib tests at RUST_TEST_THREADS=2, filters: preview_limit 88 passed 1 ignored; loupe 129 passed 1 ignored; look_ahead 14; stand_in 17; second 50; leaving_detail 7; leaving_the_loupe 5; a_neighbour 2. No failures.
- The five variants above.
- cargo xtask wasm: passes (13 warnings in untouched code, as in d4).
Checks not run / failed
- cargo clippy -p lightcraft-ui-egui --all-targets -D warnings: fails with 21 errors, all in test files this commit does not touch (widgets/icon_button_tests.rs, widgets/tests_text_button.rs, panels/edit/point_color_controls_tests.rs, ... ; lints such as drop_non_drop from this toolchain); none in changed files.
- Full ui-egui suite (out of memory here), cargo xtask ci, web wire tests, a real desktop or browser run.

Follow-ups
- look_ahead::clear (look_ahead.rs clear, on main too): with no active photo after a plan that did not settle, the queued look-ahead work is not dropped. Scenario: plan does not settle, then the last photo is removed from the filter -> queued neighbour stand-ins still run. Same fix (unconditional) would apply.
- Carried over: Renderer::memory counts only the map's stage caches; worker stage caches have no idle trim on the web.

Thread replies
- PRRT_kwDOU1ac_M7JOkq0 (CodeRabbit, Slot::Preview): Fixed in 9e988b402 (d4): leave_detail decides by Slot::only_in_detail, so the loupe's queued stand-in is dropped and asked for again on return; a finished one stays.
- PRRT_kwDOU1ac_M7JOqFO (AutoCraft 1): Fixed in 23a41f4da: leaving Detail now drops the look-ahead's queued work on every frame outside Detail, whatever the last plan did; once it is gone each step finds nothing (a few map lookups per frame).
- PRRT_kwDOU1ac_M7JOqFU (AutoCraft 2): Fixed in 23a41f4da: only a stand-in queued or running loses its mark when Detail is left; a finished attempt, failed or not, keeps it until the photo's key changes (an edit or a changed file), so it is not decoded again on return.
- PRRT_kwDOU1ac_M7JOqFX (AutoCraft 3, Slot::Preview): Same point as the first thread, fixed in 9e988b402: the loupe's queued stand-in is dropped when Detail is left and asked for again on return.

REVIEW line
Review 9e988b402 and 23a41f4da on claude/7034-d5: Slot::only_in_detail / leave_detail, look_ahead::leave (now unconditional) and drop_ahead_work (pending-only) in render.rs and panels/detail/look_ahead.rs against every look-ahead slot state, plus the four tests in render/thumbnail_tests.rs; and decide on the unreadable-preview thumbnail retry finding.

PR body sentences (add)
Leaving Detail drops the look-ahead's queued work also right after a plan that did not settle. A neighbour's stand-in that failed is not tried again on return; only work that was queued or running when Detail was left is asked for again.
