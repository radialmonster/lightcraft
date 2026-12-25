# #2556 spots: report

Branch claude/2556-spots, head 782e35837370c2824d7d6ddd4e1ea3f658e5fa2f, base cc863a3bbc2bb9f8e79f25f10393299d09614f2d (upstream/main), one commit.

## Recheck
Colour-range samples (#3379), red eye (#3398), mask planes (max_masks) and brush dabs (MAX_STROKE_DABS) have limits on main. Spots had none: effective() lays out every spot and apply_with_alpha heals each, the GPU spot pass did the same, and plan_with picked a source for every spot of a windowed render.

## Measurements (1200x800, release, 4 threads; full render / zoomed window render)
Before:
- 1 small spot 27 ms (no spots 25 ms); 400 dust-size spots (0.005) 0.45 s; 1,000: 1.15 s; 4,000: 3.4 s; 16,000: 13.4 s (linear, about 0.85 ms each; the window render costs the same)
- 1 whole-frame spot (size 2) 0.13 s; one of size 0.5 0.38 s; 10 whole-frame 0.96 s; 100 whole-frame 9.4 s. Extrapolated: 100,000 whole-frame spots about 2.6 hours at 1 MP, far more at export size
- 40 spots of the slider's largest size (0.25) 6.6 s
- one stroke spot with 1,000 points 0.23 s, 10,000 points 1.36 s (pixels x points)
So cost follows the healed box area with a per-spot floor, not the count: a plain count cap would either drop honest dust lists or still let a few hundred whole-frame spots hang an export.

After (limit: spots render in order while their box areas add up to 64 squares of the long edge, each counting at least 1/128, so at most 8,192 spots):
- 100,000 small spots 7.4 s (8,192 render); 100,000 whole-frame spots 6.8 s (64 render); 100 whole-frame 6.5 s
- 400 / 4,000 small spots, 40 largest-slider spots: unchanged (0.46 s, 3.55 s, 6.6 s), every spot renders

## Root cause and change
Nothing bounded how many spots, or how much spot area, a render processes. Spot::area (develop) is the spot's box from its points and size, as if both axes were the long edge (only overstates), clamped to 1 and floored at 1/128; rendered_spots counts the leading spots within MAX_SPOT_AREA = 64. It depends on the settings only, so preview, window, export, CPU and GPU leave out the same spots. The pipeline truncates the plan's spots once (so source picking, the cache key, the CPU and GPU passes see only the rendered ones) and spots::effective / window_for_reads use the same prefix for direct callers (export memory estimate, loupe window). Reporting follows red eye: spot.add refuses a spot that would not render, and the Remove tool now shows that refusal as an error toast instead of dropping it; spot.findDust, spot.findBlemishes and spot.findFilmDefects add none past the limit and return overLimit. Docs: whats-new entry, film-defects result fields, command help strings.

Honest edits: 4,000 dust spots + 40 largest-slider spots + 20 full-width strokes total about 42 of 64; any edit made today with the UI that renders in reasonable time stays under the limit (64 whole-frame boxes already take about 6 s at 1 MP).

## Tests (each run with the change reverted)
- pipeline spots::tests::hostile_spot_lists_render_only_the_spots_within_the_area_limit: 4,000 whole-frame spots render exactly as their rendered prefix at export size, preview size and in a zoomed window, and on the spot stage with both heal methods. Fails with the pipeline use of the limit reverted (render differs).
- develop an_honest_large_spot_list_renders_whole and a_hostile_spot_list_renders_a_bounded_part (whole-frame, infinite, NaN, zero and negative sizes). The hostile one fails with rendered_spots disabled.
- engine tests::spots::spot_add_refuses_a_spot_past_the_area_limit: fails with the refusal reverted.

## Checks
Ran: cargo fmt --check; clippy -D warnings --all-targets for develop, pipeline, engine, gpu (clean); clippy -D warnings for ui-egui lib (clean). Lib tests at RUST_TEST_THREADS=2: develop 105 ok, pipeline 638 ok (3 ignored), gpu 75 ok (8 ignored), engine filtered spot 40 ok, heal 6 ok, hostile 22 ok. cargo xtask layers OK, parity OK, wasm OK.
Not run: ui-egui clippy --all-targets fails on main already (clippy drop-of-closure lint in point_color_controls_tests.rs:271, history_sdk_action_tests.rs:375, date_picker/interaction_tests.rs:524, untouched here); ui-egui tests; GPU equivalence tests (no GPU here); full cargo xtask ci; no app screenshot of the toast.

## Still open in #2556 (not fixed here)
- Spot::points: per-pixel distance loops over every point of a stroke (crates/pipeline/src/spots.rs distance(), stroke_weights, pinned_distances), so one spot with a million points over the frame still takes minutes; the area limit doesn't count points (counting them would drop honest long thin strokes). Fix: only look at points within the radius (bucket the stroke) or cap points per spot.
- render_weight (engine export) appears not to count masks; caps on curve points and brush size were not verified here.
- Follow-up: spot.update / spot.move can grow an earlier spot so later ones pass the limit without a message (crates/engine/src/cmd/masks.rs spots_edit).

## Draft PR
Title: Limit the area a photo's spots render

Part of #2556

Every spot heals each pixel of its box and nothing limited the list, so a sidecar, preset or agent with thousands of whole-frame spots made a render take hours (100,000 whole-frame spots: about 2.6 h at 1 MP).

Spots now render in order while their boxes add up to 64 squares of the photo's long edge, each counting at least 1/128 (at most 8,192 spots). The area comes from the settings alone, so the preview, a zoomed window, export and the GPU leave out the same spots. At 1 MP, 100,000 whole-frame or small spots now take about 7 s; 4,000 dust spots or 40 of the largest spots the slider makes render as before.

Remove refuses a spot past the limit and the app shows why; Find Dust, Find Blemishes and Find Film Defects add none past it and return overLimit.

Not covered: the number of points in one spot stroke (per-pixel cost grows with it) and the other open parts of the issue.

Checks: fmt; clippy -D warnings --all-targets for develop, pipeline, engine, gpu; ui-egui lib clippy; lib tests of develop, pipeline, gpu and engine (spot, heal, hostile); xtask layers, parity, wasm. Not run: GPU tests, ui-egui tests, full ci.
