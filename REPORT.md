Branch: claude/7034-d4
Head: 9e988b402b9680350cf441a4997b74f836967e2c. Base: claude/7034-d3 5746b4816ae98aca73ab82f015e2abf230189d9a (on PR #7034); merge base with main d4e7ea040. One commit, no merge of main.

Root cause
leave_detail named the slots it lets go of in two hand-written lists (Main/Region/RegionBefore, Before/Hover/QuickFull) plus a third constant for stage caches (DETAIL_VIEWS). Slot::Preview, the loupe's stand-in while Main renders (request_stand_in, detail.rs:1744-1749, priority 110), was in none, so a queued one survived leaving Detail and ran ahead of the grid's thumbnails. Deeper: nothing forced a slot to be placed, so any slot added later could be missed the same way. Fix: Slot::only_in_detail, one match over every kind of slot with no wildcard; leave_detail drops the queued job of every pending slot it marks (clearing quick_tried when one was dropped) and the stage cache of every held slot it marks. DETAIL_VIEWS and both lists are gone.

Neighbour list (slot by slot: who queues it, what leaving Detail does)
- Main, Region, RegionBefore, Before, Hover: Detail only. Queued job dropped, stage cache retired (here and in workers). Covered (d1-d3), now via the match.
- Preview (loupe stand-in, request_quick from detail.rs request_stand_in): Detail only. Queued job dropped, quick_tried cleared so request_stand_in asks again on return; finished texture kept; a running one finishes and its texture lands. Changed.
- QuickFull (full-size camera preview, detail.rs:1340): Detail only. Same as Preview. Covered (d3), now via the match.
- QuickAhead(n), Prefetch(n): Detail's look-ahead. Not affected here: look_ahead::leave already drops them (drop_ahead_work, retain_prefetches) and keeps the orphaned-memory count; the match names them and says so.
- Preview taking over a QuickAhead texture (take_ahead) or waiting on a running QuickAhead job (settle_ahead loupe_waits): not affected; leave_detail runs before look_ahead::leave, which drops the ahead work anyway; finished ahead stand-ins stay.
- Thumb, ThumbQuick: grid, filmstrip, Compare, look-ahead thumbnails (retain_ahead_thumbnails). Kept; test checks a queued ThumbQuick stays.
- Second, SecondTile: second window (second.rs fit_photo; it borrows only Main's finished texture via main_for_fit, never Preview). Kept; test checks a queued Second stays.
- Compare(i), CompareRegion(i): Compare/Reference. Kept (compare::prepare manages them).
- Variant, HdrHistogram, CurveHistogram, Scopes: right panel, which shows outside Detail (right.rs:88-97). Kept, as in d3 (Scopes/HdrHistogram keep their stage caches).
- Slide, SlidePreview, Import: slideshow, its settings, import dialog. Kept.
- Stage caches: only is_view slots hold one; the held set dropped is now taken from the map filtered by the match = the same five views as DETAIL_VIEWS. Web wire: retire order may differ (map order); Workers::retire_stages and wire.rs treat the list as a set. Not affected.
- forget_all, release, trims: unchanged.
- Undo, photo switch, presets, copy/paste, CLI, control channel, MCP: all reach the renderer through the same request paths; leaving Detail by ui.set view (control/MCP) goes through compare::prepare -> detail::leave. Covered by the same code.
- Fullscreen and Before/After are Detail; unchanged.

What changed
- render.rs: Slot::only_in_detail (exhaustive match); leave_detail rewritten on it; DETAIL_VIEWS removed; leave_detail doc updated; the RenderOffload::retire_stages doc line wrapped (d3 nit). The d3 redundant Main/Region/RegionBefore loop is gone (one loop over pending now).
- docs/gpu-pipeline.md: names the loupe's stand-ins among the queued work dropped and the pictures kept.

Tests (render/thumbnail_tests.rs)
- leaving_detail_drops_the_loupes_queued_stand_ins_and_asks_again_on_return: queued Preview and QuickFull dropped and no longer asked; queued Second and ThumbQuick stay; Preview asked again afterwards is queued.
- leaving_detail_keeps_the_loupes_finished_stand_in: finished Preview texture stays and is not asked again.
Fail without the fix / half-right versions tried (each run, each failed):
- A, Preview left out of the match (= d3): first test fails at :3828 (still pending).
- B, dropped but quick_tried kept: first test fails at :3829.
- C, every slot but the look-ahead's dropped (wildcard true): first test fails at :3832 (Second dropped).
- D, quick_tried cleared even when nothing was dropped: second test fails at :3854 (made again).
No fixed frame counts or waits (pool with no workers; run_inline until empty). No shared ids; run at RUST_TEST_THREADS=2.

Regression pass (inputs whose result differs from d3/main)
- Outside Detail with a queued Preview job: dropped, asked again on return (intended, the thread).
- Main/Region/RegionBefore dropped jobs now also clear quick_tried: those slots never enter quick_tried (only request_quick inserts), so no difference.
- Stage caches dropped: same set as before (map filtered by the match equals DETAIL_VIEWS for every slot that can hold one).
- Per frame outside Detail: one pass over pending keys (no allocation when nothing matches); drop_queued is called per marked pending slot (a running Main/Before job re-checks the pool queue each frame until it finishes, as Before/Hover/QuickFull already did in d3).
- Running Preview job: unchanged (finishes, texture shown on return).
Outside reader's pass over my diff: no work or folder probe added on the UI thread beyond the map scan; no success message; no value saved by one path and read by another; no reply built from current state; no delayed cleanup; no two background jobs on one folder; no fixed frame count or wait in the tests. None found.

Checks run
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft-ui-egui --lib -- -D warnings: clean.
- lightcraft-ui-egui lib tests, filters tests::preview_limit, second, loupe, stand_in, leaving_detail at RUST_TEST_THREADS=2: 200 passed, 0 failed, 1 ignored (existing).
- The two new tests reverted/half-right as above.
- cargo xtask wasm: passes (after installing the wasm32 target in this container; the 13 wasm warnings are in untouched code).
Checks not run
- clippy --all-targets, the full ui-egui suite (out of memory here), lightcraft-web wire tests (web code unchanged), cargo xtask ci, a real browser or desktop run.

Follow-ups
None new. Carried over: Renderer::memory counts only the map's stage caches, not those held by running jobs (render.rs stageCaches); worker stage caches have no idle trim on the web.

Thread reply (PRRT_kwDOU1ac_M7JOkq0)
Fixed in 9e988b402: which slots leaving Detail lets go of is now one match over every kind of slot (Slot::only_in_detail, no wildcard), so the loupe's queued stand-in is dropped too and asked for again on return; a finished one stays, and the second window's and the grid's queued work stays.

REVIEW line
Review 9e988b402 on claude/7034-d4: Slot::only_in_detail and leave_detail (render.rs) against every Slot variant, quick_tried after a drop, and the two new tests in render/thumbnail_tests.rs.

PR body sentence (add to the existing body)
Which slots leaving Detail lets go of is decided by one match over every kind of slot, so the loupe's stand-in still queued is dropped too (and asked for again on return), and a slot added later must be placed there.
