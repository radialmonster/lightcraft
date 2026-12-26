# 6852: an SDR-only profile's tone settings change HDR highlights

Fix branch: claude/6852-fix, head 3b8c4ccc76b202d739b304a591042bb517105c72, one commit on upstream/main c652b3c1184ce43b6fe732079e085d4a545ceb46.

## Recheck
No commit on main and no open or closed PR mentions #6852. #5619 (merged) added `Registration::sdr_only`: it limits the colour table (bake top 1.0, `TableAt::top`, `lut_clips` finish.rs:621-650) and the look's vignette (`Vig::keep_headroom`, `split_headroom` finish.rs:156, GPU `VIG_KEEP` params.rs:553). Nothing limits the rest of the look.

## Root cause
`profiles::resolve` (profiles.rs:249, `Look::apply` :174) adds the look's slider differences and point curves into the photo's `DevelopSettings`. The renderer then has one set of settings for every pixel, so no stage can tell the look's Exposure from the photo's. Limiting that at one stage can't work: Exposure acts before the tone map, Highlights/Shadows act on local planes, the curves act after it. The only place where "the look up to SDR white, the photo above it" can be stated is after a render, comparing the photo rendered with and without the look's tone.

Paths checked: CPU `render`/`render_cached` (lib.rs render_impl) and GPU `run` (try_render, render_display, render_profiled_display) are the only producers of `OutputDepth::F32Hdr`. HDR export (export/params.rs:657-671), the gain map's HDR half (export/prepare.rs:378), the HDR histogram (`hdr_histogram`) and Visualize HDR (render_impl's HdrRange branch, which calls `render`) all go through them; render workers call the same `render`. Soft proof and every preview are SDR (`settings_for` gives the SDR rendition, peak 1), so they are not affected. Windowed/tiled renders are per pixel, so the merge holds per window.

