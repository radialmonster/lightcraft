# 6693-r2: Color Range on grainy photos, settled at the root

Branch: claude/6693-r2
Head: 3439c9a80 (one commit)
Base: 47d9fef1b (upstream/main)
Replaces claude/6693-color-range (54c39f87c). Addresses the review in claude/report-6693-review.

## Root cause
A sample is the mean of a small render, where grain has averaged out, and V31 compares each output pixel with it alone. The bigger the output, the less each pixel is averaged, so on a grainy photo the selection breaks up at 1:1 and in exports. The first fix (54c39f87c) took min(distance of the pixel, distance of a plain Gaussian blur). But a plain blur also averages across real lines and edges, so on clean photos it selected thin lines of other colours and added a rim at edges (review findings 1 and 2). The deeper cause is that nothing in the rule told grain apart from structure. The new rule measures that from the plane itself.

## What changed
- Grain-free colour (masks::RangePlanes). From the selection-space OkLab (L less 0.5) and its squared norm, both blurred with the same sigma as before (3 px per 2560 px of the long edge), each pixel gets a window mean and variance. The grain variance is the least of the pixel's own window and the four windows 3 sigmas left, right, above and below it. A line or edge through the pixel hardly reaches at least one of those. The pixel moves towards its window mean by (own - grain) / (own + flat), an adaptive Wiener filter. Here flat = (0.02 tol)^2, so the windows of a clean flat area count as flat. The distance is min(pixel's own distance, distance of the grain-free colour), as before, so nothing is selected less than under V31. Clean photo: own variance >> grain variance (0) on any structure, so the pixel keeps its own colour.
- Which option won: I measured both options the brief named. (a) Gating the soft distance by the pixel's deviation against a local noise measure: clean photos were right, but grainy lines were absorbed more (6144 px, grain 0.3: pale 1 px / 4 px lines 0.36 / 0.51 selected at K=9), and heavy-grain outliers stayed out. (b) A homogeneity gate: it absorbed lines in grain (up to 1.00). (c) The adaptive smoother above with K=1: clean photos were exact and grainy lines stayed at 0.00 to 0.01. It is also the simplest, with no tuning constant besides the flat floor. I took (c).
- Shared once per render. The planes depend only on the image, the exposure and the sigma. masks::RangeMemo, keyed by (gain, sigma), is built once in evaluate / evaluate_cached and passed through evaluate_one_with / shape_alpha_with (one new parameter). Lens blur gets a fresh memo per pass, because each pass blurs the image the next one reads. On the GPU the masks pass keeps one planes buffer for all components and masks.
- CPU cost. The planes are a 3-channel mean plus a 1-channel mean square, each blurred in place with the new raster::blur::gaussian_owned (gaussian now calls it on a clone, so its output is unchanged). Pixels already fully selected skip the second search. The window lookups are skipped where mean distance minus |pixel - mean| >= tol, which cannot change the result.
- GPU: select_lab writes lab to alpha and the square to c. It runs the shared Gaussian at nc 3 and nc 1, because the GPU blur takes at most 3 channels; my first 4-channel attempt failed the CPU/GPU test and showed this. Both go into one 4n buffer. Kind 3 runs grain_free with the same step and flat values, passed from Rust (color_range_grain_step, color_range_flat).
- Docs: process-versions V36 row, whats-new and parity-checklist now describe the filter. They say clean photos select what they did and that very heavy grain still leaves some pixels out (review finding 3). The mask.wgsl comment nit is fixed: finalize's comment is back above finalize.

## Measurements (release, 4 cores, synthetic scenes; sample taken from a 192 px render, Refine 50)
- Review finding 1 scenes (sky with dark 1/2/4 px and pale 1/4/8 px lines). Clean 1536 full size, clean 6144 full size and clean 6144 in a 2560 preview: V31 0.00 on every line, V36 0.00 on every line. Grain 0.3 at 6144: V31 0.00 on every line, V36 at most 0.01.
- Finding 2 (rim beside a near colour, 1536 full size). Neighbour at V31 0.00: V36 0.00 on every column. Half-selected neighbour (V31 0.76 / 0.85): V36 equal to within 0.01.
- Grain fix (1536 px green patch, grain 0.3). V31: preview 1.00, 1:1 0.765, export 0.765. V36: 1.000 at all three sizes (0.997 before the last refactor).
- Very heavy grain (0.5 of luminance, with pixels clipped to black): V31 0.42 at 1:1 and full size, V36 about 0.85 (the first fix reached 1.00 here, at the cost of findings 1 and 2). This is the remaining trade-off: the outliers that are left are pixels the filter cannot tell from structure.
- Cost at 9504 x 6336, exact export. One Color Range: V31 2.28 s / 2.13 GB peak RSS, V36 3.56 s / 3.30 GB. Two Color Ranges: V31 2.87 s, V36 4.28 s / 3.30 GB. The review measured the first fix at about +1.2 s / +1.65 GB for one mask, with every extra mask adding its own planes. Here the planes are built once: a second mask adds 0.7 s (V31 0.6 s) and no memory. GPU memory: 3n + n inputs, their blur ping-pong buffers, and the 4n planes, once per render.

