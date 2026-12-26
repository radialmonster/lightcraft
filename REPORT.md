# 6693-r3: Color Range takes no clean texture for grain

Branch: claude/6693-r3
Head: 97ed7213e (one commit on 3439c9a80, which is claude/6693-r2 on upstream/main 47d9fef1b)

## Root cause (review finding 1)
The grain estimate was purely local: the least variance of the pixel's window and the four windows 3 sigmas
beside it. An even texture varies as much in all five, so own - grain = 0, keep = 0 and every pixel took its
window mean. On a clean photo a texture next to a wall of its mean colour was selected with the wall.

## What changed
- crates/pipeline/src/masks.rs: RangePlanes gets the photo's grain level (RangePlanes::level): 4 x the variance
  below which 25 % of the windows on a fixed 64 x 64 grid of the rendered frame fall. Variances are binned by
  their f32 bits (exponent plus 2 mantissa bits, 2^-40..2^8), so CPU and GPU bin alike. variance() now takes
  min(own, sides, level). A clean photo with flat areas has level 0, so V36 equals V31 there.
- GPU: mask.wgsl range_level (one workgroup, workgroup histogram) writes the level after the planes
  (planes buffer 4n+1); grain_free reads it. Parameters come from masks::color_range_level_params.
- Review finding 3: AlphaCache keeps the render's RangePlanes keyed by (geo, image) and counts their bytes in
  Cache::bytes, so a Refine drag, sample or Amount edit reuses them on the CPU path.
- Docs (process-versions V36 row, whats-new, parity-checklist) and doc comments say what is now true, including
  the limits below. Review finding 2 is settled by the fix plus the rewording.

## Measurements (test profile, 1536 x 1024, periods scaled to the review's 3072 px cases; share of the texture
selected, V31 / V36 before the bound / V36 now)
- stripes 8 px, Refine 50: full 0.000 / 0.393 / 0.000; 1280 preview 0.128 / 0.531 / 0.128
- stripes 8 px, Refine 25: full 0.000 / 0.203 / 0.000; 1280 0.029 / 0.459 / 0.029
- stripes 16 px, Refine 50: full 0.000 / 0.089 / 0.000; 1280 0.065 / 0.134 / 0.065
- checker 8 px, Refine 50: 1280 0.239 / 0.585 / 0.239 (Refine 25: 0.126 / 0.400 / 0.126)
- red/blue weave 3 px, Refine 50: 1280 0.249 / 0.326 / 0.249
- foliage 2 px cells, Refine 50: full 0.077 / 0.457 / 0.077; 1280 0.239 / 0.590 / 0.239 (Refine 25 full 0.000 / 0.292 / 0.000)
- At 320 px every case is identical across the three (the window is under a pixel there).
- Now V36 equals V31 in all 30 texture cases.
- Grainy photo (existing test, grain 0.3): share of the flat patch selected at preview / 1:1 / export:
  V31 1.000 / 0.765 / 0.765; V36 1.000 / 0.987 / 0.987, the same with and without the bound. The grey stays out
  (0.0000 preview, 0.0007 export, as V31).
- GPU (llvmpipe): stripes at 1536 and 1280 selected as V31 by the GPU; without the bound in the shader the GPU
  selects 0.398 of them.

## Tests
- pipeline tests_color_range_grain::colour_range_keeps_clean_textures_out: five textures (stripes 8 and 16,
  checker, weave, foliage) beside a wall of their mean colour, full size and 1280 preview, Refine 50 (and 25 for
  stripes and foliage): V36 within 0.02 of V31. Fails without the bound (stripes 8: 0.393 vs 0.000).
- pipeline masks::tests::evaluate_cached_keeps_the_colour_range_planes: a Refine change reuses the planes (same
  Arc), selects what a fresh evaluation does, counts their bytes; another image builds new planes. Fails without
  the cache ("a Refine change reuses the planes").
- gpu it color_range_grain::clean_texture_stays_out_on_the_gpu: fails with the shader bound removed (0.398 vs 0).
- Existing grainy, line, rim and CPU/GPU tests still pass.

## Checks
Ran: cargo fmt --all --check; git diff --check; cargo clippy -D warnings --all-targets on lightcraft-pipeline
and lightcraft-gpu (clean); lightcraft-pipeline lib tests at RUST_TEST_THREADS=2 (643 passed, 3 ignored);
gpu it tests matching "mask" (4) and "color_range" (3) on llvmpipe with LIGHTCRAFT_GPU_ALLOW_SOFTWARE=1;
cargo check --target wasm32-unknown-unknown of pipeline and gpu.
Not run: cargo xtask ci (or --quick), xtask parity, the full gpu, engine, ui-egui and mcp suites, a hardware
GPU, release-build timings, the app and screenshots, real photos.

## Limits (now documented in process-versions)
- The level is taken from the rendered frame. A clean photo textured over more than three quarters of it takes
  its texture for grain, and so does a zoomed view rendered alone whose window is nearly all texture (the app's
  256 px margin does not change that). A whole-photo level would need a pass over the photo at another scale.
- A photo whose grain is much stronger in some tones than in its flattest quarter (more than 4 x the variance)
  keeps some per-pixel speckle there. Not measured on real scans.
- The CPU cache keeps the planes (16 bytes a pixel) while the photo's render cache entry lives; they are counted
  in Cache::bytes so the owner's budget can evict them.

## Follow-ups
- Review nit (unchanged): a direct `window` render from the CLI or MCP differs from the export within ~6 sigmas
  of the window edge; the pipeline does not grow the work window for Color Range reach (masks.rs evaluate_cached
  callers, local.rs:402).
- Point Color (crates/pipeline/src/colorops.rs, Overlay::PointColorRange) and Luminance Range in masks.rs still
  compare per pixel; likely size-dependent on grainy photos. Not measured.

## Draft PR
Title: Process 36: Color Range selects the same areas of a grainy photo at every size

Body:
On a grainy photo (a film scan, a high-ISO raw), a Color Range mask came out speckled at 1:1, and a full-size export selected much less than the preview showed. A colour sample is the mean of a small render, where grain has averaged out, but each output pixel was compared with it alone, and larger outputs average their pixels less.

From rendering process 36, each pixel counts as it is or without its grain, whichever is nearer to a sample. The grain-free colour comes from an adaptive filter that does not cross lines, edges or textures. Windows that scale with the photo, not the output, give each pixel's local mean and variance. The grain's variance is the least variance of the pixel's window, of four windows beside it, which a line or edge through the pixel hardly reaches, and of the photo's own grain level: four times the variance that the flattest quarter of a fixed grid of windows stays below. The pixel moves towards its window mean only by the share of variance that is grain.

