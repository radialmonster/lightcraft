# 5638: red eye counts signed near-black noise as red

Branch: claude/5638-fix
Head: 10d3ff96cd5e552810b96877720e6fe06259acfa
Base: c652b3c1184ce43b6fe732079e085d4a545ceb46 (upstream/main)
One commit.

## Recheck
Not fixed on main: crates/pipeline/src/redeye.rs:181 and crates/gpu/src/wgsl/map.wgsl:249 still divide by max(r, 1e-6) on signed values. No open PR covers it: of the 17 open PRs matching "red eye", "redeye" or 5638, four touch redeye.rs or map.wgsl (#4498, #5100, #1390, #818) and none changes the red gate. The issue names blemish.rs:120; that test reads 8-bit RGBA (`[u8; 4]`), which cannot go below zero, so it is not affected.

## Root cause
Red eye's per-pixel red gate is `(r - max(g, b)) / max(r, 1e-6)`, written for nonnegative pixels. Since process V19 the scene-linear stage (white balance, defringe, spots, red eye) runs on signed samples when RAW joint colour noise reduction is on, and red eye runs before the clamp to black on both renderers (pipeline lib.rs lin_cpu, gpu render.rs ~1630). A pixel such as [0.001, -0.004, -0.003] scores (0.001 + 0.003) / 0.001 = 4, past full red, so inside the eye's disc it is replaced by its own grey 0.5 * (g + b) (negative) and then clamped to black. Every way a person reaches it goes through these two functions: app, CLI render/export, MCP and web all render through the pipeline or the GPU renderer.

Deeper look: the clamp-first order (V18 and earlier) has a related weakness, as the clamp turns the same pixel into [0.001, 0, 0], a pure red. The real cause is that the gate treats a negative green or blue as "less than nothing", when it is noise at least that large. So the fix measures green and blue by magnitude, not by clamping.

## What changed
- redeye.rs: `rival(c) = max(|g|, |b|)`; the gate is `(r - rival(c)) / max(r, 1e-6)`. On nonnegative pixels this is exactly the old gate, so no photo without negative samples changes.
- map.wgsl redeye_k: the same, `max(abs(c.y), abs(c.z))`.
- docs/process-versions.md: the V19 row says how red eye reads signed pixels.
- docs/whats-new.md: one line, as neighbouring user-visible fixes have.
- tests_signed_retouch.rs: the commute test's comment named this exception; it now says what remains (a negative channel is noise, which clamping turned into pure red).

## Tests
- pipeline tests_signed_retouch::signed_near_black_is_not_red: the issue's pixel is left alone, and a 20,000-sample sweep of noise at 0.002 +- 0.004 at the pupil's centre leaves every pixel whose green or blue magnitude reaches its red unchanged (over 1000 of them are ones only the sign kept from red). FAILS without the fix (redeye.rs reverted, tests kept): the issue's pixel is changed.
- pipeline tests_signed_retouch::a_dark_red_eye_in_signed_noise_is_still_corrected: a dark raw (skin 0.03, pupil [0.06, 0.004, 0.004], noise sd 0.003, green and blue below zero in places) is still found (centre within 1.5 px, radius within 2 px) and the pupil's red falls below a fifth and turns neutral. Passes before and after, by design (the "as before" guard).
- gpu equivalence::red_eye_on_signed_samples_matches: a red pupil ringed by [0.03, -0.04, -0.035] on a signed V19+ raw plan; CPU and GPU agree within the suite's bounds and the ring keeps its red on both (GPU via try_render, no fallback). FAILS with only map.wgsl reverted (max 58 LSB) and with only redeye.rs reverted (max 58 LSB). Ran on llvmpipe with LIGHTCRAFT_GPU_ALLOW_SOFTWARE=1; without it the GPU tests skip here (no adapter).

## Process or cache version
AGENTS.md has no rule on process or cache versions; the repo's rule is docs/process-versions.md. The look changes only for pixels with a channel below zero, which only reach red eye on V19 and later raws with colour noise reduction on (V1 to V18 clamp at white balance, and the gate is unchanged on nonnegative pixels). The previous fix of the same kind on V19's signed samples (667fd2b1a, luminance noise reduction's guide) landed in place, amending the V19 row, with no new process and no RENDER_CACHE_VERSION bump; this change does the same. A maintainer may still want RENDER_CACHE_VERSION (crates/engine/src/media/source.rs:27, now 105) raised so cached renders of affected photos redraw; I did not, because the difference is a few near-black pixels inside red-eye discs, and a bump redraws every thumbnail.

## Follow-ups (not in this change)
- redeye.rs:127 detect_in: the pupil search scores redness per source pixel on noisy data. A patch of pure noise (0.002 +- 0.004 per channel, no pupil, red eye placed over it) is reported as a found pupil of radius about 7 px in a 256 px frame, with or without negative samples (clamped noise has the same red-only pixels). Its share denominator `r + g + b + 1e-6` can also be near zero or negative on signed samples. A fix needs a noise-aware threshold (for example a minimum red above the frame's noise at black), which changes detection on every process.

## Checks
At RUST_TEST_THREADS=2.
- Ran and passed: cargo fmt --all --check; cargo test -p lightcraft-pipeline --lib (639 passed); cargo test -p lightcraft-gpu with LIGHTCRAFT_GPU_ALLOW_SOFTWARE=1 on llvmpipe (all passed, none skipped); cargo test -p lightcraft-ui-egui --lib whats_new (9) and source_strings_use_paintable_symbols (the What's New glyph check); cargo xtask layers, assets, parity, roots, wasm.
- cargo xtask ci --quick: fmt passed; clippy --workspace --all-targets -D warnings failed only on the 20 known drop_non_drop errors in lightcraft-ui-egui test files (not mine; no other warnings), so ci stopped before its own test step; the checks above were run by hand instead.
- Not run: the full lightcraft-ui-egui test suite (runs out of memory here), the Windows CI leg, a real GPU (only the software adapter).
- Revert runs: see Tests.

## Draft PR

Title: Red eye: don't count signed near-black noise as red

Body:

Fixes #5638

Since process 19 keeps a raw's signed shadow samples through colour noise reduction, red eye runs on pixels whose green or blue can be below zero. Its red gate, `(r - max(g, b)) / r`, scored a near-black pixel such as `[0.001, -0.004, -0.003]` as four times redder than a pure red: subtracting a negative green or blue adds to the red. Inside the eye such pixels were replaced by their negative grey and clamped to black.

Red now has to exceed green and blue in magnitude, `(r - max(|g|, |b|)) / r`, on the CPU (`redeye::eye_pixel`) and the GPU (`redeye_k`). A channel below zero is noise at least that large, not an absence of green or blue. On nonnegative pixels the gate is the same as before, so photos on processes 1 to 18, and pixels without negative samples on later processes, render exactly as they did.

No new process version and no render cache bump: the change only reaches pixels with a channel below zero inside a red-eye disc, and the earlier fix to process 19's signed samples (luminance noise reduction's guide) landed the same way. The process 19 row in docs/process-versions.md says how red eye reads signed pixels.

Tests:
- `signed_near_black_is_not_red` (pipeline): the issue's pixel and a sweep of near-black noise are left alone wherever green or blue is at least as large as red in magnitude. Fails without the change.
- `a_dark_red_eye_in_signed_noise_is_still_corrected` (pipeline): a red pupil in a dark, noisy raw whose green and blue dip below zero is still found and neutralized.
- `red_eye_on_signed_samples_matches` (gpu): CPU and GPU agree on a red pupil ringed by signed dark red, and both keep the ring. Fails with either the CPU or the GPU half reverted. Ran on a software adapter (`LIGHTCRAFT_GPU_ALLOW_SOFTWARE=1`); it skips without an adapter.

Checks: fmt (cargo fmt --all --check) passed; clippy --workspace --all-targets -D warnings shows only the known drop_non_drop errors in lightcraft-ui-egui test files, nothing in the changed crates; lightcraft-pipeline lib tests (639) passed; lightcraft-gpu tests passed on a software adapter; lightcraft-ui-egui What's New and glyph tests passed (filtered: the full suite runs out of memory here); xtask layers, assets, parity, roots and wasm passed. Not run: the full ui-egui suite and the Windows leg.

Follow-up, not in this change: the pupil search (`redeye::detect`) judges redness per pixel on noisy source data and can take a patch of near-black noise with no pupil for one, with or without negative samples.

## Exact diff

```diff
diff --git a/crates/gpu/src/wgsl/map.wgsl b/crates/gpu/src/wgsl/map.wgsl
index fb3e73044..5c6a55dde 100644
--- a/crates/gpu/src/wgsl/map.wgsl
+++ b/crates/gpu/src/wgsl/map.wgsl
@@ -246,7 +246,8 @@ fn redeye_k(@builtin(global_invocation_id) g: vec3<u32>, @builtin(num_workgroups
                 let k = min(lum2020(c), 0.04) * (1.0 - 0.85 * darken);
                 c = c + (vec3<f32>(k) - c) * m;
             } else {
-                let red = (c.x - max(c.y, c.z)) / max(c.x, 1e-6);
+                // (green and blue in magnitude: a signed near-black pixel is noise, not red)
+                let red = (c.x - max(abs(c.y), abs(c.z))) / max(c.x, 1e-6);
                 let a = m * sstep(0.25, 0.5, red);
                 let n = 0.5 * (c.y + c.z) * (1.0 - 0.9 * darken);
                 c = c + (vec3<f32>(n) - c) * a;
diff --git a/crates/gpu/tests/it/equivalence.rs b/crates/gpu/tests/it/equivalence.rs
index a5abae1fc..1d233473e 100644
--- a/crates/gpu/tests/it/equivalence.rs
+++ b/crates/gpu/tests/it/equivalence.rs
@@ -1820,6 +1820,41 @@ fn red_eye_matches() {
     check("red eye + spot", &src, &info, &s, &RenderRequest::fit(600, 600));
 }
 
+/// Red eye's red gate on a raw's signed samples (#5638): a pixel whose green and blue are below zero
+/// and larger than its red is noise, not red, on both renderers. Measured on the red alone it was
+/// replaced by its (negative) grey and clamped to black.
+#[test]
+fn red_eye_on_signed_samples_matches() {
+    if !gpu() {
+        return;
+    }
+    // a red pupil ringed by a dark red whose green and blue the black level left below zero
+    let src = Arc::new(Rgb32f::from_fn(400, 400, |x, y| {
+        let d = (x as f32 + 0.5 - 200.0).hypot(y as f32 + 0.5 - 200.0);
+        if d < 10.0 {
+            [0.3, 0.02, 0.02]
+        } else if d < 24.0 {
+            [0.03, -0.04, -0.035]
+        } else {
+            [0.2, 0.15, 0.12]
+        }
+    }));
+    let info = SourceInfo { raw: true, ..Default::default() };
+    let mut s = DevelopSettings::default();
+    s.detail.nr_color = 25.0;
+    s.red_eye = vec![lightcraft_develop::RedEye { center: Point::new(0.5, 0.5), rx: 0.05, ry: 0.05, darken: 50.0, ..Default::default() }];
+    let req = RenderRequest::fit(400, 400);
+    assert!(lightcraft_pipeline::plan(&src, &info, &s, &req).signed_nr, "the render keeps signed samples");
+    check("red eye, signed ring", &src, &info, &s, &req);
+    // the ring keeps its red inside the eye (12 px out: in the generous disc) on both
+    let plain = DevelopSettings { red_eye: Vec::new(), ..s.clone() };
+    let at = |img: &lightcraft_raster::Rgba8| img.data[200 * 400 + 212];
+    let g = lightcraft_gpu::try_render(&src, &info, &s, &req, None).expect("GPU render without fallback").image;
+    let (cpu, gpu_ring, plain) = (at(&render(&src, &info, &s, &req).image), at(&g), at(&render(&src, &info, &plain, &req).image));
+    assert!(plain[0] > 20, "the ring renders dark red: {plain:?}");
+    assert!(cpu[0] + 4 >= plain[0] && gpu_ring[0] + 4 >= plain[0], "ring kept: cpu {cpu:?}, gpu {gpu_ring:?}, plain {plain:?}");
+}
+
 fn saturated(s: &mut DevelopSettings) {
     typical(s);
     s.color.saturation = 70.0;
diff --git a/crates/pipeline/src/redeye.rs b/crates/pipeline/src/redeye.rs
index 565ff6e95..2c75cede4 100644
--- a/crates/pipeline/src/redeye.rs
+++ b/crates/pipeline/src/redeye.rs
@@ -165,6 +165,16 @@ pub fn resolve(src: &Rgb32f, s: &DevelopSettings, frame: &Frame, w: usize, h: us
         .collect()
 }
 
+/// What red has to exceed for a pixel to count as red: the larger of green and blue in magnitude.
+/// A channel below zero (the signed shadow noise process V19 keeps) is noise at least that large,
+/// not an absence of green or blue, so a near-black pixel such as `[0.001, -0.004, -0.003]` is not
+/// red. On a nonnegative pixel this is the larger of green and blue, as it always was. The GPU's
+/// `redeye_k` (map.wgsl) measures the same.
+#[inline]
+fn rival(c: [f32; 3]) -> f32 {
+    c[1].abs().max(c[2].abs())
+}
+
 /// One pixel (pixel centre `(x, y)` in output pixels) through every eye.
 #[inline]
 pub fn eye_pixel(c: [f32; 3], x: f32, y: f32, eyes: &[EyeK]) -> [f32; 3] {
@@ -178,7 +188,7 @@ pub fn eye_pixel(c: [f32; 3], x: f32, y: f32, eyes: &[EyeK]) -> [f32; 3] {
                 let k = lightcraft_color::luminance_2020(c).min(0.04) * (1.0 - 0.85 * e.darken);
                 c = c.map(|v| v + (k - v) * m);
             } else {
-                let red = (c[0] - c[1].max(c[2])) / c[0].max(1e-6);
+                let red = (c[0] - rival(c)) / c[0].max(1e-6);
                 let a = m * smooth(0.25, 0.5, red);
                 let n = 0.5 * (c[1] + c[2]) * (1.0 - 0.9 * e.darken);
                 c = c.map(|v| v + (n - v) * a);
diff --git a/crates/pipeline/src/tests_signed_retouch.rs b/crates/pipeline/src/tests_signed_retouch.rs
index b60036c1c..2ca538924 100644
--- a/crates/pipeline/src/tests_signed_retouch.rs
+++ b/crates/pipeline/src/tests_signed_retouch.rs
@@ -150,7 +150,8 @@ fn retouch_stages_stay_finite_and_bounded_on_signed_shadows() {
 
 /// Defringe reads the clamped colour and writes only nonnegative pixels, and red eye is a blend
 /// of the pixel toward its own channels: clamping after them gives what clamping before them gave,
-/// except where red eye's red gate reads a channel that only the sign made the largest.
+/// except where red eye's red gate reads a channel below zero: that is noise at least as large as
+/// the red, which clamping turned into a pure red (#5638).
 #[test]
 fn defringe_and_red_eye_commute_with_the_clamp() {
     let src = scene();
@@ -302,3 +303,57 @@ fn luminance_nr_alone_keeps_the_noise_at_black() {
     tungsten.wb.mode = lightcraft_develop::WbMode::Tungsten;
     assert_ne!(plan(&src, &info, &tungsten, &req).black_key, before.black_key, "the white balance is measured through");
 }
+
+/// Red eye's red gate on signed samples (#5638). Red has to exceed green and blue in magnitude: a
+/// channel below zero is the shadow's noise, at least that large, not an absence of green or blue.
+/// Divided by its red alone, `[0.001, -0.004, -0.003]` scored four times redder than a pure red,
+/// and red eye replaced it.
+#[test]
+fn signed_near_black_is_not_red() {
+    use crate::redeye::{EyeK, eye_pixel};
+    let eyes = [EyeK { cx: 8.0, cy: 8.0, r: 6.0, darken: 0.5, pet: false, catchlight: None }];
+    let odd = [0.001, -0.004, -0.003];
+    assert_eq!(eye_pixel(odd, 8.0, 8.0, &eyes), odd);
+    // the noise around black at the pupil's centre: a pixel whose green or blue is at least as large
+    // as its red, either sign, is left alone
+    let mut rng = Rng(5638);
+    let mut signed = 0;
+    for _ in 0..20_000 {
+        let c = [0.002f32; 3].map(|v| v + 0.004 * rng.normal());
+        if c[1].abs().max(c[2].abs()) >= c[0] {
+            signed += usize::from(c[1].max(c[2]) < c[0]);
+            assert_eq!(eye_pixel(c, 8.0, 8.0, &eyes), c, "{c:?} counted as red");
+        }
+    }
+    assert!(signed > 1000, "the sweep reaches pixels that only the sign keeps from red: {signed}");
+}
+
+/// A red eye in a dark, noisy raw is still found and corrected on signed samples: its red stands
+/// well above the noise, which is all the red gate asks of a pixel with a channel below zero.
+#[test]
+fn a_dark_red_eye_in_signed_noise_is_still_corrected() {
+    // skin 0.03, iris 0.01, a pupil of radius 8 whose green and blue dip below zero in the noise
+    let rng = std::cell::RefCell::new(Rng(0x5638_0001));
+    let src = Rgb32f::from_fn(N, N, |x, y| {
+        let d = (x as f32 + 0.5 - 176.0).hypot(y as f32 + 0.5 - 176.0);
+        let base = if d < 8.0 {
+            [0.06, 0.004, 0.004]
+        } else if d < 16.0 {
+            [0.01; 3]
+        } else {
+            [0.03, 0.022, 0.018]
+        };
+        base.map(|v| v + 0.003 * rng.borrow_mut().normal())
+    });
+    let n = N as f64;
+    let eye = RedEye { center: Point::new(170.0 / n, 180.0 / n), rx: 24.0 / n, ry: 24.0 / n, darken: 50.0, ..Default::default() };
+    let p = crate::redeye::detect(&src, lightcraft_geom::Orientation::Normal, n, n, &eye);
+    assert!(p.found, "{p:?}");
+    let off = (p.center.x * n - 176.0).hypot(p.center.y * n - 176.0);
+    assert!(off < 1.5 && (p.radius * n - 8.0).abs() < 2.0, "pupil at {off} px off, radius {}", p.radius * n);
+    let (fixed, _) = linear(&src, &DevelopSettings { red_eye: vec![eye], ..settings() }, true);
+    let (plain, _) = linear(&src, &settings(), true);
+    let (before, after) = (mean_in(&plain, |d| d < 6.0), mean_in(&fixed, |d| d < 6.0));
+    assert!(after[0] < 0.2 * before[0], "red {} → {}", before[0], after[0]);
+    assert!((after[0] - after[1]).abs() < 0.2 * (before[0] - before[1]), "pupil not neutral: {after:?} from {before:?}");
+}
diff --git a/docs/process-versions.md b/docs/process-versions.md
index 3d7449e0d..ea99c0894 100644
--- a/docs/process-versions.md
+++ b/docs/process-versions.md
@@ -26,7 +26,7 @@ stronger Light sliders, issue #196) without changing a single photo someone has
 | **V16** | V15 plus: a brush stroke's edge is feathered as one dab's is. Each stroke keeps its Flow build-up (every dab that reaches a pixel adds its flow, `masks::feather_dab`) apart from its edge (the highest falloff of those dabs), and covers their product up to Density (`masks::stroke_coverage`). V1 to V15 accumulate each dab's falloff times its flow, so the soft edges of dabs r/4 apart piled up: at Feather 100 and Flow 100 a straight stroke covered 0.90 halfway out from its centre line, where one dab covers 0.50; V16 covers 0.50. Below Flow 100 the centre now builds up by Flow per radius travelled whatever the Feather (a straight stroke's 44 % at Flow 25), where V15 also weakened a soft brush's centre (25 %). CPU (`masks::rasterize_brush`), GPU (a stroke-record word in the `shape` kernel's brush data) and the live stroke (`brush_live`, the masking and Lens Blur brushes) branch on `masks::stroke_feather`. Auto Mask strokes keep V15's accumulation (their edge follows the photo's edges, not the feather). Renders without brush strokes, or with Feather 0 or Auto Mask brushes only, are the same as V15's; a saved V1 to V15 photo keeps its strokes until Update to Current Process. |
 | **V17** | V16 plus: Apple ProRAW (Make `Apple` and a DNG `ProfileToneCurve`) renders its Light sliders through Lightroom Classic's fitted tone chain (`crates/pipeline/src/proraw.rs`, #613): base operator (BaselineExposure + Exposure), Highlights / Shadows on a Gaussian neighbourhood at 6.4 % of the long edge, Whites, Blacks, the 128-knot profile tone curve per channel (hue-preserving in linear ProPhoto), then Contrast adapting to the image's key. HDR keeps the chain through the midtones and lifts highlights past white (`camera_hdr_lift`). V1 to V16 keep the 32-knot camera curve on luminance; non-ProRAW photos and older offline smart previews without the curve render identically to V16. CPU and GPU share the stage tables and Highlights / Shadows curves. |
 | **V18** | V17 plus: Whites, the parametric curve and the point curves as Lightroom applies them ([curve-stage.md](curve-stage.md), `crates/pipeline/src/curve_stage.rs`), measured on Camera Raw renders of synthetic grey steps; the point curves keep LightCraft's spline shape, and what was measured is how Lightroom applies them. Whites leaves the tone map (Apple ProRAW keeps Whites in V17's chain, and the stage then applies only the curves) and, with the parametric curve at Lightroom's default splits, comes from LightCraft's model fitted to those measurements (Whites reaches into the midtones; the regions are broad and add; moved splits keep the analytic model of V1 to V17); the master curve acts hue-preserving on sRGB-encoded linear ProPhoto RGB (largest and smallest channel through the curve, the middle one in proportion in linear light), then the red, green and blue curves per channel, between the calibrated Contrast and Blacks and the colour stage. V1 to V17 keep Whites in the tone map (Apple ProRAW from V17: in its own chain) and their per-channel curves on the output. CPU (`finish::finish_with`) and GPU (`finish.wgsl::curve_stage`) share the curve tables built from the model. With Whites, the parametric curve and the point curves neutral the curve stage does not run. The colour mixer follows LightCraft's model fitted to Camera Raw's measured response on synthetic OkLCh charts ([mixer-stage.md](mixer-stage.md), `crates/pipeline/src/mixer_stage.rs`): per band and slider the hue shift, chroma change and lightness change by input hue, chroma and lightness, applied before Whites and the tone curves; V1 to V17 keep their mixer model (`ColorOps::mixer`), after Whites (in the tone map) and before the output curves. Colour Grading follows LightCraft's model fitted to Camera Raw's measured response ([grading-stage.md](grading-stage.md), `crates/pipeline/src/grading_stage.rs`): per wheel a tint by hue and saturation, a lightness profile by Blending and Balance, a damping for colours already leaning the tint's way, and Luminance as a lightness change; V1 to V17 keep their grading (`ColorOps::grading`, with V13's Global wheel). A raw whose camera profile has no tone curve of its own (a DCP without `ProfileToneCurve`, such as Adobe Standard) gets a default base curve, LightCraft's model fitted to a synthetic chart measured on Camera Raw, applied hue preserving on linear ProPhoto channels and shifted by the camera's measured exposure offset ([default-tone.md](default-tone.md), `crates/pipeline/src/default_tone.rs`); V1 to V17 keep the photo's own tone (the file's curve or the one fitted to its camera JPEG), scaled by luminance, and Apple ProRAW keeps V17's chain. Highlights acts relative to the frame's tonal range (the base layer's 2nd to 99th percentile, from a 384 px render of the whole frame): stronger and reaching further down on a wide range ([hs-range.md](hs-range.md), `crates/pipeline/src/hs_range.rs`); global Shadows takes its amount linearly again, without V13's easing (`finish::tone_slider`: on V18's measured base curve the easing left Shadows +50 and +100 too weak, 4.75 against 3.27 tone error on held-out photos), and Apple ProRAW keeps its chain's Highlights. |
-| **V19** | V18 plus signed RAW shadows through joint colour noise reduction (#840). White balance keeps negative samples so the filter can average both halves of the noise near black. Spot removal preserves the sign and pinned healing uses a generalized log scaled to the frame’s noise at the level where the signal equals its noise (without a measurement, the unsigned log of V1 to V18, clamped at black), and never goes below the darkest sample of the photo or source in the box. Luminance noise reduction takes its guide from the pixel clamped to black and leaves a pixel whose signed luminance is at or below zero unscaled (on nonnegative pixels it is V18's filter). CPU and GPU clamp after filtering, before lens blur. Without joint RAW colour noise reduction the clamp stays at white balance. |
+| **V19** | V18 plus signed RAW shadows through joint colour noise reduction (#840). White balance keeps negative samples so the filter can average both halves of the noise near black. Spot removal preserves the sign and pinned healing uses a generalized log scaled to the frame’s noise at the level where the signal equals its noise (without a measurement, the unsigned log of V1 to V18, clamped at black), and never goes below the darkest sample of the photo or source in the box. Luminance noise reduction takes its guide from the pixel clamped to black and leaves a pixel whose signed luminance is at or below zero unscaled (on nonnegative pixels it is V18's filter). Red eye counts a pixel as red by how far its red exceeds green and blue in magnitude, so a channel below zero counts as the noise it is (#5638; on nonnegative pixels, as on every process before V19, the larger of green and blue). CPU and GPU clamp after filtering, before lens blur. Without joint RAW colour noise reduction the clamp stays at white balance. |
 | **V20**, **V21** *(none)* | No process has 20 or 21. A photo saved with either renders as V19, and Update to Current Process moves it to the latest. |
 | **V22** | V19 plus: Exposure on a display-referred source (a JPEG, PNG or TIFF) follows its gain up to 50 % (73 % in sRGB) of white and then compresses what it lifts past white along an extended Reinhard shoulder that puts the source's white on white, instead of clipping it. A pixel already above white (a channel a warm white balance lifted past 1) keeps its excess, grown by the gain as a plain Exposure would, so raising Exposure never darkens a pixel and the order above white is kept; a tiny Exposure renders like none (`finish::expose`, issue #4586). Per pixel on its largest channel, so hue and saturation are kept. The compression comes after Dehaze, which works on the plain gain like its airlight, so Dehaze doesn't turn raising Exposure into darkening (the factor `finish::exposure_scale` is read off the plain-gain pixel before Moiré, Defringe and Dehaze and multiplied in after Dehaze in `finish::adjust_scene_pixel`; `finish::compress_exposed` applies it for the local Exposure). CPU and GPU (`finish.wgsl::exposure_scale`) share the curve. Moiré, Defringe and Dehaze act on the plain gain's pixel as in V19, so the source's white lands on white also with Dehaze on, as long as the airlight is white; with a darker airlight Dehaze lifts white a little above 1, and nothing gets darker. A negative Dehaze adds its haze after the compression instead, towards the airlight compressed the same way: the factor read before it is larger for a darker pixel, and applied after the haze brought two tones close it would swap them. Exposure's local brushes and masks take the same shoulder on their own gain. Every non-raw SDR source takes it (a floating-point TIFF's values past white keep the above-white rule). Raws keep their tone curve's roll-off (V5), darkening stays a plain gain, and HDR renders with headroom (a peak above 1) are unchanged; an HDR render with 0 EV of headroom has SDR range and takes the shoulder. |
 | **V23** | V22 plus: a raw rendered through an imported camera profile (a `.dcp`) with a tone curve of its own (`ProfileToneCurve`, such as Adobe's Camera Standard profiles) takes that curve hue preserving on linear ProPhoto channels, as Adobe applies it (DNG SDK `RefBaselineRGBTone`): the largest and smallest channel through the curve, the middle one keeping its place between them (`default_tone::rgb_tone`, as V18's default curve; `SourceInfo::camera_tone_rgb`, issue #5147). Under an S-shaped curve this spreads a saturated colour's channels apart, where a luminance curve keeps their ratios: flash-lit red fruit through the Panasonic DC-ZS70's Camera Standard profile rendered about 13 C* duller than Camera Raw on luminance. V1 to V22 keep the curve on luminance. CPU (`finish::luminance_tone`) and GPU (`finish.wgsl::rgb_tone`) share the rule through `FinishParams::rgb_tone`. Raws without an imported profile, DNGs with their own curve, Apple ProRAW and fitted camera looks render as on V22. |
diff --git a/docs/whats-new.md b/docs/whats-new.md
index 3e8745ad3..9c7e8a757 100644
--- a/docs/whats-new.md
+++ b/docs/whats-new.md
@@ -2,6 +2,11 @@
 
 ## Unreleased
 
+### Red eye leaves dark noise alone
+- Red Eye Correction no longer takes the noise in a raw photo's deepest shadows for red. A near-black pixel whose
+  green or blue dipped below black counted as fully red and was turned black (#5638). Red pupils,
+  in dark photos too, are corrected as before.
+
 ### Move Files to Trash in the app
 - On macOS and other Unix systems, choose **Photo ▸ Move Files to Trash…** or use a photo's grid menu. The app asks
   first, then moves the files and their unshared XMP sidecars in the background. ✕ on the activity row stops after
```
