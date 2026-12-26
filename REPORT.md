# #2556 spots, second pass: report

Branch claude/2556-r2, head eb96b8b0cb74342c76790aa2e6a8896a8c9d2d54, base 86c879155efef27fc447d9636fcc93b71ad2043e (upstream/main), one commit: the change of claude/2556-spots (782e35837) with the review settled.

## Root cause (review finding 1, and one more under it)
The limit measured each spot's box against the whole photo, but a render covers only the crop, scaled up to the output, so a spot counting 1/128 could cover the whole output. Looking once more: the box it measured was the points plus one radius, but layout heals points plus two radii (three for content-aware fill), so even uncropped 8,192 dots of size 0.044 all passed (31 s at 512x512 here) while each healed four times the area counted.

## What changed
- develop: Spot::area_in(&SpotView) measures the real heal box (two radii, three for fill) as a share of what is rendered: the larger of its share of the whole photo (what the crop tool shows while cropping) and of the crop, at least 1/128, at most 1. The limit is 96 renders' worth (MAX_SPOT_AREA; at most 12,288 spots). SpotView holds the crop, the photo's shape and how much a correction narrows the crop.
- The bounds, all only overstating: a crop's sides come from its part on the photo (what CropGeometry::bounded keeps); a turned or straightened crop counts as the box around it, turned about the photo's centre, and a box's share of it as at most its share of that box; a crop that lens or perspective corrections narrow (Constrain to image) counts as narrowed, measured from the settings, the photo's size and its embedded lens data by pipeline::spots::view (the automatic lateral CA estimate, a fraction of a percent, is left out). Narrowing is rounded down to powers of 2^(1/4) and the shape to sixteenths of the long edge, so a preview's smaller copy and the export leave out the same spots. Slider-range perspective can narrow a crop to the 1/50 floor, so no settings-only bound short of that exists; this is why the narrowing is measured.
- Heal sources: a source patch is the target's size and automatic sources are picked on a fixed-size proxy or within a few radii, so they scale with the box the measure counts.
- pipeline: plan_with truncates the plan's spots once with that view (source picking, cache key, CPU and GPU see only those, the GPU pass is unchanged from main); window_for_reads_checked and snapshot_bytes take the truncated list, and the engine's loupe-window check and export memory estimate truncate with the same view.
- Review finding 2: spot.update refuses a change that makes fewer spots render (e.g. growing a spot, or moving one into the crop). photo.inspect returns renderedSpots and spotsLeftOut; the Remove panel shows one line under the spot count, "N past the spot area limit don't render", when any are left out. Pins of left-out spots are not dimmed (no larger interface).
- Nit: the "Spot radius limits" doc line is back on SPOT_SIZE.
- Docs: whats-new, control-protocol (photo.inspect fields), film-defects result, command help strings.

## Measurements (release, this 4-core container, 512x512 / 1200x800 output)
- Review scenario, 10% crop + 8,192 dots of 0.044: 96 render, 13.7 s / 55 s (review measured 99.9 s at 512x512 on its machine; not re-run here on the old code).
- Worst the budget allows (96 spots whose discs cover the output, uncropped or at a 10% crop): 16 s / 64 s. 96 whole-frame spots: 3.3 s / 12.9 s. For comparison the earlier limit let 64 such discs through: 11 s / 43 s, and through the crop about 130 times its budget. Export scales with pixels: about 26 min at 24 MP for a hostile list at the limit.
- 100,000 tiny spots: 12,288 render, 3.3 s / 4.2 s.
- Honest list (4,000 dust spots, 40 of the largest size, 20 strokes across the photo): all 4,060 render, uncropped 3.3 s / 12.4 s, ordinary crop 3.4 s / 13.2 s, 10% crop 1.9 s / 7.2 s. It totals 62 to 75 of the budget uncropped, at ordinary and tight crops, turned and narrowed, and at most 92 at any crop (each spot counts at most 1), so 64 would have dropped spots; 96 is the budget.

