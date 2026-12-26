# Report: issue #6262

Branch: claude/6262-fix (one commit)
Head: ea846b3d346223c22cd6d97097631a801a54059d
Base: 47d9fef1ba0863ad34ed246e7f08b36e9cc82767 (upstream/main)

## Recheck
Not fixed on main at the base: `smoothed_tone` (crates/engine/src/camera_preview/colour.rs:230) still calls
`limit_elasticity(knots, &[])`, and `extend_tone` (proxy.rs:730) did not look at smoothing. No open PR touching
`extend_tone` found in recent upstream commits of the area (last camera_preview change: 8b2e81581, #6584).

## Root cause
`extend_tone` joins a photo's curve to the profile's pooled curve with a fixed 1 EV smoothstep fade from the photo's
level (ratio = photo / pooled at the photo's last knot). The fade adds up to 1.5 log2(1 / ratio) to the log-log slope,
so a JPEG about 3x or more darker than the pooled curve where it ends makes a join steeper than
MAX_TONE_ELASTICITY (4). Every look then goes through `smoothed_tone` (starting_colour_at, colour.rs:203/217), which
has no pairs: the pinned window wins (tone.rs:216, 0.0 < 0.0 is false), widens on both sides of the steep join and
moves the photo's own knots, and spread_steep_segments / flatten_spikes can too. `extend_tone` only checked its own
thinning against THIN_TOLERANCE (one 8-bit code, proxy.rs:779), never what smoothing did after. Deeper cause: the
fade length was fixed regardless of how far the photo has to rise, so the join itself broke the render's bound.

## What changed
- proxy.rs `extend_tone`: builds the join for a given fade length, smooths it with `smoothed_tone` and compares the
  result, at every knot of the photo's curve, with the photo's curve smoothed alone (gamma 1/2.2 encoded, as
  thinning does). It takes the 1 EV fade when that stays within THIN_TOLERANCE (all photos that rendered fine before
  are unchanged), else the shortest longer fade (1.25x steps) that does, up to one adding at most 1 to the slope
  (EXTEND_FADE_ELASTICITY, below the bound and the spike rule), else returns the photo's curve as fitted (the existing
  fallback when thinning can't make room).
- colour.rs: `smoothed_tone` is pub(super) so `extend_tone` and the test can use it.
- LOOK_VERSION 41 -> 42 and RENDER_CACHE_VERSION 105 -> 106, with history lines (#6584 bumped both for a fit change,
  and the LOOK_VERSION doc says to bump for any change in the fit's result).
- docs/camera-preview-colour.md (pooled tone curve paragraph) and a What's New entry.

## How much a render changes
Measured on synthetic curves (64 cases: pooled curve smooth or with an elasticity-6 rise, photo/pooled ratio
1.2 to 0.1, photo ending at 0.01 to 0.1), old vs new smoothed curve, in 8-bit gamma codes:
- 54 of 64 unchanged (the 1 EV join was already safe).
- Within the photo's own range, the changed cases move back by 2.5 to 15.9 codes (the bug being undone).
- Past the photo's end, with a pooled curve within the fit's bound (`fit_profile_tone` runs limit_elasticity): at
  most about 13 codes (a slower rise onto the pooled curve).
- Worst: a pooled curve steeper than the bound (elasticity 6, which `fit_profile_tone` does not produce) with a photo
  brighter than it: no fade helps, the photo keeps its fitted curve and its shoulder, up to 64 codes darker past
  its end. Steep pooled curve with ratio 0.1-0.3 ending at 0.04: up to 42 codes darker past the end.
Cache: yes, both versions go up under AGENTS.md / the LOOK_VERSION doc ("bump whenever a change makes the fit give
a different result for the same file"); smart previews and cached renders are rebuilt. Saved edits are not affected
(no setting changes; only the starting look of affected dark photos with a pooled profile tone).

## Tests
- New: camera_preview::tests::smoothing_a_pooled_join_keeps_the_photos_own_curve (steep pooled ending at 0.04 with
  ratios 0.2/0.1, smooth pooled ending at 0.1 with ratios 0.3/0.1): smoothed join within THIN_TOLERANCE of the
  smoothed photo at every photo knot, and the curve still rises toward the pooled one at 0.6.
- Reverted proxy.rs: the test fails (0.2 at x=0.0347: 0.0125 vs 0.0078, 0.0267 encoded, about 7 codes).
- With only the guard and no longer fade: the test fails on the "still rises" assertion (photo curve returned).

## Checks run
- cargo fmt --check (engine): ok
- cargo clippy -p lightcraft-engine --all-targets -D warnings: ok
- RUST_TEST_THREADS=2 cargo test -p lightcraft-engine --lib: 4131 passed, 0 failed, 12 ignored
- cargo xtask wasm: ok (after installing the wasm32 target; warnings only in untouched files)
Not run: cargo xtask ci --quick / full ci, engine integration tests, other crates' tests (no other crate changed),
real-file measurements (no camera profile with a pooled tone and a matching dark raw available here).

## Follow-ups
- with_dro_off_tone (look_fit.rs:57, dro_off at look_fit.rs:240) runs after with_pooled_tone and before smoothing; it
  lowers knots to Sony's DRO-off curve, which could make a new steep segment that smoothing then spreads into the
  photo's knots. Scenario: a Sony ARW with DRO on and a pooled profile tone. Not checked here.
- limit_elasticity with empty pairs (tone.rs:216) always keeps the pinned window over the free one; other callers of
  smoothed_tone (DNG tone fit, colour.rs:136; black-and-white and dark fallbacks, colour.rs:217) have the same
  two-sided spread, though without a "keep these knots" promise.

## Draft PR
Title: Keep a dark photo's own tone curve where the camera's pooled curve takes over

Body:
A camera profile's pooled tone curve carries a dark photo's curve on past what its JPEG showed, fading from the
photo's level onto the pooled curve over 1 EV. When the JPEG was several times darker than the pooled curve where it
ended, that fade was steeper than the render allows a camera curve to be. The render smooths every look's curve with
no pixel pairs to weigh, and the window it smoothed over reached down into the knots the JPEG taught, moving them by
up to 18 8-bit codes, although the join promises to keep them within one.

`extend_tone` now smooths the join where it makes it. When smoothing would move the photo's own curve by more than one
code from where smoothing it alone puts it, the shortest longer fade that keeps it is taken, up to one that adds at
most 1 to the pooled curve's log-log slope; when none does, the photo keeps its curve as fitted.

Photos whose join was already safe render as before (54 of 64 synthetic cases). In the others the photo's own tones go
back to where its JPEG put them (2.5 to 16 codes), and past its end the curve rises onto the pooled one more slowly
(at most about 13 codes for a pooled curve within the fit's slope bound; up to 64 codes where a pooled curve steeper
than that bound leaves only the photo's own curve). LOOK_VERSION goes to 42 and RENDER_CACHE_VERSION to 106, so
smart previews and cached renders are rebuilt.

Tests: a new test joins dark photos to a smooth and to a steep pooled curve and checks the smoothed result keeps the
photo's knots within one code and still rises toward the pooled curve. It fails without the change (about 7 codes
off), and fails on the second check with only the fallback and no longer fade.

Checks run: fmt, clippy -D warnings --all-targets and lib tests for lightcraft-engine (4131 passed), the wasm check.
Not run: the full `cargo xtask ci`, engine integration tests, measurements on real files.

Fixes #6262

## Exact diff
```diff
diff --git a/crates/engine/src/camera_preview.rs b/crates/engine/src/camera_preview.rs
index bd961ac96..3e3db289d 100644
--- a/crates/engine/src/camera_preview.rs
+++ b/crates/engine/src/camera_preview.rs
@@ -116,7 +116,9 @@ use tone::{FitContext, ToneFit, fit_tone, fit_tone_conditional, highlights};
 /// 39: fitted Sony A7 IV, A7R V and A7C II M/S looks account for the baked-in white balance (#4078).
 /// 40: DNG previews that may show embedded develop edits are skipped for tone and chroma fitting (#4197).
 /// 41: a fit that needs the grey anchor is refused when channels cancel too strongly in it (#6584).
-pub const LOOK_VERSION: u32 = 41;
+/// 42: a photo's curve continued along a camera profile's pooled one keeps its own knots through the render's smoothing
+/// (`extend_tone`, #6262).
+pub const LOOK_VERSION: u32 = 42;
 
 #[derive(Clone, Debug)]
 pub(crate) struct CameraLook {
diff --git a/crates/engine/src/camera_preview/colour.rs b/crates/engine/src/camera_preview/colour.rs
index 7412ba64c..c10b7df42 100644
--- a/crates/engine/src/camera_preview/colour.rs
+++ b/crates/engine/src/camera_preview/colour.rs
@@ -227,7 +227,7 @@ pub(crate) fn correspondence_correction(raw: &RawImage, bytes: &[u8]) -> Option<
 /// elsewhere, a pooled curve, a synthetic one) passes unchanged. With no pairs to weigh a window that reaches either end against leaving that end free, the pinned
 /// window is kept; when that window cannot bring a segment under the bound, the segment is spread over a wider
 /// window between its unchanged ends ([`spread_steep_segments`]) instead of reaching the render as a step.
-fn smoothed_tone(tone: &CameraTone) -> CameraTone {
+pub(super) fn smoothed_tone(tone: &CameraTone) -> CameraTone {
     let smoothed = limit_elasticity(*tone.knots(), &[]).and_then(CameraTone::new).and_then(|t| t.with_chroma(*tone.chroma())).unwrap_or(*tone);
     let steep = smoothed.knots().windows(2).any(|w| {
         let du = f64::from(w[1][0]).ln() - f64::from(w[0][0]).ln();
diff --git a/crates/engine/src/camera_preview/proxy.rs b/crates/engine/src/camera_preview/proxy.rs
index ebb79ef36..ad8dc4ecf 100644
--- a/crates/engine/src/camera_preview/proxy.rs
+++ b/crates/engine/src/camera_preview/proxy.rs
@@ -727,9 +727,21 @@ pub(crate) fn fit_profile_tone(samples: &[([f64; 3], f64)], matrix: &Mat3) -> Op
 /// ([`CameraTone::apply`]) whose rate comes from the photo's last two knots. A dark photo's curve ends in the shadows,
 /// and that shoulder rendered it, pushed back up, 4-7 L* darker than a properly exposed photo of the same scene.
 /// `photo` unchanged when the pooled curve doesn't reach on past it.
+///
+/// The render smooths every look's curve with no pairs to weigh ([`smoothed_tone`](super::colour::smoothed_tone)), and a
+/// window around a steep segment past the photo's end can reach down into the knots its JPEG taught (issue #6262: a
+/// photo several times darker than the pooled curve at its end, faded up over 1 EV, had its last knots moved by up to
+/// 18 8-bit codes). Smoothed, the joined curve keeps the photo's own where smoothing the photo's curve alone puts it,
+/// within [`THIN_TOLERANCE`]: when the 1 EV fade does not, the shortest longer one that does, up to one that adds at
+/// most `EXTEND_FADE_ELASTICITY` to the pooled curve's log-log slope, is taken; when none does, `photo` is returned
+/// unchanged.
 pub(super) fn extend_tone(photo: &CameraTone, pooled: &CameraTone) -> CameraTone {
     /// EV over which the extension moves from the photo's level onto the pooled curve.
     const EXTEND_FADE_EV: f32 = 1.0;
+    /// Largest log-log slope the longer fade up from a photo darker than the pooled curve adds to the pooled curve's
+    /// own: under the render's bound on a camera curve (`tone::MAX_TONE_ELASTICITY`, 4) and not a narrow spike either
+    /// (`colour::MAX_SPIKE_ELASTICITY`, 1 above its neighbours).
+    const EXTEND_FADE_ELASTICITY: f32 = 1.0;
     /// Knots per EV of the extension.
     const EXTEND_KNOTS_PER_EV: f32 = 3.0;
     let (own, camera) = (photo.knots(), pooled.knots());
@@ -748,30 +760,50 @@ pub(super) fn extend_tone(photo: &CameraTone, pooled: &CameraTone) -> CameraTone
         }
         return *photo;
     };
-    if lightcraft_pipeline::profiling() {
-        eprintln!("[profile] camera look: pooled tone curve joined with {extra} knots past the photo's");
-    }
     let at_end = pooled.apply(end[0]);
     let ratio = if at_end > 0.0 && end[1] > 0.0 { end[1] / at_end } else { 1.0 };
-    let mut knots = [[0.0f32; 2]; 32];
-    let kept = 32 - extra;
-    for (knot, own) in knots.iter_mut().zip(&own) {
-        *knot = *own;
-    }
-    for k in 1..=extra {
-        let ev = span * k as f32 / extra as f32;
-        let x = end[0] * ev.exp2();
-        let t = (ev / EXTEND_FADE_EV).clamp(0.0, 1.0);
-        let w = t * t * (3.0 - 2.0 * t);
-        knots[kept + k - 1] = [x, pooled.apply(x) * ratio.powf(1.0 - w)];
-    }
-    // monotone and below white whatever the two curves do
-    let mut floor = 0.0f32;
-    for knot in &mut knots {
-        knot[1] = knot[1].max(floor).min(0.999);
-        floor = knot[1];
-    }
-    CameraTone::new(knots).and_then(|tone| tone.with_chroma(*photo.chroma())).unwrap_or(*photo)
+    let joined = |fade: f32| {
+        let mut knots = [[0.0f32; 2]; 32];
+        let kept = 32 - extra;
+        for (knot, own) in knots.iter_mut().zip(&own) {
+            *knot = *own;
+        }
+        for k in 1..=extra {
+            let ev = span * k as f32 / extra as f32;
+            let x = end[0] * ev.exp2();
+            let t = (ev / fade).clamp(0.0, 1.0);
+            let w = t * t * (3.0 - 2.0 * t);
+            knots[kept + k - 1] = [x, pooled.apply(x) * ratio.powf(1.0 - w)];
+        }
+        // monotone and below white whatever the two curves do
+        let mut floor = 0.0f32;
+        for knot in &mut knots {
+            knot[1] = knot[1].max(floor).min(0.999);
+            floor = knot[1];
+        }
+        CameraTone::new(knots).and_then(|tone| tone.with_chroma(*photo.chroma()))
+    };
+    let encoded = |v: f32| v.max(0.0).powf(1.0 / 2.2);
+    let alone = super::colour::smoothed_tone(photo);
+    let keeps_own = |tone: &CameraTone| {
+        let smoothed = super::colour::smoothed_tone(tone);
+        photo.knots().iter().all(|[x, _]| (encoded(smoothed.apply(*x)) - encoded(alone.apply(*x))).abs() <= THIN_TOLERANCE)
+    };
+    // the smoothstep's steepest rate is 1.5 times its mean: rising by 1 / `ratio` over `fade` EV adds at most
+    // 1.5 log2(1 / ratio) / fade to the log-log slope
+    let longest = if ratio < 1.0 { (1.5 * (1.0 / ratio).log2() / EXTEND_FADE_ELASTICITY).max(EXTEND_FADE_EV) } else { EXTEND_FADE_EV };
+    // the shortest that keeps the photo's curve, a quarter longer at a time
+    let mut fades = (0..16).map(|k| EXTEND_FADE_EV * 1.25f32.powi(k)).take_while(|fade| *fade < longest).chain([longest]);
+    let Some((fade, tone)) = fades.find_map(|fade| joined(fade).filter(|tone| keeps_own(tone)).map(|tone| (fade, tone))) else {
+        if lightcraft_pipeline::profiling() {
+            eprintln!("[profile] camera look: smoothing the pooled join would move the photo's curve, kept as fitted");
+        }
+        return *photo;
+    };
+    if lightcraft_pipeline::profiling() {
+        eprintln!("[profile] camera look: pooled tone curve joined with {extra} knots past the photo's, over {fade:.1} EV");
+    }
+    tone
 }
 
 /// Largest change, in gamma-encoded display values (1/2.2), that thinning a photo's curve for [`extend_tone`] may make
diff --git a/crates/engine/src/camera_preview/tests.rs b/crates/engine/src/camera_preview/tests.rs
index bec248066..236e3049f 100644
--- a/crates/engine/src/camera_preview/tests.rs
+++ b/crates/engine/src/camera_preview/tests.rs
@@ -5761,3 +5761,36 @@ fn unprofiled_partial_look_checks_the_subject_colour_after_fitting_chroma() {
         }
     }
 }
+
+#[test]
+fn smoothing_a_pooled_join_keeps_the_photos_own_curve() {
+    let encoded = |v: f32| v.max(0.0).powf(1.0 / 2.2);
+    // a pooled curve with a steep rise from 0.045 to 0.06 (issue #6262), and a smooth one
+    let steep = |x: f32| {
+        let (a, b, k) = (0.045f32, 0.06f32, 4.7f32);
+        camera_curve(x)
+            * if x <= a {
+                (a / b).powf(k)
+            } else if x < b {
+                (x / b).powf(k)
+            } else {
+                1.0
+            }
+    };
+    let cases = [(steep as fn(f32) -> f32, 0.04f32, [0.2f32, 0.1]), (camera_curve, 0.1, [0.3, 0.1])];
+    for (curve, end, ratios) in cases {
+        let pooled = sampled(curve, 0.0005, 0.9);
+        // a dark photo whose JPEG is several times darker than the camera's pooled curve where it ends
+        for ratio in ratios {
+            let photo = sampled(|x| ratio * curve(x), 0.0005, end);
+            let tone = extend_tone(&photo, &pooled);
+            let (smoothed, alone) = (colour::smoothed_tone(&tone), colour::smoothed_tone(&photo));
+            for [x, _] in photo.knots() {
+                let change = (encoded(smoothed.apply(*x)) - encoded(alone.apply(*x))).abs();
+                assert!(change <= THIN_TOLERANCE + 1e-5, "{ratio} {x}: {} vs {} ({change})", smoothed.apply(*x), alone.apply(*x));
+            }
+            // and still goes on up toward the pooled curve
+            assert!(smoothed.apply(0.6) > alone.apply(0.6) + 0.05, "{ratio}: {} vs {}", smoothed.apply(0.6), alone.apply(0.6));
+        }
+    }
+}
diff --git a/crates/engine/src/media/source.rs b/crates/engine/src/media/source.rs
index 79ae7cd15..2670c22f9 100644
--- a/crates/engine/src/media/source.rs
+++ b/crates/engine/src/media/source.rs
@@ -1,6 +1,7 @@
 use super::{Arc, DcpProfile, Deserialize, DevelopSettings, MediaKind, Photo, Rgb32f, Rgba8, Serialize, SourceInfo};
 
 /// Bump when the pipeline's output changes, to invalidate cached thumbnails.
+/// 106: a photo's curve continued along a camera profile's pooled one keeps its own knots through smoothing (#6262).
 /// 105: transparent files fitted at decode keep alpha-weighted colour, and transparent PSDs lose their white matte (#2976).
 /// 104: a camera look that needed its grey anchored is refused when channels cancel too strongly in it (#6584).
 /// 103: DNGs whose raw converter's preview may show embedded develop edits use the default tone in place of a preview fit (#4197).
@@ -24,7 +25,7 @@ use super::{Arc, DcpProfile, Deserialize, DevelopSettings, MediaKind, Photo, Rgb
 /// 86: pushed shadows keep the camera profile's colour and tone (#2092).
 /// 85: raw decoding keeps negative channels (#2278).
 /// 84: full-size raw demosaic runs on the white-balanced mosaic with a clip mask (#1328).
-pub const RENDER_CACHE_VERSION: u64 = 105;
+pub const RENDER_CACHE_VERSION: u64 = 106;
 
 /// Thumbnails render at one of these long edges (so window/cell size changes reuse the cache).
 pub const THUMB_SIZES: [usize; 4] = [128, 256, 384, 512];
diff --git a/docs/camera-preview-colour.md b/docs/camera-preview-colour.md
index 54baf58a7..2fff4a19a 100644
--- a/docs/camera-preview-colour.md
+++ b/docs/camera-preview-colour.md
@@ -329,7 +329,7 @@ When no look fits a photo of a profiled model (step 2 and 3 both fail: a black-a
 
 Before this, such a photo fell to 4 or 5 and the profile did nothing for it. Measured on two bracketed bursts of one NIKON D780 scene (a colourful woven runner in low sun, ISO 100, f/8, frames 1.1 to 3.7 EV under the burst's brightest, each rendered with Exposure raised by its measured offset and compared with the brightest frame, CIEDE2000 and chroma of the colourful areas), with a local profile pooled from 255 of the photographer's D780 photos: the five frames 2.8 EV or more under have no look (their camera JPEGs are nearly black) and rendered at 35-48% of the reference's chroma with hue off by up to 9° whether or not the profile existed; with the profile's colour kept they render at 88-99% of it, hue within 5°. Frames up to 2.3 EV under fit a look and are unchanged. The pushed frames remain 4-7 L\* darker than the reference: a dark photo's tone curve is fitted to its shadows only (or is the default curve), which the profile's colour doesn't change (the pooled tone curve, next, does).
 
-**A pooled tone curve.** A photo's tone curve only reaches as far as its JPEG's own pixels: a dark photo's ends in the shadows, and past its last knot `CameraTone::apply` goes on as a bounded shoulder whose rate comes from the last two knots. Push such a photo's exposure up and most of it lands on that shoulder. `lightcraft-cli calibrate` therefore also pools tone samples (white-balanced camera RGB → the camera JPEG's luminance, every proxy pixel whose sensor channels are above 0.0001 and whose JPEG luminance is in 0.0003-0.85; the floor applies before the profile's matrix, so channels the matrix sends negative stay in the luminance, as in the render, at most 4,000 per photo; a photo too dark or colourless for colour pairs still gives these, without counting toward the profile's photos, and a black-and-white camera JPEG gives none), and after fitting the matrix fits one curve through it by quantile matching (`fit_profile_tone`): every photo went through the same camera curve, so the pooled scene and JPEG distributions are still one monotone map apart, and dark photos supply the shadows while bright ones supply the highlights (picture styles and Active D-Lighting are averaged). The profile stores it as `tone` (absent in profiles fitted before; of the bundled ones the NIKON D780, D750 and D90 have one). A photo of the model whose look takes the profile's colour keeps its own curve up to its last knot and from there follows the pooled curve, faded from its own level over 1 EV (`extend_tone`; to make room in the curve's 32 knots it drops the photo's knots its curve needs least, by at most one 8-bit code where the JPEG taught it, using fewer extension knots or keeping the photo's curve as fitted otherwise: `thinned_knots`, `LOOK_VERSION` 17); a look fitted with the photo's own matrix (the profile's colour rejected) keeps its curve as fitted, since the pooled one maps luminance through the profile's matrix (`with_pooled_tone`, `LOOK_VERSION` 16); a photo no look fits continues its tone-only curve along the pooled one in the same way, or takes the pooled curve whole instead of the default one when no tone-only curve passes.
+**A pooled tone curve.** A photo's tone curve only reaches as far as its JPEG's own pixels: a dark photo's ends in the shadows, and past its last knot `CameraTone::apply` goes on as a bounded shoulder whose rate comes from the last two knots. Push such a photo's exposure up and most of it lands on that shoulder. `lightcraft-cli calibrate` therefore also pools tone samples (white-balanced camera RGB → the camera JPEG's luminance, every proxy pixel whose sensor channels are above 0.0001 and whose JPEG luminance is in 0.0003-0.85; the floor applies before the profile's matrix, so channels the matrix sends negative stay in the luminance, as in the render, at most 4,000 per photo; a photo too dark or colourless for colour pairs still gives these, without counting toward the profile's photos, and a black-and-white camera JPEG gives none), and after fitting the matrix fits one curve through it by quantile matching (`fit_profile_tone`): every photo went through the same camera curve, so the pooled scene and JPEG distributions are still one monotone map apart, and dark photos supply the shadows while bright ones supply the highlights (picture styles and Active D-Lighting are averaged). The profile stores it as `tone` (absent in profiles fitted before; of the bundled ones the NIKON D780, D750 and D90 have one). A photo of the model whose look takes the profile's colour keeps its own curve up to its last knot and from there follows the pooled curve, faded from its own level over 1 EV (`extend_tone`; to make room in the curve's 32 knots it drops the photo's knots its curve needs least, by at most one 8-bit code where the JPEG taught it, using fewer extension knots or keeping the photo's curve as fitted otherwise: `thinned_knots`, `LOOK_VERSION` 17). The render then smooths every look's curve with no pixel pairs to weigh (`smoothed_tone`), and a steep join could pull the photo's last knots with it: a photo whose JPEG is several times darker than the pooled curve where it ends, faded up over 1 EV, had its last knots moved by up to 18 8-bit codes (issue #6262). The joined curve is therefore smoothed in `extend_tone` too: when that moves the photo's own curve by more than one 8-bit code from where smoothing it alone puts it, the shortest longer fade that doesn't is taken, up to one that adds at most 1 to the pooled curve's log-log slope, and when none does the photo keeps its curve as fitted (`LOOK_VERSION` 42). Only such photos render differently: on synthetic curves at most about 13 codes past the photo's end for a pooled curve within the fit's bound (`fit_profile_tone` keeps it under a log-log slope of 4), and up to 64 codes where a pooled curve steeper than that drops the extension; a look fitted with the photo's own matrix (the profile's colour rejected) keeps its curve as fitted, since the pooled one maps luminance through the profile's matrix (`with_pooled_tone`, `LOOK_VERSION` 16); a photo no look fits continues its tone-only curve along the pooled one in the same way, or takes the pooled curve whole instead of the default one when no tone-only curve passes.
 
 On the same D780 brackets with the profile refitted with its tone curve (255 photos), the pushed frames match the reference's lightness: ΔL\* −0.2 to +0.5 for every frame (−1 to −7 before), median CIEDE2000 in the L\* 40-70 band 0.9-2.6 (2.0-13.5 before), hue within 5°. Colourfulness in the second burst comes out 16-28% above the reference in midtones. On 40 D780 photos the profile never saw, rendered unedited and compared with their camera JPEGs, the curve changes nothing that matters: mean ΔE 2.67 with the colour-only profile, 2.68 with the curve (2.77 without a profile), mean ΔL\* +0.71 → +0.73, one photo worse by more than 0.25 (0.38).
 
diff --git a/docs/whats-new.md b/docs/whats-new.md
index 0eeaafb93..ca00b5609 100644
--- a/docs/whats-new.md
+++ b/docs/whats-new.md
@@ -115,6 +115,12 @@
   Both now change nothing and say why, and a new album, folder or smart album from the filter asked for inside a folder
   closes with the library it was asked in.
 
+### Dark photos keep their own shadows where the camera's curve takes over
+- A camera profile with a pooled tone curve carries a dark photo's curve on past what the camera's JPEG showed. When
+  the JPEG was much darker than that curve where it ended, the join was so steep that evening it out lifted the brightest
+  tones the JPEG did show by up to 18 levels out of 255. Those tones now stay as the JPEG showed them, and the
+  curve rises onto the camera's more gently instead (issue #6262).
+
 ### No more pink skin and neon greens from a photo with few colours
 - LightCraft learns a raw's starting colour from the JPEG the camera stored in it. An indoor flash photo that is mostly
   skin could teach it a colour that fitted the skin but turned blown skin pink and leaves neon green. Such a colour is
```
