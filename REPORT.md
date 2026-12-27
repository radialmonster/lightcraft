# PR #7034, round d3

Branch claude/7034-d3, head 5746b4816 (one commit on the PR head 34a89f4fc; no merge of main). Upstream main at the time: f5d7a0d89.

## Root cause
Three places removed a view's stage cache from the renderer's map, and only two of them (leave_detail, forget_all) told the offload. Renderer::release removed the entry silently. Inside Detail, release(Region / RegionBefore) runs when the zoomed window is no longer shown (detail.rs:1076-1078), so zooming back to Fit dropped the entry, and leave_detail later found nothing to retire: the browser workers kept the window stages until the next start-over. One level deeper: release also left a queued window job in place. On native that job holds the cache; in the browser it is stamped with the stage epoch only when sent, so a worker given it after the retirement would build the window stages again.

## What changed (crates/ui-egui/src/render.rs)
- New Renderer::drop_stages(views): removes each view's map entry; for the views that held one, drops a still-queued job of that view (a running one finishes) and sends ONE retire_stages to the offload. Nothing held means no message, so callers may run every frame.
- Each remover now:
  - release: calls drop_stages(&[slot]). Zoom back to Fit in Detail retires Region/RegionBefore on the first frame only (the entry is then gone). Non-view slots (Compare, CompareRegion, QuickFull) have no entry, so nothing changes for them.
  - leave_detail: drops queued Detail work as before, then drop_stages(DETAIL_VIEWS).
  - forget_all: drop_stages over every key the map holds (queue already drained, so no queue walk).
  - forget: goes through release, so it is covered.
- Kept out on purpose: trim_stages (every frame) and the idle trim only empty a cache whose entry stays and whose view keeps using it; they remove nothing from the map. The idle trim is native-only (cfg not wasm32), and a per-frame budget trim must not send a message each frame. Worker-side idle trimming stays a follow-up.
- RenderOffload::retire_stages doc names release too. docs/gpu-pipeline.md: wrapped line fixed; notes zoom-back-to-Fit and the single helper.

## Neighbour list
- release callers: detail.rs:1078 (windows not shown) changed; detail.rs:1338 QuickFull, compare.rs:386/605/606/611/746 Compare slots: not affected, no stage entry. compare.rs:594-595 run after detail::leave: entry already gone, no second message (covered).
- forget, release_second_tiles (via forget), release_slides (Slide slots have no stage entry): covered / not affected.
- leave_detail, forget_all: changed to the helper, same messages as before.
- Map inserts: only request (render.rs:1429) for is_view slots and CurveHistogram: no change.
- trim_stages, trim_when_idle, memory(): not affected (no removal), reason above.
- Web wire: workers.rs retire_stages / epoch, wire.rs WorkerCore::retire_stages: unchanged; a running job sent before retirement cannot refill (existing epoch rule); a queued one is now dropped instead of sent later.
- Native pool: drop_queued walks the pool only when the view is queued; running jobs untouched.
- Undo/redo, photo switch, copy/paste, sync, presets, CLI, control channel, MCP: they all request through the same renderer; only the removal path changed. Headless/CLI renders have no offload: retire is a no-op there.
- Fullscreen: detail::show, same release path: covered.

## Tests (crates/ui-egui/src/tests/preview_limit.rs)
- zooming_back_to_fit_retires_the_windows_stages_once (new): Before/After side by side at 1:1, an edit's window render queued behind a held offload, zoom to Fit: the window's cache is dead, Region not pending, Region and RegionBefore retired exactly once; the offload opens, no window render ran; then later frames and the grid: still exactly once each, no window stages back. Without the fix (render.rs at 34a89f4fc): FAILED at :815 (cache still held). 
- leaving_detail_retires_both_queued_windows_of_before_after (new, the nit): side by side at 1:1, a pan queues both windows' renders, grid: both caches dead, neither pending, both retired, no window render runs later. It passes against 34a89f4fc too (that path was fixed in d2); it guards RegionBefore in DETAIL_VIEWS and the queued drop.
- Half-right versions tried: (1) helper without the queued drop: zooming_back FAILED at :815. (2) helper that messages even when nothing was held: zooming_back FAILED at :818 (retired more than once). (3) RegionBefore left out of DETAIL_VIEWS and leave_detail's loop, with release kept outside the helper: both_queued FAILED at :783, while the d2 window test still passed. With release inside the helper, (3) alone is still correct behaviour, because compare::prepare's release retires RegionBefore.
- Fix restored: filters tests::preview_limit tests::compare tests::zoom render::tests idle_trims the_renderer_trims: 155 passed, 1 ignored (existing), RUST_TEST_THREADS=2.

## Checks
- Run: cargo fmt --all --check ok. cargo clippy -p lightcraft-ui-egui --lib -D warnings: clean. With --tests: only 20 drop_non_drop lints and one cognitive_complexity in unrelated test files that came with main (red_eye_controls_flow_tests.rs:621 etc.); with those two lints allowed, clean. cargo check --target wasm32-unknown-unknown -p lightcraft-web -p lightcraft-ui-egui: ok.
- Not run: cargo test -p lightcraft-web --lib wire (its build timed out while competing with the ui-egui run; that crate is unchanged in this commit), the full ui-egui suite (out of memory here), cargo xtask ci, a real browser run.

## Follow-ups
- Renderer::memory counts only the map, not caches held by running jobs (carried over).
- Worker stage caches have no idle trim on the web (render.rs trim_when_idle is native-only).

## Reply
REVIEW: Fixed in 5746b4816. Every removal of a view's stage cache (release, leave_detail, forget_all) now goes through one helper, drop_stages, which tells the workers once, only for views that held a cache, and drops a still-queued job of those views. Zooming back to Fit in Detail now retires Region and RegionBefore in the workers on that frame, not again later or on leaving Detail. The trims only empty caches that stay in use, so they stay out. The queued-window test now also covers RegionBefore with Before shown, and the wrapped doc line is fixed.

## PR text
Title unchanged. In the body, replace the paragraph starting "In the browser, each render worker" with:

In the browser, each render worker gets a retirement message for those views and drops its own stage caches. A job sent to a worker before that message renders without them, so it cannot fill them again. Zooming back to Fit does the same for the zoomed-in windows, and drops their queued renders. Every way a view's stage cache leaves the renderer goes through one place, so the workers are always told, once. Starting the renderer over (another library, a display profile change, cleared previews) also tells the workers to drop every view's stages. On the web the GPU device pool still shrinks only when idle.

Fixes #6792
