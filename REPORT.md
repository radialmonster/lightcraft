# 6852 round 2: SDR-only profile tone in HDR, settling the review of claude/6852-fix

Fix branch: claude/6852-r2, head 354adbd8664f2d381fe28ca1b5f1a94ed956594c, one commit on upstream/main
47d9fef1ba0863ad34ed246e7f08b36e9cc82767. Replaces claude/6852-fix (3b8c4ccc7). Fixes #6852.

## Recheck
Upstream/main moved one merge (#6660, map docking) since the first round; nothing in the render path. No open or
closed PR covers #6852 besides the earlier branch.

## Root cause (unchanged from round 1)
`profiles::resolve` adds the look's sliders and curves to the photo's settings before any stage runs, so no stage can
tell the look's tone from the photo's. Two evaluations of the finish are needed; nothing simpler is right (a
single-stage limit can't separate Exposure, local Highlights/Shadows and curves). What round 2 changes is the rule
and the cost.

## How each review finding is settled
1. Plateau for brightening looks. The merge is now `with · s(m)/m + rest · (1 − s(m')/m')` along each render's
   colour ray, where `s` is identity up to 0.75 and then eases towards 1 with slope 1 at the knee
   (`sdr_headroom::soft_white`). It is nondecreasing in both renders, strictly where either rises, C1: no plateau,
   no step, no kink, whether the look darkens or brightens. Hue is a nonnegative mix of the two renders. Below 0.75
   it is the whole look exactly; far above SDR white it tends to the photo's own render.
2. Cost. `sdr_headroom::headroom_plan` makes the second plan; `prepare_cpu` prepares both from one linear image
   (sampling, WB, spots, NR, lens blur once; planes and mask alphas reused through copies of the plan's caches, so a
   view's stage cache keeps the first plan's). Two `finish_deep` calls, the second merged into the first's samples
   in place; `Rendered::from_deep` (8-bit companion, histogram) runs once. GPU: the same in `render::render` (second
   `prepare`/`masks` over the same `lin`, a factored `finish_pass`, readback merged into the first's samples), and
   the banded path finishes each band twice from `prepare_for_finishes` and merges per band. A second plan whose
   early stages differ (never seen) is prepared on its own on the CPU and declined by the GPU. GPU failure now falls
   back to one CPU render with two finishes, not four renders.
3. Vignette. The second finish uses the original `SourceInfo` and the first plan's `profile_look_applied`, so the
   photo's vignette rule (`finish.rs` `Vig::keep_headroom`) is decided once for the profile, as released code does.
4. Slope break: gone with the C1 knee (finding 1).
5. Process docs: parity-checklist LRC-DEV-PROCESS row and revision line added; process-versions.md row, a V38
   section (rule, cost) and revision line.
Nits: the four-render fallback is gone; `with_look` still clones the map of Arcs (cheap, kept: it is only used to
resolve the second plan); the alpha is not cloned any more (no second `Rendered`).

Process 38 (32 to 37 render as 31).

## Time and memory (measured)
CPU, 6000×4000 synthetic HDR ramp, F32Hdr render, 4 cores, release build, SDR-only look Exposure −1 and Highlights
−30, photo with luminance NR 20 and Clarity 20: process 31 3.7 s, process 38 5.0 s (+1.2 s: the second finish and
the merge); peak RSS 1477 MB on both (the prepare stage stays the peak). Same without NR and Clarity: 3.1 s to 4.2 s,
peak 1191 MB to 1254 MB. LIGHTCRAFT_PROFILE stages: prepare 724 ms to 740 ms (the second plan's planes and masks),
finish 1.0 s to 2.1 s. The extra memory at the merge is the second finish's samples, 12 B/px (288 MB at 24 MP), freed
after it. GPU: one more finish dispatch and readback over the same prepared buffers, plus 12 B/px of host memory for
the second readback (one band's worth on the banded path); not timed on real hardware (only a software adapter here).
Renders that don't qualify (SDR, previews, HDR-capable profiles, no tone in the look, processes before 38) are not
touched: one plan, one finish.

## Saved edits
Photos saved before keep their process and look (V31 or earlier); Update to Current Process moves them to 38. This
is why the change is a process (docs/process-versions.md convention); What's New says so.

## Tests
- pipeline `tests_hdr::an_sdr_only_looks_tone_leaves_the_hdr_headroom_to_the_photo`: tinted ramp to far above SDR
  white; looks Exposure ±1, Whites ±60, Contrast ±60, a curve up and down, at 100 % and 50 %. Asserts: below 0.7 equal
  to V31; every step brighter where both renders brighten (no plateau); no step larger than the two renders' steps
  together; blue/red ratio between the two renders' (no hue shift); brightest pixel nearer the photo's own than V31;
  HDR-capable profile and SDR render equal to V31.
  Fails without the change (no split): "Exposure -1 at 100 %: the brightest 6.19, photo 8, V31 6.19".
  Fails with round 1's hard split: "Exposure +1 at 100 %, x 58: flat where both renders brighten (0; 0.066, 0.014)".
- pipeline `tests_hdr::the_photos_vignette_keeps_the_headroom_whatever_else_an_sdr_only_look_holds`: photo vignette
  −100, SDR-only look Exposure −0.5 alone and with Vibrance; V31 and V38 keep the corner's headroom the same way.
  Passes on main (released behaviour); fails with round 1's rule (finishing the second render with the swapped
  profile): "V38: one rule: 0.99999964 vs 5.1777062".
- pipeline `sdr_headroom::tests::the_merge_rises_with_both_renders_through_sdr_white`: the merge alone, gains 0.5 to 2.
- gpu `equivalence::hdr_float_render_matches`: SDR-only looks darkening, brightening, flatter, Highlights/Shadows at
  100 % and 50 %, CPU/GPU parity, and the darkening one brighter than V31 on the GPU.
  `equivalence::storage_bands_match_the_cpu_and_each_other`: a banded HDR render with an SDR-only tone look.
  Ran on the lavapipe software adapter (LIGHTCRAFT_GPU_ALLOW_SOFTWARE=1): all match (mean ≤ 0.0002, max ≤ 0.005
  steps). With the GPU merge removed, both fail (mean 37 to 40 steps).

## Checks
Ran (RUST_TEST_THREADS=2): cargo fmt --all --check; clippy -D warnings --all-targets on lightcraft-develop,
lightcraft-pipeline, lightcraft-gpu (clean); lib tests develop 103 ok, pipeline 640 ok (3 ignored), gpu 75 ok
(8 ignored); gpu integration suite on lavapipe 61 ok (2 ignored); engine lib tests filtered on process and
thumbnail_hash 48 ok; cargo xtask wasm ok (after installing the wasm32 target); cargo xtask parity ok.
Not run: full cargo xtask ci or ci --quick; engine and ui-egui full suites; layers, assets, roots (no files they
check changed); GPU on real hardware; Windows and macOS.

## Follow-ups
- `Look::without_tone` counts Effects (Clarity, Dehaze, Texture) as not tone; a maintainer may want them in the
  tone set (one `matches!` line in profiles.rs).
- Not a bug: `Rendered::from_deep` (crates/pipeline/src/output.rs) takes about 1.2 s of a 24 MP float render for the
  8-bit companion and histogram, more than a finish; an export that only writes the float samples could skip it.

## Draft PR
Title: Keep the HDR headroom from an SDR-only profile's tone settings (process 38)

Body:
An imported profile marked as made for standard dynamic range only already keeps its colour table and its vignette
below SDR white in an HDR render. Its Light and Tone Curve settings, though, were added to the photo's own and acted
on the whole HDR range: a look with Exposure -1 also took a stop off the highlights above SDR white.

From process 38, an HDR render of such a photo is planned twice, with the profile's whole look and with the look's
tone left out (`profiles::Look::without_tone`). Both plans share everything before the finish, so the photo is
prepared once and finished twice, and the second finish is merged into the first's samples in place
(`lightcraft_pipeline::sdr_headroom`). Per pixel, along each render's colour ray, the whole-look render is eased below
SDR white and the other render adds its part above it. Below 0.75 the result is the whole look exactly; far above SDR
white it tends to the photo's own render; in between it rises with both renders with a continuous slope, so there is
no plateau, step or kink at SDR white whether the look darkens or brightens, and each colour stays between the two
renders'. The second finish uses the same source facts, so the photo's own vignette keeps the headroom as before,
whatever else the look holds.

The CPU and GPU renderers (banded GPU renders too) share the plan and the merge, so HDR exports with and without a
gain map, the HDR histogram and Visualize HDR agree. SDR renders, previews, profiles that support HDR, looks without
tone and earlier processes render as before, once. Processes 32 to 37 are reserved by open pull requests and render as
31. Saved photos keep their look until Update to Current Process.

Cost, only for an affected HDR render: one more finish and its plan. Measured on a 24 MP float render (4 cores): 3.7 s
on process 31, 5.0 s on 38, peak memory 1477 MB on both with noise reduction on (1191 MB to 1254 MB without). The
second finish's samples (12 bytes per pixel) are held only until the merge. On the GPU: one more finish dispatch and
readback over the same prepared buffers (not timed on hardware).

Tests: pipeline tests for darkening and brightening looks (Exposure, Whites, Contrast, a curve, at 100 % and 50 %)
check that the result matches the whole look below SDR white, rises at every step without a plateau or step, keeps
its colour between the two renders and leaves the brightest pixels near the photo's own; another checks the photo's
vignette rule with and without other look settings. GPU parity cases in `hdr_float_render_matches` and the banded
test. Ran fmt, clippy -D warnings on develop, pipeline and gpu, their lib tests, the gpu integration tests on a
software adapter, engine process tests, the wasm check and the parity check. Not run: the full CI, GPU tests on real
hardware, Windows and macOS.

Fixes #6852

## Diff
```diff
diff --git a/crates/develop/src/settings.rs b/crates/develop/src/settings.rs
index 5a9825616..c121b2f58 100644
--- a/crates/develop/src/settings.rs
+++ b/crates/develop/src/settings.rs
@@ -163,13 +163,17 @@ pub enum Process {
     /// Contrast that scales the fitted Blacks displacements in proportion to the slider
     /// (`lightcraft_pipeline::light_v3`, issue #1371); V1 to V30 keep their Blacks.
     V31,
+    /// V31, with an imported profile made for SDR only applying its Light and Tone Curve settings up to SDR white in
+    /// an HDR render and leaving the headroom above it as the photo's own settings make it (issue #6852). Processes 32
+    /// to 37 are reserved by open pull requests and render as V31 in this build.
+    V38,
 }
 
 impl Process {
     /// Every process, oldest first (`ProcessVersion(9)` names none and renders as V8; 11 and 12 name none and
     /// render as V10; 20 and 21 name none and render as V19; 25 names none and renders as V24; 27 names none and
-    /// renders as V26; 29 names none and renders as V28).
-    pub const ALL: [Process; 23] = [
+    /// renders as V26; 29 names none and renders as V28; 32 to 37 name none and render as V31).
+    pub const ALL: [Process; 24] = [
         Process::V1,
         Process::V2,
         Process::V3,
@@ -193,8 +197,9 @@ impl Process {
         Process::V28,
         Process::V30,
         Process::V31,
+        Process::V38,
     ];
-    pub const LATEST: Process = Process::V31;
+    pub const LATEST: Process = Process::V38;
 
     pub const fn version(self) -> ProcessVersion {
         match self {
@@ -221,6 +226,7 @@ impl Process {
             Process::V28 => ProcessVersion(28),
             Process::V30 => ProcessVersion(30),
             Process::V31 => ProcessVersion(31),
+            Process::V38 => ProcessVersion(38),
         }
     }
 }
diff --git a/crates/gpu/src/render.rs b/crates/gpu/src/render.rs
index 289a2ebba..395e4db4e 100644
--- a/crates/gpu/src/render.rs
+++ b/crates/gpu/src/render.rs
@@ -941,6 +941,13 @@ pub(crate) fn render(
         *declined = true;
         return None;
     }
+    // an HDR render through a profile made for SDR only is finished twice, with and without its look's tone, over one
+    // preparation (`lightcraft_pipeline::sdr_headroom`); a second plan whose earlier stages differ is the CPU's
+    let rest = lightcraft_pipeline::sdr_headroom::headroom_plan(src, info, s, req, &plan);
+    if rest.as_ref().is_some_and(|r| (r.geo, r.lin_key) != (plan.geo, plan.lin_key)) {
+        *declined = true;
+        return None;
+    }
     let Some(n) = w.checked_mul(h).filter(|n| n.checked_mul(12).is_some()) else {
         fail(FailKind::Limit, format!("{w}×{h} output is too large"));
         return None;
@@ -970,7 +977,7 @@ pub(crate) fn render(
             fail(FailKind::Limit, format!("{w}×{h} render exceeds the device's {} MiB storage-buffer limit", gpu.limit() >> 20));
             return None;
         }
-        return banded(gpu, src, info, &plan, req, rows.min((BAND_PIXELS / w).max(1)), fault).map(Output::Image);
+        return banded(gpu, src, info, (&plan, rest.as_ref()), req, rows.min((BAND_PIXELS / w).max(1)), fault).map(Output::Image);
     }
     let s = &*plan.settings;
     let cached = stages.and_then(|c| c.get(src, plan.geo));
@@ -1035,6 +1042,16 @@ pub(crate) fn render(
     // 4. masks
     let (masks, terms) = masks(&mut cx, &lin, &prep, &plan, &mut host, alphas.as_mut());
     lap("masks", &mut t, &mut cx);
+    // the same for the second plan, from the same linear image (on copies: a view's stages keep the first plan's)
+    let rest = rest.map(|r| {
+        let (mut planes, mut alphas) = (planes.clone(), alphas.clone());
+        let mut prep = prepare(&mut cx, &lin, &r, req, &mut planes);
+        if let Some(a) = r.fixed_air {
+            prep.air = a;
+        }
+        let (masks, terms) = self::masks(&mut cx, &lin, &prep, &r, &mut host, alphas.as_mut());
+        (r, prep, masks, terms)
+    });
     // A concurrent view must not reuse these stages before finish verifies their workgroup count.
     let verified = |output| {
         if let Some((cache, alphas)) = stages.zip(alphas)
@@ -1055,48 +1072,25 @@ pub(crate) fn render(
     };
 
     // 5. per-pixel stage
-    let present = Present {
-        clarity: prep.clarity.is_some(),
-        texture: prep.texture.is_some(),
-        sharpen: prep.sharpen.is_some(),
-        dark: prep.dark.is_some(),
-        chroma: masks.is_some() && prep.chroma.is_some(),
-    };
-    let mut finish = Finish::new(&mut cx, &plan, info, req, prep.air, &terms, &present)?;
-    let haze = plan.haze.as_ref().map(|map| {
-        let upload = || upload_haze(gpu, map);
-        stages.map_or_else(|| Arc::new(upload()), |cache| cache.haze(map, upload))
-    });
-    // the finish kernel's `tex` binding: the texture plane, then the sharpening plane (one binding
-    // for both keeps the kernel within the storage-buffer count every supported device has)
-    let tex_buf: Option<Arc<Buf>> = match (&prep.texture, &prep.sharpen) {
-        (Some(t), Some(sh)) => {
-            let both = gpu.buffer(2 * n);
-            cx.copy_into(t, &both, 0);
-            cx.copy_into(sh, &both, n);
-            Some(Arc::new(both))
-        }
-        (Some(b), None) | (None, Some(b)) => Some(b.clone()),
-        (None, None) => None,
-    };
-
-    let inputs = FinishInputs {
-        lin: &lin,
-        log_l: &prep.log_l,
-        base: &prep.base,
-        clarity: prep.clarity.as_deref(),
-        tex: tex_buf.as_deref(),
-        dark: haze.as_deref().or(prep.dark.as_deref()),
-        masks: masks.as_ref(),
-    };
-    let out = finish.dispatch(&mut cx, &inputs, 0..h, fault)?;
-    if finish.deep {
-        let samples = if req.depth == OutputDepth::U16 {
+    let pass = Pass { plan: &plan, prep: &prep, masks: masks.as_ref(), terms: &terms };
+    let (out, deep) = finish_pass(&mut cx, pass, &lin, info, req, stages, fault)?;
+    if deep {
+        let mut samples = if req.depth == OutputDepth::U16 {
             DeepSamples::U16(read_u16_samples(&mut cx, &out, n, None)?)
         } else {
             let words = read_sample_words(&mut cx, &out, n, None)?;
             DeepSamples::F32(words.map(f32::from_bits).collect())
         };
+        if let Some((r, prep, masks, terms)) = &rest {
+            // the second finish, merged into the first's samples
+            drop(out);
+            let pass = Pass { plan: r, prep, masks: masks.as_ref(), terms };
+            let (other, _) = finish_pass(&mut cx, pass, &lin, info, req, stages, fault)?;
+            let other: Vec<f32> = read_sample_words(&mut cx, &other, n, None)?.map(f32::from_bits).collect();
+            if let DeepSamples::F32(a) = &mut samples {
+                lightcraft_pipeline::sdr_headroom::keep_headroom(a, &other);
+            }
+        }
         let rendered = deep_output(samples, &plan, req);
         lap("finish + readback (deep)", &mut t, &mut cx);
         return rendered.map(Output::Image).map(verified);
@@ -1161,6 +1155,65 @@ pub(crate) fn render(
     Some(verified(Output::Image(Rendered { image, histogram, deep: None, alpha: None })))
 }
 
+/// What one finish of a render reads besides the linear image: its plan, prepared planes and masks.
+struct Pass<'a> {
+    plan: &'a Plan<'a>,
+    prep: &'a Prep,
+    masks: Option<&'a Buf>,
+    terms: &'a [[f32; MASK_TERMS]],
+}
+
+/// The per-pixel stage of a [`Pass`] over the linear image `lin`: the finished output, and whether it holds deep
+/// samples.
+fn finish_pass(
+    cx: &mut Cx<'_>,
+    pass: Pass<'_>,
+    lin: &Buf,
+    info: &SourceInfo,
+    req: &RenderRequest,
+    stages: Option<&GpuStages>,
+    fault: Option<crate::Fault>,
+) -> Option<(Buf, bool)> {
+    let Pass { plan, prep, masks, terms } = pass;
+    let gpu = cx.gpu;
+    let n = plan.w * plan.h;
+    let present = Present {
+        clarity: prep.clarity.is_some(),
+        texture: prep.texture.is_some(),
+        sharpen: prep.sharpen.is_some(),
+        dark: prep.dark.is_some(),
+        chroma: masks.is_some() && prep.chroma.is_some(),
+    };
+    let mut finish = Finish::new(cx, plan, info, req, prep.air, terms, &present)?;
+    let haze = plan.haze.as_ref().map(|map| {
+        let upload = || upload_haze(gpu, map);
+        stages.map_or_else(|| Arc::new(upload()), |cache| cache.haze(map, upload))
+    });
+    // the finish kernel's `tex` binding: the texture plane, then the sharpening plane (one binding
+    // for both keeps the kernel within the storage-buffer count every supported device has)
+    let tex_buf: Option<Arc<Buf>> = match (&prep.texture, &prep.sharpen) {
+        (Some(t), Some(sh)) => {
+            let both = gpu.buffer(2 * n);
+            cx.copy_into(t, &both, 0);
+            cx.copy_into(sh, &both, n);
+            Some(Arc::new(both))
+        }
+        (Some(b), None) | (None, Some(b)) => Some(b.clone()),
+        (None, None) => None,
+    };
+    let inputs = FinishInputs {
+        lin,
+        log_l: &prep.log_l,
+        base: &prep.base,
+        clarity: prep.clarity.as_deref(),
+        tex: tex_buf.as_deref(),
+        dark: haze.as_deref().or(prep.dark.as_deref()),
+        masks,
+    };
+    let out = finish.dispatch(cx, &inputs, 0..plan.h, fault)?;
+    Some((out, finish.deep))
+}
+
 // The output was cleared. A missing marker means a driver silently dropped
 // work (#78). Reject the whole render as soon as one band fails.
 fn read_pixels(cx: &mut Cx<'_>, out: &Buf, n: usize, band: Option<Band>) -> Option<Vec<[u8; 4]>> {
@@ -1401,7 +1454,7 @@ fn banded(
     gpu: &Gpu,
     src: &Rgb32f,
     info: &SourceInfo,
-    plan: &Plan<'_>,
+    (plan, rest): (&Plan<'_>, Option<&Plan<'_>>),
     req: &RenderRequest,
     rows: usize,
     fault: Option<crate::Fault>,
@@ -1411,47 +1464,31 @@ fn banded(
     // The mask terms and optional planes are known before evaluating any
     // pixels. Bind the actual tables once so a device limit rejects this
     // path before the CPU has run noise reduction and the other filters.
-    let terms: Vec<_> = lightcraft_pipeline::masks::evaluated(&plan.settings.masks, &plan.frame, w, h).map(|m| mask_terms(&m.adjust)).collect();
-    let planes = local::plane_sigmas(&plan.settings, plan.px_per_long, plan.native_long as f64, req.quality, plan.lr_tone);
-    let present = Present {
-        clarity: planes.clarity.is_some(),
-        texture: planes.texture.is_some(),
-        sharpen: planes.sharpen.is_some(),
-        dark: planes.dark.is_some(),
-        chroma: !terms.is_empty() && planes.chroma.is_some(),
+    let mut first = BandFinish::new(&mut cx, plan, info, req)?;
+    // (an HDR render through a profile made for SDR only: a second finish of each band, without the look's tone)
+    let mut second = match rest {
+        Some(r) => Some(BandFinish::new(&mut cx, r, info, req)?),
+        None => None,
     };
-    let mut finish = Finish::new(&mut cx, plan, info, req, 0., &terms, &present)?;
-    let haze = plan.haze.as_deref().map(|map| upload_haze(gpu, map));
     if crate::ctx::failed() {
         return None;
     }
     #[cfg(test)]
     BAND_PREPARATIONS.set(BAND_PREPARATIONS.get() + 1);
-    let p = lightcraft_pipeline::prepare_for_finish(src, info, plan, req);
-    // Only airlight depends on the prepared photo. Use the gain resolved
-    // by FinishParams, including any changes from the selected profile.
-    let gain = f32::from_bits(finish.params[crate::params::index("GAIN")?]);
-    finish.params[crate::params::index("AIR_PRE")?] = p.air.to_bits();
-    finish.params[crate::params::index("AIR")?] = (p.air * gain).to_bits();
+    let (p, rp) = lightcraft_pipeline::prepare_for_finishes(src, info, plan, rest, req);
+    first.set_air(p.air)?;
     // Allocate once. Dropping fresh uploads after each readback would fill
     // the device pool with buffers the next upload never uses.
     let cap = rows * w;
-    let lin = gpu.buffer(3 * cap);
-    let log_l = gpu.buffer(cap);
-    let base = (!Arc::ptr_eq(&p.log_l, &p.base)).then(|| gpu.buffer(cap));
-    let clarity = present.clarity.then(|| gpu.buffer(cap));
-    let dark = present.dark.then(|| gpu.buffer(cap));
-    let detail = usize::from(present.texture) + usize::from(present.sharpen);
-    let tex = (detail > 0).then(|| gpu.buffer(cap * detail));
-    let masks = (!terms.is_empty()).then(|| gpu.buffer(cap * (terms.len() + if present.chroma { 3 } else { 0 })));
-    let inputs = FinishInputs {
-        lin: &lin,
-        log_l: &log_l,
-        base: base.as_ref().unwrap_or(&log_l),
-        clarity: clarity.as_ref(),
-        tex: tex.as_ref(),
-        dark: haze.as_ref().or(dark.as_ref()),
-        masks: masks.as_ref(),
+    let first_in = BandInputs::new(gpu, cap, &p, &first);
+    let first_haze = plan.haze.as_deref().map(|map| upload_haze(gpu, map));
+    let mut second = match (second.as_mut(), rp.as_ref(), rest) {
+        (Some(f), Some(rp), Some(r)) => {
+            f.set_air(rp.air)?;
+            let inputs = BandInputs::new(gpu, cap, rp, f);
+            Some((f, rp, inputs, r.haze.as_deref().map(|map| upload_haze(gpu, map))))
+        }
+        _ => None,
     };
     let mut samples = match req.depth {
         OutputDepth::U8 => None,
@@ -1463,43 +1500,29 @@ fn banded(
         let height = rows.min(h - y);
         let range = y * w..(y + height) * w;
         let n = range.len();
-        write_band(gpu, &lin, 0, bytemuck::cast_slice(&p.img.data[range.clone()]))?;
-        write_band(gpu, &log_l, 0, &p.log_l.data[range.clone()])?;
-        if let Some(b) = &base {
-            write_band(gpu, b, 0, &p.base.data[range.clone()])?;
-        }
-        if let Some((b, plane)) = clarity.as_ref().zip(p.clarity_blur.as_ref()) {
-            write_band(gpu, b, 0, &plane.data[range.clone()])?;
-        }
-        if let Some((b, plane)) = dark.as_ref().zip(p.dark.as_ref()) {
-            write_band(gpu, b, 0, &plane.data[range.clone()])?;
-        }
-        // The last band can be shorter. The shader uses its actual pixel
-        // count as the stride of every packed plane.
-        if let Some(b) = &tex {
-            for (i, plane) in p.texture_blur.iter().chain(&p.sharpen_blur).enumerate() {
-                write_band(gpu, b, i * n, &plane.data[range.clone()])?;
-            }
-        }
-        if let Some(b) = &masks {
-            for (i, m) in p.masks.iter().enumerate() {
-                write_band(gpu, b, i * n, &m.alpha.data[range.clone()])?;
-            }
-            if let Some(c) = &p.chroma_blur {
-                write_band(gpu, b, terms.len() * n, bytemuck::cast_slice(&c.data[range]))?;
-            }
-        }
+        first_in.write(gpu, &p, range.clone())?;
         // Exercise the partial-result case on injected failures, after earlier bands succeeded.
         let last_fault = fault.filter(|_| y + height == h);
-        let out = finish.dispatch(&mut cx, &inputs, y..y + height, last_fault)?;
+        let out = first.finish.dispatch(&mut cx, &first_in.inputs(first_haze.as_ref()), y..y + height, last_fault)?;
         let band = Some(Band { y, rows: height, width: w, height: h });
         match &mut samples {
             Some(DeepSamples::U16(samples)) => samples.extend(read_u16_samples(&mut cx, &out, n, band)?),
-            Some(DeepSamples::F32(samples)) => samples.extend(read_sample_words(&mut cx, &out, n, band)?.map(f32::from_bits)),
+            Some(DeepSamples::F32(samples)) => {
+                let at = samples.len();
+                samples.extend(read_sample_words(&mut cx, &out, n, band)?.map(f32::from_bits));
+                if let Some((f, rp, inputs, haze)) = &mut second {
+                    // (read back first: the uploads below must not reach the band before its finish ran)
+                    drop(out);
+                    inputs.write(gpu, rp, range)?;
+                    let other = f.finish.dispatch(&mut cx, &inputs.inputs(haze.as_ref()), y..y + height, last_fault)?;
+                    let other: Vec<f32> = read_sample_words(&mut cx, &other, n, band)?.map(f32::from_bits).collect();
+                    lightcraft_pipeline::sdr_headroom::keep_headroom(samples.get_mut(at..)?, &other);
+                }
+            }
             None => pixels.extend(read_pixels(&mut cx, &out, n, band)?),
         }
     }
-    drop(p);
+    drop((p, rp));
     if let Some(samples) = samples {
         return deep_output(samples, plan, req);
     }
@@ -1513,6 +1536,113 @@ fn banded(
     Some(Rendered { image, histogram, deep: None, alpha: None })
 }
 
+/// The finish of one plan in a banded render ([`banded`]), set up before anything is prepared.
+struct BandFinish {
+    finish: Finish,
+    present: Present,
+    terms: usize,
+}
+
+impl BandFinish {
+    fn new(cx: &mut Cx<'_>, plan: &Plan<'_>, info: &SourceInfo, req: &RenderRequest) -> Option<Self> {
+        let terms: Vec<_> =
+            lightcraft_pipeline::masks::evaluated(&plan.settings.masks, &plan.frame, plan.w, plan.h).map(|m| mask_terms(&m.adjust)).collect();
+        let planes = local::plane_sigmas(&plan.settings, plan.px_per_long, plan.native_long as f64, req.quality, plan.lr_tone);
+        let present = Present {
+            clarity: planes.clarity.is_some(),
+            texture: planes.texture.is_some(),
+            sharpen: planes.sharpen.is_some(),
+            dark: planes.dark.is_some(),
+            chroma: !terms.is_empty() && planes.chroma.is_some(),
+        };
+        let finish = Finish::new(cx, plan, info, req, 0., &terms, &present)?;
+        Some(BandFinish { finish, present, terms: terms.len() })
+    }
+
+    /// Only airlight depends on the prepared photo. Use the gain resolved
+    /// by FinishParams, including any changes from the selected profile.
+    fn set_air(&mut self, air: f32) -> Option<()> {
+        let params = &mut self.finish.params;
+        let gain = f32::from_bits(*params.get(crate::params::index("GAIN")?)?);
+        *params.get_mut(crate::params::index("AIR_PRE")?)? = air.to_bits();
+        *params.get_mut(crate::params::index("AIR")?)? = (air * gain).to_bits();
+        Some(())
+    }
+}
+
+/// The band-sized device buffers a [`BandFinish`] reads, filled band by band from its prepared photo.
+struct BandInputs {
+    lin: Buf,
+    log_l: Buf,
+    base: Option<Buf>,
+    clarity: Option<Buf>,
+    dark: Option<Buf>,
+    tex: Option<Buf>,
+    masks: Option<Buf>,
+    terms: usize,
+}
+
+impl BandInputs {
+    fn new(gpu: &Gpu, cap: usize, p: &lightcraft_pipeline::Prepared, f: &BandFinish) -> Self {
+        let present = &f.present;
+        let detail = usize::from(present.texture) + usize::from(present.sharpen);
+        BandInputs {
+            lin: gpu.buffer(3 * cap),
+            log_l: gpu.buffer(cap),
+            base: (!Arc::ptr_eq(&p.log_l, &p.base)).then(|| gpu.buffer(cap)),
+            clarity: present.clarity.then(|| gpu.buffer(cap)),
+            dark: present.dark.then(|| gpu.buffer(cap)),
+            tex: (detail > 0).then(|| gpu.buffer(cap * detail)),
+            masks: (f.terms != 0).then(|| gpu.buffer(cap * (f.terms + if present.chroma { 3 } else { 0 }))),
+            terms: f.terms,
+        }
+    }
+
+    /// Uploads the pixels `range` of `p` (one band).
+    fn write(&self, gpu: &Gpu, p: &lightcraft_pipeline::Prepared, range: std::ops::Range<usize>) -> Option<()> {
+        let n = range.len();
+        write_band(gpu, &self.lin, 0, bytemuck::cast_slice(p.img.data.get(range.clone())?))?;
+        write_band(gpu, &self.log_l, 0, p.log_l.data.get(range.clone())?)?;
+        if let Some(b) = &self.base {
+            write_band(gpu, b, 0, p.base.data.get(range.clone())?)?;
+        }
+        if let Some((b, plane)) = self.clarity.as_ref().zip(p.clarity_blur.as_ref()) {
+            write_band(gpu, b, 0, plane.data.get(range.clone())?)?;
+        }
+        if let Some((b, plane)) = self.dark.as_ref().zip(p.dark.as_ref()) {
+            write_band(gpu, b, 0, plane.data.get(range.clone())?)?;
+        }
+        // The last band can be shorter. The shader uses its actual pixel
+        // count as the stride of every packed plane.
+        if let Some(b) = &self.tex {
+            for (i, plane) in p.texture_blur.iter().chain(&p.sharpen_blur).enumerate() {
+                write_band(gpu, b, i * n, plane.data.get(range.clone())?)?;
+            }
+        }
+        if let Some(b) = &self.masks {
+            for (i, m) in p.masks.iter().enumerate() {
+                write_band(gpu, b, i * n, m.alpha.data.get(range.clone())?)?;
+            }
+            if let Some(c) = &p.chroma_blur {
+                write_band(gpu, b, self.terms * n, bytemuck::cast_slice(c.data.get(range)?))?;
+            }
+        }
+        Some(())
+    }
+
+    fn inputs<'a>(&'a self, haze: Option<&'a Buf>) -> FinishInputs<'a> {
+        FinishInputs {
+            lin: &self.lin,
+            log_l: &self.log_l,
+            base: self.base.as_ref().unwrap_or(&self.log_l),
+            clarity: self.clarity.as_ref(),
+            tex: self.tex.as_ref(),
+            dark: haze.or(self.dark.as_ref()),
+            masks: self.masks.as_ref(),
+        }
+    }
+}
+
 /// Assemble the validated samples in the requested output space.
 fn deep_output(samples: DeepSamples, plan: &Plan<'_>, req: &RenderRequest) -> Option<Rendered> {
     let (w, h) = (plan.w, plan.h);
diff --git a/crates/gpu/tests/it/equivalence.rs b/crates/gpu/tests/it/equivalence.rs
index a5abae1fc..ff7dc3124 100644
--- a/crates/gpu/tests/it/equivalence.rs
+++ b/crates/gpu/tests/it/equivalence.rs
@@ -2305,6 +2305,22 @@ fn storage_bands_match_the_cpu_and_each_other() {
             s.light.exposure = 1.5;
             inject_fault(small);
             check_hdr("banded HDR", &src, &raw, &s, &req, true);
+            // a profile made for SDR only whose look has tone of its own: each band finished twice (issue #6852)
+            let mut look = DevelopSettings::default();
+            (look.light.exposure, look.light.highlights) = (-0.7, -40.0);
+            let mut sdr_tone = raw.clone();
+            sdr_tone.profiles.set(
+                "lut:gpu-test-banded-sdr-only",
+                lightcraft_pipeline::imported::Registration {
+                    look: Some(lightcraft_pipeline::profiles::Look::new(&look, true)),
+                    sdr_only: true,
+                    ..Default::default()
+                },
+            );
+            let mut toned = s.clone();
+            (toned.profile.id, toned.profile.amount) = ("lut:gpu-test-banded-sdr-only".into(), 100.0);
+            inject_fault(small);
+            check_hdr("banded HDR SDR-only look", &src, &sdr_tone, &toned, &req, true);
         }
         let run = |limit| {
             inject_fault(limit);
@@ -2481,6 +2497,53 @@ fn hdr_float_render_matches() {
         assert!(bright_differs, "{style:?}: being made for SDR only keeps the vignetted headroom");
         check_hdr(&format!("HDR SDR-only vignette {style:?}"), &src, &sdr_only, &s, &req, true);
     }
+    // a profile made for SDR only whose look has tone of its own: from V38 the look shapes the range up to SDR white
+    // and the headroom above it is the photo's own (issue #6852), on the GPU as on the CPU, for looks that darken and
+    // looks that brighten, at 100 % and 50 %; on V31 a darkening look darkened the headroom too
+    let tone_looks: [(&str, Edit); 4] = [
+        ("darkening", |l| {
+            (l.light.exposure, l.light.contrast) = (-1.0, 20.0);
+            l.curve.master = vec![Point::new(0.0, 0.0), Point::new(0.5, 0.42), Point::new(1.0, 1.0)];
+        }),
+        ("brightening", |l| {
+            (l.light.exposure, l.light.whites) = (1.0, 40.0);
+            l.curve.master = vec![Point::new(0.0, 0.0), Point::new(0.5, 0.6), Point::new(1.0, 1.0)];
+        }),
+        ("flatter", |l| l.light.contrast = -50.0),
+        ("highlights", |l| (l.light.highlights, l.light.shadows) = (-60.0, 40.0)),
+    ];
+    for (name, set) in tone_looks {
+        let mut look = DevelopSettings::default();
+        set(&mut look);
+        let mut sdr_tone = raw.clone();
+        sdr_tone.profiles.set(
+            "lut:gpu-test-sdr-only-tone",
+            lightcraft_pipeline::imported::Registration {
+                look: Some(lightcraft_pipeline::profiles::Look::new(&look, true)),
+                sdr_only: true,
+                ..Default::default()
+            },
+        );
+        let mut s = hdr(Process::LATEST);
+        s.profile.id = "lut:gpu-test-sdr-only-tone".into();
+        for amount in [100.0, 50.0] {
+            s.profile.amount = amount;
+            check_hdr(&format!("HDR SDR-only {name} look at {amount} %"), &src, &sdr_tone, &s, &req, true);
+        }
+        if name == "darkening" {
+            let brightest = |s: &DevelopSettings| {
+                let r =
+                    lightcraft_gpu::try_render(&src, &sdr_tone, s, &RenderRequest { depth: lightcraft_pipeline::OutputDepth::F32Hdr, ..req }, None)
+                        .expect("a float render on the GPU");
+                match r.deep.map(|d| d.samples) {
+                    Some(lightcraft_pipeline::DeepSamples::F32(v)) => v.iter().copied().fold(0.0f32, f32::max),
+                    _ => panic!("float samples"),
+                }
+            };
+            let (kept, whole) = (brightest(&s), brightest(&DevelopSettings { process: Process::V31.version(), ..s.clone() }));
+            assert!(kept > whole + 1e-2, "the GPU keeps the photo's headroom from an SDR-only look's tone: {kept} vs {whole}");
+        }
+    }
     // Apple ProRAW: Lightroom's chain with the highlights lifted past white
     let proraw = SourceInfo { proraw: Some(proraw_tone()), ..raw.clone() };
     let mut s = hdr(Process::V17);
diff --git a/crates/pipeline/src/finish.rs b/crates/pipeline/src/finish.rs
index 0945b6293..4b5f1d2bc 100644
--- a/crates/pipeline/src/finish.rs
+++ b/crates/pipeline/src/finish.rs
@@ -211,6 +211,7 @@ impl GrainModel {
             | Process::V28
             | Process::V30
             | Process::V31
+            | Process::V38
                 if draft =>
             {
                 crate::crystal::CrystalGrain::draft(g, px_per_long).map(GrainModel::Crystal)
@@ -231,7 +232,8 @@ impl GrainModel {
             | Process::V26
             | Process::V28
             | Process::V30
-            | Process::V31 => crate::crystal::CrystalGrain::new(g, px_per_long).map(GrainModel::Crystal),
+            | Process::V31
+            | Process::V38 => crate::crystal::CrystalGrain::new(g, px_per_long).map(GrainModel::Crystal),
         }
     }
 }
@@ -798,14 +800,21 @@ pub fn base_tone(s: &DevelopSettings, info: &SourceInfo, peak: f32) -> ToneMap {
         // whose profile has no tone curve gets the fitted default curve (`crate::default_tone`) instead of its own.
         // V31 (issue #1371): global Blacks on a generic raw leaves the tone map for the even operator that follows it
         // (`crate::light_v3::even_blacks`), as on a camera or default curve.
-        Process::V18 | Process::V19 | Process::V22 | Process::V23 | Process::V24 | Process::V26 | Process::V28 | Process::V30 | Process::V31 => {
-            match crate::default_tone::for_source(s, info).or(info.camera_tone.filter(|_| info.raw)) {
-                Some(curve) => ToneMap::camera_rolloff_hdr(&curve, 0.0, 0.0, 0.0, peak),
-                None if crate::light_v3::even_blacks(s, info) => ToneMap::rolloff_hdr(l.contrast, 0.0, 0.0, peak),
-                None if info.raw => ToneMap::rolloff_hdr(l.contrast, 0.0, l.blacks, peak),
-                None => ToneMap::display_hdr(l.contrast, 0.0, l.blacks, peak),
-            }
-        }
+        Process::V18
+        | Process::V19
+        | Process::V22
+        | Process::V23
+        | Process::V24
+        | Process::V26
+        | Process::V28
+        | Process::V30
+        | Process::V31
+        | Process::V38 => match crate::default_tone::for_source(s, info).or(info.camera_tone.filter(|_| info.raw)) {
+            Some(curve) => ToneMap::camera_rolloff_hdr(&curve, 0.0, 0.0, 0.0, peak),
+            None if crate::light_v3::even_blacks(s, info) => ToneMap::rolloff_hdr(l.contrast, 0.0, 0.0, peak),
+            None if info.raw => ToneMap::rolloff_hdr(l.contrast, 0.0, l.blacks, peak),
+            None => ToneMap::display_hdr(l.contrast, 0.0, l.blacks, peak),
+        },
     }
 }
 
diff --git a/crates/pipeline/src/imported.rs b/crates/pipeline/src/imported.rs
index 78d5fee2e..f4f0843fc 100644
--- a/crates/pipeline/src/imported.rs
+++ b/crates/pipeline/src/imported.rs
@@ -335,6 +335,25 @@ impl ImportedProfiles {
         Arc::make_mut(&mut self.map).insert(id.to_string(), Arc::new(p));
     }
 
+    /// This snapshot with profile `id`'s look replaced by `look` (its colour table, `.cube` table, camera and SDR-only
+    /// flag kept, shared, not copied), under a fingerprint of its own. `None`: no profile `id`.
+    pub fn with_look(&self, id: &str, look: Look) -> Option<ImportedProfiles> {
+        let p = self.get(id)?;
+        let mut h = Digest::new();
+        h.str("look-replaced").u128(p.fingerprint).u64(look.fingerprint());
+        let q = ImportedProfile {
+            lut: p.lut.clone(),
+            look: Some(Arc::new(look)),
+            table: p.table.clone(),
+            camera: p.camera.clone(),
+            sdr_only: p.sdr_only,
+            fingerprint: h.finish().max(1),
+        };
+        let mut out = self.clone();
+        Arc::make_mut(&mut out.map).insert(id.to_string(), Arc::new(q));
+        Some(out)
+    }
+
     /// A catalogue of just profile `id` with `p`'s content: a render worker's snapshot for one job.
     pub fn only(id: &str, p: Arc<ImportedProfile>) -> ImportedProfiles {
         let restricted = usize::from(p.camera.is_some());
diff --git a/crates/pipeline/src/lib.rs b/crates/pipeline/src/lib.rs
index a8b49083b..55ecfdd29 100644
--- a/crates/pipeline/src/lib.rs
+++ b/crates/pipeline/src/lib.rs
@@ -70,6 +70,7 @@ pub mod output;
 pub mod profiles;
 pub mod proraw;
 pub mod redeye;
+pub mod sdr_headroom;
 pub mod spots;
 pub mod straighten;
 pub mod tone;
@@ -1051,17 +1052,33 @@ fn lap(what: &str, t: &mut Option<std::time::Instant>) {
 /// Run the whole-frame CPU stages of an existing render plan, including mask
 /// evaluation. A GPU finish can then consume arbitrary rows without halos.
 pub fn prepare_for_finish(src_img: &Rgb32f, info: &SourceInfo, plan: &Plan<'_>, req: &RenderRequest) -> Prepared {
-    prepare_cpu(&Src::Borrowed(src_img), info, plan, req, None, &mut None).0
+    prepare_cpu(&Src::Borrowed(src_img), info, plan, None, req, None, &mut None).0
 }
 
+/// [`prepare_for_finish`] for `plan` and, when there is one, the plan of the same render with an SDR-only profile's
+/// look without its tone ([`sdr_headroom::headroom_plan`]): prepared together, sharing every stage before the finish.
+pub fn prepare_for_finishes(
+    src_img: &Rgb32f,
+    info: &SourceInfo,
+    plan: &Plan<'_>,
+    rest: Option<&Plan<'_>>,
+    req: &RenderRequest,
+) -> (Prepared, Option<Prepared>) {
+    let (prep, rest, _) = prepare_cpu(&Src::Borrowed(src_img), info, plan, rest, req, None, &mut None);
+    (prep, rest)
+}
+
+/// The prepared image of `plan`, of `rest` when given (a plan of the same render with other finishing settings:
+/// [`sdr_headroom::headroom_plan`]), and the alpha.
 fn prepare_cpu(
     src: &Src<'_>,
     info: &SourceInfo,
     plan: &Plan<'_>,
+    rest: Option<&Plan<'_>>,
     req: &RenderRequest,
     cache: Option<&StageCache>,
     t: &mut Option<std::time::Instant>,
-) -> (Prepared, Option<Plane>) {
+) -> (Prepared, Option<Prepared>, Option<Plane>) {
     let src_img = src.image();
     let Plan { ref frame, w, h, px_per_long, detail_scale, geo, lin_key, .. } = *plan;
     let s = &*plan.settings;
@@ -1124,12 +1141,27 @@ fn prepare_cpu(
         Some(p) if req.quality == Quality::Draft && p.pre_nr == plan.pre_nr_key => p.for_other_nr(),
         _ => local::Planes { key: lin_key, pre_nr: plan.pre_nr_key, ..Default::default() },
     };
-    let alpha_cache = cache_target.as_ref().map(|_| &mut alphas);
+    // (a second plan reuses the masks the first evaluated, where they don't read what differs)
+    let alpha_cache = (cache_target.is_some() || rest.is_some()).then_some(&mut alphas);
     let mut prep = local::prepare(lin.clone(), plan, req.quality, &mut planes, alpha_cache);
     if let Some(a) = plan.fixed_air {
         prep.air = a;
     }
     prep.hs_range = plan.hs_range;
+    let rest = rest.map(|r| {
+        if (r.geo, r.lin_key) != (geo, lin_key) {
+            // (its earlier stages differ: prepared on its own)
+            return prepare_cpu(src, info, r, None, req, None, &mut None).0;
+        }
+        // (on copies: a stage cache keeps the first plan's planes and masks)
+        let (mut planes, mut alphas) = (planes.clone(), alphas.clone());
+        let mut p = local::prepare(lin.clone(), r, req.quality, &mut planes, Some(&mut alphas));
+        if let Some(a) = r.fixed_air {
+            p.air = a;
+        }
+        p.hs_range = r.hs_range;
+        p
+    });
     lap("prepare", t);
     if let Some((a, c, sampled)) = cache_target {
         c.put(CacheEntry {
@@ -1143,7 +1175,7 @@ fn prepare_cpu(
             masks: alphas,
         });
     }
-    (prep, alpha)
+    (prep, rest, alpha)
 }
 
 fn render_impl(
@@ -1162,7 +1194,9 @@ fn render_impl(
     let mut t = profiling().then(std::time::Instant::now);
     let src_img = src.image();
     let plan = plan(src_img, info, s, req);
-    let (prep, alpha) = prepare_cpu(&src, info, &plan, req, cache, &mut t);
+    // an HDR render through a profile made for SDR only: finished twice, with and without its look's tone
+    let rest = if input.is_none() { sdr_headroom::headroom_plan(src_img, info, s, req, &plan) } else { None };
+    let (prep, rest_prep, alpha) = prepare_cpu(&src, info, &plan, rest.as_ref(), req, cache, &mut t);
     if let Some(input) = input {
         return curve_input::finish(&prep, &plan, info, req, input);
     }
@@ -1171,7 +1205,17 @@ fn render_impl(
         (a, _) => a,
     };
     if req.depth != OutputDepth::U8 {
-        let deep = finish::finish_deep(&prep, &plan, info, req);
+        let mut deep = finish::finish_deep(&prep, &plan, info, req);
+        drop(prep);
+        if let Some((rest, rest_prep)) = rest.as_ref().zip(rest_prep) {
+            // (the same source facts: the profile is in both renders, `sdr_headroom::headroom_plan`)
+            let other = finish::finish_deep(&rest_prep, rest, info, req);
+            drop(rest_prep);
+            if let (DeepSamples::F32(a), DeepSamples::F32(b)) = (&mut deep.samples, &other.samples) {
+                sdr_headroom::keep_headroom(a, b);
+            }
+            lap("finish (headroom)", &mut t);
+        }
         let deep = match plan.keep {
             Some(k) => deep.crop(k.x, k.y, k.w, k.h),
             None => deep,
diff --git a/crates/pipeline/src/profiles.rs b/crates/pipeline/src/profiles.rs
index 55564098d..fd08bb181 100644
--- a/crates/pipeline/src/profiles.rs
+++ b/crates/pipeline/src/profiles.rs
@@ -130,6 +130,14 @@ impl Look {
         !self.deltas.is_empty() || self.bw || self.vignette_style.is_some() || look_applied
     }
 
+    /// This look without its tone: the sliders of the Light and Tone Curve sections and its point curves left out,
+    /// everything else (colour, black and white, effects, the vignette) kept. What a profile made for SDR only leaves
+    /// on the photo's HDR headroom ([`crate::sdr_headroom::headroom_plan`]).
+    pub fn without_tone(&self) -> Look {
+        let tone = |id: &str| controls::CONTROLS.iter().any(|c| c.id == id && matches!(c.section, Section::Light | Section::Curve));
+        Look { deltas: self.deltas.iter().filter(|(id, _)| !tone(id)).copied().collect(), curves: [None, None, None, None], ..self.clone() }
+    }
+
     /// Whether the look changes anything.
     pub fn is_empty(&self) -> bool {
         self.deltas.is_empty() && !self.bw && self.curves.iter().all(Option::is_none) && self.vignette_style.is_none()
diff --git a/crates/pipeline/src/sdr_headroom.rs b/crates/pipeline/src/sdr_headroom.rs
new file mode 100644
index 000000000..d18e01b68
--- /dev/null
+++ b/crates/pipeline/src/sdr_headroom.rs
@@ -0,0 +1,109 @@
+//! An imported profile made for SDR only ([`crate::imported::Registration::sdr_only`]) in an HDR render, from process
+//! V38 (issue #6852): its look's tone (the Light and Tone Curve sliders and point curves, [`Look::without_tone`])
+//! shapes the range up to SDR white, and the headroom above it is what the photo's own settings make of it.
+//!
+//! A look's sliders are added to the photo's own before any stage runs ([`crate::profiles::resolve`]), so no single
+//! stage can tell the look's Exposure from the photo's. The photo is planned twice ([`headroom_plan`]: once with the
+//! whole look, once with its tone left out), prepared once (both plans share every stage before the finish), finished
+//! twice, and the two finishes are merged per pixel ([`keep_headroom`]).
+//!
+//! [`Look::without_tone`]: crate::profiles::Look::without_tone
+
+use crate::{OutputDepth, Plan, RenderRequest, SourceInfo};
+use lightcraft_develop::{DevelopSettings, Process};
+use lightcraft_raster::Rgb32f;
+
+/// Where the merge starts leaving SDR white to the photo (the largest channel, linear; SDR white is 1): below it the
+/// look's render is kept exactly.
+const KNEE: f32 = 0.75;
+
+/// `x` up to [`KNEE`], and above it eased towards SDR white without reaching it: continuous with slope 1 at the knee,
+/// the slope then falling towards 0. What it leaves, `x − soft_white(x)`, is the part above SDR white: 0 up to the
+/// knee, rising smoothly towards `x − 1`.
+fn soft_white(x: f32) -> f32 {
+    if x <= KNEE {
+        return x;
+    }
+    let room = 1.0 - KNEE;
+    KNEE + room * (1.0 - (-(x - KNEE) / room).exp())
+}
+
+/// The plan of the photo with its SDR-only profile's look without its tone, for an HDR render ([`OutputDepth::F32Hdr`])
+/// of `s` (the effective settings of the rendition) whose plan with the whole look is `with`: what [`keep_headroom`]
+/// takes the headroom from. `None` when the render takes the look whole: not an HDR render, a process before V38, no
+/// imported look or a profile that supports HDR, or a look whose tone changes nothing in the resolved settings (an
+/// Amount of 0, a point curve where the photo has one of its own).
+///
+/// It finishes with the same [`SourceInfo`] as `with`, and records the same [`Plan::profile_look_applied`], so the
+/// profile counts as in the render for both (the photo's own vignette keeps the headroom as it does with the whole
+/// look, whatever the look holds besides its tone). The CPU and the GPU renderer both use it.
+pub fn headroom_plan<'a>(src: &Rgb32f, info: &SourceInfo, s: &'a DevelopSettings, req: &RenderRequest, with: &Plan<'_>) -> Option<Plan<'a>> {
+    if req.depth != OutputDepth::F32Hdr || s.hdr.peak() <= 1.0 || s.process.process() < Process::V38 {
+        return None;
+    }
+    let look = info.profiles.get(&s.profile.id).filter(|p| p.sdr_only)?.look.as_deref()?;
+    let without = SourceInfo { profiles: info.profiles.with_look(&s.profile.id, look.without_tone())?, ..info.clone() };
+    let mut rest = crate::plan(src, &without, s, req);
+    // (the two finishes merge pixel by pixel: the same output pixels, or the look whole)
+    if *rest.settings == *with.settings || (rest.w, rest.h, rest.keep) != (with.w, with.h, with.keep) {
+        return None;
+    }
+    rest.profile_look_applied = with.profile_look_applied;
+    Some(rest)
+}
+
+/// Merges, in place, the float HDR samples `with` (finished with the profile's whole look) with `rest` (finished from
+/// [`headroom_plan`], the look's tone left out), interleaved RGB of the same pixels. Per pixel, `with` is held below
+/// SDR white along its colour ray (its largest channel `m` eased by [`soft_white`]), and `rest` adds its part above SDR
+/// white along its own ray (`rest × (1 − soft_white(m') / m')`, `m'` its largest channel).
+///
+/// For a pixel whose two renders are below the knee it is `with` exactly; far above SDR white it tends to `rest`. It is
+/// nondecreasing in each of the two renders and continuous with a continuous slope, so a gradient that both renders
+/// brighten stays strictly brighter, whether the look darkens or brightens: no plateau at SDR white, no step, no kink.
+/// Each pixel is a sum of its two renders' colours with weights of 0 or more, so its hue lies between theirs. Equal
+/// renders give `with` back. A pixel that is not finite in either render is left as `with` has it.
+pub fn keep_headroom(with: &mut [f32], rest: &[f32]) {
+    let max = |p: &[f32; 3]| p[0].max(p[1]).max(p[2]);
+    for (a, b) in with.as_chunks_mut::<3>().0.iter_mut().zip(rest.as_chunks::<3>().0) {
+        let (ma, mb) = (max(a), max(b));
+        if !(ma.is_finite() && mb.is_finite()) {
+            continue;
+        }
+        let held = if ma > KNEE { soft_white(ma) / ma } else { 1.0 };
+        let above = if mb > KNEE { 1.0 - soft_white(mb) / mb } else { 0.0 };
+        for (x, y) in a.iter_mut().zip(b) {
+            *x = *x * held + y * above;
+        }
+    }
+}
+
+#[cfg(test)]
+mod tests {
+    use super::*;
+
+    /// The merge of two neutral levels.
+    fn merged(a: f32, b: f32) -> f32 {
+        let mut px = [a; 3];
+        keep_headroom(&mut px, &[b; 3]);
+        px[0]
+    }
+
+    /// Strictly brighter along any path on which both renders brighten, wherever the look puts SDR white: one that
+    /// darkens (the look reaches it later) and one that brightens (earlier, where the photo alone is still below it).
+    #[test]
+    fn the_merge_rises_with_both_renders_through_sdr_white() {
+        for gain in [0.5f32, 0.8, 1.0, 1.25, 2.0] {
+            let mut last = merged(0.0, 0.0);
+            for i in 1..=4000 {
+                let b = i as f32 * 0.002;
+                let m = merged(gain * b, b);
+                assert!(m > last, "gain {gain}: {m} after {last} at {b}");
+                last = m;
+            }
+        }
+        // below the knee the look's render, far above SDR white the photo's own
+        assert_eq!(merged(0.3, 0.6), 0.3);
+        assert!((merged(4.0, 8.0) - 8.0).abs() < 1e-3 && (merged(16.0, 8.0) - 8.0).abs() < 1e-3);
+        assert_eq!(merged(2.5, 2.5), 2.5);
+    }
+}
diff --git a/crates/pipeline/src/tests_grain.rs b/crates/pipeline/src/tests_grain.rs
index 5fb100248..261610621 100644
--- a/crates/pipeline/src/tests_grain.rs
+++ b/crates/pipeline/src/tests_grain.rs
@@ -51,7 +51,8 @@ fn processes_before_v7_keep_the_value_noise() {
             | Process::V26
             | Process::V28
             | Process::V30
-            | Process::V31 => {
+            | Process::V31
+            | Process::V38 => {
                 assert!(matches!(model, Some(GrainModel::Crystal(_))), "{p:?}")
             }
         }
diff --git a/crates/pipeline/src/tests_hdr.rs b/crates/pipeline/src/tests_hdr.rs
index 857c2eb13..186147aeb 100644
--- a/crates/pipeline/src/tests_hdr.rs
+++ b/crates/pipeline/src/tests_hdr.rs
@@ -341,3 +341,137 @@ fn an_sdr_only_look_whose_curve_the_photo_already_has_leaves_the_photos_vignette
     assert!(applied, "a look curve that applies counts");
     assert!(applying > 0.4, "the look's curve applies: the headroom stays ({applying})");
 }
+
+/// A float HDR render of `src` through an imported profile `id` with `look` (made for SDR only, or not).
+fn through_look(src: &Rgb32f, look: &DevelopSettings, sdr_only: bool, s: &DevelopSettings, depth: OutputDepth) -> Vec<f32> {
+    let id = "test:sdr-only-tone";
+    let mut info = raw();
+    let reg = crate::imported::Registration { look: Some(crate::profiles::Look::new(look, true)), sdr_only, ..Default::default() };
+    info.profiles.set(id, reg);
+    let mut s = s.clone();
+    s.profile.id = id.into();
+    let req = RenderRequest { depth, ..RenderRequest::fit(src.width, src.height) };
+    match render(src, &info, &s, &req).deep.map(|d| d.samples) {
+        Some(DeepSamples::F32(v)) => v,
+        other => panic!("expected float samples, got {other:?}"),
+    }
+}
+
+/// From process V38, a profile made for SDR only applies its look's tone (Exposure, Whites, Contrast, a point curve,
+/// darkening or brightening, at 100 % and 50 %) up to SDR white in an HDR render, and the headroom above it is what
+/// the photo's own settings make of it. Along a tinted ramp from the shadows to far above SDR white: below SDR white the
+/// look applies as on V31; every step brightens (no plateau where the look reaches SDR white before the photo does),
+/// by no more than the two renders together (no step); the colour stays between theirs (no hue shift); the brightest
+/// pixels are nearer the photo's own than V31's. On V31 the look's tone acted on the headroom too. SDR renders and
+/// profiles that support HDR are as on V31.
+#[test]
+fn an_sdr_only_looks_tone_leaves_the_hdr_headroom_to_the_photo() {
+    use lightcraft_develop::Process;
+    use lightcraft_geom::Point;
+    let (w, h) = (256, 4);
+    let tint = [1.0, 0.8, 0.55];
+    let src = Rgb32f::from_fn(w, h, |x, _| tint.map(|c| c * (0.01 + 8.0 * (x as f32 / (w - 1) as f32).powi(2))));
+    let looks: [(&str, fn(&mut DevelopSettings)); 8] = [
+        ("Exposure +1", |l| l.light.exposure = 1.0),
+        ("Exposure -1", |l| l.light.exposure = -1.0),
+        ("Whites +60", |l| l.light.whites = 60.0),
+        ("Whites -60", |l| l.light.whites = -60.0),
+        ("Contrast +60", |l| l.light.contrast = 60.0),
+        ("Contrast -60", |l| l.light.contrast = -60.0),
+        ("curve up", |l| l.curve.master = vec![Point::new(0.0, 0.0), Point::new(0.5, 0.66), Point::new(1.0, 1.0)]),
+        ("curve down", |l| l.curve.master = vec![Point::new(0.0, 0.0), Point::new(0.5, 0.36), Point::new(1.0, 1.0)]),
+    ];
+    let px = |v: &[f32], x: usize| -> [f32; 3] { [v[3 * x], v[3 * x + 1], v[3 * x + 2]] };
+    let m = |p: [f32; 3]| p[0].max(p[1]).max(p[2]);
+    for (name, set) in looks {
+        let mut look = DevelopSettings::default();
+        set(&mut look);
+        for amount in [100.0, 50.0] {
+            let settings = |process: Process| {
+                let mut s = hdr_on(3.0);
+                s.process = process.version();
+                s.profile.amount = amount;
+                s
+            };
+            let hdr = OutputDepth::F32Hdr;
+            let now = through_look(&src, &look, true, &settings(Process::LATEST), hdr);
+            let whole = through_look(&src, &look, true, &settings(Process::V31), hdr);
+            // the photo's own render: the look with nothing in it
+            let photo = through_look(&src, &DevelopSettings::default(), true, &settings(Process::LATEST), hdr);
+            let at = format!("{name} at {amount} %");
+            assert!(m(px(&photo, w - 1)) > 2.0 && m(px(&whole, w - 1)) > 1.2, "{at}: the ramp reaches well above SDR white");
+            let (mut below, mut above) = (0, 0);
+            for x in 0..w {
+                let (n, a, b) = (px(&now, x), px(&whole, x), px(&photo, x));
+                if m(a).max(m(b)) < 0.7 {
+                    // the look applies as on V31
+                    assert!((m(n) - m(a)).abs() < 1e-4, "{at}, x {x}: below SDR white {n:?} vs V31 {a:?}");
+                    below += 1;
+                }
+                // the colour stays between the two renders' (blue against red)
+                let ratio = |p: [f32; 3]| p[2] / p[0].max(1e-6);
+                let (lo, hi) = (ratio(a).min(ratio(b)), ratio(a).max(ratio(b)));
+                assert!((lo - 1e-3..=hi + 1e-3).contains(&ratio(n)), "{at}, x {x}: hue {} outside {lo}..{hi}", ratio(n));
+                if x > 0 {
+                    let (dn, da, db) = (m(n) - m(px(&now, x - 1)), m(a) - m(px(&whole, x - 1)), m(b) - m(px(&photo, x - 1)));
+                    if da > 1e-5 && db > 1e-5 {
+                        assert!(dn > 0.0, "{at}, x {x}: flat where both renders brighten ({dn}; {da}, {db})");
+                    }
+                    assert!(dn <= da.max(0.0) + db.max(0.0) + 1e-4, "{at}, x {x}: a step of {dn} ({da}, {db})");
+                }
+                above += usize::from(m(b) > 1.5);
+            }
+            assert!(below > 0 && above > 0, "{at}: the ramp has pixels on both sides of SDR white ({below}, {above})");
+            // the brightest pixel: the headroom is the photo's own, nearer it than V31's whole look
+            let (n, a, b) = (m(px(&now, w - 1)), m(px(&whole, w - 1)), m(px(&photo, w - 1)));
+            if (a - b).abs() > 0.05 {
+                assert!((n - b).abs() < 0.5 * (a - b).abs(), "{at}: the brightest {n}, photo {b}, V31 {a}");
+            }
+        }
+        // a profile that supports HDR, and an SDR render, take the look whole as before
+        let settings = |process: Process| {
+            let mut s = hdr_on(3.0);
+            s.process = process.version();
+            s.profile.amount = 100.0;
+            s
+        };
+        let same = |a: Vec<f32>, b: Vec<f32>| a.iter().zip(&b).all(|(a, b)| (a - b).abs() < 1e-5);
+        let (latest, v31) = (settings(Process::LATEST), settings(Process::V31));
+        assert!(
+            same(through_look(&src, &look, false, &latest, OutputDepth::F32Hdr), through_look(&src, &look, false, &v31, OutputDepth::F32Hdr)),
+            "{name}: a profile that supports HDR is as on V31"
+        );
+        assert!(
+            same(through_look(&src, &look, true, &latest, OutputDepth::F32Linear), through_look(&src, &look, true, &v31, OutputDepth::F32Linear)),
+            "{name}: an SDR render is as on V31"
+        );
+    }
+}
+
+/// From V38 the photo's own darkening vignette keeps the HDR headroom under a profile made for SDR only as it did
+/// before (the part above SDR white stays), whether the look holds only tone (here Exposure) or more besides
+/// (Vibrance): the profile is in the render either way. A render of the photo without the look's tone must not decide
+/// that from what of the look is left in it.
+#[test]
+fn the_photos_vignette_keeps_the_headroom_whatever_else_an_sdr_only_look_holds() {
+    let (w, h) = (96, 64);
+    let mut src = Rgb32f::new(w, h);
+    src.data.fill([6.0, 6.0, 6.0]);
+    let corner = |look: &DevelopSettings, process: lightcraft_develop::Process| {
+        let mut s = hdr_on(3.0);
+        s.vignette.amount = -100.0;
+        s.vignette.style = lightcraft_develop::VignetteStyle::PaintOverlay;
+        s.process = process.version();
+        s.profile.amount = 100.0;
+        through_look(&src, look, true, &s, OutputDepth::F32Hdr)[0]
+    };
+    let mut tone = DevelopSettings::default();
+    tone.light.exposure = -0.5;
+    let mut more = tone.clone();
+    more.color.vibrance = 10.0;
+    for process in [lightcraft_develop::Process::V31, lightcraft_develop::Process::LATEST] {
+        let (only, with_more) = (corner(&tone, process), corner(&more, process));
+        assert!(only > 0.4 && with_more > 0.4, "{process:?}: the headroom stays ({only}, {with_more})");
+        assert!((only - with_more).abs() < 0.05 * with_more, "{process:?}: one rule: {only} vs {with_more}");
+    }
+}
diff --git a/docs/parity-checklist.md b/docs/parity-checklist.md
index 564884731..38797ec9f 100644
--- a/docs/parity-checklist.md
+++ b/docs/parity-checklist.md
@@ -752,7 +752,7 @@ From `08-lightroom-classic-extras.md` (Classic-only features) and part 2 of `06-
 | LRC-DEV-CALIB | Calibration panel | P1 | ✅ | `ctl:calibration.*` | |
 | LRC-DEV-TAT | Targeted adjustment tools | P1 | ✅ | `cmd:develop.targeted` (`target`: curve / hue / sat / lum) | |
 | LRC-DEV-DEFAULTS | Per-camera raw defaults | P1 | ✅ | `cmd:library.preferences` (`camera`, `import.perCamera`), `crates/ui-egui/src/dialogs/settings.rs` | Settings → Import: raw default and per-camera presets |
-| LRC-DEV-PROCESS | Process versions, Update to Current Process | P1 | ✅ | `cmd:develop.updateProcess`, `cmd:develop.reset`, `cmd:develop.get`, `crates/develop/src/settings.rs`, `crates/pipeline/src/finish.rs`, `docs/process-versions.md` | Each photo keeps its saved rendering process. V1 is legacy, V2 preserves Highlights/Shadows detail, V3 is pixel-scale sharpening, V4 calibrates camera-look Contrast and Blacks, V5 rolls raw tone curves off into white in stops (#1632), V6 takes colour noise reduction to the joint method (#815), V7 draws film grain from crystal layers, V8 keeps the gaps in dark lettering under Highlights and Shadows (#3460), V10 checks the Bradford white-balance fallback (craft-libs#587), V13 eases global Shadows off at large amounts and has negative Texture and the Global grading wheel act less, as measured against Lightroom exports (#523), V14 pins Heal and Remove spots to the photo on the spot's edge, V17 renders Apple ProRAW in Lightroom's fitted tone chain, V18 measures Whites, the tone curves, the colour mixer and Colour Grading against Lightroom and keeps hue through the master curve, V26 bounds the Bradford white-balance fallback at extreme tint so low-temperature tint stays continuous (#5615), V31 moves raw shadows in even steps under global Blacks (#1371); 25 and 27 name no process and render as V24 and V26 (29 is reserved and renders as V28). New photos and Reset use the latest; Update is one undoable step and never downgrades a future number. Copy/paste/sync preserve the receiving process. Persistent render keys include the resolved process from V3 on; V1/V2 keys remain unchanged. |
+| LRC-DEV-PROCESS | Process versions, Update to Current Process | P1 | ✅ | `cmd:develop.updateProcess`, `cmd:develop.reset`, `cmd:develop.get`, `crates/develop/src/settings.rs`, `crates/pipeline/src/finish.rs`, `docs/process-versions.md` | Each photo keeps its saved rendering process. V1 is legacy, V2 preserves Highlights/Shadows detail, V3 is pixel-scale sharpening, V4 calibrates camera-look Contrast and Blacks, V5 rolls raw tone curves off into white in stops (#1632), V6 takes colour noise reduction to the joint method (#815), V7 draws film grain from crystal layers, V8 keeps the gaps in dark lettering under Highlights and Shadows (#3460), V10 checks the Bradford white-balance fallback (craft-libs#587), V13 eases global Shadows off at large amounts and has negative Texture and the Global grading wheel act less, as measured against Lightroom exports (#523), V14 pins Heal and Remove spots to the photo on the spot's edge, V17 renders Apple ProRAW in Lightroom's fitted tone chain, V18 measures Whites, the tone curves, the colour mixer and Colour Grading against Lightroom and keeps hue through the master curve, V26 bounds the Bradford white-balance fallback at extreme tint so low-temperature tint stays continuous (#5615), V31 moves raw shadows in even steps under global Blacks (#1371), V38 keeps the HDR headroom from an imported SDR-only profile's Light and Tone Curve settings (#6852); 25 and 27 name no process and render as V24 and V26 (29 is reserved and renders as V28, 32 to 37 as V31). New photos and Reset use the latest; Update is one undoable step and never downgrades a future number. Copy/paste/sync preserve the receiving process. Persistent render keys include the resolved process from V3 on; V1/V2 keys remain unchanged. |
 | LRC-DEV-VIEWOPTIONS | Develop view options | P2 | 🟡 | `cmd:view.viewOptions`, `crates/ui-egui/src/dialogs/settings.rs` (`view_options`) | View ▸ Loupe Overlay ▸ View Options… (⌘J), the Loupe View part: Show Info Overlay with Info 1 / Info 2, and the three lines of each (none, file name, capture date, dimensions, exposure, camera, lens, camera + lens) with Use Defaults; Show Briefly When Photo Changes under each Info (one at most): with the overlay off, that Info shows for 3 s each time the loupe changes photo; General's Show message when loading or rendering photos (on by default; off, only a render still on its way after 3 s says "Rendering…"; it waits 0.5 s with the message on: `RENDERING_AFTER_SECS`, `SLOW_RENDERING_AFTER_SECS` in `crates/ui-egui/src/panels/detail/info.rs`); applied as they change, saved with the app settings; `view.viewOptions {info1, info2, briefly, loupeMessages}` sets them for agents. Not yet: the Grid View tab, more fields (ratings, metadata, copy name), the video-frame option |
 | LRC-DEV-LOUPEOVERLAY | Loupe overlay: layout image | P2 | 🟡 | `cmd:view.chooseLayoutImage`, `cmd:view.layoutImage`, `cmd:view.layoutImageOpacity`, `cmd:view.layoutImageMatte`, `crates/ui-egui/src/panels/layout_overlay.rs` | View ▸ Loupe Overlay: a PNG with transparency (a cover layout, a banner's safe areas) fitted and centred over the loupe photo, following zoom and pan; opacity and matte (the photo darkened outside the graphic's box) in steps; ⌥⌘O shows / hides it; read off the UI thread; saved with the UI state. Not yet: the Grid and Guides overlays, moving and resizing the layout with ⌘ held, free opacity / matte sliders |
 | LRC-DEV-VIDEO | Video frame capture | P2 | ⬜ | | |
@@ -834,6 +834,7 @@ GPU equivalence covers V18, V26 and V28 in SDR and HDR.
 |---|---|---|
 | 2026-12-25 | patch | LR-EDIT-COLOR-GRADING: a menu on each wheel to copy, paste and reset it, or reset all four (`grading.copyWheel`, `grading.pasteWheel`, `grading.resetWheel`, #6524). Status and counts unchanged. |
 | 2026-12-25 | minor | LR-LIB-DELETE: Move Files to Trash… in the app (Photo menu, grid menu, Recently Deleted), in the background with a separate question before erasing; MCP needs `--allow-trash-files` (#2943). Status and counts unchanged. |
+| 2026-12-26 | minor | LRC-DEV-PROCESS: from process V38 an imported profile made for SDR only applies its Light and Tone Curve settings up to SDR white in an HDR render, and the headroom above it is the photo's own (#6852); 32 to 37 are reserved and render as V31; status unchanged |
 | 2026-12-24 | minor | LR-EDIT-LIGHT-BLACKS, LRC-DEV-PROCESS: from process V31 global Blacks on raws moves the shadows in even steps (#1371); V1 to V30 keep their Blacks; statuses unchanged |
 | 2026-12-24 | minor | LR-EDIT-EFFECTS-DEHAZE gains a guided haze map and a gentler slider response in V30 (#1237). Status and counts unchanged. |
 | 2026-12-23 | minor | LR-MASK-SLIDERS, LR-MASK-EFFECTS: each mask has a Grain slider (added to the global Grain, carried by effect presets, `LocalGrain` imported), its own Point Color samples (`mask.pointColor.*`, CPU and GPU, a Point Color group in the Masking panel) and an eye per section (`mask.sectionEnabled`); LR-EDIT-COLOR-POINTCOLOR notes the per-mask samples. Statuses unchanged |
diff --git a/docs/process-versions.md b/docs/process-versions.md
index 3d7449e0d..5847bd357 100644
--- a/docs/process-versions.md
+++ b/docs/process-versions.md
@@ -37,7 +37,33 @@ stronger Light sliders, issue #196) without changing a single photo someone has
 | **V28** | V26 plus: the camera look's chroma is bounded along each colour ray, so no channel falls as scene brightness rises, after the gamut map into any destination containing sRGB (#3865). Details below. |
 | **V29** *(none)* | Reserved by open pull request #5563. A photo saved with 29 renders as V28. |
 | **V30** | V28 with a gentler Dehaze slider. Positive values protect shadows near bright edges. Negative values add haze without lifting pure black (#1237). |
-| **V31** (the latest) | V30 plus even global Blacks steps on raws (#1371). Global Blacks on a raw outside the ProRAW chain, with its own camera curve, the fitted default curve (V18) or the generic curve, is one operator after the tone map and Contrast, before the curve stage's Whites (`light_v3::linear_blacks`): V4's fitted Blacks displacements, scaled in proportion to the slider directly in sRGB-encoded ProPhoto instead of through the fitted amount law, so each quarter of travel moves the shadows by about the same step. Negative drops are capped at 0.16 before scaling, with the same drop at the first two knots, so the black point advances by about ten 8-bit levels per quarter. On the generic curve Blacks leaves the tone map (`finish::base_tone`); Contrast stays where it was on every curve. CPU and GPU share the table through `FinishParams::light`. Masked Blacks, rendered images and the ProRAW chain render as on V30. |
+| **V31** | V30 plus even global Blacks steps on raws (#1371). Global Blacks on a raw outside the ProRAW chain, with its own camera curve, the fitted default curve (V18) or the generic curve, is one operator after the tone map and Contrast, before the curve stage's Whites (`light_v3::linear_blacks`): V4's fitted Blacks displacements, scaled in proportion to the slider directly in sRGB-encoded ProPhoto instead of through the fitted amount law, so each quarter of travel moves the shadows by about the same step. Negative drops are capped at 0.16 before scaling, with the same drop at the first two knots, so the black point advances by about ten 8-bit levels per quarter. On the generic curve Blacks leaves the tone map (`finish::base_tone`); Contrast stays where it was on every curve. CPU and GPU share the table through `FinishParams::light`. Masked Blacks, rendered images and the ProRAW chain render as on V30. |
+| **V32** to **V37** *(none)* | Reserved by open pull requests. A photo saved with any of them renders as V31. |
+| **V38** (the latest) | V31 plus: an imported profile made for SDR only (`crs:SupportsHighDynamicRange` false) applies its look's Light and Tone Curve settings (Exposure, Contrast, Highlights, Shadows, Whites, Blacks, the parametric and point curves) up to SDR white in an HDR render, and the headroom above SDR white is what the photo's own settings make of it (#6852). Details below. |
+
+### V38 — SDR-only profiles in HDR
+
+A profile's look is added to the photo's own sliders before any stage runs (`profiles::resolve`), so no stage can
+tell the look's Exposure from the photo's. An HDR render (`OutputDepth::F32Hdr`: HDR exports with or without a gain
+map, the HDR histogram, Visualize HDR) of a photo whose imported profile is made for SDR only, and whose look's tone
+changes the resolved settings, is therefore planned twice: with the whole look, and with the look's tone left out
+(`profiles::Look::without_tone`; colour, black and white, effects and vignette stay). Both plans share every stage up
+to the finish (resampling, white balance, spots, noise reduction, lens blur, the spatial planes), so the photo is
+prepared once and finished twice (`lightcraft_pipeline::sdr_headroom`). The second finish uses the same source facts
+as the first, so the photo's own vignette treats the headroom the same way whatever the look holds besides its tone.
+
+The two finishes are merged per pixel, in place, along each render's colour ray (`m` is a render's largest channel):
+the whole-look render times `s(m)/m`, plus the other render times `1 − s(m')/m'`, where `s` is the identity up to
+0.75 and above it eases towards SDR white (`0.75 + 0.25·(1 − e^(−(m − 0.75)/0.25))`). Below 0.75 the result is the
+whole look exactly; far above SDR white it tends to the photo's own render. It is nondecreasing in both renders with a
+continuous slope, so a gradient stays strictly brighter through SDR white whether the look darkens or brightens: no
+plateau, no step, no kink. Its colour lies between the two renders'. Under an Exposure −1 look a pixel the photo's
+own render puts at 4 stays near 4, where V31 took a stop off it. CPU (`pipeline::render`) and GPU (`lightcraft_gpu`,
+banded renders too) do the same; the GPU hands a render whose second plan has other early stages to the CPU.
+
+Cost, for an affected HDR render only: a second finish (the per-pixel stage) and its plan, about 12 bytes per pixel
+more at the merge (the second finish's samples). SDR renders, the SDR rendition of an HDR edit, profiles that support
+HDR and looks without tone render as on V31, once.
 
 ### V30 — Dehaze
 
@@ -208,6 +234,7 @@ extra field and retain their existing cached renders. No cache-version bump is n
 
 | Date | Change | Summary |
 |---|---|---|
+| 2026-12-26 | minor | V38: an SDR-only profile's Light and Tone Curve settings leave the HDR headroom to the photo's own settings (#6852). 32 to 37 are reserved by open pull requests and render as V31. |
 | 2026-12-24 | minor | V31: global Blacks on raws moves the shadows in even steps (#1371), first claimed as 27. V1 to V30 keep their Blacks; 27 names no process and renders as V26. |
 | 2026-12-24 | minor | V30 revises positive and negative Dehaze (#1237). Process 29 still renders as V28. |
 | 2026-12-23 | minor | Document the corrected Sony M/S white balance reference for existing edits (#4078). |
diff --git a/docs/whats-new.md b/docs/whats-new.md
index 0eeaafb93..75604cd0a 100644
--- a/docs/whats-new.md
+++ b/docs/whats-new.md
@@ -19,6 +19,12 @@
   exported metadata. Copies already in the library are unchanged: remove the keywords there if a copy has them.
 - If the catalog's keywords or captions could not be read at all, a new copy still takes them from its original.
 
+### SDR-only profiles leave the HDR highlights alone (process 38)
+- An imported profile made for standard dynamic range only now applies its Exposure, Contrast and other Light and
+  Tone Curve settings up to SDR white in an HDR edit. The highlights above SDR white keep the brightness your own
+  settings give them, in HDR exports and gain maps too, with a smooth transition at SDR white (#6852). This is
+  rendering process 38: photos you already edited keep their look until you choose Photo ▸ Update to Current Process.
+
 ### Blacks moves raw shadows in even steps (process 31)
 - Global Blacks darkens or lifts the shadows of a raw photo in more even steps, with or without a camera look or an
   imported camera profile, and the black point moves from the first small step (#1371). ProRAW photos keep their own
diff --git a/docs/xmp-interop.md b/docs/xmp-interop.md
index f9017a856..93a618ec0 100644
--- a/docs/xmp-interop.md
+++ b/docs/xmp-interop.md
@@ -575,9 +575,13 @@ the file import's summary, or the catalog import's result window. A photo from a
 it anyway (settings written by an earlier version, or a profile imported again made for another camera, which an edit
 leaves as it is) renders without it; the import row and `profiles.list` carry
 `cameraModel` and the row's note says so. `crs:SupportsHighDynamicRange="False"` marks a profile made for standard
-dynamic range: in an HDR render it shapes the range up to SDR white and never clips the headroom above it away (its
-settings are slider offsets, which work in HDR as in SDR; a darkening post-crop vignette darkens the part up to SDR
-white and leaves the excess above it). `SupportsNormalDynamicRange`, `SupportsColor` and
+dynamic range: in an HDR render it shapes the range up to SDR white and never clips the headroom above it away (a
+darkening post-crop vignette darkens the part up to SDR white and leaves the excess above it). From process V38 the
+same holds for its Light and Tone Curve settings: they shape the range up to SDR white, and above it the headroom is
+what the photo's own settings make of it, eased across SDR white so that no gradient flattens or steps there
+(`lightcraft_pipeline::sdr_headroom`, on the CPU and the GPU: HDR exports with or without a gain map, the HDR histogram
+and Visualize HDR agree; see [process-versions.md](process-versions.md)). Its other settings (colour, black and white,
+effects) act on the whole range. Before V38 the tone settings acted on the whole range too. `SupportsNormalDynamicRange`, `SupportsColor` and
 `SupportsMonochrome` are informational: a profile applies the same way to colour and black-and-white photos.
 
 A session keeps its own catalogue of what its imported profiles render with (a `.cube` LUT, or a look with its colour
```