## What changed
- `Look::without_tone` (profiles.rs): the look without Light and Tone Curve sliders and point curves; colour, B&W, effects and vignette stay.
- `ImportedProfiles::with_look` (imported.rs): the snapshot with one profile's look swapped, sharing its LUT/table Arcs, under its own fingerprint.
- `headroom_source` and `keep_headroom` (pipeline lib.rs): for an F32Hdr render at process V36+, peak > 1, an SDR-only profile whose tone actually changes the resolved settings, render a second time without the look's tone and merge per pixel: the full-look render held to SDR white along its colour ray, plus the other render's part above SDR white along its ray (`b * (1 - 1/max(b))`). Same split rule as the vignette's `split_headroom`, but ray-wise so hue holds. Identical inputs give the input back.
- CPU `render_impl` and GPU `run` both call them; the GPU falls back to the CPU if a half comes back as a display texture.
- Process V36 (V32 to V35 are reserved by open PRs #6877, #6879, #4103, #6917/#3664 and render as V31). Exhaustive matches updated (finish.rs grain and base_tone, tests_grain).
- Docs: process-versions.md row and revision line, xmp-interop.md SDR-only paragraph, a What's New entry.

## Do saved edits change look?
Yes, for HDR renders (HDR exports, gain maps, HDR histogram, Visualize HDR) of photos with HDR on and an imported SDR-only profile whose look has Light or Tone Curve settings. AGENTS.md has no rule about this; the repo's convention (docs/process-versions.md: improvements "without changing a single photo someone has already edited") puts such a change behind a new process, so it is V36 and saved photos keep V31 rendering until Update to Current Process. A process number is a shared resource: if one of the PRs holding 32 to 35 closes, a maintainer may want this renumbered.

Cost: an affected HDR render is two renders (stage caches are shared, so the scene-linear stages are reused, but the finish runs twice). Nothing else pays.

## Tests
- `tests_hdr::an_sdr_only_looks_tone_leaves_the_hdr_headroom_to_the_photo` (pipeline): ramp to 8x SDR white, look Exposure -1. Below SDR white equal to V31; above it the result is the look's held part plus the photo's own headroom, and brighter than V31; an HDR-capable profile and an SDR render equal V31. Fails without the fix (wrapper disabled): "above SDR white: 0.398, look 0.398, photo 1.037".
- GPU `equivalence::hdr_float_render_matches`: new cases with an SDR-only look (Exposure, Contrast, point curve) at 100 % and 50 %: CPU/GPU parity through `check_hdr`, and the GPU's brightest value above V31's. NOT RUN here: no GPU adapter, the test reports `skipped (gpu): no GPU adapter`.
- Existing SDR-only vignette tests (CPU and the GPU loop, which now goes through the split at the latest process) still pass on CPU; the GPU loop was skipped likewise.

## Checks
Ran: cargo fmt --check; clippy -D warnings --all-targets for lightcraft-develop, lightcraft-pipeline, lightcraft-gpu (clean); lib tests of develop (103 ok) and pipeline (638 ok, 3 ignored) and gpu (75 ok, 8 ignored) at RUST_TEST_THREADS=2; engine lib tests filtered on `process`/`thumbnail_hash` (48 ok); `cargo xtask wasm` (ok, after fixing a cfg the split first moved).
Not run: GPU equivalence on a real adapter; full `cargo xtask ci` (`--quick` diffed against the fork's stale main and stopped at the known clippy drop_non_drop errors in ui-egui test files); engine/ui-egui full suites; layers/assets/parity (no files they check changed).

## Follow-ups
- Vignette under the split (V36 only): the headroom now comes from the render without the look's tone. If the look has nothing left (tone only), that render has no profile look, so `Vig::keep_headroom` (finish.rs:552-554) is off there and the photo's own darkening vignette now darkens the headroom; on V31 an SDR-only look kept the whole excess un-vignetted, the photo's own vignette included. If the look keeps something (a colour slider, a vignette style), the excess stays un-vignetted as before. This follows "the headroom is the photo's own", but a maintainer may want one rule for both cases.
- `Look::without_tone` counts Effects (Clarity, Dehaze, Texture) as not tone. If a maintainer wants them treated as tone too, it is one `matches!` line.

## Draft PR
Title: Keep the HDR headroom from an SDR-only profile's tone settings (process 36)

Body:
An imported profile marked as made for standard dynamic range only already keeps its colour table and its vignette below SDR white in an HDR render. Its Light and Tone Curve settings, though, were added to the photo's own and acted on the whole HDR range: a look with Exposure -1 also took a stop off the highlights above SDR white.

From process 36, an HDR render of such a photo is made twice, once with the profile's whole look and once with the look's tone left out. Each pixel is the first held to SDR white along its colour ray, plus the second's part above SDR white. The CPU and GPU renderers share the decision (`headroom_source`) and the merge (`keep_headroom`), so HDR exports with and without a gain map, the HDR histogram and Visualize HDR agree. The look's colour, black and white, effects and vignette still act on the whole range. SDR renders, previews, profiles that support HDR and earlier processes are unchanged. Processes 32 to 35 are reserved by open pull requests and render as 31.

Saved photos keep their look until Update to Current Process. An affected HDR render costs a second finish pass; nothing else does.

Tests: a CPU test that compares against process 31 and the photo's own render (fails without the change), and GPU parity cases in `hdr_float_render_matches`. Ran fmt, clippy -D warnings on develop, pipeline and gpu, their lib tests, and the wasm check. The GPU equivalence test was not run on a GPU here (no adapter).

Fixes #6852

## Diff
```diff
diff --git a/crates/develop/src/settings.rs b/crates/develop/src/settings.rs
index 5a9825616..12931b71e 100644
--- a/crates/develop/src/settings.rs
+++ b/crates/develop/src/settings.rs
@@ -163,13 +163,17 @@ pub enum Process {
     /// Contrast that scales the fitted Blacks displacements in proportion to the slider
     /// (`lightcraft_pipeline::light_v3`, issue #1371); V1 to V30 keep their Blacks.
     V31,
+    /// V31, with an imported profile made for SDR only applying its Light and Tone Curve settings up to SDR white in
+    /// an HDR render and leaving the headroom above it as the photo's own settings make it (issue #6852). Processes 32
+    /// to 35 are reserved by open pull requests and render as V31 in this build.
+    V36,
 }
 
 impl Process {
     /// Every process, oldest first (`ProcessVersion(9)` names none and renders as V8; 11 and 12 name none and
     /// render as V10; 20 and 21 name none and render as V19; 25 names none and renders as V24; 27 names none and
-    /// renders as V26; 29 names none and renders as V28).
-    pub const ALL: [Process; 23] = [
+    /// renders as V26; 29 names none and renders as V28; 32 to 35 name none and render as V31).
+    pub const ALL: [Process; 24] = [
         Process::V1,
         Process::V2,
         Process::V3,
@@ -193,8 +197,9 @@ impl Process {
         Process::V28,
         Process::V30,
         Process::V31,
+        Process::V36,
     ];
-    pub const LATEST: Process = Process::V31;
+    pub const LATEST: Process = Process::V36;
 
     pub const fn version(self) -> ProcessVersion {
         match self {
@@ -221,6 +226,7 @@ impl Process {
             Process::V28 => ProcessVersion(28),
             Process::V30 => ProcessVersion(30),
             Process::V31 => ProcessVersion(31),
+            Process::V36 => ProcessVersion(36),
         }
     }
 }
diff --git a/crates/gpu/src/lib.rs b/crates/gpu/src/lib.rs
index 31f656baa..bfcbd933a 100644
--- a/crates/gpu/src/lib.rs
+++ b/crates/gpu/src/lib.rs
@@ -956,6 +956,29 @@ fn run(
     req: &RenderRequest,
     stages: Option<&StageCache>,
     display: Presentation<'_>,
+) -> Result<Output, Fallback> {
+    // a profile made for SDR only shapes an HDR render up to SDR white, and the headroom above it is the photo's own
+    // (as on the CPU: `lightcraft_pipeline::headroom_source`)
+    let Some(without) = lightcraft_pipeline::headroom_source(info, s, req) else {
+        return run_one(src, info, s, req, stages, display);
+    };
+    let pixels = |info: &SourceInfo| match run_one(src, info, s, req, stages, Presentation::Pixels)? {
+        render::Output::Image(r) => Ok(r),
+        render::Output::Display { .. } => Err(Fallback::NotTried),
+    };
+    let rest = pixels(&without)?;
+    let with = pixels(info)?;
+    lightcraft_pipeline::keep_headroom(&with, &rest, req).map(render::Output::Image).ok_or(Fallback::NotTried)
+}
+
+#[cfg(not(target_arch = "wasm32"))]
+fn run_one(
+    src: &Arc<Rgb32f>,
+    info: &SourceInfo,
+    s: &DevelopSettings,
+    req: &RenderRequest,
+    stages: Option<&StageCache>,
+    display: Presentation<'_>,
 ) -> Result<Output, Fallback> {
     {
         // sections switched off with their eye render as if at their defaults (issue #316)
diff --git a/crates/gpu/tests/it/equivalence.rs b/crates/gpu/tests/it/equivalence.rs
index a5abae1fc..a51a033ca 100644
--- a/crates/gpu/tests/it/equivalence.rs
+++ b/crates/gpu/tests/it/equivalence.rs
@@ -2481,6 +2481,34 @@ fn hdr_float_render_matches() {
         assert!(bright_differs, "{style:?}: being made for SDR only keeps the vignetted headroom");
         check_hdr(&format!("HDR SDR-only vignette {style:?}"), &src, &sdr_only, &s, &req, true);
     }
+    // a profile made for SDR only whose look has tone of its own (Exposure, Contrast, a point curve): from V36 the
+    // look shapes the range up to SDR white and the headroom above it is the photo's own (issue #6852), on the GPU as
+    // on the CPU; on V31 the look darkened the headroom too
+    let mut tone_settings = DevelopSettings::default();
+    (tone_settings.light.exposure, tone_settings.light.contrast) = (-1.0, 20.0);
+    tone_settings.curve.master = vec![Point::new(0.0, 0.0), Point::new(0.5, 0.42), Point::new(1.0, 1.0)];
+    let tone_look = lightcraft_pipeline::profiles::Look::new(&tone_settings, true);
+    let mut sdr_tone = raw.clone();
+    sdr_tone.profiles.set(
+        "lut:gpu-test-sdr-only-tone",
+        lightcraft_pipeline::imported::Registration { look: Some(tone_look), sdr_only: true, ..Default::default() },
+    );
+    let mut s = hdr(Process::LATEST);
+    s.profile.id = "lut:gpu-test-sdr-only-tone".into();
+    s.profile.amount = 100.0;
+    let brightest = |s: &DevelopSettings| {
+        let r = lightcraft_gpu::try_render(&src, &sdr_tone, s, &RenderRequest { depth: lightcraft_pipeline::OutputDepth::F32Hdr, ..req }, None)
+            .expect("a float render on the GPU");
+        match r.deep.map(|d| d.samples) {
+            Some(lightcraft_pipeline::DeepSamples::F32(v)) => v.iter().copied().fold(0.0f32, f32::max),
+            _ => panic!("float samples"),
+        }
+    };
+    let (kept, whole) = (brightest(&s), brightest(&DevelopSettings { process: Process::V31.version(), ..s.clone() }));
+    assert!(kept > whole + 1e-2, "the GPU keeps the photo's headroom from an SDR-only look's tone: {kept} vs {whole}");
+    check_hdr("HDR SDR-only look's tone", &src, &sdr_tone, &s, &req, true);
+    s.profile.amount = 50.0;
+    check_hdr("HDR SDR-only look's tone at 50 %", &src, &sdr_tone, &s, &req, true);
     // Apple ProRAW: Lightroom's chain with the highlights lifted past white
     let proraw = SourceInfo { proraw: Some(proraw_tone()), ..raw.clone() };
     let mut s = hdr(Process::V17);
diff --git a/crates/pipeline/src/finish.rs b/crates/pipeline/src/finish.rs
index 0945b6293..9e87da5d0 100644
--- a/crates/pipeline/src/finish.rs
+++ b/crates/pipeline/src/finish.rs
@@ -211,6 +211,7 @@ impl GrainModel {
             | Process::V28
             | Process::V30
             | Process::V31
+            | Process::V36
                 if draft =>
             {
                 crate::crystal::CrystalGrain::draft(g, px_per_long).map(GrainModel::Crystal)
@@ -231,7 +232,8 @@ impl GrainModel {
             | Process::V26
             | Process::V28
             | Process::V30
-            | Process::V31 => crate::crystal::CrystalGrain::new(g, px_per_long).map(GrainModel::Crystal),
+            | Process::V31
+            | Process::V36 => crate::crystal::CrystalGrain::new(g, px_per_long).map(GrainModel::Crystal),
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
+        | Process::V36 => match crate::default_tone::for_source(s, info).or(info.camera_tone.filter(|_| info.raw)) {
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
index a8b49083b..100d7ab0d 100644
--- a/crates/pipeline/src/lib.rs
+++ b/crates/pipeline/src/lib.rs
@@ -1026,6 +1026,7 @@ pub fn render_cached(src: &Arc<Rgb32f>, info: &SourceInfo, s: &DevelopSettings,
     render_impl(Src::Shared(src), info, s, req, Some(cache), None)
 }
 
+#[derive(Clone, Copy)]
 enum Src<'a> {
     Borrowed(&'a Rgb32f),
     Shared(&'a Arc<Rgb32f>),
@@ -1153,6 +1154,68 @@ fn render_impl(
     req: &RenderRequest,
     cache: Option<&StageCache>,
     input: Option<curve_input::CurveInput>,
+) -> Rendered {
+    // a profile made for SDR only shapes an HDR render up to SDR white, and the headroom above it is the photo's own
+    if input.is_none()
+        && let Some(without) = headroom_source(info, s, req)
+    {
+        let rest = render_one(src, &without, s, req, cache, None);
+        let with = render_one(src, info, s, req, cache, None);
+        return keep_headroom(&with, &rest, req).unwrap_or(with);
+    }
+    render_one(src, info, s, req, cache, input)
+}
+
+/// An HDR render ([`OutputDepth::F32Hdr`]) of `s` through an imported profile made for SDR only
+/// ([`imported::Registration::sdr_only`]) whose look has tone settings of its own, from process V36: the source facts
+/// that render the photo again with the look's tone left out ([`profiles::Look::without_tone`]), whose part above SDR
+/// white [`keep_headroom`] keeps. `None` when the render takes the look whole: not an HDR render, an earlier process,
+/// a profile that supports HDR, or a look whose tone changes nothing in the settings the render resolves (at an Amount
+/// of 0, or a point curve where the photo has one of its own). The CPU and the GPU renderer both go through this.
+pub fn headroom_source(info: &SourceInfo, s: &DevelopSettings, req: &RenderRequest) -> Option<SourceInfo> {
+    if req.depth != OutputDepth::F32Hdr {
+        return None;
+    }
+    let effective = s.effective();
+    let s = &*effective;
+    if s.hdr.peak() <= 1.0 || s.process.process() < lightcraft_develop::Process::V36 {
+        return None;
+    }
+    let look = info.profiles.get(&s.profile.id).filter(|p| p.sdr_only)?.look.as_deref()?;
+    let without = SourceInfo { profiles: info.profiles.with_look(&s.profile.id, look.without_tone())?, ..info.clone() };
+    (profiles::resolve(s, info).0 != profiles::resolve(s, &without).0).then_some(without)
+}
+
+/// The HDR render `with` (a profile made for SDR only with its whole look) up to SDR white, and above it the HDR
+/// render `without` (the look's tone left out: [`headroom_source`]): per pixel, `with` held to SDR white along its
+/// colour ray (its largest channel at most 1) plus the part of `without` above SDR white along its own ray
+/// (`without × (1 − 1 / its largest channel)`). Where `without` stays within SDR white that is `with` held there; where
+/// the two are the same it is either. `None` unless both are float renders of the same size.
+pub fn keep_headroom(with: &Rendered, without: &Rendered, req: &RenderRequest) -> Option<Rendered> {
+    let (a, b) = (with.deep.as_ref()?, without.deep.as_ref()?);
+    let (DeepSamples::F32(av), DeepSamples::F32(bv)) = (&a.samples, &b.samples) else { return None };
+    if (a.width, a.height) != (b.width, b.height) || av.len() != bv.len() {
+        return None;
+    }
+    let max = |p: &[f32; 3]| p[0].max(p[1]).max(p[2]);
+    let mut out = Vec::with_capacity(av.len());
+    for (pa, pb) in av.as_chunks::<3>().0.iter().zip(bv.as_chunks::<3>().0) {
+        let (ma, mb) = (max(pa), max(pb));
+        let held = if ma > 1.0 { 1.0 / ma } else { 1.0 };
+        let above = if mb > 1.0 { 1.0 - 1.0 / mb } else { 0.0 };
+        out.extend(pa.iter().zip(pb).map(|(x, y)| x * held + y * above));
+    }
+    let deep = DeepImage { width: a.width, height: a.height, space: a.space, samples: DeepSamples::F32(out) };
+    Some(Rendered { alpha: with.alpha.clone(), ..Rendered::from_deep(deep, req) })
+}
+
+fn render_one(
+    src: Src<'_>,
+    info: &SourceInfo,
+    s: &DevelopSettings,
+    req: &RenderRequest,
+    cache: Option<&StageCache>,
+    input: Option<curve_input::CurveInput>,
 ) -> Rendered {
     // sections switched off with their eye render as if at their defaults (issue #316)
     let effective = s.effective();
diff --git a/crates/pipeline/src/profiles.rs b/crates/pipeline/src/profiles.rs
index 55564098d..4070c6d76 100644
--- a/crates/pipeline/src/profiles.rs
+++ b/crates/pipeline/src/profiles.rs
@@ -130,6 +130,14 @@ impl Look {
         !self.deltas.is_empty() || self.bw || self.vignette_style.is_some() || look_applied
     }
 
+    /// This look without its tone: the sliders of the Light and Tone Curve sections and its point curves left out,
+    /// everything else (colour, black and white, effects, the vignette) kept. What a profile made for SDR only leaves
+    /// on the photo's HDR headroom ([`crate::headroom_source`]).
+    pub fn without_tone(&self) -> Look {
+        let tone = |id: &str| controls::CONTROLS.iter().any(|c| c.id == id && matches!(c.section, Section::Light | Section::Curve));
+        Look { deltas: self.deltas.iter().filter(|(id, _)| !tone(id)).copied().collect(), curves: [None, None, None, None], ..self.clone() }
+    }
+
     /// Whether the look changes anything.
     pub fn is_empty(&self) -> bool {
         self.deltas.is_empty() && !self.bw && self.curves.iter().all(Option::is_none) && self.vignette_style.is_none()
diff --git a/crates/pipeline/src/tests_grain.rs b/crates/pipeline/src/tests_grain.rs
index 5fb100248..cb3a9a89d 100644
--- a/crates/pipeline/src/tests_grain.rs
+++ b/crates/pipeline/src/tests_grain.rs
@@ -51,7 +51,8 @@ fn processes_before_v7_keep_the_value_noise() {
             | Process::V26
             | Process::V28
             | Process::V30
-            | Process::V31 => {
+            | Process::V31
+            | Process::V36 => {
                 assert!(matches!(model, Some(GrainModel::Crystal(_))), "{p:?}")
             }
         }
diff --git a/crates/pipeline/src/tests_hdr.rs b/crates/pipeline/src/tests_hdr.rs
index 857c2eb13..35b07209f 100644
--- a/crates/pipeline/src/tests_hdr.rs
+++ b/crates/pipeline/src/tests_hdr.rs
@@ -341,3 +341,68 @@ fn an_sdr_only_look_whose_curve_the_photo_already_has_leaves_the_photos_vignette
     assert!(applied, "a look curve that applies counts");
     assert!(applying > 0.4, "the look's curve applies: the headroom stays ({applying})");
 }
+
+/// From process V36, a profile made for SDR only applies its look's tone (here Exposure −1) up to SDR white in an HDR
+/// render, and the part of the photo above SDR white is what the photo's own settings make of it. Before (and on V31),
+/// the look's Exposure took a stop off the headroom too. SDR renders and profiles that support HDR are as on V31.
+#[test]
+fn an_sdr_only_looks_tone_leaves_the_hdr_headroom_to_the_photo() {
+    let (w, h) = (96, 32);
+    // a ramp from shadows to far above SDR white
+    let src = Rgb32f::from_fn(w, h, |x, _| [0.02 + 8.0 * (x as f32 / (w - 1) as f32).powi(2); 3]);
+    let mut look = DevelopSettings::default();
+    look.light.exposure = -1.0;
+    let id = "test:sdr-only-tone";
+    let info = |sdr_only: bool| {
+        let mut info = raw();
+        let reg = crate::imported::Registration { look: Some(crate::profiles::Look::new(&look, true)), sdr_only, ..Default::default() };
+        info.profiles.set(id, reg);
+        info
+    };
+    let settings = |process: lightcraft_develop::Process, profile: bool| {
+        let mut s = hdr_on(3.0);
+        s.process = process.version();
+        if profile {
+            s.profile.id = id.into();
+            s.profile.amount = 100.0;
+        }
+        s
+    };
+    let float = |info: &SourceInfo, s: &DevelopSettings, depth: OutputDepth| {
+        let req = RenderRequest { depth, ..RenderRequest::fit(w, h) };
+        match render(&src, info, s, &req).deep.map(|d| d.samples) {
+            Some(DeepSamples::F32(v)) => v,
+            other => panic!("expected float samples, got {other:?}"),
+        }
+    };
+    use lightcraft_develop::Process;
+    let hdr = OutputDepth::F32Hdr;
+    let now = float(&info(true), &settings(Process::LATEST, true), hdr);
+    let whole = float(&info(true), &settings(Process::V31, true), hdr);
+    let photo = float(&info(true), &settings(Process::LATEST, false), hdr);
+    assert!(photo.iter().any(|&v| v > 2.0), "the photo reaches well above SDR white");
+    let (mut darker, mut kept) = (0, 0);
+    for ((n, wh), p) in now.chunks(3).zip(whole.chunks(3)).zip(photo.chunks(3)) {
+        // (the largest channel: the split is along each pixel's colour ray)
+        let m = |c: &[f32]| c.iter().copied().fold(0.0f32, f32::max);
+        let (n, wh, p) = (m(n), m(wh), m(p));
+        if p <= 1.0 {
+            // within SDR white the look applies as before
+            assert!((n - wh).abs() < 1e-4, "below SDR white: {n} vs {wh}");
+            darker += usize::from(n < p - 1e-3);
+        } else {
+            // the look's darkened part up to SDR white, and above it the photo's own headroom
+            assert!((n - (wh.min(1.0) + p - 1.0)).abs() < 1e-3, "above SDR white: {n}, look {wh}, photo {p}");
+            assert!(n > wh + 1e-3, "the headroom is not darkened by the look: {n} vs {wh}");
+            kept += 1;
+        }
+    }
+    assert!(darker > 0 && kept > 0, "the ramp has pixels on both sides: {darker} darkened, {kept} above SDR white");
+    // a profile that supports HDR, and an SDR render, take the look whole as before
+    let full = float(&info(false), &settings(Process::LATEST, true), hdr);
+    let full_v31 = float(&info(false), &settings(Process::V31, true), hdr);
+    assert!(full.iter().zip(&full_v31).all(|(a, b)| (a - b).abs() < 1e-5), "a profile that supports HDR is as on V31");
+    let sdr = float(&info(true), &settings(Process::LATEST, true), OutputDepth::F32Linear);
+    let sdr_v31 = float(&info(true), &settings(Process::V31, true), OutputDepth::F32Linear);
+    assert!(sdr.iter().zip(&sdr_v31).all(|(a, b)| (a - b).abs() < 1e-5), "an SDR render is as on V31");
+}
diff --git a/docs/process-versions.md b/docs/process-versions.md
index 3d7449e0d..ce0de0b5f 100644
--- a/docs/process-versions.md
+++ b/docs/process-versions.md
@@ -37,7 +37,9 @@ stronger Light sliders, issue #196) without changing a single photo someone has
 | **V28** | V26 plus: the camera look's chroma is bounded along each colour ray, so no channel falls as scene brightness rises, after the gamut map into any destination containing sRGB (#3865). Details below. |
 | **V29** *(none)* | Reserved by open pull request #5563. A photo saved with 29 renders as V28. |
 | **V30** | V28 with a gentler Dehaze slider. Positive values protect shadows near bright edges. Negative values add haze without lifting pure black (#1237). |
-| **V31** (the latest) | V30 plus even global Blacks steps on raws (#1371). Global Blacks on a raw outside the ProRAW chain, with its own camera curve, the fitted default curve (V18) or the generic curve, is one operator after the tone map and Contrast, before the curve stage's Whites (`light_v3::linear_blacks`): V4's fitted Blacks displacements, scaled in proportion to the slider directly in sRGB-encoded ProPhoto instead of through the fitted amount law, so each quarter of travel moves the shadows by about the same step. Negative drops are capped at 0.16 before scaling, with the same drop at the first two knots, so the black point advances by about ten 8-bit levels per quarter. On the generic curve Blacks leaves the tone map (`finish::base_tone`); Contrast stays where it was on every curve. CPU and GPU share the table through `FinishParams::light`. Masked Blacks, rendered images and the ProRAW chain render as on V30. |
+| **V31** | V30 plus even global Blacks steps on raws (#1371). Global Blacks on a raw outside the ProRAW chain, with its own camera curve, the fitted default curve (V18) or the generic curve, is one operator after the tone map and Contrast, before the curve stage's Whites (`light_v3::linear_blacks`): V4's fitted Blacks displacements, scaled in proportion to the slider directly in sRGB-encoded ProPhoto instead of through the fitted amount law, so each quarter of travel moves the shadows by about the same step. Negative drops are capped at 0.16 before scaling, with the same drop at the first two knots, so the black point advances by about ten 8-bit levels per quarter. On the generic curve Blacks leaves the tone map (`finish::base_tone`); Contrast stays where it was on every curve. CPU and GPU share the table through `FinishParams::light`. Masked Blacks, rendered images and the ProRAW chain render as on V30. |
+| **V32** to **V35** *(none)* | Reserved by open pull requests (#6877, #6879, #4103, #6917 and #3664). A photo saved with any of them renders as V31. |
+| **V36** (the latest) | V31 plus: an imported profile made for SDR only (`crs:SupportsHighDynamicRange` false) applies its look's Light and Tone Curve settings (Exposure, Contrast, Highlights, Shadows, Whites, Blacks, the parametric and point curves) up to SDR white in an HDR render, and the headroom above SDR white is what the photo's own settings make of it (#6852). The photo is rendered with the whole look and again with the look's tone left out (`profiles::Look::without_tone`); each pixel is the first held to SDR white along its colour ray (its largest channel at most 1) plus the second times `1 − 1/max` (its part above SDR white along its own ray), `lightcraft_pipeline::keep_headroom`. Under an Exposure −1 look a pixel the photo's own render puts at 1.5 keeps its 0.5 of headroom on top of the look's darkened SDR part, where V31 took the stop off the headroom as well. The look's colour, black and white, effects and vignette act on the whole range as before. CPU (`pipeline::render`) and GPU (`lightcraft_gpu::run`) decide with `lightcraft_pipeline::headroom_source`, so HDR exports with or without a gain map, the HDR histogram and Visualize HDR agree; such a render costs two renders. SDR renders, the SDR rendition of an HDR edit, profiles that support HDR and looks with no tone of their own render as on V31. |
 
 ### V30 — Dehaze
 
@@ -208,6 +210,7 @@ extra field and retain their existing cached renders. No cache-version bump is n
 
 | Date | Change | Summary |
 |---|---|---|
+| 2026-12-26 | minor | V36: an SDR-only profile's Light and Tone Curve settings leave the HDR headroom to the photo's own settings (#6852). 32 to 35 are reserved by open pull requests and render as V31. |
 | 2026-12-24 | minor | V31: global Blacks on raws moves the shadows in even steps (#1371), first claimed as 27. V1 to V30 keep their Blacks; 27 names no process and renders as V26. |
 | 2026-12-24 | minor | V30 revises positive and negative Dehaze (#1237). Process 29 still renders as V28. |
 | 2026-12-23 | minor | Document the corrected Sony M/S white balance reference for existing edits (#4078). |
diff --git a/docs/whats-new.md b/docs/whats-new.md
index 3e8745ad3..f7decf712 100644
--- a/docs/whats-new.md
+++ b/docs/whats-new.md
@@ -19,6 +19,12 @@
   exported metadata. Copies already in the library are unchanged: remove the keywords there if a copy has them.
 - If the catalog's keywords or captions could not be read at all, a new copy still takes them from its original.
 
+### SDR-only profiles leave the HDR highlights alone (process 36)
+- An imported profile made for standard dynamic range only now applies its Exposure, Contrast and other Light and
+  Tone Curve settings up to SDR white in an HDR edit. The highlights above SDR white keep the brightness your own
+  settings give them, in HDR exports and gain maps too (#6852). This is rendering process 36: photos you already
+  edited keep their look until you choose Photo ▸ Update to Current Process.
+
 ### Blacks moves raw shadows in even steps (process 31)
 - Global Blacks darkens or lifts the shadows of a raw photo in more even steps, with or without a camera look or an
   imported camera profile, and the black point moves from the first small step (#1371). ProRAW photos keep their own
diff --git a/docs/xmp-interop.md b/docs/xmp-interop.md
index f9017a856..b810c3883 100644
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
+darkening post-crop vignette darkens the part up to SDR white and leaves the excess above it). From process V36 the
+same holds for its Light and Tone Curve settings: the photo is rendered with the whole look and again without the
+look's tone, and each pixel is the first held to SDR white along its colour ray plus the part of the second above SDR
+white (`lightcraft_pipeline::headroom_source`, `keep_headroom`; CPU and GPU, so previews' HDR histogram, Visualize HDR
+and HDR exports with or without a gain map agree). Its other settings (colour, black and white, effects) act on the
+whole range. Before V36 the tone settings acted on the whole range too. `SupportsNormalDynamicRange`, `SupportsColor` and
 `SupportsMonochrome` are informational: a profile applies the same way to colour and black-and-white photos.
 
 A session keeps its own catalogue of what its imported profiles render with (a `.cube` LUT, or a look with its colour
```