On a clean photo with flat areas the grain level is about 0, so a Color Range selects what it did: thin lines of other colours, the rim beside a near colour, and even textures such as stripes, a checker, a weave or foliage beside a wall of their mean colour stay out at every size. On a grainy photo, the flat areas are selected at every size (in the test photo 0.99 of a flat patch at 1:1 and at full size, against 0.77 before). Lines that stand out of the grain stay out, and nothing is selected less than before. Known limits: a clean photo textured almost all over, or a zoomed view of such a part rendered alone, takes its texture for grain; very heavy grain, or grain much stronger in some tones than in the flattest parts, still leaves some pixels outside at full size.

A render builds the filter's planes once and shares them across all its Color Range masks, on the CPU and the GPU, and the CPU keeps them for the next render of the same image, so a Refine drag or a new sample does not rebuild them. A 60 MP export with one Color Range takes about 1.3 s and 1.2 GB more than on process 31, and each further Color Range costs about what it did before. CPU and GPU select the same areas. Photos keep their process until Update to Current Process; processes 32 to 35 are reserved by open pull requests.

Tests: new pipeline tests check that clean thin lines of other colours, the rim at an edge and five clean textures beside a wall of their mean colour are selected as under process 31, at full size and in a preview; that a grainy patch is selected at every size; and that the cached planes are reused after a Refine change. New GPU tests check that the GPU matches the CPU, including two Color Range masks in one render and a clean striped area. Each fails without the change.

Fixes #6693

