Reviewed: 26991c75582b2b72bc46b9fcb69f2a1aead925ca
Verdict: CLEAN

Pull request #7025 (red eye leaves a red at the noise level alone on signed raw shadows), whole diff against merge base 03aa29a7b, newest commit 26991c755 read closely.

Neighbour list (made before reading the author's)
- redeye::apply / eye_pixel: CPU lin_cpu_with_alpha (lib.rs:980), the GPU's CPU branch (render.rs linear, lin_needs_cpu_stage), Color Range pick (with_select_image, lib.rs:1340), GPU kernel redeye_k (map.wgsl, parameter layout moved by one word).
- Measured-look sources (looks::keeps_negatives): CPU passes Some(0.0), so floor 0; the GPU is not used for them (looks::needs_cpu).
- black_noise gate and black_key: CPU CacheEntry and GPU Entry (both filter by black_key), windowed renders (key now on the full frame, which is what black_noise samples), spot drags, eye drags, adding the first red eye, a pet eye only, spots section on/off.
- redeye::resolve: unchanged; it never drops an eye for a window, so the "taken" flag in black_key and the gate in black_noise read the same eyes.
- Source levels (Thumb, Preview, Full): src_long and detail_scale stay in black_key.
- Process gating: before V19, non-raws, V19 without colour NR (signed_nr false): floor 0, as main.
- Thumbnails: RENDER_CACHE_VERSION 107, main's 106 entry kept.
- Docs: process-versions V19 row, What's New, module docs.
The author's list covers the same paths.

Regression pass (inputs whose result differs from main, whole diff)
- eye_pixel: signed_nr with a measurement: a red at or under 0.25 of the noise at black is untouched, full weight from 0.5. Intended. Floor 0 (every other render): identical arithmetic to main (the multiplier is 1.0; WGSL select gives 1.0).
- black_noise gate: V19 raw, joint colour NR, a red (not pet) eye and no spots: measured, main None. Intended. Pet eyes only, no spots: None as main.
- black_key: window pans, Optics, lens blur, heal method, spot and eye parameters no longer change it; black_noise reads none of them (it samples the full frame, then Convert Negative, local tone, white balance). Intended. The "taken" flag equals black_noise's own gate exactly.
- Pupil detection: lines 1-167 of redeye.rs are identical to upstream/main (git diff against current upstream/main has no hunk before line 165); the resolve call in plan_with is not in the diff. No input differs.
- The tree at 26991c755 equals the merge commit 2ca2d34ea apart from one sentence of docs/process-versions.md (git diff --stat).
- Render cache 107. Intended.

Findings
None.

Root cause
- Correction: the cause is that redness is judged by a ratio, (R - max(G,B)) / R, which says nothing about a red at noise level: on signed samples a near-black R with negative G and B scores far above 1 and the pixel is replaced by its negative grey, which colour NR then spreads as black. The fix removes that at the pixel: a red counts only as far as it stands above the frame's measured noise at black, same rule on CPU (above_noise) and GPU (redeye_k). It doesn't special-case negative G/B, so an out-of-gamut real red still counts (tested). I tried other paths to the same fault: the GPU kernel path, the GPU's CPU branch, a window render, the Color Range pick: all receive the same floor. A measured-look source without colour NR also carries signed samples into red eye with floor 0, but there nothing averages the replaced pixel afterwards, so the change stays within one noise-level pixel; main behaves the same (follow-up below, not caused by this change).
- black_key: settled at its cause (keyed by what the measurement reads plus whether it is taken).
- Detector: taken out again; the brief keeps it open in #5638 by decision. Everything left is needed: the floor (correction), the black_noise gate (provides the floor without spots), black_key (keeps eye drags from re-measuring, the bot's finding 1), cache 107 (renders changed).
- Not a symptom fix: no retry, no per-caller special case; the one gate (signed_nr) is where signed samples exist.

Tests (do they fail on a half-right fix?)
- Floor removed (above_noise = 1): a_red_at_the_noise_floor_is_not_red and a_dark_red_eye_in_signed_noise_is_still_corrected fail.
- Floor too slack (0.1/0.2 of the noise): a_red_at_the_noise_floor_is_not_red fails.
- Floor too high (1/2 of the noise): a_dark_red_eye_in_signed_noise_is_still_corrected fails.
- black_key without the "taken" flag: luminance_nr_alone_keeps_the_noise_at_black fails.
- GPU kernel without the floor (CPU kept): red_eye_leaves_a_red_at_the_noise_floor fails at the frame check; with that check removed, the direct ring assertion alone also fails ("ring kept: cpu [13,0,0], gpu [0,0,0], plain [14,0,1]"). So the P3 thread from round 1 (pixel outside the support) is settled: pixel (134,128) is inside the eye's reach and proves the GPU floor.
- Tests use a fixed-seed local RNG and no shared state; fine at RUST_TEST_THREADS=2.

Reply lines checked
- PRRT_kwDOU1ac_M7JQZKC (107, main's 106 kept): true.
- PRRT_kwDOU1ac_M7JQZKF (detection exactly main's): true, verified above.
- REVIEW line (detector floor removed completely, detection identical to main, tree equals the merge apart from the V19 sentence): true.

Nits
- Color Range pick (lib.rs:1340) now also runs black_noise uncached when the photo has a red eye and no spots. It already runs colour_noise uncached there, and a pick is one click, so the cost is small.

Out-of-scope follow-ups
- Red eye on measured-look sources without colour NR: crates/pipeline/src/lib.rs:978 passes Some(0.0), so near-black signed samples in the eye still score as red there; the effect is per pixel at noise level (no NR spreads it). Main does the same.
- noise_key holds eyes and spots through pre_nr_key (lib.rs:792): each red-eye drag refits the colour noise model on windowed or multi-tile renders. Main does the same.
- Pupil detector on signed samples: #5638.

Checks run (RUST_TEST_THREADS=2)
- cargo test -p lightcraft-pipeline --lib -- redeye red_eye noise_floor black tests_signed_retouch: 32 passed.
- LIGHTCRAFT_GPU_ALLOW_SOFTWARE=1 cargo test -p lightcraft-gpu --test it -- red_eye: 2 passed (software adapter).
- The revert and half-right probes above.
- cargo fmt --all --check: clean. cargo clippy -p lightcraft-pipeline -p lightcraft-gpu --lib --tests -- -D warnings: clean.
- Hygiene: no CRLF, no other vendors' names in added lines or commit messages, no scratch files.
Not run: wasm check (target not installed here), engine tests (only a constant changed there), full suites, cargo xtask ci, a real GPU, the app.
