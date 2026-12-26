# 6792: leaving Detail keeps its stages and look-ahead

Branch: claude/6792-fix
Head: 93528fe1683b169cfb070653d1fc63f075e861f5
Base: 47d9fef1ba0863ad34ed246e7f08b36e9cc82767 (upstream/main)

## Recheck
No commit on upstream/main mentions 6792, and nothing recent in compare.rs or render.rs touches this.
The GitHub API for storytold/lightcraft was not reachable from this session, so open PRs were not
searched; no claude/*6792* branch exists on origin.

## Root cause
`panels::compare::prepare` runs every frame and, outside Detail, freed only the zoom windows
(Region, RegionBefore). Everything else only Detail uses stayed:
- the loupe's stage cache (`Renderer::stages[Main]`), and the Before and Hover stages, held until
  `trim_when_idle` cleared them after 60 s without renders. That trim is compiled out on wasm, so
  on the web they were never freed.
- the look-ahead (`detail::look_ahead`): its stand-ins (QuickAhead), prepared decodes (Prefetch)
  and look-ahead thumbnails stayed queued. `look_ahead::update` only runs inside Detail, so nothing
  dropped them. At priority 86 they ran before the grid's own thumbnails.
- the Before and Hover textures and the full-size camera preview (QuickFull, up to the photo's
  full size: 96 MB for 24 MP).

## What changed
- `Renderer::leave_detail` (render.rs): removes Main's stage cache from the map and forgets Before,
  Hover and QuickFull (texture, stages, queued job, pending entry) when anything of theirs is held.
  The Main texture and the Preview stand-in stay. It checks before acting, so running it every frame
  outside Detail costs only a few map lookups.
- `detail::leave` = `leave_detail` + the existing `look_ahead::clear` (drops queued stand-ins,
  decodes and look-ahead thumbnails; running ones are orphaned and their results thrown away).
  It is called from `compare::prepare`'s not-Detail branch, so it covers every way of leaving:
  keys, menus, `ui.set`, commands, MCP and web. Full-screen preview does not go through it, and
  shows the loupe.
- Late results: the cache is removed from the map, not cleared, so a job still queued or running
  fills only its own Arc and drops it when done. A late Main result shows its picture (as before)
  but no stages come back. Before/Hover/QuickFull lose their request, so their late results are
  discarded.
- docs/gpu-pipeline.md (Memory) and docs/whats-new.md updated.

## Measurements (picked the rule)
Ignored measurement test, not committed (`measure_leaving_detail`, release build, CPU only, 4 cores).
Setup: six real 6000x4000 PNG fixtures, 1400x900 window, filmstrip on. Each figure is one run.
- Fit, before the fix: grid kept 122 MB of CPU stages, plus the QuickAhead texture. Back to Detail:
  first frame 7 ms, settled 33 ms. First edit after return 34 ms (warm edits 35 ms).
- Fit, with the fix: grid keeps 0 MB of stages. Back: first frame 7 ms, settled 33 ms. First edit
  after return 45 ms, second 33 ms.
- 100 %, before: grid kept 47 MB of Main stages (main already freed the Region window and its
  140 MB). Back: settled 239 ms (the window is re-rendered, as on main). First edit 160 ms.
- 100 %, with the fix: grid keeps 0 MB. Back: settled 182 ms. First edit 137 ms (single runs:
  noise of about ±30 ms).
Rule picked from these: free at once, with no grace period. Going back costs nothing because the
picture stays and no new render is needed. The only cost is about 11 ms, once, on the first edit
after a return at Fit, against 47 to 122 MB held for up to a minute (forever on the web). The
look-ahead's dropped stand-ins are made again in the background after a return, and they never
delay the photo shown.

## Tests
- tests::preview_limit::in_the_loupe::leaving_detail_lets_go_of_its_stage_cache_but_not_its_picture:
  an edit's render is held back by a RenderGate and the view goes to the grid. Stage bytes are 0 in
  the grid and stay 0 after the late render arrives and is shown. Back in Detail, the kept picture
  is current and no Main render is pending.
- render::thumbnail_tests::leaving_the_loupe_drops_its_queued_look_ahead: with a zero-worker pool,
  the look-ahead queues stand-ins; `compare::prepare` in the grid leaves none pending or queued.
- With `detail::leave` commented out in compare.rs, both fail: "nothing of the loupe's stages is
  kept in the grid" and "nothing of it is left to run". With it, both pass.
- An app-level version of the look-ahead test, using a RenderGate, passed without the fix. Quick
  stand-ins and decodes run on the pool, not the offload, so it was replaced.

## Checks run
- cargo fmt --all --check: ok.
- cargo clippy -p lightcraft-ui-egui -- -D warnings (lib): ok.
- cargo clippy -p lightcraft-ui-egui --all-targets -- -D warnings: fails with 20 errors, all the
  `dropping_non_drop` lint (`drop(closure)`), in test files this change does not touch
  (icon_button_tests.rs, point_color_controls_tests.rs, history_sdk_action_tests.rs,
  date_picker/interaction_tests.rs). This is a newer toolchain here (rustc 1.98.1). None are in
  the changed files.
- cargo test -p lightcraft-ui-egui --lib --release, filtered on leaving_, look_ahead, preview_limit,
  before_after, compare, idle, stage, thumbnail_tests: 317 passed, 0 failed.
- cargo xtask wasm (wasm32 check of the workspace): ok. The unused-import and unused-variable warnings it prints are in code already on main (one is detail.rs request_main's `ui`/`whole_draft`, unchanged).
- Not run: the full ui-egui suite (runs out of memory here) and `cargo xtask ci --quick`, which
  includes it. Tests ran in the release profile, not debug.

## Follow-ups (not in this change)
- render.rs `trim_when_idle` (around line 2995) is `cfg(not(target_arch = "wasm32"))`. On the web the
  stage caches of a photo left open in Detail are never trimmed while idle. Scenario: open a 24 MP
  photo on the web, edit it, leave the tab idle: about 120 MB stays.
- `look_ahead::clear` (detail/look_ahead.rs:251) drops finished QuickAhead stand-in textures as well
  as queued ones. After a return, stepping to the next photo waits for its stand-in to be made
  again if the user steps within the first moments. It was not measured here.

## Draft PR
Title: Free the Detail view's stage cache and look-ahead when leaving it

Body:
Fixes #6792

Leaving Detail for the grid or another view kept the loupe's stage cache until the 60 s idle
trim, and never released it on the web, where that trim doesn't run. For a 24 MP photo in a
1400x900 window that was 122 MB at Fit and 47 MB at 100 %. The look-ahead's queued stand-ins and
prepared decodes also stayed queued, at a priority above the grid's thumbnails. Before, Hover and
the full-size camera preview were kept as well.

Now the view change frees them at once (`Renderer::leave_detail` and the existing
`look_ahead::clear`, called from `compare::prepare` outside Detail). The loupe's picture stays, so
going back to Detail shows the photo with no new render. The cache is removed rather than cleared,
so a render still running when the view changed fills only its own copy and drops it: a late
result shows its picture but brings no stages back.

Measured (six 24 MP fixtures, CPU, single runs): going back takes the same time as before
(first frame 7 ms, settled 33 ms at Fit). The first edit after going back costs about 11 ms more,
once, while the stages are rebuilt. With those numbers the memory is freed at once, with no
grace period.

Tests: `leaving_detail_lets_go_of_its_stage_cache_but_not_its_picture` and
`leaving_the_loupe_drops_its_queued_look_ahead`. Both fail without the change.

Checks: fmt; clippy on the ui-egui lib; targeted ui-egui tests (317 passed); the wasm check.
`clippy --all-targets` stops on 20 `dropping_non_drop` errors in test files this PR doesn't touch,
from a newer toolchain. The full ui-egui suite and `cargo xtask ci --quick` were not run.
