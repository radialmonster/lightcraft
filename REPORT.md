# PR #7034, round d1

Branch claude/7034-d1, head e99361d4373feb223981a438d8407a3b1c7385ff (one commit on the PR head a402856506).

## Finding 1 (P2): Detail's stage cache stays resident in browser workers
Fixed, in the browser too, so the PR can keep "Fixes #6792".
- RenderOffload gets `retire_stages(views)` (no-op by default). `Renderer::leave_detail` (crates/ui-egui/src/render.rs) calls it once, with the views whose stage cache it actually removed (Main, Before, Hover). It does not call it on every frame.
- The web `Workers` offload (apps/lightcraft-web/src/workers.rs) increments a stage epoch and posts `{retire, epoch}` to every live worker. Each WireJob carries the epoch current when it was sent (new `stage_epoch` field, serde default 0).
- The worker handles a retire message before anything else and sends no reply. `WorkerCore::retire_stages` drops those views' caches and records the epoch. `stages_for` gives a job sent before the retirement no stage cache, so a job still waiting on a storage read renders uncached and doesn't fill the cache again. Jobs sent after the retirement use stages again.
- Test: wire::tests::retired_stages_are_not_filled_again_by_an_earlier_job (worker memory: filled, retired, not refilled by the earlier job, refilled by a later one, same pixels). The UI side is covered in the running-edit test below: the offload is told once, with Main, and the picture is kept.

## Finding 2 (P2): a queued Main edit holds the cache and starts an obsolete render
Fixed by retiring the queued job. `leave_detail` now also drops a queued Main job (`drop_queued`). It checks `pending` first, so it costs nothing on most frames. On return to Detail, the edit is requested and rendered. A running job finishes, its picture is kept, and its cache goes with it.
- Test leaving_detail_retires_a_queued_edit_and_its_stage_cache replaces the closed-gate test. It holds a Weak to the actual stage cache and checks that it is dead right after the transition, that no render ran in the grid (the Main texture key is unchanged), that no stages came back, and that the edit renders on return.
- New test leaving_detail_lets_a_running_edit_end_without_its_stage_cache uses an offload that starts the Main job and keeps it running. Through the transition the Weak stays alive while the job runs, and it is dead once the job finishes. The picture is kept and current on return, with no new render. The offload is asked to retire once, not every frame.
- Added a test-only `Renderer::stage_cache(slot) -> Weak`.

Docs: docs/gpu-pipeline.md and the What's New entry are updated (workers, a dropped queued edit rendered on return, a running render ending without its cache).

## Checks
- Fails without the fix: I reverted the retire call, the Main drop and the epoch check. retired_stages_are_not_filled_again_by_an_earlier_job FAILED (wire.rs:761). leaving_detail_retires_a_queued_edit_and_its_stage_cache FAILED (cache still alive, :653). leaving_detail_lets_a_running_edit_end_without_its_stage_cache FAILED (no retirement, :681). All pass with the fix restored.
- cargo test -p lightcraft-ui-egui --lib (filters leaving_, leave_detail, idle_trims, pending_work_and_zoom, the_renderer_trims): 21 passed.
- cargo test -p lightcraft-web --lib wire: 18 passed.
- cargo clippy -p lightcraft-ui-egui -p lightcraft-web --lib --tests -D warnings: clean except the 20 known drop_non_drop lints in ui-egui test files. With those allowed it is clean.
- cargo fmt --check: ok.
- cargo check --target wasm32-unknown-unknown -p lightcraft-web -p lightcraft-ui-egui: ok. It prints existing wasm-only warnings, none in the changed files.
- Not run: the full ui-egui suite (runs out of memory here), cargo xtask ci, and a real browser run of the worker messages (the worker code is only compiled for wasm and is covered through WorkerCore natively).

## Replies
REVIEW: Both fixed in e99361d. Leaving Detail now also drops a queued loupe edit, which is rendered on return; a test holds a weak reference to the real stage cache and sees it freed at once, and another covers an edit already running at the transition. The browser's render workers get a stage-retirement message, and jobs sent before it render without stages, so they can't fill the cache again (covered by a WorkerCore test).

## PR text
Title unchanged. In the body, describe the cleanup as: "Leaving Detail drops the loupe, Before and Hover stage caches, in the browser's render workers too (jobs sent to a worker before that render without them), and the queued work of the loupe (an edit not rendered yet is rendered on return), Before, Hover and the full-size camera preview. A render already running finishes and then lets go of its cache." Replace any claim that only delayed GPU-pool trimming is a web limitation with: "On the web the GPU device pool still shrinks only when idle." Keep "Fixes #6792". The What's New entry on the branch is already corrected.

## Follow-ups
- crates/ui-egui/src/panels/compare.rs prepare: Region and RegionBefore are released outside Detail, but the browser workers keep their stage caches. Scenario: zoom in Detail in the browser, then go to the grid; the window's worker stages stay. The same retire_stages call would cover it.
- Renderer::memory (render.rs, stageCaches) counts only the map, not caches still held by running jobs.
