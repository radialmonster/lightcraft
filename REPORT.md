Report: claude/6262-r2, round 2 of the fix for #6262 (settles the review on claude/report-6262-review)

Branch claude/6262-r2, one commit.
Head: ed4cfa9d821a347e772af1117d3319bc33641ef6
Base: fd02a656a80fd7e03be8d2de6c4d7e5f21130bc6 (upstream/main)
Recheck: on this base main still joins with a fixed 1 EV fade and does not check what smoothing does to the join
(proxy.rs extend_tone, colour.rs smoothed_tone). Upstream has no commits to camera_preview since the first round's
base (47d9fef1b).

Root cause (unchanged from round 1)
extend_tone fades a dark photo's curve onto the pooled curve over 1 EV. When the JPEG is several times darker than the
pooled curve where it ends, that fade is steeper than MAX_TONE_ELASTICITY. The render smooths every look's curve with no
pairs (smoothed_tone -> limit_elasticity(knots, &[])), so the pinned window it centres on the steep fade widens on both
sides and moves the photo's own knots. The deeper cause, two-sided smoothing with no pairs (tone.rs limit_elasticity),
is still listed as a follow-up.

What changed (the reviewer's suggested way: no longer fade)
- extend_tone builds the 1 EV join as before. If the render's smoothing keeps the photo's knots within THIN_TOLERANCE
  of where smoothing the photo alone puts them, that join is returned as before, byte for byte.
- Otherwise held_join smooths the join itself. Its window starts at the photo's last knot, which stays fixed with every
  knot below it. The knots inside the window go onto the straight log-log line (with ELASTICITY_BLACK, as the render
  measures) from that knot to the first knot under HELD_JOIN_ELASTICITY (MAX_TONE_ELASTICITY - 0.01). The narrowest
  window whose smoothed result keeps the photo's knots is used. The fade length stays 1 EV.
- Finding 1, "the extension stops below the pooled curve": a slope-bounded line may meet the pooled curve only near or
  past the pooled curve's last knot. In that case the extension span grows to 1 EV past the meeting point (capped at
  8 EV), and the photo's knots are thinned again for the longer span. Past the pooled curve's last knot the extension
  follows the pooled curve's own shoulder (CameraTone::apply). Pushed tones reach the pooled curve, and the render's
  shoulder past the joined curve's end follows the pooled curve's shoulder instead of the window's slope.
- If no held window keeps the photo's knots, the photo keeps its curve as fitted (the existing fallback).
- colour.rs: smoothed_tone is now pub(super). LOOK_VERSION goes from 41 to 42 and RENDER_CACHE_VERSION from 105 to 106,
  for the same reasons as round 1. The docs paragraph and the What's New entry are rewritten with the measured
  numbers below.

