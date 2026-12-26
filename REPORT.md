# PR 6997, review round c1

Branch claude/6997-c1, head af753e4046ad71b693ae4c9fa231470f389b72de. Base: the PR head 63637f70a365fb019e512187a5e346efa1d58cb3 plus one commit (not rebased; upstream/main was 2c204b43b745c69bb77b34519983d86bd25c3932).

## Decisions

PRRT_kwDOU1ac_M7JEBrp (turned crop box): real. Spot::area_in measured a turned crop by the spot's box in photo axes against the box around the turned crop. A render turns the points into the output's axes and lays out the box there, so a thin stroke at 45 degrees laid out about 0.227 of the output while counting 1/128 (the reviewer's numbers, reproduced). Fix: area_in turns the points by the crop's angle about the photo's centre (the inverse of CropGeometry::output_to_source), adds the mode's reach (2 radii, 3 for fill), and overlaps that box with the crop in those axes; the whole-photo share stays the other bound. Engine (spot.add/update, finders, photo.inspect, export, loupe window) and pipeline (plan) all call this one function. Mirrored: flips mirror the box and the crop alike, so the share does not change. Perspective: spots are placed after the warp, so it only narrows the crop, which the narrowing factor already counts.
Reply: Fixed. area_in now turns the stroke's points by the crop angle into the output's axes and measures the box, with the mode's radius margin, against the crop there; the whole-photo share remains the other bound. A new test compares it with the box layout() makes at many angles, with flips and a perspective correction.

PRRT_kwDOU1ac_M7JEBru (overLimit on early returns): real. spot.findDust, spot.findBlemishes and spot.findFilmDefects now return overLimit: 0 when add is false or nothing is found.
Reply: Fixed. The add: false and no-findings returns of all three commands now include "overLimit": 0, and tests check it for Find Dust and Find Film Defects.

PRRT_kwDOU1ac_M7JEBrv (spot.update doc): real. docs/control-protocol.md now says spot.add refuses a spot that would not render, and spot.update an edit that would leave out spots that render now, while an edit that leaves out none of those succeeds when others stay left out.
Reply: Fixed. The protocol doc now states the two rules separately, and that an edit succeeds while earlier-omitted spots stay left out as long as it drops none that render now.

## Tests
- pipeline spots::tests::a_spot_counts_the_box_a_render_lays_out (new): angles -45..45, all four flip combinations, with and without a perspective correction, three photo shapes, heal/fill/clone strokes; asserts area_in >= the share of the output the layout box covers. Fails without the fix (counts 0.0078125, lays out 0.227 at -45 degrees).
- engine tests::film_defects::an_area_limits_the_search_and_add_false_changes_nothing and tests::import::dust_spots_are_found_and_healed gain overLimit == 0 checks for add: false. Both fail with the three early returns reverted, pass with them.
- Find Blemishes needs the face model, so its early return has no test.

## Checks run
- cargo fmt --check: pass.
- cargo clippy -D warnings --all-targets for develop, pipeline, engine: pass.
- lightcraft-develop lib tests: 106 pass. lightcraft-pipeline lib tests filtered "spots": 60 pass. lightcraft-engine lib tests filtered spots / film_defects / dust_spots_are_found: 54 pass (RUST_TEST_THREADS=2).
- cargo xtask wasm: pass (after installing the wasm32 target).
Not run: full pipeline/engine suites, ui-egui tests, cargo xtask ci.

## Follow-ups
None new.

## PR title/body
No change needed.
