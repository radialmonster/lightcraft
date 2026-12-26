Review of claude/7034-d1, last commit e99361d4373feb223981a438d8407a3b1c7385ff (PR #7034), whole PR read with it on top of a402856506 against main bb7317f95.

Verdict: NOT CLEAN (one medium finding, small fix). The maintainer's Main-slot findings are settled; the browser fix stops one view short.

Findings

1. Medium. The zoomed windows' stage caches stay in the browser workers after Detail is left, and a queued window render still runs in the grid.
   crates/ui-egui/src/render.rs:1328 retires only Main, Before and Hover. Region and RegionBefore are also stage-cached views (render.rs:848 is_view, render.rs:1426 with_stages, so the WireJob carries stages "Region"/"RegionBefore" to a worker). compare::prepare (crates/ui-egui/src/panels/compare.rs:592-593) removes them with Renderer::release (render.rs:1310), which drops the map entry but never calls RenderOffload::retire_stages and never drops a queued job.
   Scenario (browser): open a large photo in Detail, zoom to 1:1 and pan or drag a slider, go to the grid. The worker that rendered the window keeps its "Region" (and with Before shown, "RegionBefore") StageCache, full-resolution working images, indefinitely; the UI's own memory report shows 0. Native: an edit made while zoomed and still queued for Region when the grid is shown keeps the Region stage cache alive through its job's Arc and then runs an obsolete window render in the grid (its texture is released again next frame).
   This is the same mistake the review named for Main, one slot over. The What's New entry ("frees the working images Detail keeps ... also in the browser's render workers") and the proposed PR body with "Fixes #6792" overclaim while it stays.
   Fix: treat the windows like the loupe on leaving Detail: in leave_detail iterate [Main, Before, Hover, Region, RegionBefore] for the map removal and the retire_stages call, and drop queued Region/RegionBefore jobs (compare::prepare already throws their pictures away, so nothing is kept for them). Extend retired_stages_are_not_filled_again_by_an_earlier_job or the running-edit test with a Region view.

Nits

- render.rs:1333 sends the retirement only for views that still had a map entry. Renderer::forget_all (render.rs:1962, clearing self.stages at render.rs:2000; called on a library switch, dialogs/settings/libraries.rs:98, a display profile change, render.rs:1284, and a preview-cache generation change, render.rs:2449) empties the map without telling the workers. If Detail is left before the loupe asks again (e.g. a library switch from Detail with no active photo in the new one), no retirement is sent and the worker keeps the old library's Main stages. Narrow; a retire_stages call in forget_all for the view slots it held closes it.
- render.rs:1339: pending also holds a running job, so while a loupe render runs outside Detail, drop_queued(Main) runs every frame, locking the pool queue and walking every queued grid thumbnail (pool.rs:258 reprioritize). Cheap, but checking pool.is_queued(Main) or the offload queue first would make it really free, as the doc comment says.
- Native pool with a draft running and the final render queued behind it: the drop clears requests[Main] (drop_queued, render.rs:3155) while the draft still runs, so whether that draft's picture is kept depends on poll's request-id check; the doc's "its picture is kept" holds for a lone running job only. Harmless (the edit renders on return).

Answers to the points the brief asked about

- Nothing outside Detail requests Main: the only requester is detail::request_main (panels/detail.rs:1485), reached only from detail::show, which runs in the docked layout for ViewMode::Detail (docking.rs:1812) or in the fullscreen branch (app/frame.rs:778), which does not call compare::prepare. The histogram (panels/edit/histogram.rs:18), control.rs:200-206, the web bench and frame_rate only read the Main texture or its pending state; the second window uses Slot::Second/SecondTile, the slideshow Slot::Slide. No wait helper waits on Main outside Detail. So no request-and-drop loop and no endless repaint.
- An edit made and left at once: drop_queued removes pending and requests for Main, the kept texture keeps the old key, and on return request_needed sees a different key (after undo back to the shown look the key matches and correctly nothing renders; a photo switch or preview size change gives a new key). Covered for the edit case by leaving_detail_retires_a_queued_edit_and_its_stage_cache.
- Web worker epochs: jobs are posted only to ready, live workers (workers.rs:521), one at a time; a worker still starting gets no retirement but holds no stages and its first job carries the current epoch; dead workers are not replaced and their busy job is failed (workers.rs:333). The retire message is handled in its own spawn_local before a job awaiting storage resumes, and FIFO posting keeps it after earlier jobs. Inline jobs (all workers dead) run synchronously inside try_start with the renderer's Arc, so nothing lingers; a deferred inline job goes back to the renderer queue and is dropped.
- Region and RegionBefore: see finding 1.

Reply lines and PR text: REVIEW reply is true for Main. The proposed body and the What's New entry are accurate for Main/Before/Hover but not for the zoomed windows in the browser (finding 1); after the fix they are true as written. The commit message says "Part of #6792" while the proposed body keeps "Fixes #6792": harmless, the body governs.

Follow-ups (out of scope)
- Renderer::memory (render.rs:3090) counts only the map, not caches held by running jobs (author noted).
- Scopes, HdrHistogram and CurveHistogram also carry stage caches (render.rs:848, 1426); if their panels can show outside Detail they are legitimately kept, otherwise they could be retired the same way.

Checks run: read the full diff of the PR and the commit, traced callers of Slot::Main/Before/Hover/Region requests, leave_detail, drop_queued, pool reprioritize, forget_all and the web worker message path; rustfmt --check on the changed .rs files: clean; no CRLF; no other vendors' names in new text.
Checks not run: no build, clippy, unit tests or wasm check (the brief asks for reading first, and no doubt needed a build); the author's revert-and-fail claims were not reproduced.
