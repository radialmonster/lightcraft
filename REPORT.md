Reviewed: 4db81043e12277fba9b99b2fdf501960d99eb23b
Verdict: NOT CLEAN

Review of PR #7034 as a whole (a402856506 + e99361d43 + 4db81043e) against merge base bb7317f95, newest commit read with most care.

Neighbour list (mine, made before the author's report)
- Every removal of a view's stage-cache map entry: leave_detail, forget_all, Renderer::release (compare::prepare, and detail.rs:1077 when a zoomed window stops being shown inside Detail), idle trims.
- Every requester of Main/Before/Hover/Region/RegionBefore/QuickFull: only detail::show (docked Detail and the fullscreen branch); compare tiles use Compare slots, second window Second, slideshow Slide.
- Fullscreen entered from the grid and left again; Detail -> Compare/Reference/Survey/Map/People.
- Native pool queue vs running job, draft with final queued, GPU jobs; web worker queue in Renderer.queue, inline jobs when all workers are dead, workers still starting or dead.
- Worker message order: retire vs a job awaiting a storage read; epoch per view; jobs of other views sent between retirements.
- Library switch / display profile change / preview generation change (forget_all).
- Scopes, HdrHistogram, CurveHistogram (panels shown in every view).
The author's list covers all of these except the in-Detail release path (finding 1).

Findings

1. Medium. Zooming back to Fit before leaving Detail leaves the window's stages in the browser workers for good.
   crates/ui-egui/src/panels/detail.rs:1076-1078 calls Renderer::release(Region / RegionBefore) every frame a window is not shown, inside Detail. release (crates/ui-egui/src/render.rs:1310-1312) removes the map entry but never calls RenderOffload::retire_stages. leave_detail (render.rs:1332) sends a retirement only for views whose map entry still exists (`filter(|s| self.stages.remove(s).is_some())`), so Region is no longer in the list when Detail is left.
   Scenario (browser, the ordinary path): open a large photo in Detail, zoom to 1:1, pan or drag a slider (a worker builds "Region" stages for the full-resolution window), zoom back to Fit, go to the grid. The retirement names only Main (and Before/Hover); the worker keeps its "Region" (and with Before shown "RegionBefore") StageCache indefinitely, until the next forget_all, while the UI's memory report shows 0. The same happens with no view change at all: a user who zooms in, then out, keeps the window stages in the worker while in Detail. The What's New entry and proposed body ("frees ... the zoomed-in windows ... also in the browser's render workers") overclaim while it stays. The new test leaving_detail_retires_a_queued_window_edit_and_its_stage_cache goes straight from 1:1 to the grid, so it cannot see this.
   Root-cause fix: whatever drops a view's stage cache from the map tells the offload. In Renderer::release, when `self.stages.remove(&slot).is_some()` and slot.is_view(), call offload.retire_stages(&[slot]) (one message, the first frame only, since the entry is then gone). leave_detail and forget_all then stay as they are. Test: zoom to 1:1 with an offload recording retirements, zoom to Fit (view.zoomFit), then show the grid; assert Region was retired (fails today).

Nits
- crates/ui-egui/src/tests/preview_limit.rs:737: the new test covers Region only. Leaving RegionBefore out of DETAIL_VIEWS or out of the queued-drop loop (render.rs:1338) would still pass every test. A Before/After 1:1 variant (or asserting on both slots with Before shown) would catch it.
- docs/gpu-pipeline.md:661: one line runs past the file's wrap width ("... in the workers too. On the GPU a dropped stage cache ...").
- Commit message says "Part of #6792" while the proposed body says "Fixes #6792"; the body governs, harmless.

Checked and settled (no finding)
- Nothing outside Detail requests Main, Before, Hover, Region, RegionBefore or QuickFull (detail.rs:1485/1525/1538/1340 only, reached from detail::show; docking.rs:1812 and frame.rs:778; fullscreen does not call compare::prepare and leaving it runs leave). No request-and-drop loop.
- Moving detail::leave ahead of the releases in compare::prepare (compare.rs:593) is needed for the map entries to exist at leave time; it is the right order.
- The queued-only drop (pending && is_queued) leaves a running job alone and costs no pool walk per frame; a draft with its final queued is dropped with it and re-rendered on return, as the doc says.
- Web epoch: one global counter, per-view max in the worker; a job of another view sent between retirements is unaffected; retire messages go only to ready, live workers, which is enough (a starting worker holds no stages). Order versus a job awaiting storage is safe either way (rendering is synchronous after the await).
- forget_all retirement (render.rs:2004) is correct and only sends when the map held entries.
- Scopes/HdrHistogram/CurveHistogram kept: their panels draw in every view (docking.rs:1628), reasonable.
- Reply lines: true for every view except the zoomed windows after a zoom-out (finding 1). "Only Detail asks for these views", "forget_all now tells the workers which views it cleared" and the queue-walk statement are true.
- No CRLF, no other vendors' names in new text, no scratch files, no unrelated changes.

Out-of-scope follow-ups
- Renderer::memory (render.rs:3099) counts only the map, not caches held by running jobs (already noted by the author).
- Worker stage caches have no idle trim on the web (render.rs:3059/3090 trim only the UI side).

Checks run: read the whole diff and the three commits; traced every stage-map removal and every view-slot requester; rustfmt --check on the changed .rs files: clean; grep for CRLF and vendor names: clean.
Checks not run: no build, clippy, unit tests or wasm check (reading settled each doubt); the author's revert-and-fail claims were not reproduced.
