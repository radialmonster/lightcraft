# 5638 round 2: red eye and signed near-black noise

Branch: claude/5638-r2
Head: 20a78890bfaeb5248634d7ead6e0f9113ab9e12d
Base: fd02a656a80fd7e03be8d2de6c4d7e5f21130bc6 (upstream/main)
One commit. It replaces claude/5638-fix (10d3ff96c) and settles the review on claude/report-5638-review.

## What the review asked, and how it is settled

1. Dark noisy pupils kept more red than on main. Settled: the magnitude rule is gone. The red gate is main's again (`(r - max(g, b)) / r`). The fix is the noise floor the reviewer suggested: a pixel's red counts toward red eye only above a quarter of the frame's noise at black and fully from half of it. The noise is `black_noise`, which the signed spot heal already uses. It is now also measured when the photo has a red (not pet) eye.
   Measured with the reviewer's scene (pupil [r, 0.1r, 0.1r] plus noise sigma, V19, colour NR 100, NR and clamp). The figure is the red left in the pupil (r - g inside 6 px, as a share of the uncorrected excess), main -> this change:
   - r 0.008, sigma 0.004: 15.83 % -> 16.18 % (x1.022)
   - r 0.010, sigma 0.006: 30.14 % -> 30.63 % (x1.016)
   - r 0.012, sigma 0.004: 9.36 % -> 9.40 % (x1.005)
   - r 0.015, sigma 0.006: 20.45 % -> 20.62 % (x1.008)
   - r 0.020, sigma 0.006: identical
   - r 0.030, sigma 0.010: 43.55 % -> 43.60 % (x1.001)
   - r 0.060, sigma 0.003: identical
   The old branch was x1.25 to x1.65 on the same rows.
   Trade-off, stated openly: this is not strictly as well as main. Inside a pupil only two or three noise deviations above black, some pixels' red is itself at the noise level. A pixel cannot tell those from the issue's noise pixel, and the brief says a red at the noise level must not count. So the red left grows by 0.1 to 2.2 % of itself (about 0.00001 to 0.00003 linear). I chose the quarter-to-half band to keep that cost small. With a band from half to the full noise, the measured cost was up to x1.15 at r = 2 sigma. A cheaper per-pixel rule without a measurement (red must exceed its own negative green or blue) was worse: x1.04 to x1.47 on the same scene. The test asserts at most x1.05 on all seven rows.
2. Cache version: RENDER_CACHE_VERSION 105 -> 106, with a doc line. The wrong precedent sentence is gone from the PR text.
3. Nit, colours outside the gamut: the gate no longer reads green and blue by magnitude, so [0.2, -0.12, 0.0] is corrected exactly as on main. The test checks this.
4. Nit, commit message: rewritten. The commute test's comment now says what remains.

## Root cause

Red eye's red gate `(r - max(g, b)) / max(r, 1e-6)` was written for nonnegative pixels. Since V19, with RAW joint colour NR, red eye runs on signed samples before the clamp (lin_cpu; GPU linear() -> redeye_k). A red that is only noise, with green and blue below zero, can then score anything: [0.001, -0.004, -0.003] scores 4. It was replaced by its negative grey and clamped to black. The deeper cause, as the review said, is that nothing tells a real red from one at the noise level. The noise at black was measured only for spots.

## What changed

- crates/pipeline/src/redeye.rs: `above_noise(r, floor)` = smoothstep(floor/4, floor/2, r), or 1 without a floor. `eye_pixel` and `apply` take the floor.
- crates/pipeline/src/lib.rs: `black_noise` is also measured for a red (not pet) eye on signed plans. `lin_cpu` passes it to red eye. It is already cached by `black_key`, which includes the eyes.
- crates/gpu/src/wgsl/map.wgsl and render.rs: redeye_k reads the floor from P[3], and the eyes move to P[4..].
- crates/engine/src/media/source.rs: RENDER_CACHE_VERSION 106.
- docs/process-versions.md (V19 row) and docs/whats-new.md (one entry): what red eye does now, and that very dark pupils may keep a trace more red.
- Without signed samples the floor is 0, so V1 to V18, non-raws and raws without colour NR render bit-identically to main.
- Cost: on a V19 raw with colour NR and a red eye but no spots, the first linear render now also measures the noise at black (the same tile pass spots already trigger). It is cached by black_key afterwards.

## Tests

- pipeline tests_signed_retouch::a_red_at_the_noise_floor_is_not_red. The issue's pixel is left alone with a floor and changed without one. Reds above the floor, including the out-of-gamut [0.2, -0.12, 0], are judged exactly as without a floor and corrected. Through lin_cpu on a dark pupil in near-black noise with no spots: the noise is measured, and no pixel whose red is under a quarter of it is touched. Fails with above_noise reverted to 1, and with black_noise's old spots-only gate.
- pipeline tests_signed_retouch::a_dark_red_eye_in_signed_noise_is_still_corrected. This is the reviewer's table as a test: on seven rows, the red left with the floor is at most 1.05 times the red left without it, and the floor changes at least one row. Fails with above_noise reverted (its non-vacuity check) and with the old gate (no measurement).
- gpu equivalence::red_eye_leaves_a_red_at_the_noise_floor. A red pupil ringed by [0.003, -0.012, -0.01] in noise. CPU and GPU match (0 LSB on llvmpipe), and the ring renders as without red eye on both. Fails with only the map.wgsl half reverted (max 14 LSB) and with only the CPU half reverted (14 LSB).
- The test helper `linear` now expects the noise measured for spots or a red eye. Three existing tests fail with the old gate through it.

