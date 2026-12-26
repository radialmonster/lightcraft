# 7025-d1 report

Branch claude/7025-d1, head 204d2c3a0 (base: PR head dfd0b48bb plus one commit). Pushed.

## Per finding

1. Medium, black_key over-keyed (crates/pipeline/src/lib.rs, plan): black_key was hashed from pre_nr_key, which holds the eyes' and spots' own parameters, so every Darken, Pupil Size, ellipse or spot drag re-measured the whole frame on the CPU. It is now built from what black_noise reads: the whole frame (p.full: frame, width, height, not the window), the white balance inputs (temp, tint, as shot, checked and smooth WB), local tone mapping, Convert Negative, source size, signed_nr, detail_scale, plus one flag for whether it is taken (spots, or a red not-pet eye) so a cached None is not reused after the first red eye. lin_key and pre_nr_key unchanged. Doc of Plan::black_key updated. Test: luminance_nr_alone_keeps_the_noise_at_black now also checks a moved spot and a red eye's Darken, Pupil Size and ellipse keep black_key while lin_key changes, the first red eye changes black_key, and a pet eye alone keys like none. With the old key the test fails ("the moved spot keeps the noise at black").

2. Low, GPU ring pixel outside the eye (crates/gpu/tests/it/equivalence.rs, red_eye_leaves_a_red_at_the_noise_floor): moved to (134,128), 6.52 px from the eye centre, detected radius 6.17 px, so at about 0.92 of full weight (support ends at 8.33 px). The test asserts the pixel is within 1.1 r, and that redeye::eye_pixel on its colour with the plan's eyes changes it with floor 0 (red goes below 0) and keeps it with the measured floor. Measured with LIGHTCRAFT_GPU_ALLOW_SOFTWARE=1 (llvmpipe), floor 0.0479, by a temporary env switch forcing floor 0 in redeye::apply and the GPU redeye_k parameter (removed before commit):
   - (134,128): floor on cpu [13,0,0], gpu [13,0,0]; floor off cpu [0,0,0], gpu [0,0,0]; without red eye [14,0,1]. So the "ring kept" assertion (within 2 levels) passes with the floor and fails without it, on both renderers.
   - (133,130), the pixel one review proposed (6.04 px, inside r): floor on and off both [0,0,0] on CPU and GPU, without red eye [120,0,27], because colour NR spreads the uncorrected pupil's red into it in the plain render. Not a usable witness, so not used.
   - Every ring pixel between 6.5 and 8 px out showed the same pattern (floor on 13-14 within 1 of plain; floor off 0-10).

3. Low, the CPU guard counted the whole image (crates/pipeline/src/tests_signed_retouch.rs, a_red_at_the_noise_floor_is_not_red): counting low reds inside the eye's radius r found only 3 (of 1770 in the frame), too weak. It now counts witnesses: low reds that redeye::eye_pixel with the plan's eyes and floor 0 would change, which are necessarily in the eye's reach. 8 on this fixed seed; guard set to more than 3. The equality over all low pixels is kept. With the floor forced to 0 the test fails ("a red at the noise floor counted as red").

## Checks
- cargo test -p lightcraft-pipeline --lib (RUST_TEST_THREADS=2): 641 passed, 3 ignored.
- cargo test -p lightcraft-gpu --test it -- red_eye with LIGHTCRAFT_GPU_ALLOW_SOFTWARE=1 (llvmpipe): 2 passed.
- Reverted runs: old black_key fails the key test; floor forced to 0 fails the CPU test and gives the GPU numbers above.
- cargo fmt --check on both crates: clean.
- cargo clippy -p lightcraft-pipeline -p lightcraft-gpu --lib --tests -- -D warnings: clean.
- cargo check -p lightcraft-pipeline --target wasm32-unknown-unknown: clean.
- Not run: the rest of the lightcraft-gpu suite, other crates, cargo xtask ci, a real GPU (only llvmpipe), timing of red-eye drags before and after.

## Thread replies
PRRT_kwDOU1ac_M7JGN9K: Moved the check to (134,128), 6.5 px out at about 0.92 of full weight; (133,130) renders black with and without the floor because colour NR spreads the pupil's red into it in the plain render. Measured on llvmpipe: with the floor CPU and GPU give [13,0,0] against [14,0,1] without red eye, with the floor forced to 0 both give [0,0,0].
PRRT_kwDOU1ac_M7JHqqg: The ring pixel is now (134,128), 6.52 px from the centre with r 6.17, and the test first proves it a witness with redeye::eye_pixel (floor 0 replaces it, the measured floor keeps it); the rendered value drops from 13 to 0 with the floor off, on both renderers.
PRRT_kwDOU1ac_M7JHqqh: Inside r only 3 low reds remain, so the guard now counts low reds that red eye would change without the floor (8 here, asserted above 3), which are by construction inside the eye's reach; the equality still covers every low pixel.
REVIEW: black_key is now built only from what the measurement reads (whole frame, white balance, local tone, Convert Negative, source size, signed samples, detail scale) plus whether it is taken, so red-eye and spot drags reuse it; the key test covers Darken, Pupil Size, the ellipse and a moved spot, and the first red eye still re-keys it.

## Follow-ups
- crates/pipeline/src/lib.rs, noise_key (hash of pre_nr_key plus luminance NR): colour_noise also measures tiles with no eyes and no retouching, yet its key holds the eyes, spots, defringe and lens blur, so with joint colour NR on a windowed or multi-tile render each red-eye or spot drag re-fits the colour noise model. Same fix pattern, separate change.

## PR text
The title and body stay correct; no change needed. The render cache version is still 106: if another change takes 106 first, the later one takes the next number.