## Tests (each run with its change reverted and seen to fail)
- develop tests::spots_count_their_share_of_the_crop: fails with the crop share removed. an_honest_large_spot_list_renders_whole checks the honest list uncropped (3:2, 2:3, square), ordinary crop, 10% crop, turned, narrowed. a_hostile_spot_list_renders_a_bounded_part kept.
- pipeline spots::tests: hostile_spot_lists_render_only_the_spots_within_the_area_limit (adds a 10% crop case and the crop tool's whole-photo render; fails with the plan's truncation removed); a_crop_narrowed_by_a_correction_counts_spots_against_it (fails with narrowing forced to 1); a_turned_crop_holds_every_spot_it_shows (fails with the turn's sign flipped).
- engine tests::spots: spot_add_measures_the_limit_in_the_crop, spot_update_refuses_a_change_that_leaves_spots_out, photo_inspect_counts_the_spots_left_out: all three fail with the crop share, the update check and the inspect fields reverted. spot_add_refuses_a_spot_past_the_area_limit reworked.
- ui-egui tests::spot_stroke::the_remove_panel_counts_spots_past_the_area_limit: fails with the panel line removed.
None depends on time.

## Checks
Ran: cargo fmt --check; clippy -D warnings --all-targets for develop, pipeline, engine, gpu (clean); clippy -D warnings for the ui-egui lib (clean). RUST_TEST_THREADS=2: develop lib 106 ok; pipeline lib 640 ok (3 ignored); engine lib filtered spot 43, heal 6, remove 72, hostile 22 ok; ui-egui lib filtered spot 39, remove 56 ok. cargo xtask layers OK, parity OK, wasm OK.
Not run: gpu lib tests and GPU equivalence (no GPU), ui-egui clippy --all-targets (known drop_non_drop failures on main), full ui-egui suite, full cargo xtask ci, an app screenshot of the panel line.

## Follow-ups
- Still open in #2556: points in one stroke. crates/pipeline/src/spots.rs distance(), stroke_weights and pinned_distances loop over every point per pixel, so one spot with a million points over the frame takes minutes; the area limit does not count points.
- The engine measures with the stored settings: an Auto Upright not yet solved and stored, a photo whose size the catalog doesn't know, or a demo photo drawn at another size can make spot.add/spot.update's check and the inspect counts differ from what a render leaves out (the render's own measure is what holds).
- Panoramas longer than 16:1 keep their exact shape (not rounded), so a preview and an export of one could differ by a spot at the limit.
- render_weight (engine export) appears not to count masks (from the first pass, unverified).

## Draft PR
Title: Limit the area a photo's spots render

Part of #2556

Every spot heals each pixel of its box and nothing limited the list, so a sidecar, preset or agent with thousands of large spots made a render take hours.

Spots now render in order while their boxes add up to 96 times what is rendered. A spot counts its heal box's share of the crop (a render scales the crop up to fill the output) or of the whole photo, whichever is larger, and at least 1/128, so at most 12,288 render. A turned crop counts as the box around it and a crop that lens or perspective corrections narrow counts as narrowed; the photo's shape and the narrowing are rounded, so the preview, a zoomed window, the crop tool's whole-photo view, export and the GPU leave out the same spots.

At 512x512 (4 cores), a 10% crop with 8,192 small spots now renders 96 of them in 14 s; the most the limit lets through is about 16 s (64 s at 1200x800). 4,000 dust spots, 40 of the largest spots and 20 strokes across the photo render whole uncropped and at ordinary and tight crops: they use 62 to 75 of the 96, and at most 92 at any crop.

Remove refuses a spot past the limit and an edit of a spot that would leave others out, and the app shows why. Find Dust, Find Blemishes and Find Film Defects add none past it and return overLimit. photo.inspect returns renderedSpots and spotsLeftOut, and the Remove panel says how many spots don't render.

Still open in #2556: the number of points in one spot stroke (per-pixel cost grows with it), and the other parts of the issue.

Checks: fmt; clippy -D warnings --all-targets for develop, pipeline, engine, gpu; ui-egui lib clippy; lib tests of develop and pipeline; engine lib tests filtered to spot, heal, remove, hostile; ui-egui lib tests filtered to spot and remove; xtask layers, parity, wasm. Not run: GPU tests, the full ui-egui suite, full ci.
