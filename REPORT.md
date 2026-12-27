# 7025-d3 report

Branch claude/7025-d3, head 26991c75582b2b72bc46b9fcb69f2a1aead925ca = claude/7025-d2 (901bb5e9a) plus one commit. Base: 901bb5e9a; merge base with main 03aa29a7b (no new merge of main).

PRRT_kwDOU1ac_M7JQZKC: Unchanged from d2: main's 106 entry is kept and this change takes render cache 107, with its history line.
PRRT_kwDOU1ac_M7JQZKF: Left for #5638; this pull request now fixes the correction only and finding the pupil is exactly main's. The detector reads single point samples at the source's own pixel scale and pools them over the whole ellipse, so a near-black signed sample whose channels sum to about zero scores as fully red; and one weight stands for both how sure a sample is and how large the pupil is, so any noise rule placed in that weight either lets the noise pull the pupil or shrinks a real dim one.
REVIEW: Took the detector's noise floor out completely (DETECT_NOISE, source_floor and its cache, the resolve parameter, its test, noise_at_black, the docs sentences); detection is byte-identical to main. Kept the merge, render cache 107, the correction and black_key. The V19 note now gives the red left measured with main's detector on off-centre pupils.

## Root cause
- Symptom (review findings 1 to 3, thread ...KF): with the d2 floor, a dim pupil off centre was found smaller and further off (2 sigma: 27 % of the pupil inside the disc against main's 63 %), preview and export found different pupils, and the factor 6 only fitted the test's geometry.
- Why: the floor's weight multiplied into the same weight that measures the pupil's area (redeye.rs d2 :131, :143-145), and it was judged against the per-pixel noise of whichever source level the detector read (d2 :163-191). Why does that exist: the detector's design is point samples at the source's pixel scale pooled over the whole ellipse with one weight for confidence and area (main redeye.rs detect_in, lines 87-145). That design decision is the cause; no factor over it serves both dim pupils and noise beside small pupils (review finding 3 measured both directions).
- What d1, d2 had in common: each added a knob at the place the symptom showed (the correction's floor, then a tuned detector floor) instead of changing how a sample is read. The correction's own floor is settled at its cause (the review agrees: a red at noise level judged by a ratio that explodes near zero sum, now judged against the frame's measured noise at the pixel, same CPU and GPU). The detector's cause is a redesign with a decision on landed processes, so per the brief it goes to #5638 and this change removes code rather than adding another knob.
- Other symptoms of the detector cause, still on main and here: a dark noisy patch pulling or widening the pupil, a pupil found in noise alone, a dim off-centre pupil only partly covered (probe below), detection depending on the source level (Thumb, Preview, Full).
- Evidence detection equals main: lines 1-167 of crates/pipeline/src/redeye.rs (module doc, smooth, detect, detect_in, resolve) are byte-identical to upstream/main 9ec9a6037 (diff of the two up to the first changed doc line shows only that line); the call `redeye::resolve(src, s, &frame, w, h, px_per_long)` in plan_with is unchanged; noise_at_black is gone (black_noise is as before d2). The tree equals the d2 merge commit 2ca2d34ea apart from the V19 doc sentence.

## Neighbour list
- redeye::resolve / detect_in: only caller plan_with; every renderer reads plan.eyes (CPU lin_cpu, GPU redeye_k, the GPU's CPU branch, Color Range pick via plan, CLI/MCP/control through render). Changed: back to main.
- redeye::detect (pub, tests): main's signature again. Covered.
- Thumb / Preview / Full source levels: detection no longer depends on a per-source floor. Not affected beyond main's own behaviour.
- source_floor static cache: removed, so no shared state at RUST_TEST_THREADS=2 or on wasm. Changed.
- Correction (eye_pixel, apply, redeye_k), black_noise gate, black_key: kept from d1. Covered by their tests.
- Measured-look path (black Some(0.0)): correction floor 0, as main. Not affected.
- Render cache 107: still needed for the correction. Kept.
- Pet eyes, non-raws, processes before V19: as main. Not affected.
- Undo/redo, copy/paste, sync, presets: no new settings. Not affected.
- Docs: process-versions V19 row, What's New, module doc, black_noise doc. Changed (the d2 detector sentences gone; numbers re-measured).

## What changed (this commit)
- crates/pipeline/src/redeye.rs: removed DETECT_NOISE, FLOORS_KEPT, source_floor(_uncached), the floor argument of detect_in and the signed argument of resolve; MAX_RED_EYES truncation back to main's .take(); module doc and above_noise doc back to d1's.
- crates/pipeline/src/lib.rs: signed_source and noise_at_black removed; signed_nr and black_noise as in d1; resolve called as on main.
- crates/pipeline/src/tests_signed_retouch.rs: removed the_pupil_is_found_above_the_noise and its helpers; a_red_at_the_noise_floor_is_not_red back to its pre-d2 form (its change only compensated for the detector floor finding a smaller disc; with main's detector the found disc reaches the noise again and the test passes as written before).
- docs/whats-new.md: the detector line removed.
- docs/process-versions.md: detector sentence removed; the "0.5 to 2 %" claim replaced by numbers measured with main's detector, plus "Finding the pupil is as in V18."

## Probe (reviewer's off-centre geometry; not committed)
Noise sigma 0.004, 6 px pupil red k*sigma (G, B a tenth) in a dark iris, ellipse radius 28 px centred 4 px off the pupil, Darken 50, 4 seeds. Share of the pupil's red (R-G) left after correction and NR, mean of seeds; main = same render without the correction floor (main's detector either way):
- 2 sigma: main 25.1 %, here 25.6 %; per seed relative growth 0.5 to 3.8 %. Disc coverage (main's detector) 0.68.
- 3 sigma: main 12.4 %, here 12.6 %; per seed 0 to 7.4 %. Coverage 0.81.
- 4 sigma: 5.7 % both. Coverage 0.90.
- 6 sigma: 1.3 % both. Coverage 0.95.
Most of the red left on main comes from the detector's partial coverage, not from the floor.

## Tests
- No new test: this commit removes code. Tests guarding what stays: a_red_at_the_noise_floor_is_not_red and a_dark_red_eye_in_signed_noise_is_still_corrected (pipeline), red_eye_leaves_a_red_at_the_noise_floor (GPU), the black_key test.
- Reverted check: above_noise forced to 1.0 (no floor): both pipeline tests fail (tests_signed_retouch.rs:369 and :434). Restored, both pass.
- Half-right versions: CPU-only rule would fail the GPU equivalence test (d1 evidence, not rerun here); the removed detector floor at 0/3/4/10 was the review's half-right set, no longer relevant.

## Regression pass (inputs whose result differs from main)
- V19 raw with joint colour NR and a red (not pet) eye: a red at or under 0.25 of the frame's noise at black is untouched, full from 0.5. Intended.
- Same photos: black_noise is measured for a red eye without spots. Intended.
- black_key: eye and spot parameter drags reuse the measurement. Intended.
- Render cache 107. Intended.
- Pupil detection: no difference from main for any input (d2 differed for every V19+ raw with a red eye; that is gone).

## Checks
- cargo fmt --all --check: clean.
- cargo test -p lightcraft-pipeline --lib -- redeye red_eye pupil noise_floor black tests_signed_retouch (RUST_TEST_THREADS=2): 32 passed.
- cargo test -p lightcraft-engine --lib -- red_eye: 2 passed.
- LIGHTCRAFT_GPU_ALLOW_SOFTWARE=1 cargo test -p lightcraft-gpu --test it -- red_eye: 2 passed (red_eye_matches, red_eye_leaves_a_red_at_the_noise_floor).
- cargo clippy -p lightcraft-pipeline --lib --tests -- -D warnings: clean.
- cargo check -p lightcraft-pipeline --target wasm32-unknown-unknown: clean.
- Not run: cargo xtask ci (quick or full), full pipeline/engine/GPU suites, clippy on engine and gpu (not changed by this commit), a real GPU, the app.

## Follow-ups
- #5638 detector (comment draft below).
- Carried from d1: crates/pipeline/src/lib.rs noise_key holds eyes and spots through pre_nr_key, so on windowed or multi-tile renders with joint colour NR each red-eye or spot drag re-fits the colour noise model.

## Comment draft for issue #5638
The correction half of this issue is handled in #7025: on signed raw shadows (V19 with colour noise reduction) a red counts toward the correction only above a quarter of the frame's noise at black, fully from half of it, on CPU and GPU. Finding the pupil is unchanged, and that part stays open here.

Cause in the detector: `redeye::detect_in` reads single point samples on a fixed grid at the source's own pixel scale and pools all of them over the whole ellipse, with one weight standing for both how sure a sample is and how much area it adds. On signed raw samples a near-black sample's channels sum to about zero, so its redness score `(R - max(G,B)) / (R+G+B)` explodes (`[0.0012, -0.0005, -0.0004]` scores above 5) and it gets full weight.

Measured (synthetic linear patches, noise deviation 0.004):
- a 6 px pupil with near-black noise filling the rest of a 28 px ellipse: the centre found lands about 12 px off the pupil; noise alone is taken for a pupil (r about 10 px);
- a dim pupil 4 px off the ellipse's centre in a dark iris, 4 seeds: share of the pupil inside the disc found 0.68 at 2 noise deviations, 0.81 at 3, 0.90 at 4, 0.95 at 6; red left after correction 25 %, 12 %, 6 %, 1 %;
- the detector reads whatever source level the render uses (preview against full size), so on main already a 12 px pupil 3 deviations above black is 91 % covered in a 2x downscaled preview and 82 % at full size (export). A tried fix that judged samples against the per-pixel noise of that source made preview and export disagree: a 12 px pupil 3 deviations above black was 90 % covered in a 2x downscaled preview but 59 % at full size.
- A noise floor as a tuned multiple of the source noise was tried and dropped: no single factor kept both a dim pupil's size and a small pupil's centre in a large ellipse.

Proposed fix: read each grid sample as the mean of the source over a fixed share of the ellipse (the same on thumbnail, preview and full size), judge it against that mean's noise (source noise at black divided by the square root of the pixels averaged), and let significance decide whether a sample belongs to the pupil, not how much area it adds. Changing pupil detection moves pupils on landed edits, so it needs a decision on whether it lands in place or on a new process version. Not claimed; open for anyone.

## PR title
Red eye: leave a red at the noise level alone on signed raw shadows

## PR body
Part of #5638

## What was wrong
Since process V19, a raw's deep shadows keep signed samples through colour noise reduction. Red Eye Correction judged a pixel's colour by its red against green and blue, so a near-black pixel such as `[0.001, -0.004, -0.003]` scored four times redder than a pure red and was replaced by its own grey, which turned it black.

## What changed
- A red counts toward the correction only as far as it stands above the frame's noise at black (`redeye::above_noise`): not at all at or below a quarter of that noise, fully from half of it. Green and blue are not judged by their sign, since a negative channel can also be a real colour outside the working gamut.
- The noise at black is the measurement the signed spot heal already uses (`black_noise`), now also taken when the photo has a red (not pet) eye. CPU (`eye_pixel`) and GPU (`redeye_k`) share the rule. It applies only when the render keeps signed samples (a V19 raw with colour noise reduction); everything else renders as before.
- The noise-at-black cache key holds only what the measurement reads, plus whether it is taken, so dragging Darken, Pupil Size, the ellipse or a spot reuses it.
- Render cache version 107, so cached thumbnails and previews of affected edits render again. Main's 106 entry is kept.
- Process notes (V19 row) and What's New describe the change.

## Effect on a real dark pupil
A pupil's red mostly stands above the noise, so the correction is nearly unchanged. Synthetic linear patches, noise deviation 0.004, a 6 px pupil 4 px off the centre of a 28 px ellipse, four noise draws each, share of the pupil's red left after correction:
- red 2 noise deviations above black: 25.1 % before, 25.6 % now;
- 3 deviations: 12.4 %, 12.6 %;
- 4 and 6 deviations: unchanged (5.7 %, 1.3 %).

## What is left in #5638
Finding the pupil is unchanged and exactly as on main. On signed raw samples the detector can still take near-black noise inside the eye's outline for red: such a sample's channels sum to about zero, so its redness score explodes, and a dark noisy patch can pull the pupil found towards it, widen it, or be taken for a pupil. A dim pupil off centre is also only partly covered on main already (68 % of the pupil inside the disc found at 2 deviations, 81 % at 3), which is where the red left above comes from. An earlier round tried a noise floor in the detector, a tuned multiple of the source's noise; it shrank such pupils further and made the preview and the export find different pupils, so it is not part of this change. The detector's cause is written up on #5638.

## Tests
- `a_red_at_the_noise_floor_is_not_red`: a red at the noise level is left alone, a red above it (also one outside the gamut) is corrected as before, and through the render no pixel whose red is under a quarter of the measured noise is touched. Fails without the rule.
- `a_dark_red_eye_in_signed_noise_is_still_corrected`: a dark pupil keeps at most 5 % more of its red than without the rule. Fails without the rule.
- `red_eye_leaves_a_red_at_the_noise_floor` (GPU equivalence): the GPU kernel leaves the same pixels alone as the CPU.
- The noise-at-black key test: Darken, Pupil Size, the ellipse and a moved spot keep the measurement; the first red eye takes it; a pet eye does not.

## Checks
- `cargo test -p lightcraft-pipeline --lib` filtered to red eye, pupil, noise floor, black and the signed retouch tests: 32 passed.
- `cargo test -p lightcraft-engine --lib -- red_eye`: 2 passed.
- `cargo test -p lightcraft-gpu --test it -- red_eye` on a software adapter: 2 passed.
- `cargo fmt --all --check`, `cargo clippy -p lightcraft-pipeline --lib --tests -- -D warnings`, `cargo check -p lightcraft-pipeline --target wasm32-unknown-unknown`: clean.
- Not run: the full `cargo xtask ci`, the full engine and GPU suites, clippy on engine and gpu (unchanged in the last commit), a real GPU.