## Diff (97ed7213e on 3439c9a80)
```diff
diff --git a/crates/gpu/src/ctx.rs b/crates/gpu/src/ctx.rs
index f02edffab..a41ecf039 100644
--- a/crates/gpu/src/ctx.rs
+++ b/crates/gpu/src/ctx.rs
@@ -111,7 +111,7 @@ const MODULES: &[Module] = &[
     Module {
         src: include_str!("wgsl/mask.wgsl"),
         bindings: &[("img", false, "f32"), ("log_l", false, "f32"), ("aux", false, "f32"), ("c", true, "f32"), ("alpha", true, "f32")],
-        entries: &["shape", "shape_pressure", "select_lab", "combine", "finalize"],
+        entries: &["shape", "shape_pressure", "select_lab", "range_level", "combine", "finalize"],
     },
     Module {
         src: include_str!("wgsl/present.wgsl"),
diff --git a/crates/gpu/src/render.rs b/crates/gpu/src/render.rs
index 7475d1705..683ea6ef0 100644
--- a/crates/gpu/src/render.rs
+++ b/crates/gpu/src/render.rs
@@ -2265,8 +2265,8 @@ fn masks(
         cx.copy_into(ch, &alpha, n * list.len());
     }
     let comp_plane = cx.gpu.buffer(n);
-    // the colour ranges' `masks::RangePlanes` (the mean colours, three floats a pixel, then the mean squares) and
-    // the blur they were made with
+    // the colour ranges' `masks::RangePlanes` (the mean colours, three floats a pixel, then the mean squares, then
+    // the grain level) and the blur they were made with
     let mut range: Option<(u32, Buf)> = None;
     for (mi, m) in list.iter().enumerate() {
         let key = alphas.is_some().then(|| alpha_key(m, keys, ev));
@@ -2338,10 +2338,17 @@ fn masks(
                         // (three floats a pixel, then one: the Gaussian takes at most three channels)
                         let (lab, sq) = (cx.gpu.buffer(3 * n), cx.gpu.buffer(n));
                         cx.run("select_lab", &[n as u32, ev.exp2().to_bits()], &[Some(lin), None, None, Some(&sq), Some(&lab)], groups1(n));
-                        let planes = cx.gpu.buffer(4 * n);
+                        let planes = cx.gpu.buffer(4 * n + 1);
                         let (mean, mean_sq) = (gaussian(cx, &lab, w, h, 3, sigma), gaussian(cx, &sq, w, h, 1, sigma));
                         cx.copy_into(&mean, &planes, 0);
                         cx.copy_into(&mean_sq, &planes, 3 * n);
+                        // then the photo's grain level (`masks::RangePlanes::level`)
+                        // (every binding a buffer of its own or a read one: a shared stand-in would be read and written)
+                        let (level, unused) = (cx.gpu.buffer(1), cx.gpu.buffer(1));
+                        let mut lp = vec![w as u32, h as u32];
+                        lp.extend(cpu_masks::color_range_level_params());
+                        cx.run("range_level", &lp, &[Some(lin), Some(&planes), Some(lin), Some(&unused), Some(&level)], [1, 1, 1]);
+                        cx.copy_into(&level, &planes, 4 * n);
                         range = Some((sigma.to_bits(), planes));
                     }
                     Some(3)
diff --git a/crates/gpu/src/wgsl/mask.wgsl b/crates/gpu/src/wgsl/mask.wgsl
index b13edb24b..da6b68519 100644
--- a/crates/gpu/src/wgsl/mask.wgsl
+++ b/crates/gpu/src/wgsl/mask.wgsl
@@ -12,8 +12,8 @@ fn pos(x: u32, y: u32) -> vec2<f32> {
 //   0 linear: a.xy, d.xy, |d|²         1 radial: centre.xy, cos, sin, rx, ry, feather, invert
 //   2 luminance range: lo, hi, lo feather, hi feather, ev
 //   3 colour range: tol, gain, sample count (OkLab triples in aux), grain free, grain step (px), flat
-//     variance (grain free: log_l holds the blurred `select_lab`, `masks::RangePlanes`: process V36,
-//     `masks::color_range_grain_free`)
+//     variance (grain free: log_l holds the blurred `select_lab`, then the grain level, `range_level`:
+//     `masks::RangePlanes`, process V36, `masks::color_range_grain_free`)
 //   4 brush: stroke count (stroke records + dabs in aux)
 // `masks::chromaticity` of pixel i.
 fn chroma_at(i: u32) -> vec3<f32> {
@@ -214,13 +214,52 @@ fn grain_free(lab: vec3<f32>, x: u32, y: u32, o: u32, flat: f32) -> vec3<f32> {
     let yi = i32(y);
     let oi = i32(o);
     let own = window_variance(xi, yi);
-    let sides = min(min(window_variance(xi - oi, yi), window_variance(xi + oi, yi)), min(window_variance(xi, yi - oi), window_variance(xi, yi + oi)));
+    // (bounded by the photo's grain level, after the planes)
+    let level = log_l[4u * pu(0u) * pu(1u)];
+    let sides = min(min(min(window_variance(xi - oi, yi), window_variance(xi + oi, yi)), min(window_variance(xi, yi - oi), window_variance(xi, yi + oi))), level);
     let keep = (own - min(own, sides)) / (own + flat);
     let i = y * pu(0u) + x;
     let soft = vec3<f32>(log_l[3u * i] + 0.5, log_l[3u * i + 1u], log_l[3u * i + 2u]);
     return soft + keep * (lab - soft);
 }
 
+// `masks::RangePlanes::level`: the photo's grain level → alpha[0], from the planes in log_l (one workgroup).
+// P: w, h, grid (windows across and down), the windows to reach, lowest bin (`f32` bits >> 21), bins (at most
+// 192), bound (f32).
+var<workgroup> level_bins: array<atomic<u32>, 192>;
+
+@compute @workgroup_size(256)
+fn range_level(@builtin(local_invocation_index) t: u32) {
+    if (t < 192u) {
+        atomicStore(&level_bins[t], 0u);
+    }
+    workgroupBarrier();
+    let n = pu(2u);
+    let low = pu(4u);
+    let last = min(pu(5u), 192u) - 1u;
+    for (var k = t; k < n * n; k += 256u) {
+        let x = (2u * (k % n) + 1u) * pu(0u) / (2u * n);
+        let y = (2u * (k / n) + 1u) * pu(1u) / (2u * n);
+        let b = min(max(bitcast<u32>(window_variance(i32(x), i32(y))) >> 21u, low) - low, last);
+        atomicAdd(&level_bins[b], 1u);
+    }
+    workgroupBarrier();
+    if (t == 0u) {
+        var seen = 0u;
+        var level = 0.0;
+        for (var b = 0u; b <= last; b++) {
+            seen += atomicLoad(&level_bins[b]);
+            if (seen >= pu(3u)) {
+                if (b > 0u) {
+                    level = pf(6u) * bitcast<f32>((b + low + 1u) << 21u);
+                }
+                break;
+            }
+        }
+        alpha[0] = level;
+    }
+}
+
 // The selection-space OkLab a colour range compares (`masks::RangePlanes`: L less 0.5) → `alpha`, three
 // floats a pixel, and its squared norm → `c`: P[0] = pixel count, P[1] = exposure gain.
 @compute @workgroup_size(256)
diff --git a/crates/gpu/tests/it/color_range_grain.rs b/crates/gpu/tests/it/color_range_grain.rs
index e17c5da3a..202bbdc1d 100644
--- a/crates/gpu/tests/it/color_range_grain.rs
+++ b/crates/gpu/tests/it/color_range_grain.rs
@@ -120,3 +120,36 @@ fn clean_colour_ranges_match_the_cpu() {
         }
     }
 }
+
+/// A clean, evenly striped area beside a wall of its mean colour: the GPU, like the CPU, takes no more variance for
+/// grain than the photo's grain level (`masks::RangePlanes::level`, about 0 here), so a Color Range sampled on the
+/// wall leaves the stripes out, at full size and in a preview.
+#[test]
+fn clean_texture_stays_out_on_the_gpu() {
+    if !super::equivalence::gpu() {
+        return;
+    }
+    let stripe = |x: usize| if (x / 4).is_multiple_of(2) { 0.02 } else { 0.6 };
+    let wall = (0..W / 2).map(stripe).sum::<f32>() / (W / 2) as f32;
+    let src = Arc::new(Rgb32f::from_fn(W, H, |x, _| [if x < W / 2 { stripe(x) } else { wall }; 3]));
+    let info = SourceInfo::default();
+    let sample =
+        lightcraft_pipeline::color_range_sample(&src, &info, &DevelopSettings::default(), &RenderRequest::fit(192, 192), Point::new(0.75, 0.5))
+            .unwrap();
+    let shape = MaskShape::ColorRange { samples: vec![sample], refine: 50.0 };
+    let mask = Mask { id: 1, components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape }], ..Default::default() };
+    let overlay = Overlay::Mask { id: 1, view: MaskView::WhiteOnBlack, color: [255, 0, 0], opacity: 100 };
+    let striped = |m: &Rgba8| {
+        let (w, h) = (m.width, m.height);
+        (h / 4..h * 3 / 4).flat_map(|y| (w / 20..w * 9 / 20).map(move |x| (x, y))).map(|(x, y)| m.data[y * w + x][0] as f64 / 255.0).sum::<f64>()
+            / ((h * 3 / 4 - h / 4) * (w * 9 / 20 - w / 20)) as f64
+    };
+    for req in [RenderRequest::exact(W, H), RenderRequest::fit(1280, 1280)] {
+        let req = RenderRequest { overlay, ..req };
+        let settings = |p: Process| DevelopSettings { process: p.version(), masks: vec![mask.clone()], ..Default::default() };
+        let old = striped(&render(&src, &info, &settings(Process::V31), &req).image);
+        let gpu =
+            striped(&lightcraft_gpu::try_render(&src, &info, &settings(Process::V36), &req, None).expect("GPU render without CPU fallback").image);
+        assert!(gpu <= old + 0.02, "{} px wide: the GPU selects {gpu:.3} of the stripes, V31 {old:.3}", req.max_w);
+    }
+}
diff --git a/crates/pipeline/src/lib.rs b/crates/pipeline/src/lib.rs
index 5cef5cb3c..fc9adc367 100644
--- a/crates/pipeline/src/lib.rs
+++ b/crates/pipeline/src/lib.rs
@@ -537,6 +537,9 @@ impl StageCache {
             for p in planes.chain(pl.dark.iter().map(|x| &x.1)).chain(e.masks.planes()) {
                 add(Arc::as_ptr(p) as usize, size(p));
             }
+            for (p, n) in e.masks.range_bytes() {
+                add(p, n);
+            }
             // the chroma plane of a Moiré or Noise mask is a whole colour image (#6007)
             if let Some((_, c)) = &pl.chroma {
                 add(Arc::as_ptr(c) as usize, size(c));
diff --git a/crates/pipeline/src/masks.rs b/crates/pipeline/src/masks.rs
index 47eb5a11e..86e6ad840 100644
--- a/crates/pipeline/src/masks.rs
+++ b/crates/pipeline/src/masks.rs
@@ -223,17 +223,20 @@ pub struct AlphaCache<P = Plane> {
     /// owner counts their bytes and frees them with it).
     mattes: Option<Weak<Mattes>>,
     slots: Vec<(u64, Arc<P>)>,
+    /// The Color Ranges' [`RangePlanes`] of the last render, keyed by its frame and image ([`AlphaKeys`]): a Refine
+    /// drag, a sample or Amount changes no plane (the CPU's; a renderer keeps its own).
+    range: Option<((u64, u64), RangeHeld)>,
 }
 
 impl<P> Clone for AlphaCache<P> {
     fn clone(&self) -> Self {
-        AlphaCache { mattes: self.mattes.clone(), slots: self.slots.clone() }
+        AlphaCache { mattes: self.mattes.clone(), slots: self.slots.clone(), range: self.range.clone() }
     }
 }
 
 impl<P> Default for AlphaCache<P> {
     fn default() -> Self {
-        AlphaCache { mattes: None, slots: Vec::new() }
+        AlphaCache { mattes: None, slots: Vec::new(), range: None }
     }
 }
 
@@ -256,6 +259,22 @@ impl<P> AlphaCache<P> {
         self.slots = slots;
     }
 
+    /// The Color Range planes held for a render with `keys`, taken out of the cache: hand back the ones the render
+    /// used with [`Self::keep_range`].
+    fn take_range(&mut self, keys: AlphaKeys) -> RangeHeld {
+        self.range.take().filter(|(k, _)| *k == (keys.geo, keys.image)).map(|(_, r)| r).unwrap_or_default()
+    }
+
+    /// Hold the Color Range planes a render with `keys` used, dropping any others.
+    fn keep_range(&mut self, keys: AlphaKeys, held: RangeHeld) {
+        self.range = (!held.is_empty()).then_some(((keys.geo, keys.image), held));
+    }
+
+    /// The bytes of the Color Range planes held, each counted once with its address.
+    pub fn range_bytes(&self) -> impl Iterator<Item = (usize, usize)> {
+        self.range.iter().flat_map(|(_, r)| r.iter().map(|(_, _, p)| (Arc::as_ptr(p) as usize, p.bytes())))
+    }
+
     /// The alphas held.
     pub fn planes(&self) -> impl Iterator<Item = &Arc<P>> {
         self.slots.iter().map(|(_, p)| p)
@@ -443,7 +462,8 @@ pub(crate) fn evaluate_cached(
     let (w, h) = (img.width, img.height);
     let old = cache.take(mattes);
     let mut used = Vec::new();
-    let memo = RangeMemo::default();
+    // (the last render's Color Range planes, when its frame and image are this one's)
+    let memo = RangeMemo(std::sync::Mutex::new(cache.take_range(keys)));
     // (the same first `max_masks` as `evaluate`: the cache holds no more planes than a render keeps)
     let out = evaluated(masks, frame, w, h)
         .map(|m| {
@@ -457,6 +477,7 @@ pub(crate) fn evaluate_cached(
         })
         .collect();
     cache.keep(mattes, used);
+    cache.keep_range(keys, memo.0.into_inner().unwrap_or_else(std::sync::PoisonError::into_inner));
     out
 }
 
@@ -952,8 +973,9 @@ pub fn color_range_tolerance(refine: f64) -> f32 {
 /// less averaged, and their grain leaves the tolerance: a flat area came out speckled at 1:1 and an export selected
 /// about half of what the preview showed. The photo without its grain ([`RangePlanes`]) is the same at every output
 /// size, so a preview, a zoomed view and an export select the same areas; it does not cross lines and edges, so a
-/// thin line of another colour across the selected one, or the rim beside a near colour, stays out as before (and a
-/// clean photo selects what it did); and the pixel as it is still counts, so nothing is selected less than before.
+/// thin line of another colour across the selected one, or the rim beside a near colour, stays out as before; it takes no
+/// more variance for grain than the photo's own grain level, so an even texture stays itself (and a clean photo with
+/// flat areas selects what it did); and the pixel as it is still counts, so nothing is selected less than before.
 /// V1 to V31 compare each output pixel alone.
 pub fn color_range_grain_free(s: &lightcraft_develop::DevelopSettings) -> bool {
     s.process.process() >= lightcraft_develop::Process::V36
@@ -987,6 +1009,8 @@ pub struct RangePlanes {
     mean: Rgb32f,
     mean_sq: Plane,
     step: usize,
+    /// The photo's own grain: the most variance a pixel's grain can have ([`RangePlanes::level`]).
+    level: f32,
 }
 
 impl RangePlanes {
@@ -998,7 +1022,32 @@ impl RangePlanes {
         let sq = lab.map(|[l, a, b]| l * l + a * a + b * b);
         // (each blurred in place: at 60 MP every plane of these is a gigabyte or near it)
         let mean = lightcraft_raster::blur::gaussian_owned(lab, sigma);
-        RangePlanes { mean, mean_sq: lightcraft_raster::blur::gaussian_owned(sq, sigma), step: color_range_grain_step(sigma) }
+        let mut planes =
+            RangePlanes { mean, mean_sq: lightcraft_raster::blur::gaussian_owned(sq, sigma), step: color_range_grain_step(sigma), level: 0.0 };
+        planes.level = planes.level();
+        planes
+    }
+
+    /// The photo's own grain level: [`COLOR_RANGE_GRAIN_BOUND`] times the variance that a [`COLOR_RANGE_LEVEL`]
+    /// share of the windows on a fixed grid of the frame ([`color_range_level_grid`]) stay below, binned as the GPU's
+    /// `masks` bins it ([`color_range_level_bin`]). Grain covers the whole photo, so the flattest windows hold it and
+    /// little else; a clean photo has flat areas (sky, walls, skin, out of focus), so its level is about 0, and an even
+    /// texture has a variance well above the grain of a grainy one.
+    fn level(&self) -> f32 {
+        let (w, h) = (self.mean.width, self.mean.height);
+        let mut bins = [0u32; COLOR_RANGE_LEVEL_BINS];
+        for (x, y) in color_range_level_grid(w, h) {
+            let ([l, a, b], sq) = self.at(x, y);
+            if let Some(n) = bins.get_mut(color_range_level_bin((sq - (l * l + a * a + b * b)).max(0.0))) {
+                *n += 1;
+            }
+        }
+        color_range_level_of(&bins)
+    }
+
+    /// The bytes the planes hold.
+    fn bytes(&self) -> usize {
+        (self.mean.data.len() * 3 + self.mean_sq.data.len()) * std::mem::size_of::<f32>()
     }
 
     /// The window centred on (x, y), clamped to the frame: its mean colour (L less 0.5) and mean squared norm.
@@ -1008,9 +1057,10 @@ impl RangePlanes {
         (self.mean.data.get(i).copied().unwrap_or_default(), self.mean_sq.data.get(i).copied().unwrap_or_default())
     }
 
-    /// The variance of the window centred on (x, y) (`.0`), and the grain's around it (`.1`): the least of that and
-    /// of the windows [`COLOR_RANGE_GRAIN_STEP`] sigmas left, right, above and below it. A line or an edge adds its
-    /// contrast to the variance of a window it crosses, and hardly to one beside it.
+    /// The variance of the window centred on (x, y) (`.0`), and the grain's around it (`.1`): the least of that, of
+    /// the windows [`COLOR_RANGE_GRAIN_STEP`] sigmas left, right, above and below it, and of the photo's grain level
+    /// ([`RangePlanes::level`]). A line or an edge adds its contrast to the variance of a window it crosses, and hardly
+    /// to one beside it; an even texture adds its contrast to all of them, but not to the level.
     fn variance(&self, x: usize, y: usize) -> (f32, f32) {
         let o = self.step;
         let var = |(x, y)| {
@@ -1019,13 +1069,13 @@ impl RangePlanes {
         };
         let own = var((x, y));
         let sides = [(x.saturating_sub(o), y), (x.saturating_add(o), y), (x, y.saturating_sub(o)), (x, y.saturating_add(o))];
-        (own, sides.into_iter().map(var).fold(own, f32::min))
+        (own, sides.into_iter().map(var).fold(own.min(self.level), f32::min))
     }
 
     /// The pixel at (x, y), of selection colour `lab`, without its grain (an adaptive Wiener filter): its window's
     /// mean where the window varies no more than grain does, itself where something else varies there (a line, a
-    /// letter, the rim of an edge, or anything on a clean photo), and in between by the share of the window's variance
-    /// that is more than grain. `tol` is the Color Range's tolerance ([`color_range_tolerance`]).
+    /// letter, the rim of an edge, an even texture, or anything on a clean photo with flat areas), and in between by
+    /// the share of the window's variance that is more than grain. `tol` is the Color Range's tolerance ([`color_range_tolerance`]).
     fn grain_free(&self, lab: [f32; 3], tol: f32, x: usize, y: usize) -> [f32; 3] {
         let (own, grain) = self.variance(x, y);
         let keep = (own - grain) / (own + color_range_flat(tol));
@@ -1052,6 +1102,59 @@ impl RangePlanes {
     }
 }
 
+/// The windows on a fixed grid of a `w` x `h` frame ([`COLOR_RANGE_LEVEL_GRID`] by as many, at the centres of equal
+/// cells) that measure the photo's grain level ([`RangePlanes::level`]; the GPU's `range_level` takes the same).
+fn color_range_level_grid(w: usize, h: usize) -> impl Iterator<Item = (usize, usize)> {
+    let n = COLOR_RANGE_LEVEL_GRID;
+    (0..n * n).map(move |k| ((2 * (k % n) + 1) * w / (2 * n), (2 * (k / n) + 1) * h / (2 * n)))
+}
+
+/// The histogram bin of a window's variance `v` for [`RangePlanes::level`]: its float exponent and the first two bits
+/// of its mantissa (bins a fifth of an octave or less apart), from 2^-40 (bin 0, and all below) to 2^8.
+fn color_range_level_bin(v: f32) -> usize {
+    ((v.to_bits() >> 21) as usize).saturating_sub(COLOR_RANGE_LEVEL_LOW).min(COLOR_RANGE_LEVEL_BINS - 1)
+}
+
+/// The grain level of a histogram of [`color_range_level_bin`]s: [`COLOR_RANGE_GRAIN_BOUND`] times the upper edge of
+/// the bin where a [`COLOR_RANGE_LEVEL`] share of the windows is reached (0 in the lowest bin).
+pub fn color_range_level_of(bins: &[u32]) -> f32 {
+    let total: u32 = bins.iter().sum();
+    let want = (total as f32 * COLOR_RANGE_LEVEL).ceil().max(1.0) as u32;
+    let mut seen = 0u32;
+    for (b, n) in bins.iter().enumerate() {
+        seen = seen.saturating_add(*n);
+        if seen >= want {
+            return if b == 0 { 0.0 } else { COLOR_RANGE_GRAIN_BOUND * f32::from_bits(((b + COLOR_RANGE_LEVEL_LOW + 1) << 21) as u32) };
+        }
+    }
+    0.0
+}
+
+/// The parameters of the GPU's `range_level` (after the frame's width and height): [`color_range_level_grid`]'s
+/// windows across, the windows [`color_range_level_of`] reaches, the lowest bin and the bins of
+/// [`color_range_level_bin`], and [`COLOR_RANGE_GRAIN_BOUND`] (`f32` bits).
+pub fn color_range_level_params() -> [u32; 5] {
+    let n = COLOR_RANGE_LEVEL_GRID * COLOR_RANGE_LEVEL_GRID;
+    [
+        COLOR_RANGE_LEVEL_GRID as u32,
+        (n as f32 * COLOR_RANGE_LEVEL).ceil().max(1.0) as u32,
+        COLOR_RANGE_LEVEL_LOW as u32,
+        COLOR_RANGE_LEVEL_BINS as u32,
+        COLOR_RANGE_GRAIN_BOUND.to_bits(),
+    ]
+}
+
+/// [`color_range_level_grid`]'s windows across and down.
+const COLOR_RANGE_LEVEL_GRID: usize = 64;
+/// [`color_range_level_bin`]: the bins, and the lowest one's (`f32::to_bits() >> 21`): 2^-40.
+const COLOR_RANGE_LEVEL_BINS: usize = 192;
+const COLOR_RANGE_LEVEL_LOW: usize = (127 - 40) << 2;
+/// The share of the windows below the photo's grain level ([`RangePlanes::level`]).
+const COLOR_RANGE_LEVEL: f32 = 0.25;
+/// How far a pixel's grain may exceed the photo's grain level ([`RangePlanes::level`]): grain is weaker in the
+/// shadows and the highlights than in the mid-tones, where the flattest windows may not be.
+const COLOR_RANGE_GRAIN_BOUND: f32 = 4.0;
+
 /// The variance below which a window counts as flat in [`RangePlanes::grain_free`], for a tolerance `tol` (the GPU's
 /// `masks` takes it too).
 pub fn color_range_flat(tol: f32) -> f32 {
@@ -1067,7 +1170,10 @@ pub fn color_range_grain_step(sigma: f32) -> usize {
 /// planes depend on the exposure and the blur (the frame), which a render's masks share but a lens blur's mask (no
 /// exposure) may not.
 #[derive(Default)]
-pub(crate) struct RangeMemo(std::sync::Mutex<Vec<(u32, u32, Arc<RangePlanes>)>>);
+pub(crate) struct RangeMemo(std::sync::Mutex<RangeHeld>);
+
+/// The [`RangePlanes`] a [`RangeMemo`] holds, by gain and blur (`f32` bits).
+type RangeHeld = Vec<(u32, u32, Arc<RangePlanes>)>;
 
 impl RangeMemo {
     fn planes(&self, img: &Rgb32f, gain: f32, sigma: f32) -> Arc<RangePlanes> {
diff --git a/crates/pipeline/src/masks/tests.rs b/crates/pipeline/src/masks/tests.rs
index 79ea51a77..0b6c90a47 100644
--- a/crates/pipeline/src/masks/tests.rs
+++ b/crates/pipeline/src/masks/tests.rs
@@ -1123,3 +1123,34 @@ fn alpha_cache_is_tied_to_the_mattes() {
     assert_eq!(c.take(Some(&a)).len(), 1);
     assert!(c.is_empty());
 }
+
+/// A Color Range's grain-free planes ([`RangePlanes`]) outlive the render that built them: a Refine change on the
+/// same frame and image reuses them (and selects what a fresh evaluation does), and another image builds new ones.
+#[test]
+fn evaluate_cached_keeps_the_colour_range_planes() {
+    let s = DevelopSettings { process: lightcraft_develop::Process::V36.version(), ..Default::default() };
+    let f = Frame::new(64, 48, &s, true);
+    assert!(f.color_range_grain_free);
+    let img = Rgb32f::from_fn(64, 48, |x, y| if (x / 3 + y) % 2 == 0 { [0.1, 0.2, 0.4] } else { [0.12, 0.2, 0.35] });
+    let log_l = Plane::new(64, 48);
+    let range = |refine| {
+        let shape = MaskShape::ColorRange { samples: vec![[0.55, -0.02, -0.08]], refine };
+        vec![Mask { id: 1, components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape }], ..Default::default() }]
+    };
+    // (each held, so that a new one cannot take its address)
+    let held = |c: &AlphaCache| c.range.iter().flat_map(|(_, r)| r.iter().map(|(_, _, p)| p.clone())).collect::<Vec<_>>();
+    let same = |a: &[Arc<RangePlanes>], b: &[Arc<RangePlanes>]| a.len() == b.len() && a.iter().zip(b).all(|(a, b)| Arc::ptr_eq(a, b));
+    let mut cache = AlphaCache::default();
+    let keys = AlphaKeys { geo: 1, image: 2 };
+    evaluate_cached(&range(50.0), &f, (&img, &log_l), 0.0, None, keys, &mut cache);
+    let first = held(&cache);
+    assert_eq!(first.len(), 1, "one set of planes held");
+    let out = evaluate_cached(&range(30.0), &f, (&img, &log_l), 0.0, None, keys, &mut cache);
+    assert!(same(&held(&cache), &first), "a Refine change reuses the planes");
+    assert_eq!(cache.range_bytes().map(|(_, n)| n).sum::<usize>(), 64 * 48 * 16, "and counts their bytes");
+    let fresh = evaluate(&range(30.0), &f, 64, 48, &img, &log_l, 0.0, None);
+    assert_eq!(out[0].alpha.data, fresh[0].alpha.data, "and selects what a fresh evaluation does");
+    evaluate_cached(&range(30.0), &f, (&img, &log_l), 0.0, None, AlphaKeys { image: 3, ..keys }, &mut cache);
+    let other = held(&cache);
+    assert!(other.len() == 1 && !same(&other, &first), "another image builds its own planes");
+}
diff --git a/crates/pipeline/src/tests_color_range_grain.rs b/crates/pipeline/src/tests_color_range_grain.rs
index 893c1365e..10f70eb4a 100644
--- a/crates/pipeline/src/tests_color_range_grain.rs
+++ b/crates/pipeline/src/tests_color_range_grain.rs
@@ -213,3 +213,52 @@ fn colour_range_adds_no_rim_at_edges() {
         }
     }
 }
+
+/// Even textures of a clean photo (by name; colour at source pixel x, y), at about 4 to 5 window sigmas
+/// ([`crate::masks::color_range_blur`]) where a purely local grain estimate takes them for grain.
+const TEXTURES: [(&str, fn(usize, usize) -> [f32; 3]); 5] = [
+    ("stripes 8", |x, _| if (x / 4).is_multiple_of(2) { [0.02; 3] } else { [0.6; 3] }),
+    ("stripes 16", |x, _| if (x / 8).is_multiple_of(2) { [0.02; 3] } else { [0.6; 3] }),
+    ("checker 8", |x, y| if (x / 4 + y / 4).is_multiple_of(2) { [0.02; 3] } else { [0.6; 3] }),
+    ("weave 3", |x, y| if (x / 3 + y / 3).is_multiple_of(2) { [0.35, 0.03, 0.04] } else { [0.03, 0.05, 0.4] }),
+    ("foliage 2", |x, y| [[0.02, 0.06, 0.015], [0.10, 0.25, 0.05], [0.005; 3]][(uniform((((y / 2) << 20) | (x / 2)) as u64) * 3.0) as usize % 3]),
+];
+
+/// The share of the texture (left half) that a Color Range sampled on the wall (right half, the texture's mean
+/// colour) selects, under `process` at `refine`, in a `req` render.
+fn texture_selected(texture: fn(usize, usize) -> [f32; 3], process: Process, refine: f64, req: RenderRequest) -> f64 {
+    let n = (W / 2 * H) as f32;
+    let mut wall = [0f32; 3];
+    for y in 0..H {
+        for x in 0..W / 2 {
+            let c = texture(x, y);
+            (0..3).for_each(|k| wall[k] += c[k] / n);
+        }
+    }
+    let src = Rgb32f::from_fn(W, H, |x, y| if x < W / 2 { texture(x, y) } else { wall });
+    let mut s = with_range(process, sample_at(&src, Point::new(0.75, 0.5)));
+    if let MaskShape::ColorRange { refine: r, .. } = &mut s.masks[0].components[0].shape {
+        *r = refine;
+    }
+    let (mask, all) = mask_of(&src, &s, req);
+    share(&mask, all, |u, v| u < 0.45 && (0.05..0.95).contains(&u) && (0.05..0.95).contains(&v))
+}
+
+/// A clean, evenly textured area beside a wall of its mean colour stays out of a Color Range sampled on the wall as
+/// it did under V31, at full size and in a preview: its texture is not the photo's grain (the photo's grain level,
+/// about 0 here, bounds the local estimate). Before the bound, V36 selected up to half of each texture.
+#[test]
+fn colour_range_keeps_clean_textures_out() {
+    let cases = TEXTURES.iter().flat_map(|t| [(t, 50.0, RenderRequest::exact(W, H)), (t, 50.0, RenderRequest::fit(1280, 1280))]);
+    let extra =
+        TEXTURES.iter().filter(|(n, _)| n.starts_with("stripes 8") || n.starts_with("foliage")).map(|t| (t, 25.0, RenderRequest::exact(W, H)));
+    for ((name, texture), refine, req) in cases.chain(extra) {
+        let (old, new) = (texture_selected(*texture, Process::V31, refine, req), texture_selected(*texture, Process::V36, refine, req));
+        assert!(
+            new <= old + 0.02,
+            "{name}, Refine {refine}, {}x{}: {new:.3} of the texture selected under V36, {old:.3} under V31",
+            req.max_w,
+            req.max_h
+        );
+    }
+}
diff --git a/docs/parity-checklist.md b/docs/parity-checklist.md
index 02193d862..648b26dc9 100644
--- a/docs/parity-checklist.md
+++ b/docs/parity-checklist.md
@@ -316,7 +316,7 @@ differences and missing bindings are in [ui-parity.md](ui-parity.md#shortcuts).
 | LR-MASK-BRUSH | Brush mask | P0 | 🟡 | `cmd:tool.brush`, `cmd:mask.brushStroke` (`autoMask`), `crates/pipeline/src/masks.rs`, `crates/ui-egui/src/brush_live.rs` | size/feather/flow/density/erase; at Flow 100 a stroke's edge falls off over its Feather as one dab's does, and below it the Flow build-up is shaped by that falloff (process V16, `masks::stroke_coverage`; V1 to V15 pile overlapping soft edges up); Create New Mask starts a separate brush in paint mode; the stroke shows while the button is held with the committed stroke's dab spacing, feather and flow, so fast strokes have no gaps (#517); with the mask overlay hidden (O / the eye, or after a mask slider hid it) or a colour overlay at opacity 0 it is not tinted while painting either, so dodging and burning is judged on the photo, and its effect shows once the stroke is committed (#2549); coverage builds up by passes, not hold time (holding the brush still adds nothing, live or committed, #518); from process V15 Flow is the coverage a stroke adds per brush radius travelled, as in Lightroom Classic (a stroke's centre: 44 % at Flow 25, 75 % at 50; measured in Lightroom 41 % and 76 %), whatever the drag speed; oversized path segments skip intermediate dabs instead of allocating a million samples; Auto Mask: dabs weighted by similarity to the colour under the dab centre, refined by a guided filter on luminance (CPU + GPU); ⇧-click draws a straight stroke from where the last stroke ended (`connect`), tapering size, feather and flow from that stroke's values when they changed; no A/B brushes; pen pressure (Brush ▸ Pen Pressure, on by default; `pressure` per point in `mask.brushStroke`) scales each dab's size (a tenth to all of it) and flow, live and committed alike, where winit reports a pen force (Windows; not macOS / Linux tablets yet); no tilt |
 | LR-MASK-LINEAR | Linear gradient | P0 | ✅ | `cmd:tool.linear`, `cmd:mask.update`, `crates/pipeline/src/mask_space.rs` | gradients, brushes and AI selections stay on the photo's content when lens corrections, Upright, Transform or Rotate Left / Right change (`Mask.on_photo`; CPU and GPU); a pointer pick (Create New Mask tile, a mask's Add / Subtract / Intersect menu) draws it by dragging on the photo (⇧ keeps it horizontal or vertical, ⌥ draws out both ways), one undo step; by keyboard, L and `cmd:tool.linear` place it at once, and `{"draw": true, "op"?}` picks it for drawing (`crates/ui-egui/src/tests/masking.rs`) |
 | LR-MASK-RADIAL | Radial gradient | P0 | ✅ | `cmd:tool.radial`, `cmd:mask.update`, `crates/ui-egui/src/panels/detail.rs` | drag the selected ellipse's body or centre pin to move; edge grips resize, outer grip rotates; rotated and compound radial components, hidden pins, outside hit rejection and one-step undo tested; a pointer pick draws it by dragging on the photo, centred on the press (⇧ a circle, ⌥ from a corner), one undo step; by keyboard, R and `cmd:tool.radial` place it at once, and `{"draw": true, "op"?}` picks it for drawing |
-| LR-MASK-COLORRANGE | Colour range | P1 | ✅ | `cmd:mask.add` (`colorRange`), `cmd:mask.sampleColor`, `cmd:mask.update`, `crates/pipeline/src/lib.rs` (`color_range_sample`) | Color tile → click the photo to sample, or drag over an area to sample its colours (`color_range_sample_area`, up to 8 per drag; ⇧ adds, up to 64; samples taken in the space the mask compares in, respecting section eyes and the requested HDR/SDR rendition), Pick button, Refine slider; at most 64 samples (`MAX_COLOR_RANGE_SAMPLES`, render cost is pixels × samples) however the mask arrives: `mask.add` / `mask.update`, a sidecar's `lc:settings`, a preset, `develop.merge`, `render --settings` or the catalog and history keep the first 64 (issue #2556). From process V36 each pixel counts as it is or without its grain (an adaptive filter that does not cross lines or edges, `masks::RangePlanes`), whichever is nearer to a sample, so a preview, 1:1 and an export of a grainy photo select the same areas, and a clean photo selects what it did (`masks::color_range_grain_free`, #6693) |
+| LR-MASK-COLORRANGE | Colour range | P1 | ✅ | `cmd:mask.add` (`colorRange`), `cmd:mask.sampleColor`, `cmd:mask.update`, `crates/pipeline/src/lib.rs` (`color_range_sample`) | Color tile → click the photo to sample, or drag over an area to sample its colours (`color_range_sample_area`, up to 8 per drag; ⇧ adds, up to 64; samples taken in the space the mask compares in, respecting section eyes and the requested HDR/SDR rendition), Pick button, Refine slider; at most 64 samples (`MAX_COLOR_RANGE_SAMPLES`, render cost is pixels × samples) however the mask arrives: `mask.add` / `mask.update`, a sidecar's `lc:settings`, a preset, `develop.merge`, `render --settings` or the catalog and history keep the first 64 (issue #2556). From process V36 each pixel counts as it is or without its grain (an adaptive filter that does not cross lines or edges and takes no more variance for grain than the photo's own grain level, `masks::RangePlanes`), whichever is nearer to a sample, so a preview, 1:1 and an export of a grainy photo select the same areas, and a clean photo with flat areas, its even textures included, selects what it did (`masks::color_range_grain_free`, #6693) |
 | LR-MASK-LUMRANGE | Luminance range | P1 | ✅ | `cmd:mask.add` (`luminanceRange`), `cmd:mask.update`, `crates/ui-egui/src/panels/masking.rs` (`range_controls`) | range bar with two handles (the pressed endpoint stays selected through fast/crossing drags; one undo step per drag), Smoothness, Show Luminance Map (B&W photo with the range tinted) |
 | LR-MASK-DEPTHRANGE | Depth range | P2 | ⬜ | | shape exists, needs depth data |
 | LR-MASK-COMBINE | Add / subtract / intersect | P0 | ✅ | `cmd:mask.addComponent`, `cmd:tool.brush` | Add/Subtract > Brush creates a component with the chosen operation; Erase removes paint within that brush component |
diff --git a/docs/process-versions.md b/docs/process-versions.md
index a31c65123..e8fc3b5dd 100644
--- a/docs/process-versions.md
+++ b/docs/process-versions.md
@@ -39,7 +39,7 @@ stronger Light sliders, issue #196) without changing a single photo someone has
 | **V30** | V28 with a gentler Dehaze slider. Positive values protect shadows near bright edges. Negative values add haze without lifting pure black (#1237). |
 | **V31** | V30 plus even global Blacks steps on raws (#1371). Global Blacks on a raw outside the ProRAW chain, with its own camera curve, the fitted default curve (V18) or the generic curve, is one operator after the tone map and Contrast, before the curve stage's Whites (`light_v3::linear_blacks`): V4's fitted Blacks displacements, scaled in proportion to the slider directly in sRGB-encoded ProPhoto instead of through the fitted amount law, so each quarter of travel moves the shadows by about the same step. Negative drops are capped at 0.16 before scaling, with the same drop at the first two knots, so the black point advances by about ten 8-bit levels per quarter. On the generic curve Blacks leaves the tone map (`finish::base_tone`); Contrast stays where it was on every curve. CPU and GPU share the table through `FinishParams::light`. Masked Blacks, rendered images and the ProRAW chain render as on V30. |
 | **V32** to **V35** *(none)* | Reserved by open pull requests. A photo saved with any of them renders as V31. |
-| **V36** (the latest) | V31 plus Color Range masks that select the same areas of a grainy photo at every output size (#6693). A sample is the mean of a small render, where grain has averaged out, and V1 to V31 compare each output pixel with it alone: the larger the output, the less a pixel is averaged and the more of a grainy area leaves the tolerance, so a flat area came out speckled at 1:1 and an export selected as little as half of what the preview showed. From V36 a pixel counts as it is or without its grain, whichever is nearer to a sample (`masks::color_range_grain_free`). The pixel without its grain comes from an adaptive filter of the selection-space OkLab that does not cross structure (`masks::RangePlanes`): Gaussian windows with a sigma of 3 px per 2560 px of the photo's long edge (`masks::color_range_blur`, so they follow the photo, not the output size or the crop) give each pixel's local mean and variance; the grain's variance is the least of the pixel's window and the windows 3 sigmas left, right, above and below it, which a line or an edge through the pixel hardly reaches; and the pixel moves towards its window's mean by the share of that window's variance that is grain. Where nothing but grain varies, a pixel takes the mean; on a line, a letter or the rim of an edge, and anywhere on a clean photo, it stays itself. So a clean photo selects what it did under V31 (fine lines of other colours inside the selected one and the rim beside a near colour stay out, at every size), a grainy one selects its flat areas at every size, and lines that stand out of the grain stay out of it. In very heavy grain (half the luminance or more, with pixels clipped to black) some pixels still fall outside the tolerance at full size. Nothing is selected less than under V31. A render builds the planes once and shares them across its Color Ranges (`masks::RangeMemo`; the GPU likewise). CPU (`masks::shape_alpha_with`) and GPU (`mask.wgsl` `select_lab` and kind 3) take the same planes. Other masks are unchanged. |
+| **V36** (the latest) | V31 plus Color Range masks that select the same areas of a grainy photo at every output size (#6693). A sample is the mean of a small render, where grain has averaged out, and V1 to V31 compare each output pixel with it alone: the larger the output, the less a pixel is averaged and the more of a grainy area leaves the tolerance, so a flat area came out speckled at 1:1 and an export selected as little as half of what the preview showed. From V36 a pixel counts as it is or without its grain, whichever is nearer to a sample (`masks::color_range_grain_free`). The pixel without its grain comes from an adaptive filter of the selection-space OkLab that does not cross structure (`masks::RangePlanes`): Gaussian windows with a sigma of 3 px per 2560 px of the photo's long edge (`masks::color_range_blur`, so they follow the photo, not the output size or the crop) give each pixel's local mean and variance; the grain's variance is the least of the pixel's window, the windows 3 sigmas left, right, above and below it, which a line or an edge through the pixel hardly reaches, and the photo's own grain level; and the pixel moves towards its window's mean by the share of that window's variance that is grain. The grain level (`masks::RangePlanes::level`) is 4 times the variance that a quarter of the windows on a fixed 64 by 64 grid of the rendered frame stay below: grain covers a whole photo, so its flattest windows hold the grain and little else, while a clean photo has flat areas and a level of about 0. Where nothing but grain varies, a pixel takes the mean; on a line, a letter or the rim of an edge, in an even texture (stripes, a weave, foliage) that varies more than the grain does, and anywhere on a clean photo with flat areas, it stays itself. So a clean photo selects what it did under V31 (fine lines and textures of other colours inside or beside the selected one and the rim beside a near colour stay out, at every size), a grainy one selects its flat areas at every size, and lines that stand out of the grain stay out of it. A clean photo that is textured almost all over (more than three quarters of it) takes its texture for grain, as does a zoomed view of such a part when it is rendered alone; a photo whose grain is much stronger in its shadows than anywhere else (more than 4 times the variance of its flattest quarter) keeps some of the per-pixel speckle there. In very heavy grain (half the luminance or more, with pixels clipped to black) some pixels still fall outside the tolerance at full size. Nothing is selected less than under V31. A render builds the planes and the level once and shares them across its Color Ranges (`masks::RangeMemo`; the GPU likewise), and the CPU keeps them with the cached mask alphas for the next render of the same frame and image (`masks::AlphaCache`), so a Refine drag or a new sample does not rebuild them. CPU (`masks::shape_alpha_with`) and GPU (`mask.wgsl` `select_lab`, `range_level` and kind 3) take the same planes and bin the level the same way. Other masks are unchanged. |
 
 ### V30 — Dehaze
 
diff --git a/docs/whats-new.md b/docs/whats-new.md
index bad395d5f..5f88da795 100644
--- a/docs/whats-new.md
+++ b/docs/whats-new.md
@@ -7,7 +7,8 @@
   1:1, and an export selects what the preview shows instead of as little as half of it (#6693). This is rendering
   process 36: photos you already edited keep their look until you choose Photo ▸ Update to Current Process. After
   the update, a Color Range on a grainy photo selects more of its flat areas, mostly at full size; fine lines and
-  edges of other colours stay out, and on a clean photo it selects what it did.
+  edges of other colours stay out, and on a clean photo, even textures such as stripes, fabric or foliage included,
+  it selects what it did.
 
 ### Move Files to Trash in the app
 - On macOS and other Unix systems, choose **Photo ▸ Move Files to Trash…** or use a photo's grid menu. The app asks
```
