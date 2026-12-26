# Review of claude/2556-r2 (eb96b8b0c, one commit on upstream/main 86c879155) for #2556

Verdict: NOT CLEAN

The core design holds up. The plan cuts the spot list once (crates/pipeline/src/lib.rs:679-684), so CPU, GPU, windows and the crop tool's whole-photo view all draw from one list. I found no honest list that loses spots it renders today, uncropped or at ordinary crops. Three things don't hold: refusals of spot edits are dropped silently in the UI; copies of the same photo can leave out different spots; and a crop angle past 45 degrees gets around the limit.

## Findings (most severe first)

1. Medium: the app hides spot.update refusals. The commit and the draft PR say "the app shows why", but only the two spot.add sites in retouch.rs got a toast. Every edit path still drops the error:
   - dragging a pin, crates/ui-egui/src/panels/detail/retouch.rs:145
   - arrow-key nudges, retouch.rs:268
   - the Size and Feather sliders, crates/ui-egui/src/panels/right/crop.rs:1137 through panels/edit/sliders.rs:38 (`let _ = set(..)`)
   - wheel resize, panels/detail/brush.rs:94
   - bracket keys, menus/run.rs:153
   Scenario: a photo's spots sit at the limit and the person drags the selected spot's Size slider up. The handle moves, the spot stays the same size and nothing explains why. With the bracket keys, the brush size changes but the spot's does not, so the two drift apart. This breaks AGENTS.md rule 15. Fix: report the error at these sites; apply_slider_out could do it once for every slider.

2. Medium: different copies of one photo can leave out different spots. SpotView::sized (crates/develop/src/settings.rs, `sized`) rounds the short side down to sixteenths of the long edge. Its tolerance is 0.01 of a sixteenth, less than one pixel on any copy under about 1,600 px. Photos whose shape is exactly a sixteenth (4:3, 16:9, 2:1) jump a bucket when a smaller copy rounds its short side down. Measured with pipeline::spots::view:
   - 4032x3024 gives 0.75 and 1024x767 gives 0.6875; 5200x3888 gives 0.6875 and 1920x1440 gives 0.75.
   - 3,000 spots of size 0.05: 1,892 render at 4032x3024 and 1,737 at 1024x767.
   So a preview, thumbnail, smart preview or embedded-preview render can drop spots the export applies, or the other way round. spot.add, photo.inspect and the panel line, which measure at the catalog's size, agree with only one of them.
   Root-cause fix, and also much less code: measure every render against one size, the original's (the catalog's width and height; in the plan, info.native_size / native_long, which frame_for already uses). Narrowing worked out at that size from the settings is then the same in every render, so neither `sized` nor the 2^(1/4) rounding in `narrowed` is needed. The engine re-derives the view in three places (lib.rs spot_view, media/session.rs:597, export/prepare.rs:514); they would then share one helper.

3. Medium (hostile input): a crop angle past ±45 degrees gets around the limit. The render clamps the angle to ±45 (CropGeometry::bounded, crates/geom/src/crop.rs:54). Spot::area_in turns its box by the raw angle (settings.rs, area_in: `let angle = if view.crop.angle.is_finite() ...`).
   Measured on a 0.1 x 0.8 crop of a 3:2 photo: a size-0.02 spot at the edge of what the render shows counts 0.11 to 0.128 at angles up to 50 degrees, 0.062 at 60, and 0.010 at 80, 90 and -70. That is up to about 11 times more spot area rendered than the budget allows.
   Fix: measure the crop as bounded() returns it, angle clamped as the render clamps it. The existing test a_turned_crop_holds_every_spot_it_shows would catch this with 60 or 90 in its angle list.

4. Low/known: the number of points per stroke still gets around the limit. stroke_weights and pinned_distances call distance() over every point for every pixel (crates/pipeline/src/spots.rs:895, 917).
   - Measured at 512 px output: one stroke with 5,000 points across the photo takes 0.41 s, and 4 take 1.61 s. 96 such strokes would take about 40 s, and with 50,000 points each about 6.5 min at 512 px and hours at 24 MP.
   The draft PR names this as still open. But its "the most the limit lets through is about 16 s" and whats-new's "the same in the preview, export and every renderer" (contradicted by finding 2) need qualifying.

5. Low (partly disclosed): the engine's checks measure the stored settings, the catalog's size and p.embedded_lens. A render measures the Auto Upright it resolves from pixels (pipeline lib.rs:672-676) and the lens pinned_lens picks (media/source.rs:311), where the file's own correction wins over the catalog's copy. When these differ, spot.add accepts a spot the render leaves out, and the panel line and photo.inspect counts disagree with the picture.
   Separately, crop commands, paste, sync and presets are not checked. Tightening the crop after retouching drops the last spots without a word: the crop tool shows no line, and the pins of left-out spots look the same as the others. With the honest list in the tests at 92 of 96 at its worst crop, that margin is thin.

## Real edits
- The honest test list (4,000 dust spots, 40 of the largest, 20 strokes) fits everywhere it was tried.
- Rough arithmetic for real retouching:
  - a 10% crop with brush sizes scaled to it: about 1,600 dots;
  - content-aware fill strokes across a 25% crop: about 260;
  - strokes across a 10% crop: about 100.
- So only heavy fill work at tight crops comes near the limit. When it does, it hits findings 2 and 5.

## Versions
- No process version bump is needed: this is a safety cap, not a change in look.
- I recommend RENDER_CACHE_VERSION 105 -> 106 (or the next free number). Any photo already past the limit, honest near-limit ones at tight crops included, keeps a cached thumbnail and preview that show spots the export now leaves out. #5527 (cache version 96) bumped it for the mask limit; the red-eye cap (be6e462db) did not.

## Nits
- whats-new says the honest list stays "well inside" the limit "at any crop", but the tests show up to 92 of 96.
- export/prepare.rs:514 and media/session.rs:597 measure at the catalog's size, while the plan measures at the source's (see finding 2).

## Out-of-scope follow-ups
- Stroke point count (spots.rs:903 distance): already listed in the PR as open in #2556.

## Checks
Ran:
- cargo fmt --check: clean.
- clippy -D warnings --all-targets for lightcraft-develop, -pipeline and -engine: clean.
- With RUST_TEST_THREADS=2: develop lib (106 ok), pipeline lib filtered to spots in release (58 ok), engine lib filtered to spot (43 ok).
- Revert check: with the plan's truncation removed (pipeline lib.rs:681), hostile_spot_lists_render_only_the_spots_within_the_area_limit fails. The other tests' revert claims were not re-checked.
- A scratch example (deleted) gave the measurements in findings 2-4.

Not run:
- the wasm check (the wasm32 target is not installed here);
- ui-egui clippy and tests, including the new panel test;
- gpu tests (no GPU);
- full cargo xtask ci;
- an app screenshot.

Hygiene: no CRLF, no scratch files, no other vendors' names in the new prose.