## Checks (RUST_TEST_THREADS=2)

- Ran and passed: cargo fmt --all --check. cargo clippy -p lightcraft-pipeline -p lightcraft-gpu -p lightcraft-engine --all-targets -D warnings. cargo test -p lightcraft-pipeline --lib (639 passed). cargo test -p lightcraft-gpu, all targets, with LIGHTCRAFT_GPU_ALLOW_SOFTWARE=1 on llvmpipe (all passed). cargo test -p lightcraft-engine --lib thumbnail_hash (27). cargo check --target wasm32-unknown-unknown -p lightcraft-pipeline -p lightcraft-gpu.
- These ran on base 47d9fef1b. After the rebase onto fd02a656a, which touches none of these crates' red eye code, I reran the tests_signed_retouch and gpu red_eye tests and fmt.
- cargo test -p lightcraft-ui-egui --lib whats_new (9 passed; the What's New tests), on the rebased head.
- Not run: cargo xtask ci --quick and workspace-wide clippy, the full lightcraft-ui-egui suite (runs out of memory here), the full xtask wasm, xtask layers, assets, parity and roots (no new files or dependencies), a real GPU (only llvmpipe), and the Windows leg.

## Follow-ups (not in this change)

- crates/pipeline/src/redeye.rs:127 (detect_in): the pupil search still scores redness per source pixel without a noise floor. Red eye placed over a patch of near-black noise reports a pupil, and its share denominator r + g + b + 1e-6 can be near zero or negative on signed sources. The same measured floor could feed it, but detection runs at plan time, before the noise is measured, and it changes detection on every process. That is its own issue.
- crates/pipeline/src/redeye.rs:189 and map.wgsl pet branch: pet eye blends toward min(lum, 0.04), which is negative for a negative-luminance pixel. The later clamp makes it harmless today.

## Draft PR

Title: Red eye: leave a red at the noise level alone

Body:

Fixes #5638

Since process 19 keeps a raw's signed shadow samples through colour noise reduction, red eye runs on pixels whose green or blue can be below zero. Its red gate, `(r - max(g, b)) / r`, scored a near-black pixel such as `[0.001, -0.004, -0.003]` four times redder than a pure red. Inside the eye such pixels were replaced by their negative grey and clamped to black.

A red at the noise level is noise, whatever green and blue are. Now a pixel's red counts toward red eye only above a quarter of the frame's noise at black, and fully from half of it. The noise is the measurement the signed spot heal already uses (`black_noise`), now also taken when the photo has a red eye. The red gate itself is unchanged: a channel below zero can be a real colour outside the working gamut, so a saturated red such as `[0.2, -0.12, 0]` is still corrected fully. Without signed samples there is no floor, so processes 1 to 18, non-raws and raws without colour noise reduction render exactly as before. CPU (`redeye::eye_pixel`) and GPU (`redeye_k`) share the rule.

The trade-off: in a pupil only two or three noise deviations above black, a few pixels' red is itself at the noise level, and those are now left too. On synthetic dark pupils (red 0.008 to 0.06, noise 0.003 to 0.01, colour noise reduction 100), the red left after correction grows by 0 to 2.2 % of itself (at most about 0.00003 linear). Bright pupils are unchanged. What's New and the process 19 row say so.

Cached thumbnails and previews of affected photos would keep the old pixels, so the render cache version goes to 106.

Tests:
- `a_red_at_the_noise_floor_is_not_red` (pipeline): the issue's pixel is left alone with the measured floor. Reds above it, an out-of-gamut red included, are judged as before. Through the linear stage, no pixel whose red is under a quarter of the noise is touched. Fails without the change.
- `a_dark_red_eye_in_signed_noise_is_still_corrected` (pipeline): on seven dark, noisy pupils the red left with the floor stays within 5 % of the red left without it. Fails without the measurement.
- `red_eye_leaves_a_red_at_the_noise_floor` (gpu): CPU and GPU agree on a red pupil ringed by noise-level red, and both leave the ring alone. Fails with either the CPU or the GPU half reverted. Ran on a software adapter (`LIGHTCRAFT_GPU_ALLOW_SOFTWARE=1`); it skips without an adapter.

Checks: fmt; clippy -D warnings --all-targets on lightcraft-pipeline, lightcraft-gpu and lightcraft-engine; lightcraft-pipeline lib tests; lightcraft-gpu tests on a software adapter; lightcraft-engine thumbnail_hash tests; wasm32 check of pipeline and gpu. lightcraft-ui-egui What's New tests (filtered). Not run: cargo xtask ci (the full ui-egui suite runs out of memory here), a hardware GPU and the Windows leg.

Follow-up, not in this change: the pupil search (`redeye::detect`) still judges redness per pixel without a noise floor, so it can take a patch of near-black noise for a pupil.
