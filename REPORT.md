# PR #7034, round d2

Branch claude/7034-d2, head 4db81043e (one commit on claude/7034-d1 e99361d43; PR head a402856506; upstream main bb7317f95).

## Root cause
Leaving Detail retired only Main, Before and Hover. The zoomed-in windows (Region, RegionBefore) are stage-cached views too, but compare::prepare removed them with Renderer::release, which only drops the map entry. It never told the offload and never dropped a queued job. In the browser the workers kept their window stages. On native, a window edit still queued kept the cache alive through its job and rendered in the grid. Looking one level deeper: release ran before detail::leave, so leave_detail could not see the window entries even if it listed them. The fix lists them and moves detail::leave ahead of the release calls.

## What changed (crates/ui-egui/src/render.rs, panels/compare.rs)
- Finding 1: leave_detail retires every Detail-only view, Main, Region, RegionBefore, Before and Hover (new DETAIL_VIEWS), from the map and from the offload (retire_stages). It also drops queued Main, Region and RegionBefore jobs. compare::prepare now calls detail::leave before it releases the windows' textures.
- Only Detail requests windows: request_windows is called only from detail::show (detail.rs:356). detail::show runs for ViewMode::Detail (docking.rs:1812) or in fullscreen (frame.rs:778), and fullscreen does not call compare::prepare. Everything else only reads the windows: control.rs:208-210 and frame_rate.rs:110 read their texture or pending state, and drop_unsettled only drops them. So outside Detail nothing shows or asks for them again.
- Nit 1: forget_all drains the stage map and passes the views it held to retire_stages, including Scopes, HdrHistogram and CurveHistogram. The worker accepts any view name, so wire.rs/workers.rs needed no change.
- Nit 2: Main, Region and RegionBefore are dropped only when pending AND is_queued. A running job no longer causes a pool queue walk on every frame.
- Nit 3: the doc comment now says a running job finishes and lets go of its cache. Its picture is kept unless a newer request for that view was still queued behind it, as when a drag's final render waits behind its draft. That request is dropped, and so is the draft, because poll's is_newer_draft needs requests[slot]. The edit renders on return.
- Scopes, HdrHistogram, CurveHistogram: left as they are. Their panels are in the Tools dock panel (right.rs:89-101, curve via edit::show). The dock draws that panel in every view mode (docking.rs:1628), independent of the canvas switch at docking.rs:1810, so the grid can show them for the active photo.
- docs/gpu-pipeline.md: lists the windows, notes the kept scope caches and the start-over retirement. The What's New entry on the branch is now true as written, so it is unchanged.

## Tests
- tests::preview_limit::in_the_loupe::leaving_detail_retires_a_queued_window_edit_and_its_stage_cache (new): zooms to 1:1 and holds a Weak to the real Region stage cache. An offload holds window renders back, so the edit's window render stays queued. After the switch to the grid the cache is dead, Region is not pending, and the offload was told to retire Region. Once the offload opens and the test settles, no window render started and no Region stages came back. Reverted, it FAILED at preview_limit.rs:749 (cache still alive).
- tests::preview_limit::in_the_loupe::starting_the_renderer_over_retires_the_offloads_stages (new, uses the existing RunningOffload): forget_all tells the offload to retire Main. Reverted, it FAILED at :768.
- wire::tests::retired_window_stages_are_not_filled_again_by_an_earlier_job (new): the worker holds Main and Region (window job) stages, both are retired, and a window job sent earlier does not refill them. It passes. I did not run it reverted: this commit does not change the worker code, so reverting would change nothing. The UI test above covers the new retire call.
- Fix restored: the ui-egui filters leaving_detail, starting_the_renderer_over, leave_detail, idle_trims, the_renderer_trims and an_edit_replaces_the_window gave 8 passed at RUST_TEST_THREADS=2. That includes both d1 loupe tests, unchanged. cargo test -p lightcraft-web --lib wire: 19 passed.

## Checks
- Run: cargo fmt --all --check: ok. cargo clippy -p lightcraft-ui-egui -p lightcraft-web --lib --tests -D warnings: only the 20 known drop_non_drop lints, all in unrelated test files (icon_button_tests, tests_text_button, point_color_controls_tests, history_sdk_action_tests, date_picker interaction_tests). With that lint allowed it is clean. cargo check --target wasm32-unknown-unknown -p lightcraft-web -p lightcraft-ui-egui: ok, with existing dead-code warnings and none in the changed files.
- Not run: the full ui-egui suite (it runs out of memory here), cargo xtask ci, and a real browser run.

## Follow-ups
- Renderer::memory (render.rs, stageCaches) counts only the map, not caches held by running jobs (carried over).

## Reply
REVIEW: Fixed in 4db81043e (on e99361d). Together the two commits do this. Leaving Detail retires the stage caches of the loupe, its zoomed windows, Before and Hover, in the browser's render workers too, and drops their queued jobs, so a queued edit renders on return and not in the grid. Only Detail asks for these views. forget_all now tells the workers which views it cleared. A running loupe render no longer costs a queue walk each frame. The doc comment covers a draft with its final render queued. Scopes and the histograms keep their caches because their panels show in every view.

## PR text
Title unchanged. Body paragraphs for the final state:

Leaving Detail (for the grid, Compare, Reference, Survey, Map or People) frees what only Detail uses, right away instead of after a minute of idle. That covers the stage caches of the loupe, its zoomed-in windows, Before and Hover, which are the intermediate images that make slider drags fast and are often over 100 MB. It also covers the queued renders of those views and of the full-size camera preview, and the look-ahead's work. An edit that was not rendered yet is rendered when you come back, not in a view that does not show it. A render already running finishes and then lets go of its cache. If a newer request for that view was queued behind it, both are dropped and the edit renders on return.

Finished pictures are kept: the loupe, Before, Hover, the camera preview and the prepared neighbours. Going back to Detail shows them at once, and only the first edit there rebuilds the stages. The scopes, the histogram and the tone curve's histogram keep their caches, because their panels show in every view.

In the browser, each render worker gets a retirement message for those views and drops its own stage caches. A job sent to a worker before that message renders without them, so it cannot fill them again. Starting the renderer over (another library, a display profile change, cleared previews) also tells the workers to drop every view's stages. On the web the GPU device pool still shrinks only when idle.

Fixes #6792
