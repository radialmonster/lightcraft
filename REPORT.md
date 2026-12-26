# Review of claude/6693-r2 at 3439c9a80 (#6693, process 36)

Verdict: NOT CLEAN

The earlier findings are settled. Thin lines of other colours and the rim at edges now match V31 on clean photos. The planes are built once per render. CPU and GPU agree. Processes before 36 render byte-identical. Gradients, small selected areas, tiny images, bands and the app's zoomed windows are fine. One new problem: a clean photo with a fine texture changes. The texture has the same variance in every window, so the filter takes it for grain. This contradicts the stated design and the docs.

## Findings (most severe first)

1. A clean, evenly textured area whose mean colour is near the sample is now selected.
   crates/pipeline/src/masks.rs:1013-1025 (RangePlanes::variance and grain_free), and mask.wgsl grain_free the same way.
   Scenario: measured with a review-only probe, test profile. A clean 3072 x 2048 photo, no grain. Sample taken from a 192 px render, as mask.sampleColor takes it. The left half is a texture; the right half is a flat wall in the grey or green that a small render shows as the texture's mean. That is the worst case. The sample is on the wall. Share of the texture selected, V31 -> V36:
   - Black/white stripes, period 16 px: full size 0.00 -> 0.50 (Refine 50) and 0.00 -> 0.41 (Refine 25). 2560 preview 0.07 -> 0.52. 640 preview 0.39 -> 0.70.
   - Black/white checker, period 16: 2560 preview 0.12 -> 0.42. 640 preview 0.64 -> 0.90.
   - Red/blue weave, period 6, Refine 50: 2560 preview 0.25 -> 0.88.
   - Foliage (4 px cells of dark green, light green and black): full size 0.01 -> 0.44 (Refine 25) and 0.33 -> 0.72 (Refine 50). 640 preview 0.50 -> 0.72.
   - Black/white stripes, period 32: full size 0.00 -> 0.11.
   So "Color Range on the grey wall, Exposure -1" now also darkens half of a striped shirt, blinds or a fence in front of it, on a clean photo, at every size. Foliage next to a sampled grey-green wall is selected too. The window scales with the photo, so the affected pattern scale is about 4 to 5 window sigmas (3/2560 of the long edge): 15 to 35 px on a 24 MP photo.
   Root cause: the grain estimate is purely local. A texture has the same variance in the pixel's window and in the four windows beside it, so own - grain = 0, keep = 0, and every pixel takes its window mean. Patterns much finer than the window are mostly not hit: the mean in OkLab differs from the linear-light mean that the sample holds. Patterns near the window scale are hit.
   Fix direction (not tried): bound the grain variance by the photo's own grain level. For example, use a low percentile of the window variance over the whole photo, taken from the same planes, so it does not depend on the output size. On a clean photo that level is about 0, so V36 equals V31 there. On a grainy photo, texture well above the grain keeps its colour. Add a test: a clean stripe or cell texture beside a wall of its mean colour is selected as under V31, at full size and in a preview. Otherwise the docs must say that clean textures near the sample's colour are selected.

2. The docs and the PR text promise the opposite of finding 1.
   docs/process-versions.md (V36 row): "on a line, a letter or the rim of an edge, and anywhere on a clean photo, it stays itself. So a clean photo selects what it did under V31".
   docs/whats-new.md: "on a clean photo it selects what it did".
   docs/parity-checklist.md (LR-MASK-COLORRANGE): "and a clean photo selects what it did".
   The PR body: "On a clean photo, a Color Range selects what it did".
   Fix: fix 1, or reword all four.

3. (minor, cost on interactive CPU paths) The planes are rebuilt on every render, even when only the Color Range changed.
   crates/pipeline/src/masks.rs:443-446 (evaluate_cached) and 198-199 (evaluate) make a fresh RangeMemo per call.
   Scenario: a Refine drag, an added sample, or Amount/Invert on a Color Range mask with no GPU (the web build, software fallback). The alpha cache misses, so the planes are built again, even though they depend only on the image, the exposure and the blur. Measured in the test profile (opt-level 1, 4 cores), masks::evaluate of one Color Range at 2560 x 1707: V31 43 ms, V36 175 ms. Release numbers were not measured.
   Fix: keep the planes next to the alpha cache, keyed by (image key, geo, ev, sigma). A Refine or sample edit then only reruns the per-pixel search.

