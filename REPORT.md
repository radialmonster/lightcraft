# 7025-d2 report

Branch claude/7025-d2, head 901bb5e9a. Base: PR head 204d2c3a0 (claude/7025-d1). Commits:
- 2ca2d34ea merge of upstream/main 03aa29a7b (own commit)
- 3d6eae429 detector and correction share one noise rule
- 901bb5e9a the detector's rule follows the source (also without colour NR)
(The second fix commit came after the first push, and force-pushing is not allowed, so there are two fix commits rather than one.)

## Merge
Conflicts in three files:
- crates/engine/src/media/source.rs: main took render cache 106 (RX1RM3). Kept main's 106 line and gave this change 107, so RENDER_CACHE_VERSION = 107.
- crates/pipeline/src/lib.rs (lin_cpu_with_alpha): main added the measured-look path (defringe_for_source, and black = Some(0.0) for a measured look without signed NR). Kept main's code and this PR's comment. redeye::apply gets floor 0 there (Some(0.0) → floor 0), so a measured look's red eye is unchanged.
- docs/whats-new.md: kept both sides' entries, this PR's entry first.

## Root cause (thread PRRT_kwDOU1ac_M7JQZKF, brief's second note)
Symptom: dark signed raw noise inside the eye's outline is scored as red by the pupil detector, which pulls the pupil it finds towards the noise or widens it, or "finds" a pupil in noise alone.
- Why is noise scored red? The detector's score is (R − max(G,B)) / (R+G+B+1e-6) (redeye.rs detect_in). On a sample at the noise level, the channel sum is about 0, so the score explodes: [0.0012, −0.0005, −0.0004] scores about 5.7, and smooth(0.22, 0.42, s) gives it full weight.
- Why does such a sample reach the detector? The detector reads the decoded source itself (redeye::resolve, called from plan with `src`). Raw decoding keeps negative channels (render cache 85, #2278), whatever the process and whether or not colour NR runs.
- Why is it not filtered out? The detector's only brightness test is a fixed `c[0] > 1e-3`, which has nothing to do with the photo's noise or exposure. This PR's earlier commit dfd0b48 added a noise-level rule (above_noise) only to the correction (eye_pixel / redeye_k), which runs after the pupil has been placed. So two places each decided separately whether a red can be judged, and only one of them knew about the noise. That split is the cause.
Evidence: a probe on synthetic linear 256 px patches (noise σ 0.004, a 6 px pupil, an ellipse of radius 28 px), measuring detect_in with the floor at k times the source's noise at black:
- A pupil [0.06, 0.006, 0.006] with near-black noise elsewhere in the ellipse: the centre lands 12.3 px off the pupil with no floor, still 12.0 px off with k=1 (the correction's thresholds), and 0.6 px off with k=6.
- Noise alone: with no floor a pupil is found (r 9.8 px); with k=6 nothing is found.
Other symptoms of the same cause, now covered by the test:
- a pupil "found" in noise alone;
- a very dark real pupil pulled by the shadow beside it (5σ pupil: 12.6 px off, now 1.0 px);
- detection depending on exposure, because of the fixed 1e-3 gate (×0.25 and ×4 now give the same pupil within 0.5 px);
- V19 with colour NR off: the source is still signed, so the first fix commit (gated on signed_nr) still had the fault there. The second commit fixes it, and its test fails without it.
Earlier rounds: dfd0b48 added the floor to the correction only, and d1 re-keyed black_key and moved the GPU test pixel. What they have in common is that the noise judgement had one consumer. Now one function, `above_noise`, is the rule for both. Each caller passes the noise of the samples it judges, measured by one function, `noise_at_black`, which is extracted from black_noise unchanged.

## What changed
- crates/pipeline/src/lib.rs: `noise_at_black(tiles)` is the fit plus fixed point, moved out of black_noise (same result). `signed_source` = raw && process ≥ V19, computed once; `signed_nr` is built from it, and the detector gets it.
- crates/pipeline/src/redeye.rs:
  - detect_in weights a red sample by `above_noise(c[0], floor)`, with floor = DETECT_NOISE (6) × `source_floor`, which is the noise at black of the source as the detector reads it (the source's fixed tiles, a negative converted).
  - The floor is cached per source fingerprint and negative settings (8 entries), as local::frame_range caches its range.
  - Without a signed source, the floor is 0 and detection is exactly as on main.
  - The correction is unchanged.
- Why six times: the detector pools about 1,250 samples over an ellipse mostly larger than the pupil, so its rate of noise judged red has to be far lower than the correction's, which judges one pixel at a time inside the disc already placed. With k=1 the pull stays (12 px). k=5 leaves 1.9 px, k=6 leaves 0.6 px, k=8 shrinks a 3σ pupil to 3.8 px.
- Docs: process-versions V19 row (detector sentence), What's New line, module doc.
- Simpler designs considered:
  - Pass the render's black_noise to the detector. It is measured at output size (area-downscaled, so lower noise in a preview), while the detector reads source pixels, so detection would depend on the render size. The test asserts the same pupil at N and N/4.
  - A fixed absolute gate fails the scaled-exposure check (tried, see below).

## Does the detector's result change for eyes main finds correctly
Yes, slightly, only for very dark pupils on V19+ raws. Synthetic, two seeds each, centre offset from the true pupil and radius (true 6 px):
- bright pupil [0.3, 0.03, 0.03] in an iris: (0.7,−0.7) r 6.7 → (0.6,−0.7) r 6.7, and seed 2 is unchanged (0.5,−0.9) r 6.6.
- 3σ pupil [0.012, 0.0012, 0.0012] in an iris: (0.8,−1.0) r 5.9 → (1.5,−1.2) r 4.9, and seed 2 goes from (0.9,−1.7) r 5.5 to (1.2,−2.3) r 4.5. The radius is about 17 % smaller. The correction's disc reaches 1.35 r, so about 6.6 px, still covering the 6 px pupil at the default Pupil Size.
- 5σ pupil in an iris: r 6.4 → 6.3. 10σ pupil: r 6.7 → 6.6.
- Processes before V19 and non-raws: identical (floor 0).

## Neighbour list
- redeye::resolve: the only caller is plan(), and every renderer uses plan.eyes: CPU lin_cpu, GPU redeye_k params (render.rs:1650), the GPU's CPU-stage branch, Color Range pick / colour probe (engine cmd/color.rs:47 via plan), MCP/CLI/control (through render). Covered: one change.
- redeye::detect (pub, tests only): keeps floor 0. Not affected.
- Pet eyes: no floor (brightness-based). Not affected.
- Negative conversion: the floor tiles are converted with the same Pixels. Covered (cache key holds s.negative).
- Measured looks (main's new path, black = Some(0.0)): the correction gets floor 0. The detector judges the source, unchanged by looks. Covered.
- Caches: pre_nr_key/lin_key hold format!("{eyes:?}"), so a moved pupil re-keys. black_key holds only "is it taken", unchanged. The GPU Entry uses the same keys. Thumbnails: render cache 107. The source_floor cache is keyed by source fingerprint and negative settings, and holds no settings beyond those. Covered.
- Web worker: plan runs in the shared pipeline, nothing extra on the wire. Not affected.
- Undo/redo, copy/paste, sync, presets: settings only, no new state. Not affected.
- Failure: an empty or non-finite source gives no measurement and floor 0 (noise_at_black filters non-finite), so detection is as on main. No panics added.
- Blemish detector: reads rendered Rgba8, which has no negatives. Not affected.
- Cost: the first plan for a source with a red eye on a V19+ raw measures the source once: 30–75 ms (optimized test build; 75 ms on a 6000×4000 synthetic, 8–28 ms on 512² to 1.5 MP). Later plans hit the cache. The colour-pick probe uses the Thumb source, which is small. Timing in the app was not measured.

## Tests
- New: tests_signed_retouch::the_pupil_is_found_above_the_noise. It checks:
  - a real pupil alone (bright, and 3σ) is found as without the rule: within 1 px and r > 0.75×;
  - noise alone finds nothing (equal to the fallback on plain grey), while V18 takes it for a pupil;
  - the pupil plus noise, and a very dark 5σ pupil plus noise: within 2 px, r 6 ± 1.5, while V18 is pulled more than 8 px;
  - the same pupil at a quarter render size and at exposure ×0.25 and ×4;
  - the same pupil without colour NR.
- Fails without the change:
  - floor 0: "noise alone is no pupil";
  - the correction's own thresholds (k=1): same failure;
  - a fixed absolute floor 0.033: fails at "×0.25";
  - the detector gated on signed_nr instead of the source: fails "without colour noise reduction".
- Changed: a_red_at_the_noise_floor_is_not_red. Its render now gets a fixed eye disc (r 16 at the pupil) for the correction. The detector now finds the 3σ pupil at its own size, so the found disc no longer reached the surrounding noise (0, then 3, witnesses). The test is about the correction, and the witness guard (> 3) and the equality over every low red are unchanged.

## Checks
- cargo test -p lightcraft-pipeline --lib (RUST_TEST_THREADS=2): 669 passed, 3 ignored.
- cargo test -p lightcraft-gpu --test it -- red_eye with LIGHTCRAFT_GPU_ALLOW_SOFTWARE=1 (llvmpipe): 2 passed.
- cargo test -p lightcraft-engine --lib -- red_eye: 2 passed.
- cargo fmt --check (pipeline, engine, gpu): clean.
- cargo clippy -p lightcraft-pipeline --lib --tests -D warnings: clean.
- cargo check -p lightcraft-pipeline --target wasm32-unknown-unknown: clean (the first try failed only because the target was not installed; installed it and reran).
- Not run: other GPU equivalence tests, engine tests other than red_eye, other crates, cargo xtask ci, a real GPU, app timing.

## Regression pass (inputs whose result differs from main)
- Detector: only V19+ raws with a red (not pet) eye. A sample whose red is below 3× the source's noise at black counts less, and none below 1.5×. Effects: pupils over noise move to the real pupil, noise alone finds nothing, very dark pupils are found somewhat smaller (numbers above).
- Correction (earlier commits): V19 raw with colour NR. A red below 0.5× the frame's noise counts partly, none below 0.25×.
- black_noise now also runs for a red eye without spots (earlier commit), keyed by black_key.
- Render cache 107.
- Everything else (V1–V18, non-raws, pet eyes, measured looks' correction) is identical to main.
- Outside reader's pass: no UI-thread folder work. The measurement runs inside plan() on the render threads, and once on the colour-pick probe's thumbnail source. No fixed waits in tests, and no shared ids. The static cache is keyed by content, so tests running in parallel can't read each other's entries wrongly.

## Thread replies
PRRT_kwDOU1ac_M7JQZKC: Kept main's 106 entry and gave this change render cache 107, with its history line. If another change takes 107 first, the later one takes the next number.
PRRT_kwDOU1ac_M7JQZKF: The detector now judges a red with the same rule as the correction (above_noise), against the noise at black of the source pixels it reads, measured as the frame's is and kept per source. Because it pools ~1,250 samples it judges at six times that noise. Your [0.0012, −0.0005, −0.0004] sample gets no weight. The new test puts a real pupil and a competing near-black noise patch in one ellipse: the centre found is 0.6 px from the pupil, where V18 lands 12 px off. Noise alone finds nothing, and exposure ×0.25/×4 and a quarter-size render find the same pupil.
REVIEW: Merged main as its own commit. Render cache 107. The pupil detector and the correction now share one "bright enough to judge its colour" rule, each against the noise of the samples it reads. That applies to V19+ raws with or without colour NR, because the decoded source keeps its negative channels either way. Bright pupils are found as before; a pupil only ~3 noise deviations above black is found about 1 px smaller.

## Follow-ups
- Processes V1–V18 still detect pupils on the signed raw source with the fixed 1e-3 gate, so near-black noise in the ellipse can still pull their pupil (the probe's "without" case: 12 px). Changing it would change saved older-process edits; it needs a decision on landing in place.
- Carried from d1: crates/pipeline/src/lib.rs noise_key holds the eyes and spots through pre_nr_key, so on windowed or multi-tile renders with joint colour NR each red-eye or spot drag re-fits the colour noise model.

## PR title
Red eye: leave a red at the noise level alone on signed raw shadows

## PR body
Fixes #5638

## What was wrong
Since process V19, a raw's deep shadows keep signed samples through colour noise reduction, and raw decoding keeps negative channels in the source. Red eye judged colour on samples at the noise level.
- The correction scored a near-black pixel such as `[0.001, -0.004, -0.003]` four times redder than a pure red, and turned it black.
- The pupil detector scored such noise, whose channels sum to about zero, as redder than a real pupil. A dark patch inside the eye's outline pulled the pupil it found towards the patch and made it larger, and noise alone could be taken for a pupil.

## What changed
- One rule decides whether a red is bright enough to judge (`redeye::above_noise`). A red counts only as far as it stands above the noise at black of the samples being judged: not at all at or below a quarter of that noise, fully from half of it.
- The correction judges against the frame's noise at black. This is the measurement the signed spot heal already uses (`black_noise`), now also taken when the photo has a red (not pet) eye. CPU (`eye_pixel`) and GPU (`redeye_k`) share the rule. It applies only when the render keeps signed samples (a V19 raw with colour noise reduction).
- The detector judges against the noise at black of the source pixels it reads. This is measured the same way (`noise_at_black`, on the source's fixed tiles, with a negative converted) and kept per source. The detector pools about 1,250 samples over an ellipse usually much larger than the pupil, so it judges at six times that noise: a red counts fully from three times the noise, and not at all below one and a half. The source keeps negative channels with or without colour noise reduction, so this applies to every raw on V19 or later.
- The noise-at-black cache key holds only what the measurement reads, plus whether it is taken, so dragging Darken, Pupil Size, the ellipse or a spot reuses it.
- Render cache version 107, so cached thumbnails and previews of affected edits are rendered again. If another change takes 107 first, the later one takes the next number.

## Effect
- On synthetic linear raw patches (noise σ 0.004, a 6 px pupil, an ellipse of radius 28 px), with near-black noise filling the rest of the ellipse:
  - the pupil found was 12 px off and is now under 1 px off;
  - a very dark pupil (5σ) was 12.6 px off and is now 1.0 px off;
  - noise alone is no longer taken for a pupil;
  - the same pupil is found at a quarter render size and at a quarter or four times the exposure.
- A bright pupil is found as before (within 0.1 px). A pupil only about three noise deviations above black is found in the same place, about 1 px smaller (4.9 against 5.9 px). The correction's disc still covers it at the default Pupil Size.
- In a dark pupil two to three noise deviations above black, the red left after correction grows by about 0.5 to 2 %.
- Processes before V19 and non-raws render as before. With colour noise reduction off, the correction is unchanged; only the detector's rule applies.
- The first render of a raw with a red eye measures the source's noise once: 30 to 75 ms on large sources in an optimized test build. Later renders reuse it.

## Not covered
- The blemish finder reads rendered 8-bit pixels, which cannot carry negative channels, so it needs no change.
- Processes V1 to V18 keep their pupil detection, so saved edits on them don't change.

## Tests
- `the_pupil_is_found_above_the_noise`: a real pupil alone, noise alone, both, a very dark pupil, a quarter-size render, scaled exposure, and no colour noise reduction, each compared with V18's detection. It fails:
  - without the rule;
  - with the correction's thresholds;
  - with a fixed floor;
  - with the rule tied to colour noise reduction.
- `a_red_at_the_noise_floor_is_not_red` and `a_dark_red_eye_in_signed_noise_is_still_corrected` cover the correction. `luminance_nr_alone_keeps_the_noise_at_black` covers the cache key. The GPU test `red_eye_leaves_a_red_at_the_noise_floor` checks a pixel inside the eye: with the floor it renders [13,0,0] on CPU and GPU, without it [0,0,0].

## Checks
- `cargo test -p lightcraft-pipeline --lib`: 669 passed.
- `cargo test -p lightcraft-gpu --test it -- red_eye` on a software adapter: 2 passed.
- `cargo test -p lightcraft-engine --lib -- red_eye`: 2 passed.
- fmt and `clippy -D warnings` on the pipeline: clean.
- `cargo check -p lightcraft-pipeline --target wasm32-unknown-unknown`: clean.
- Not run: the rest of the GPU and engine suites, other crates, a hardware GPU.