Measured (scratch sweep, not committed, on old vs new extend_tone followed by the render's smoothed_tone, in 8-bit
gamma codes)
Inputs: 2,420 cases: pooled curves (the three bundled pooled curves, the tests' smooth camera_curve, and a stress curve
steeper than the fit's bound); 4 photo shapes; ends 0.002 to 0.4; photo/pooled ratios 0.03 to 3. Reach is measured
1/2/3 EV past the photo's end against pooled.apply, up to x = 0.98, and includes points past the pooled curve's last
knot.
- Unchanged: in all 1,809 cases where the old join already kept the photo's knots, the result is byte-identical.
- Changed: 611 cases. In each, the photo's knots stay within 0.24 codes of the photo smoothed alone. On main they moved
  by up to 34.4 codes on bounded pooled curves.
- Fallback: 31 cases keep the photo's curve as fitted. All are on the steep stress curve, with photos whose own curve
  contains that steep rise. None are on a bounded pooled curve.
- Reach on bounded pooled curves, compared with main: at +2 EV at most 0.6 codes further from the pooled curve, and
  at +3 EV at most 1.7 codes (in those cases the new curve is slightly above it). At +1 EV tones are darker than on
  main, which got there by lifting the photo's own tones. The worst case by photo/pooled ratio: 0.03: 109 codes,
  0.05: 54, 0.1: 49, 0.2: 18, 0.3: 9, 0.5: 2.3, 0.7 and up: 0. This is inherent: from a fixed last knot under the
  render's bound, no curve rises faster.
- The reviewer's scenario (bundled pooled curve ending at 0.325, photo at 0.1x ending at 0.2), codes below the pooled
  curve at +1/+2 EV: main 21.9/0.0, round 1 (per the review) 56/19, now 53.3/0.0. At ratio 0.05: main 34.0/4.9, now
  56.8/0.2.
- Cost: on average about 19 us per call against 7 us on main (dev test build), at most 93 us for a changed call. It
  runs once per look fit.
- Nit settled: the new test includes a pooled curve that ends within one fade of the photo's end (span 0.58 EV), the
  path of finding 1.
- Finding 2: the bound claims in the docs, the What's New entry and the PR body are replaced by the figures above, all
  measured. The "steep curve" photo that the review's nit called impossible for fit_profile_tone is kept as a stress
  case. It is now labelled steeper than the fit's bound.

Tests
- New: camera_preview::tests::smoothing_a_steep_pooled_join_keeps_the_photos_curve_and_still_reaches_the_pooled_one.
  It covers a smooth pooled curve ending at 0.1, a steep one ending at 0.04, and one whose pooled curve ends 0.58 EV
  past the photo, each at ratios 0.3/0.1/0.05. It asserts that the smoothed photo knots stay within THIN_TOLERANCE,
  and that 2 EV past the end the gap to the pooled curve is under a tenth of the gap at the end.
- With proxy.rs reverted to main, it fails on the first check: 0.1 end, ratio 0.3, x=0.1: 0.1338 vs 0.1125 (0.030
  encoded, about 8 codes).
- With round 1's proxy.rs (ea846b3d3), it fails on the reach check: steep curve, end 0.04, ratio 0.05, the gap goes
  from 0.189 at the end to 0.084 2 EV past, because the extension was dropped.

Checks run
- cargo fmt -p lightcraft-engine --check: ok.
- cargo clippy -p lightcraft-engine --all-targets -- -D warnings: ok.
- RUST_TEST_THREADS=2 cargo test -p lightcraft-engine --lib: 4163 passed, 0 failed, 12 ignored.
- cargo xtask wasm: ok (wasm32 target installed for it; its warnings are all in files this change does not touch).
Not run: cargo xtask ci or ci --quick, engine integration tests, other crates' tests (no other crate changed),
measurements on real raw files (none with a pooled profile and a matching dark JPEG here), and a check of the version
numbers against open upstream PRs.

Follow-ups (unchanged from round 1 and the review)
- limit_elasticity with no pairs always keeps the pinned two-sided window (camera_preview/tone.rs limit_elasticity,
  via colour.rs smoothed_tone). Scenario: any look curve with a steep segment near its end has knots far from the
  segment moved.
- with_dro_off_tone runs after with_pooled_tone (look_fit.rs, starting_colour path), so extend_tone's check does not see
  the curve the render smooths. Scenario: a DRO-on raw of a model with a pooled profile tone.
- A pooled curve steeper than the fit's bound can come only from a hand-edited or foreign profile JSON. A photo whose
  own curve includes such a rise then keeps its curve as fitted (31 of the sweep's cases). Consider checking the
  profile tone when it is loaded (camera_profiles.rs load).

Draft PR
Title: Keep a dark photo's own tone curve where the camera's pooled curve takes over

Body:
A camera profile's pooled tone curve carries a dark photo's curve on past what its JPEG showed, fading from the
photo's level onto the pooled curve over 1 EV. When the JPEG was several times darker than the pooled curve where it
ended, that fade was steeper than the render allows a camera curve to be. The render smooths every look's curve with
no pixel pairs to weigh. The window it centred on the fade reached down into the knots the JPEG taught and moved them
by up to 34 8-bit codes on synthetic photos of the bundled pooled curves, although the join promises to keep them
within one code.

`extend_tone` now smooths such a join itself. Its window starts at the photo's last knot and rises at just under the
render's bound, so the photo's knots stay and the fade keeps its length. When that line meets the pooled curve only
near or past the pooled curve's last knot, the extension goes on along the pooled curve's shoulder to 1 EV past the
meeting point, so pushed tones still reach it. A join the render already left alone is unchanged. When no such window
keeps the photo's knots, the photo keeps its curve as fitted.

Measured on 2,420 synthetic cases: the three bundled pooled curves, a smooth synthetic one, and one steeper than the
fit's bound, with four photo shapes, ends 0.002 to 0.4, and photo/pooled ratios 0.03 to 3.
- The 1,809 cases whose join was already safe are byte-identical.
- In the 611 that change, the photo's own tones stay within 0.24 codes of the photo smoothed alone, against up to 34
  before.
- On bounded pooled curves, pushed tones 2 EV past the photo's end are at most 0.6 codes further from the pooled curve
  than before, and 3 EV past at most 1.7.
- 1 EV past the end they are darker than before. Before, they got there by lifting the photo's own tones; from a fixed
  last knot under the render's bound, no curve rises faster. The worst case is 109 codes for a photo 33 times darker
  than the pooled curve: 54 at 20 times, 49 at 10, 18 at 5, 9 at about 3, and 2 at 2.
- 31 cases keep the photo's curve as fitted. All are photos whose own curve contains the rise of the curve steeper
  than the fit's bound.
LOOK_VERSION goes to 42 and RENDER_CACHE_VERSION to 106, so smart previews and cached renders are rebuilt.

Tests: a new test joins dark photos to a smooth pooled curve, to a steep one, and to one that ends within the fade.
It checks that the smoothed result keeps the photo's knots within one code, and that 2 EV past the end the gap to the
pooled curve has closed to under a tenth. Without the change it fails on the first check, by about 8 codes.

Checks run: fmt, clippy -D warnings --all-targets and lib tests for lightcraft-engine (4163 passed), and the wasm
check. Not run: the full `cargo xtask ci`, engine integration tests, and measurements on real files.

Fixes #6262
