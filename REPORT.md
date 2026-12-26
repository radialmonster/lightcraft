6852-r3: fix for #6852, round 3 (process 38)

Branch claude/6852-r3, head fb5bac2af, one commit on upstream/main ed55d2f8d.
The commit is claude/6852-r2 (354adbd86) replayed on current main (it applied cleanly), with a new merge rule, tests and docs. Plan, preparation, GPU and banded paths are unchanged from r2. They all call the same lightcraft_pipeline::sdr_headroom::keep_headroom, so CPU, GPU and bands get the new rule alike.

Root cause of review findings 1 and 2
r2 combined two terms with separate knees: the look's render was eased below white by its own height, and the photo's render added its excess by the photo's own height. A darkening look reaches SDR white later than the photo, so the photo's term began while the look was still a stop below white (finding 1). A brightening look reaches white earlier, so its term saturated while the photo's had not yet started (finding 2, the shelf).

New rule (crates/pipeline/src/sdr_headroom.rs)
One reference, the whole-look render (a), drives the crossover. Let m be a's largest channel, m' that of the photo's render, A = ln m, B = ln m'.
- Photo share: w = 1 - exp(-r/p). r is A eased in over its first 0.25 (zero slope at SDR white, so no kink). p = max(0.5, 2*(A - B)): it slows only where the look brightens the photo.
- Result: level m^(1-w) * m'^w, along the colour ray (1-w)*a/m + w*b/m'.
- w = 0 wherever m <= 1. A pixel the look keeps at or below SDR white is therefore exactly the look's render, however bright the photo's own render is.
- Proof sketch in the doc comment: in log terms the merge is B + g*exp(-u), where g = A - B. Both partial derivatives are >= 0 and add up to >= 1 - 1/2. So the merge rises wherever both renders rise, at least half as fast in stops as the slower of them. This holds for darkening, brightening and changing gains.
- Above SDR white, a brightening look keeps part of its lift, fading with height. Exposure +1 ramp: where the photo is at 3.07, the result is 3.60 and the whole look 5.61. This is the best compromise found. A faster crossover breaks the slope bound for brightening looks, because the slope bound needs a pace of at least about twice the look's gain.

Measured on the test's tinted ramp (0.01 to 8x SDR white, HDR peak 3) with Exposure ±1 and +2, Whites ±60, Contrast ±60 and point curves up and down, each at 100 % and 50 %:
- Whole look exact wherever the look's render is <= 1.
- Every step is >= 0.70 of the smaller of the two renders' own steps (0.74 without the +2 look).
- No step exceeds 1.2x the two renders' steps together.
Reviewer scenario 1, Exposure -1: the look's 0.54, 0.68 and 0.94 stay exact while the photo's render is at 1.39, 2.07 and 2.73.
Reviewer scenario 2, Exposure +1: at x 58 to 82 the result goes 1.09, 1.35, 1.57, 1.79, 2.03, while the photo goes 0.48 to 1.08 and the look 1.10 to 2.97 (r2 rose about 0.09 there).
Contrast +60: 1.12, 1.41, 1.70, 2.00, 2.32 over the same stretch.

Tests
- tests_hdr::an_sdr_only_looks_tone_leaves_the_hdr_headroom_to_the_photo, tightened:
  - "below SDR white" is now judged by the look's render alone (m(a) <= 1), not both renders < 0.7.
  - The slope check is now dn >= 0.5*min(da, db), not dn > 0.
  - The step bound is now dn <= 2*(da+db), previously 1x. The darkening crossover must climb from the look's 1 to the photo's level faster than either render.
  - New counters assert that the Exposure -1 ramp has pixels the look keeps below white while the photo is above it, and that the Exposure +1 ramp has shelf-zone pixels.
- sdr_headroom::tests::the_merge_rises_with_both_renders_through_sdr_white (rewritten): seven gain shapes (x0.25 to x4, a contrast shape and a flattening one), with the log-step >= half of the slower render's.
- sdr_headroom::tests::the_look_up_to_sdr_white_the_photo_far_above (new): exact look at or below white, including (0.9, 3.0) and (1.0, 8.0); near the photo far above; hue between the renders; a black photo pixel is left alone.
Revert check: with r2's keep_headroom and these tests, all three fail. The integration test fails at its below-SDR-white assertion (finding 1), and both unit tests fail.

Checks run (RUST_TEST_THREADS=2)
- cargo fmt --all
- clippy -D warnings --all-targets on lightcraft-develop, lightcraft-pipeline and lightcraft-gpu: ok
- lib tests: develop 103 ok, pipeline 641 ok (3 ignored), gpu 75 ok (8 ignored)
- gpu integration hdr_float_render_matches and storage_bands_* with LIGHTCRAFT_GPU_ALLOW_SOFTWARE=1: 3 passed (software adapter only)
- cargo xtask wasm: ok (after installing the wasm32 target; its warnings are in lightcraft-ui-egui, which this change does not touch)
Not run: GPU on real hardware, the engine and ui-egui suites, full cargo xtask ci (layers, assets, parity, roots), Windows and macOS.

Follow-ups (unchanged from r2)
- Effects in Look::without_tone.
- Rendered::from_deep cost.
- with_look clones the profile map for each qualifying render.

Draft PR
Title: Keep the HDR headroom from an SDR-only profile's tone settings (process 38)
Body:
An imported profile marked as made for standard dynamic range only already kept its colour table and its vignette below SDR white in an HDR render. Its Light and Tone Curve settings, though, were added to the photo's own and acted on the whole HDR range: a look with Exposure -1 also took a stop off the highlights above SDR white.

From process 38, an HDR render of such a photo is planned twice: once with the profile's whole look and once with the look's tone left out. The photo is prepared once and finished twice, and the second finish is merged into the first in place.

The whole-look render alone drives the merge.
- Wherever it is at or below SDR white, the pixel is the whole look exactly, even where the photo's own render is already brighter.
- Above SDR white, the photo's share grows with the whole-look render's height in stops. It starts with a zero slope and grows more slowly where the look brightens the photo more.
- The merge rises wherever both renders rise, at least half as fast in stops as the slower of them. There is no shelf, step or kink at SDR white, whether the look darkens, brightens or adds contrast.
- Its colour stays between the two renders', and far above SDR white it tends to the photo's own render.

The CPU and GPU renderers, banded renders included, share the plan and the merge. HDR exports with and without a gain map, the HDR histogram and Visualize HDR therefore agree. SDR renders, profiles that support HDR, looks without tone and earlier processes are unchanged. Processes 32 to 37 are reserved by open pull requests and render as 31.

Tests: a ramp through SDR white under Exposure, Whites, Contrast and point-curve looks (darkening and brightening, 100 % and 50 %) checks four things: the exact look below SDR white, a minimum slope relative to both renders, colour between them, and the brightest pixels near the photo's own. Unit tests check the merge's slope bound for seven look shapes.

Fixes #6852
