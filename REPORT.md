# 6693-r4 (#6693, process 36): PARTIAL

Branch claude/6693-r4. Head a2b331fab, base 97ed7213e (claude/6693-r3), one commit on top.

## What is done (review finding 2, finding 3 and the nit)
- Black windows are left out of the grain level. RangePlanes::level (crates/pipeline/src/masks.rs) skips grid
  windows whose mean OkLab lightness is 0.01 or less (COLOR_RANGE_BLACK): a border, a film rebate, a letterbox,
  the fill of a transform. The share is taken of the windows that remain (color_range_level_of already used the
  counted total). The GPU's range_level (mask.wgsl) does the same: it skips the same windows, sums its bins and
  takes the 25 % share of that total in thread 0. color_range_level_params now passes the share and the black
  threshold as f32 bits (6 values, was 5 with a fixed window count).
- Why not "no variance" as the review offered: a clean synthetic wall also has zero variance. Leaving it out would
  set the level from the texture, and the r3 texture test (colour_range_keeps_clean_textures_out) would break.
  Black is the case that has no grain because it has no signal, so the rule keys on the mean, like hs_range's
  BLACK.
- Docs: the V36 row in docs/process-versions.md names the black rule. It now says that the level is measured on
  the frame being rendered, so a crop or a zoomed window measures its own frame, and it names both effects. The
  nit is fixed ("stronger in its mid-tones than in its flattest quarter"). The whats-new and parity-checklist rows
  now say "the whole frame selects what it did" and that black borders do not switch it off.

## What is missing (review finding 1, the main one)
The level is still measured on the rendered frame, not on the whole uncropped photo in photo coordinates. So a crop
or a zoomed window can still move it. The review's probes for crop top 0.3 or 0.45, a window y 0.5-1.0, and a
texture-only window are not fixed when the extra part of the frame is clean or textured. They are fixed only when
the extra part is black (finding 2). Not done, for lack of time in this run. What it needs:
- In pipeline::plan_with, measure the level once for the whole uncropped frame at the render's output scale
  (frame.px_per_long of the full output). Keep it in Plan, like hs_range and haze. Cache it as local::frame_range
  does, keyed by the source fingerprint, the settings the masks' image depends on (Plan::lin_key without geo) and
  the scale.
- Measure it without a full-size render. For each of the 64 x 64 grid points in photo coordinates, take the image
  the masks see (after WB, NR and the rest of the lin stage) in a patch of about 6 sigma square at the output scale.
  Then take the Gaussian-weighted variance, leaving out black. The pipeline's window renders (frame.window) can
  give the patches. But 4096 small plans are too slow. A banded or strided pass over the full-scale frame is
  needed, or a measured proxy scale with a known conversion. That needs a design decision and a timing check
  against the 60 ms loupe budget.
- Pass the level through Frame or Plan into RangeMemo / RangePlanes::new (CPU) and into the planes buffer at 4n
  (GPU), in place of range_level. Then every frame, window and band shares it.
- Tests: the review's scenes. A grainy photo with the bottom 20 % black, cropped at the top by 0.3 and 0.45,
  selects the same patch share as the uncropped export. A window y 0.5-1.0 selects the same as the export. A
  stripes-8 texture window (x 0-0.4) selects no more than the export, and so does a crop to the textured half.

## Tests
- New: pipeline tests_color_range_grain::grainy_colour_range_ignores_black_borders. The grainy patch photo with
  the bottom 28 % and 40 % exact black selects more than 0.98 of the patch at full size. With the exclusion
  turned off (COLOR_RANGE_BLACK = -1), it fails: "bottom 0.28 black: 0.7647 of the patch selected" (run here).
- New: gpu it color_range_grain::black_border_keeps_the_grain_out_on_the_gpu (40 % black, full size, GPU > 0.98).
  It passes on llvmpipe (LIGHTCRAFT_GPU_ALLOW_SOFTWARE=1). With the shader's skip turned off, it fails:
  "the GPU selects 0.7648 of the patch above 40 % black" (run here).
- All 6 tests in pipeline tests_color_range_grain pass, including the r3 texture test and the every-size test.

## Checks
Ran:
- cargo fmt --all --check and git diff --check: clean.
- cargo clippy -p lightcraft-pipeline -p lightcraft-gpu --all-targets -- -D warnings: clean.
- lightcraft-pipeline lib tests (release, RUST_TEST_THREADS=2): 644 passed, 3 ignored.
- gpu it tests matching color_range on llvmpipe: 4 passed.
- cargo check --target wasm32-unknown-unknown of pipeline and gpu: OK.
- Both new tests, reverted: they fail as quoted above.
Not run: cargo xtask ci, xtask parity, the full pipeline, engine, ui-egui and mcp suites, a hardware GPU, release
timings, the app and screenshots, and Windows and macOS.

## Follow-ups (unchanged from the review)
- A direct `window` render from the CLI or MCP differs from the export within about 6 sigmas of the window edge.
  The work window does not grow for Color Range reach (masks.rs evaluate_cached callers, local.rs:402).
- Point Color (colorops.rs, Overlay::PointColorRange) and Luminance Range still compare per pixel. Not measured.

## Draft PR
Title: Process V36: Color Range selects the same areas of a grainy photo at every size

Body:
On a grainy photo (a film scan, a high-ISO raw), a Color Range mask came out speckled at 1:1. An export selected as
little as half of what the preview showed. A sample is the mean of a small render, where grain has averaged out.
Each output pixel was then compared with it alone, and the larger the output, the more of a grainy area left the
tolerance.

Process 36 compares each pixel as it is or without its grain, whichever is nearer to a sample. The pixel without
its grain comes from an adaptive filter of the selection colour. Gaussian windows that follow the photo, not the
output size, give each pixel's mean and variance. The grain's variance is the least of the pixel's window, the
windows beside it, and the photo's own grain level. The level is 4 times the variance that a quarter of the
non-black windows on a 64 x 64 grid stay below. A pixel moves toward its window's mean by the share of the variance
that is grain. Lines, edges, even textures and anything on a clean photo with flat areas stay themselves. Black
borders such as a film rebate or a letterbox are left out of the level.

The CPU and the GPU build the same planes and bin the level the same way. A render builds them once for all its
Color Ranges, and the CPU keeps them with the cached mask alphas, so a Refine drag does not rebuild them. Photos
edited before keep their look until Update to Current Process.

Known limit: the level is measured on the frame being rendered. A crop or a zoomed view that is mostly clean or
textured can select less of a grainy photo's flat areas than the whole frame does. A view of a clean photo that is
mostly texture takes the texture for grain. docs/process-versions.md says so.

Tests: grainy patches select more than 0.98 in a preview, at 1:1 and at full size, and V31 keeps its look. Thin
lines are kept, lines of other colours stay out, no rim forms at edges, clean textures stay out, and black borders
do not switch the filter off. The GPU matches the CPU on each of these.

Fixes #6693