## Tests (which fail without the change)
- pipeline tests_color_range_grain:
  - colour_range_leaves_out_thin_lines_of_other_colours (new): clean at full size and in a 640 preview, and grainy at full size, compared with V31.
  - colour_range_adds_no_rim_at_edges (new).
  - grainy_colour_range_selects_the_same_at_every_size: grain now 0.3, V31 bar 0.15 below the preview.
  - colour_range_keeps_thin_lines (unchanged).
- With the filter forced to the plain mean (keep = 0, the 54c39f87c behaviour): the two new tests fail (line 0.62 / 0.94 selected, rim 0.44). With the V36 flag forced off: the grain test fails (1:1 0.76).
- gpu it color_range_grain:
  - grainy_colour_range_matches_the_cpu_at_every_size (grain 0.3).
  - clean_colour_ranges_match_the_cpu (new): two Color Range masks in one render share the planes, at full size and 640, worst pixel within 8 levels. With the WGSL keep forced to 0, both GPU tests fail (up to 158 levels).

## Checks
Ran:
- cargo fmt --all --check and git diff --check: clean.
- clippy -D warnings --all-targets on lightcraft-raster, -develop, -pipeline, -gpu: clean.
- Lib tests, RUST_TEST_THREADS=2: raster 67, develop 103, pipeline 641 passed (3 ignored).
- gpu it tests matching color_range and mask: 6 passed on llvmpipe (LIGHTCRAFT_GPU_ALLOW_SOFTWARE=1). Without that variable they skip for lack of an adapter.
- cargo check --target wasm32-unknown-unknown of raster, develop, pipeline and gpu: OK.

Not run:
- cargo xtask ci and cargo xtask parity (parity hit a 10-minute timeout while building).
- The full wasm build, and the engine, ui-egui and mcp suites.
- The gpu crate's full test suite.
- A hardware GPU.
- The app and screenshots, Windows and macOS.
- Real photos: all scenes were synthetic.

## Follow-ups (not changed here)
- crates/pipeline/src/colorops.rs (Overlay::PointColorRange): Point Color compares each output pixel with a sampled colour, so on grainy photos it likely depends on size in the same way. Not measured.
- masks.rs LuminanceRange arm: the same per-pixel comparison, made mild by its 12 EV feathers. Not measured.
- GPU kind 3 at 60 MP: the planes buffer (4n floats) exceeds common binding limits, as the 3n image buffer already does on main.
- The CPU computes each pixel's OkLab twice, once for the planes and once in the loop. Storing it would save time and cost 12 bytes a pixel.

## Draft PR
Title: Process 36: Color Range selects the same areas of a grainy photo at every size

Body:
On a grainy photo (a film scan, a high-ISO raw), a Color Range mask came out speckled at 1:1, and a full-size export selected much less than the preview showed. A colour sample is the mean of a small render, where grain has averaged out, but each output pixel was compared with it alone, and larger outputs average their pixels less.

From rendering process 36, each pixel counts as it is or without its grain, whichever is nearer to a sample. The grain-free colour comes from an adaptive filter that does not cross lines or edges. Windows that scale with the photo, not the output, give each pixel's local mean and variance. The grain's variance is the least variance of the pixel's window and of four windows beside it, which a line or edge through the pixel hardly reaches. The pixel moves towards its window mean only by the share of variance that is grain. On a clean photo, a Color Range selects what it did: thin lines of other colours across the selected one, and the rim beside a near colour, stay out at every size. On a grainy photo, the flat areas are selected at every size. Lines that stand out of the grain stay out, and nothing is selected less than before. In very heavy grain, some pixels still fall outside at full size.

A render builds the filter's planes once and shares them across all its Color Range masks, on the CPU and the GPU. A 60 MP export with one Color Range takes about 1.3 s and 1.2 GB more than on process 31, and each further Color Range costs about what it did before. CPU and GPU select the same areas. Photos keep their process until Update to Current Process; processes 32 to 35 are reserved by open pull requests.

Tests: new pipeline tests check that clean thin lines of other colours and the rim at an edge are selected as under process 31, at full size and in a preview, and that a grainy patch is selected at every size. New GPU tests check that the GPU matches the CPU, including two Color Range masks in one render. Each fails without the change.

Fixes #6693
