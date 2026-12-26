# Review of claude/6693-r3 at 97ed7213e (#6693, process 36)

Verdict: NOT CLEAN

The r2 review's texture finding is fixed for whole-frame renders: the five clean textures select as under V31 (the new test fails with the bound removed: stripes 8 at 0.393 vs 0.000, rerun here). The plane cache, the docs wording and the CPU/GPU binning are sound. But the new grain level is measured on the rendered frame, not on the photo. So it changes with the crop and with a zoomed window, and the mask jumps. A grainy photo whose frame is about a quarter or more exact black loses the whole V36 fix.

## Findings (most severe first)

1. The grain level follows the crop and the zoomed window, so the mask jumps while zooming or cropping.
   crates/pipeline/src/masks.rs:1037-1046 (RangePlanes::level, grid over self.mean's w x h, the rendered frame or window) and mask.wgsl range_level (pu(0), pu(1) = the frame being rendered).
   Measured with review-only probes in the test profile, using the existing 1536 x 1024 grain-0.3 photo (green patch on grey). The sample is from the 192 px render, Refine 50. Share of the patch pixels selected (v 0.58-0.66):
   - The bottom 15 % of the photo is exact black. Full export 0.987. A window x 0.3-0.7, y 0.4-0.7 gives 0.987. A window y 0.5-1.0 (30 % black) gives 0.765. A window y 0.6-1.0 gives 0.765. So panning a 1:1 view down onto the patch drops it to the V31 speckle.
   - The bottom 20 % is black. Uncropped export 0.987. Crop top 0.3: 0.831. Crop top 0.45: 0.846. The same pixels lose selection when the user crops.
   - Clean photo, stripes-8 texture beside a wall of its mean (the PR's own test scene). The export selects 0.000 of the texture. A window over the texture only (x 0-0.4 of the photo, wider than the app's margin) selects 0.390. The docs name this for zoomed views of "a photo textured almost all over". Here the photo is only half textured, and a crop to the textured half does the same. The crop is not documented.
   Why: the level is a percentile of the windows in the frame being rendered. A zoomed view (ui-egui region::window_for, a 256 px margin), a crop or a direct `window` render measures a different population. The docs say the windows "follow the photo, not the output size or the crop". The level does not.
   Root-cause fix: measure the level on the whole uncropped photo at the render's scale. Use a fixed grid in photo coordinates. Compute each grid window's variance directly from the source at the output scale: 4096 windows of about (6 sigma)^2 pixels, a few million samples at any size. Then pass the level into the planes for any frame, window or band, on CPU and GPU alike. Then no window or crop can move it. Add a test: a zoomed window and a cropped render select the same patch pixels as the export, with a black or textured region in the window.

2. A grainy photo whose frame is about a quarter or more exact black (film rebate on a scan, a letterbox, empty fill after a transform, crushed blacks) loses V36 entirely.
   crates/pipeline/src/masks.rs:1037-1046 and 1123-1135 (color_range_level_of returns 0 when the 25 % share is reached in bin 0).
   Same probe photo, share of the patch selected at full size, V31 -> V36: no black 0.765 -> 0.987. Bottom 15 % black: 0.765 -> 0.987. Bottom 28 % black: 0.765 -> 0.765. Bottom 40 % black: 0.636 -> 0.636. Zero-variance windows hold no grain but count in the percentile, so the level is 0 and every pixel keeps its own speckled colour.
   By contrast, grainy dark shadows (linear 0.01 and 0.03, 35 % of the frame) and grainy highlights over 1.0 (35 %) did not hurt: 0.987 at full size. The 4x bound covers those.
   Fix: leave windows with no variance (or with variance below a float-noise floor) out of the histogram, so the level is taken over windows that hold any signal. This belongs with fix 1. Add the black-border case to the grain test. Otherwise the docs must name it. Today they only name "a clean photo textured almost all over" and stronger grain in the shadows.

3. (docs) The V36 row in docs/process-versions.md still says the windows follow "the photo, not the output size or the crop". It describes the level as taken from "the rendered frame" but does not say that crop and zoomed windows change it. The parity-checklist and whats-new rows say a clean photo with flat areas "selects what it did", which finding 1's crop and window case contradicts. Fix with 1, or reword.

## Nits
- docs/process-versions.md V36 row: "a photo whose grain is much stronger in its shadows than anywhere else ... keeps some of the per-pixel speckle there". The constant's comment (masks.rs COLOR_RANGE_GRAIN_BOUND) says the opposite: grain is weaker in the shadows. In OkLab, multiplicative grain is weaker in the dark. The limit as measured is "stronger in the mid-tones than in the flattest quarter". Reword.

## Out of scope follow-ups (unchanged)
- A direct `window` render from the CLI or MCP differs from the export within about 6 sigmas of the window edge. The pipeline does not grow the work window for Color Range reach (masks.rs evaluate_cached callers, local.rs:402).
- Point Color (crates/pipeline/src/colorops.rs, Overlay::PointColorRange) and Luminance Range in masks.rs still compare per pixel. They are likely size-dependent on grainy photos. Not measured.

## What else was checked (no finding)
- Processes before 36: this commit touches only grain-free paths. The CPU builds the level inside RangePlanes::new, used only when color_range_grain_free. The GPU dispatches range_level only in the grain-free branch, and the planes buffer grows by one float only there. AlphaCache::take_range/keep_range hold nothing when no Color Range used planes. Checked by reading. Renders were not hashed again; r2's 27-hash check covered the rest.
- CPU/GPU binning: both clamp variance at 0 before binning (masks.rs:1068, mask.wgsl:207). They use the same grid, bins and threshold (color_range_level_params). The pipeline and GPU it tests agree on llvmpipe.
- Cache: the planes are keyed by (geo, image) and inside by gain and sigma bits. A different image or frame builds new ones. The bytes are counted once by address in StageCache. The new evaluate_cached_keeps_the_colour_range_planes test passes.
- Bands: the masks are evaluated on the whole frame before the band finish, as in r2, so the level is shared across bands.
- Tiny frames: the grid indices stay in range (x < w for w >= 1), and at.min clamps.
- Hygiene: no CRLF, fmt clean, git diff --check clean, no scratch files, no other vendors' names in the new prose.

## Checks
Ran:
- cargo fmt --all --check and git diff --check: clean.
- cargo clippy -p lightcraft-pipeline -p lightcraft-gpu --all-targets -D warnings: clean.
- lightcraft-pipeline lib tests at RUST_TEST_THREADS=2: 643 passed, 3 ignored.
- gpu it tests matching color_range on llvmpipe (LIGHTCRAFT_GPU_ALLOW_SOFTWARE=1): 3 passed.
- cargo check --target wasm32-unknown-unknown of pipeline and gpu: OK.
- With the level forced to infinity, colour_range_keeps_clean_textures_out fails (0.393 vs 0.000).
- Probes for findings 1 and 2: review-only test functions, not pushed.

Not run:
- cargo xtask ci, xtask parity, and the full gpu, engine, ui-egui and mcp suites.
- A hardware GPU. The black-area and window probes on the GPU.
- Re-hashing processes before 36.
- Release timings, the app and screenshots, Windows and macOS, real photos.
- Reverting the cache test.