## Nits
- Without a margin, a zoomed window differs from the export near its edges. The difference reaches 225 levels within 4 px of the edge and 188 at 8-12 px, and the two match beyond about 5 sigmas (probe: 3072 px, sigma 3.6, grainy). The app is not affected: ui-egui region::window_for adds a margin of at least 256 px, which is well past the planes' reach (about 6 sigmas, some 70 px at 60 MP). Other masks such as Sky already have reach without the pipeline growing the window, so this is not new in kind. The pipeline grows its work window for spots, lens blur and colour NR. It does not do so for Color Range reach, so a direct `window` render from the CLI or MCP shows the edge.
- The memo's Mutex is held while RangePlanes::new runs its rayon work. This is harmless today because masks are evaluated one at a time. Any future parallel use of one memo would serialize on it.

## Out of scope follow-ups
- (unchanged from the earlier review) Point Color, crates/pipeline/src/colorops.rs (Overlay::PointColorRange), and the Luminance Range arm in masks.rs use the same per-pixel comparison. They likely depend on size on grainy photos. Not measured.

## What else was checked (no finding)
- Earlier findings 1, 2 and 4, and both nits: settled. Finding 3 is settled except for the texture claim in finding 2 above.
- Processes before 36 are byte-identical on the CPU. A review-only test hashed renders on 47d9fef1b and on the branch: two Color Range components (Add and Subtract) with mask exposure and saturation, plus global exposure, under processes 1, 8, 16, 24, 28, 30, 31, 32 and 35, at full size, a 300 px fit and a window. All 27 hashes were equal. The GPU gets three extra parameters; with grain free off, it skips the new branch. raster::gaussian is unchanged in output (only refactored onto gaussian_owned).
- Caches: Frame gets color_range_grain_free, and geo hashes the frame's Debug output. Update to Current Process therefore invalidates the cached alphas. The memo is keyed by gain and sigma; the GPU keys by sigma, and ev is fixed within one masks call. Lens blur uses a fresh memo per pass.
- The early exit in RangePlanes::distance is exact. The grain-free point lies between the pixel and the window mean, and the distance is a weighted norm, so the triangle inequality holds. Leaving it out of the WGSL only costs time.
- Gradients (clean, 3072 px, sample on the ramp): linear ramp, identical in every column. Quadratic ramp: at most 1 level apart. Steep ramp (1/8 of the width): identical.
- Small selected areas: red dots of radius 1.5, 3 and 6 px on green, clean and grain 0.3. Dots selected 1.00 -> 1.00 (clean) and 0.82 -> 0.82 to 0.86 (grainy). A ring 1 to 12 px around each dot: 0.000 under both.
- Images smaller than the windows (1x1, 3x2, 40x30, 200x2, grainy): V36 equals V31, no panic.
- Water (blue with 1 % white sparkles): the sparkles go 0.00 -> 0.01. Dark leaf blobs over a sampled sky: 0.000 under both.
- Bands: masks are evaluated on the whole frame before any GPU band finish (prepare_for_finish), so bands cannot differ.
- Process number: no open PR claims 36; #6996 uses 37.

## Checks
Ran:
- cargo fmt --all --check, git diff --check and a CRLF scan of the diff: clean.
- cargo clippy -D warnings --all-targets on lightcraft-raster, -develop, -pipeline and -gpu: clean.
- Lib tests with RUST_TEST_THREADS=2: raster 67, develop 103, and pipeline 641 plus 7 review probes, 3 ignored. All passed.
- With keep forced to 0 (the first fix), the two new line and rim tests fail. With color_range_grain_free forced off, the grain test fails. Both as the PR states.
- gpu it tests matching color_range and mask: 6 passed on llvmpipe (LIGHTCRAFT_GPU_ALLOW_SOFTWARE=1).
- cargo check --target wasm32-unknown-unknown of pipeline and gpu: OK.
- Probes for findings 1 and 3, the byte-identity check and the extra scenarios: review-only test modules, not pushed.

Not run:
- cargo xtask ci, xtask parity, the full wasm build, and the engine, ui-egui and mcp suites.
- The full gpu suite, a hardware GPU, and GPU byte-identity for processes before 36 (only the CPU was hashed).
- Release-build timings.
- The app and screenshots, Windows and macOS.
- Real photos: every scene was synthetic.
- The suggested fix for finding 1.
