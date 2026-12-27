Reviewed: 5746b4816ae98aca73ab82f015e2abf230189d9a
Verdict: CLEAN

Review of PR #7034 as a whole (a402856506, e99361d43, 4db81043e, merge 34a89f4fc, 5746b4816) against merge base d4e7ea040; the newest commit 5746b4816 read with most care.

Neighbour list (mine)
- Every remover of a stage-cache map entry: Renderer::release (detail.rs:1078 window not shown: zoom to Fit, preset hover, Original view held, aspect mismatch, navigation settling; compare.rs:594-595), forget (second.rs, thumbnails), leave_detail, forget_all; trims (trim_stages, idle trim) that empty but keep entries.
- Every inserter: Renderer::request (render.rs:1446) for is_view slots and CurveHistogram.
- Queue vs running job on native pool and in the offload queue; drop_queued clearing pending/requests so the next frame asks again.
- Web: Workers::retire_stages to ready, live workers only; epoch stamped at send; jobs awaiting a storage read; inline path when all workers are dead (uses the renderer's own Arc); worker started after a retirement (empty core).
- Fullscreen, second window (Second slot), slideshow (Slide), Compare/CompareRegion, QuickFull (no stage entry); Scopes/HdrHistogram/CurveHistogram (only forget_all).
- Library switch / display profile / cleared previews (forget_all); undo, photo switch, presets, copy/paste, CLI, MCP, control channel all request through the same renderer.
The author's list covers all of these.

Regression pass (inputs whose result differs from main)
- Any non-Detail view, every frame: queued Main/Region/RegionBefore/Before/Hover/QuickFull jobs dropped, Detail stage caches removed and retired in workers, look-ahead work and prefetches dropped, finished pictures kept. Intended by #6792.
- compare::prepare: detail::leave now runs before the Region/RegionBefore releases. Intended (needed for the entries to exist at leave time).
- forget_all: now also retires every held view in an offload's workers. Intended.
- release of a view slot that held a stage entry (new in d3): also drops a still-queued job of that slot and sends one retirement. Ordinary cases: zoom to Fit, Before/After toggled off at 1:1, a preset hovered at 1:1, Original view held with Backslash at 1:1, a crop/rotation whose shown aspect lags, photo navigation while zoomed. On native the stage cache was already dropped in all these cases on main; the only new native effect is that the queued window job goes and is asked again next frame if the window comes back (pending is cleared by drop_queued, so no stuck window). In the browser the workers now drop the window stages in these cases too, matching native: the window's next render after a preset hover or Original view at 1:1 starts from no stages there. Intended by the d2 review's finding (release must retire); noted, not a finding.
- release of Compare, CompareRegion, QuickFull, Second, SecondTile, Thumb, Slide slots: no stage entry, unchanged from main.
- Worker render: a job whose view was retired at a later epoch renders without stages; jobs of other views unaffected (per-view max). Intended.

Findings
None.

Nits
- crates/ui-egui/src/render.rs:365: the RenderOffload::retire_stages doc line is now 200 characters, past the file's comment wrap.
- crates/ui-egui/src/render.rs:1333-1338: leave_detail's own queued-drop loop for Main/Region/RegionBefore is now redundant with drop_stages (a queued view job always has a map entry, since request creates it); harmless.
- Commit message says "Part of #6792" while the PR body says "Fixes #6792" (carried over).

Reply and PR text
- "Every removal of a view's stage cache (release, leave_detail, forget_all) now goes through one helper": true; the only other writers are request (insert) and the trims (no removal).
- "Zooming back to Fit ... retires Region and RegionBefore in the workers on that frame, not again later or on leaving Detail": true when both windows held a cache (side by side); with only the After window, only Region is retired, which is correct.
- Proposed body paragraph matches the code. docs/gpu-pipeline.md mentions zoom back to Fit; it does not list hover/Original view, which take the same path (fine).

Tests
- zooming_back_to_fit_retires_the_windows_stages_once: with release reverted to a plain map removal it FAILED at preview_limit.rs:815 (reproduced here). It also catches a helper without the queued drop (cache still held) and one that messages every frame (count != 1), as the author says (not reproduced).
- leaving_detail_retires_both_queued_windows_of_before_after guards RegionBefore in DETAIL_VIEWS and the queued drop; passes on d2 too, as the author says.
- Counts asserted as "exactly once" are relations (once, not per frame), not chosen values. No shared ids or globals; ran at RUST_TEST_THREADS=2.

Out-of-scope follow-ups (carried over)
- Renderer::memory (render.rs, stageCaches) counts only the map, not caches held by running jobs.
- Worker stage caches have no idle trim on the web (trim_when_idle is native-only).

Checks run
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft-ui-egui --lib -- -D warnings: clean.
- lightcraft-ui-egui lib tests filter tests::preview_limit at RUST_TEST_THREADS=2: 81 passed, 0 failed, 1 ignored (existing).
- Revert of release's drop_stages: zooming_back_to_fit... FAILED at :815; restored.
- CRLF and other vendors' names in added lines: none.
Checks not run
- clippy --all-targets, the full ui-egui suite (out of memory here), lightcraft-web wire tests (unchanged in d3), the wasm check, cargo xtask ci, a real browser run.
