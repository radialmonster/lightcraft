Reviewed: 901bb5e9a32cd380b5e035a48e5c5c6a47b60f13
Verdict: NOT CLEAN

Pull request #7025 (red eye and the noise at black on signed raw samples), whole diff against merge base 03aa29a7b, newest commits 3d6eae429 and 901bb5e9a read closely.

Neighbour list (made before reading the author's)
- redeye::resolve (detector): plan_with is the only caller; every renderer reads plan.eyes (CPU lin_cpu, GPU redeye_k, the GPU's CPU-stage branch), the Color Range pick (engine cmd/color.rs:47 via plan, Thumb source), CLI/MCP/control through render.
- The source the detector reads: Thumb (512), Preview (2560) and Full sources of one photo (engine media/source.rs:85-104), smart previews. Loupe and export read different levels.
- redeye::apply / eye_pixel / redeye_k: CPU stage, GPU kernel (parameter layout shift), GPU's CPU branch, measured-look path (black = Some(0.0)).
- black_noise and black_key: CPU CacheEntry, GPU Entry, Color Range pick, windowed renders, spot drags, eye drags.
- source_floor's static cache: keyed by optics::fingerprint (512 samples) + negative settings; RUST_TEST_THREADS=2; wasm.
- Process gating: <V19, non-raw, V19 with and without colour NR, negatives on raw, pet eyes, mixed eyes, more than MAX_RED_EYES.
- Thumbnails (RENDER_CACHE_VERSION), process-versions doc, What's New.
The author's list covers the same paths except the source level (Preview vs Full) of one photo, which is finding 2.

Regression pass (inputs whose result differs from main)
- black_noise gate: V19 raw, joint colour NR on, a red (not pet) eye, no spots: now measured, main None. Intended.
- black_key: window pan, Optics/defringe, lens blur, moving a spot, an eye's Darken/Pupil Size/ellipse: now reuse the measurement where main measured again. Intended (black_noise reads none of these; full frame, WB, local tone, negative, source size, signed_nr, detail scale and "taken at all" are still keyed).
- Correction: signed_nr with a measurement: a red at or under 0.25 of the floor is untouched, full from 0.5. Intended. Measured look without signed NR: floor 0, as main. <V19 and non-raws: as main. GPU parameter shift: same output at floor 0.
- Detector: every V19+ raw with a red eye (with or without colour NR) now weights each sample by above_noise(r, 6 x source floor). Intended for noise; NOT intended for a real dim pupil (finding 1) and makes the result depend on the source level (finding 2). Pet eyes, non-raws, <V19: as main.
- MAX_RED_EYES truncation moved before the floor: same eyes.
- RENDER_CACHE_VERSION 106 -> 107: needed, main's 106 kept.

Findings
1. (P2) The detector's floor shrinks and shifts a real dim pupil that main corrects, so part of the pupil stays red. crates/pipeline/src/redeye.rs:131 (weight x above_noise) with :143-145 (radius = sqrt(sum of weights / samples)), floor from :206 (DETECT_NOISE 6, :154).
   Scenario: V19 raw at high ISO, a dim red pupil 6 px in a dark iris (no near-black patch, the ordinary case main gets right), pupil red 2 to 4 noise deviations above black. Probe (synthetic, sigma 0.004, ellipse 28 px, pupil 4 px off centre, 4 seeds; share of the true pupil inside the found disc, i.e. fully corrected at default Pupil Size):
   - 2 sigma: main 0.63, PR 0.27 (r 4.8 -> 3.2)
   - 3 sigma: main 0.81, PR 0.52 (r 5.5 -> 4.3, centre 1.0 -> 1.4 px off)
   - 4 sigma: main 0.90, PR 0.81; 6 sigma: equal.
   The author's numbers (3 sigma r 5.9 -> 4.9, "still covered") use a centred pupil; off centre, half the 3 sigma pupil is left red. a_dark_red_eye_in_signed_noise_is_still_corrected cannot see this: it compares floor vs no floor in the correction with the same (new) detected disc, and still passes with DETECT_NOISE 10. The V19 row of docs/process-versions.md ("the red left after correction grows by about 0.5 to 2 %") and What's New ("may be found a little smaller") are therefore not true end to end.
   Cause: one weight does two jobs. The noise significance is multiplied into the weight that also measures the pupil's area, so lowering confidence in a real pupil's samples is read as a smaller pupil.
   Fix at that place: use the noise significance to decide which samples can be pupil (centroid, and whether anything is found) but measure the area from the redness of the samples near the centre found, judged at the correction's own level (above_noise with floor, not 6x), or count significant samples as members at full weight; add a test with an off-centre pupil at 2 to 4 sigma that asserts coverage against floor 0.

2. (P2) Preview and export find different pupils: the detector's floor is the per-pixel noise of whichever source level it reads. crates/pipeline/src/redeye.rs:163-191 (source_floor on src), :206.
   Scenario: the loupe renders from the Preview source (2560 px, downscaled, less noise per pixel), export from Full. A pupil 3 sigma above black at full resolution is about 6 sigma in a 2x area-averaged preview. Probe (512 px full vs 2x box average, 12 px pupil, 4 seeds, coverage): main export 0.82 / preview 0.91; PR export 0.59 / preview 0.90 (r 9.4 vs 11.4); at 2 sigma PR 0.34 vs 0.66. The person sees a corrected eye in Develop and exports a red crescent. The test's "same pupil at a quarter size" varies only the render size on one source, not the source level. CLAUDE.md requires previews and exports to match.
   Cause: detection is judged per point sample at the source's own pixel scale, so both the noise and the threshold follow the source level rather than the image.
   Fix at that place: read each grid sample as the mean of the source over the grid cell's footprint (a fixed fraction of the ellipse, whatever the source size) and judge it against the noise of that mean (source floor / sqrt(pixels in the cell)); then the same eye gives the same samples on Thumb, Preview and Full, and the pooled false rate follows from the cell count. Test: same scene at two source levels, same found disc.

3. (P2, the brief's question on the factor of six) DETECT_NOISE = 6 is tuned on the test's own geometry (6 px pupil, 28 px ellipse), not derived from the pool size or a false rate. redeye.rs:148-154.
   Probe, bright pupil (15 sigma) off centre, near-black noise on half or all of the rest of the ellipse, 3 seeds, sigma 0.002/0.004/0.01:
   - rp 6, ellipse 28: k6 centre 0.5-1.3 px off, coverage 0.95-1.0 (the tuned case).
   - rp 3, ellipse 28: k6 still 1.6-2.1 px off, coverage 0.61-0.70; k10 0.83.
   - rp 4 or 6, ellipse 48: k6 2.4-3.8 px off, coverage 0.58-0.87; k10 0.92-1.0.
   - sigma 0.01, half black, rp 6 ellipse 48: k6 r 11.4 for a 6 px pupil (widened).
   So the pull the PR removes for one size remains for a small pupil in a generous ellipse (the false weight scales with the noise area over the pupil area), while finding 1 shows a larger factor hurts dim pupils more. No single factor serves both: the factor is a symptom-level knob over the cause in findings 1 and 2 (point samples pooled across the whole ellipse with no footprint). The test pins it narrowly (3, 4 and 10 all fail it), which proves the tuning, not the rule.

Root cause
- Correction (dfd0b48): the cause, a red at noise level judged by a ratio that explodes when the channel sum is near zero, is removed at the pixel: above_noise against the frame's measured noise, same on CPU and GPU. Settled at its root for every renderer path I traced (CPU stage, GPU kernel, GPU CPU branch, colour pick).
- black_key (204d2c3): keyed by what the measurement reads plus "taken at all"; settled.
- Detector (3d6eae429, 901bb5e9a): the author names the split between the detector and the correction as the cause and shares above_noise. That removes the reported symptom for the tested geometry, but the detector's real fault is reading single point samples at the source's pixel scale and pooling them over the whole ellipse, with one weight standing for both confidence and area. The fix adds a tuned multiplier (DETECT_NOISE 6) and a per-source floor cache over that, so: the pull returns for other pupil/ellipse ratios (finding 3), a real dim pupil shrinks (finding 1), and preview and export disagree (finding 2). Symptom fix: NOT CLEAN. Fix: footprint-averaged grid samples judged against the footprint's noise, with significance deciding membership, not area.
- I reached the same fault by another path: a 3-4 px pupil in a 48 px ellipse with dark noise beside it (finding 3 numbers).
- Reply-line check: "k=6 leaves 0.6 px" is true for the tested geometry only; "pupil barely brighter than the noise may be found a little smaller" understates 2-3 sigma (half the disc).

Nits
- source_floor (redeye.rs:163-176) locks, misses, computes, locks again: two render threads can both measure and push the same key; harmless but duplicates entries in an 8-slot cache.
- The detector floor runs a full-source tile measurement (about 75 ms on 24 MP per the author) on the first plan of each source level; on the render thread, not measured in the app.

Out-of-scope follow-ups
- None beyond the above; the measured-look path and the blemish detector (8-bit input) are as on main.

Checks run
- cargo test -p lightcraft-pipeline --lib, filters redeye red_eye pupil noise_floor black tests_signed_retouch (RUST_TEST_THREADS=2): 33 passed.
- Revert/half-right: DETECT_NOISE 0, 3, 4, 10: the_pupil_is_found_above_the_noise fails each time; a_dark_red_eye_in_signed_noise_is_still_corrected passes at all of them. Detector gated on signed_nr instead of signed_source: fails "without colour noise reduction", as the author says.
- Local probe test (not pushed) for findings 1-3, numbers above.
- cargo fmt --all --check: clean. cargo clippy -p lightcraft-pipeline --lib --tests -D warnings: clean. No CRLF, no other vendors' names in added lines or commit messages.
Not run: GPU equivalence tests (red_eye_leaves_a_red_at_the_noise_floor), engine tests, wasm check, the black_key test reverted, timing in the app.
