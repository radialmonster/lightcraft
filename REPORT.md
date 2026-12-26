# Issue 6077: HDR Clip colour table sees colour already mapped into the output gamut

Branch: claude/6077-fix
Head: 5be3bb94b7d0131cd3f450a2b57b5f676f22359f (one commit)
Base: 47d9fef1ba0863ad34ed246e7f08b36e9cc82767 (upstream/main)

## Recheck

Not fixed on main. No open or closed PR names 6077. Open PR #6924 (HDR Extend tables applied in their own
encoding, #6078) touches the same lines (the `match &p_lut` in finish.rs and the LUT block in finish.wgsl) but only
the Extend path; the two will conflict textually, not in behaviour.

## Measured first

A made-up Clip table that mutes colour by 40 % (Rec. 2020 or ProPhoto primaries, sRGB curve), sRGB HDR output at
peak 4, 6000 sampled colours inside the table's space up to 2x SDR white, only those sRGB can't hold (1114 and 1497):
current order against "table on the colour, then the gamut map" differs by mean 3.0 and 2.8 OkLab dE x100, worst
6.5 and 7.6, with 51 % and 39 % of colours above 2 (about one just-noticeable step). Gentler tables move less: a
15 % mute averages 1.3 to 1.5 (worst 2.8); a warm shift 0.6 to 1.2 (worst 1.9). On the GPU test scene with the
existing red/green swap Rec. 2020 table and a saturated edit, the two orders differ by mean 2.5 and up to 71 8-bit
sRGB steps. Visible, so the fix went ahead.

## Root cause

finish_pixels (crates/pipeline/src/finish.rs, the gamut map near the old line 1091) and finish.wgsl (gamut_apply
before the encode, old lines 1407-1426) map every colour into the output's 0..peak before the LUT step. The Clip
table's HDR bake already reaches below 0 and past SDR white (ColorTable::domain_below / domain) and lut_hdr / lut_hold
already handle signed colour, but nothing signed ever reached them: the gamut map had folded it onto the output's edge.
Looked once more for a deeper cause: the bake domain, hold and knees are correct for signed input (the existing test
an_hdr_colour_with_negative_output_components... drives lut_hdr directly and passes); only the render order is wrong.

## What changed

- New process V38 (crates/develop/src/settings.rs). 32 to 36 are taken by open work and 37 is assigned to the
  #2866 rework, so 38 is the next free number; 32 to 37 render as V31. docs/process-versions.md asks for a new
  process for any change in how existing settings render unless it is a crash/NaN/CPU-GPU-mismatch style fix;
  this changes the look of saved HDR edits with wide Clip tables, so it is a process.
- FinishParams::lut_signed: from V38, HDR, a colour table (not .cube), Clip, not SDR-only.
- CPU: with lut_signed the colour is encoded signed (odd-symmetric sRGB curve), goes through grain and lut_hdr as
  before, then is decoded, gamut-mapped into the output (same gamut_map_to, same luma, same peak) and re-encoded.
  The gamut warnings of soft proofing are worked out as before. SDR, .cube, Extend, SDR-only and V1 to V31 unchanged.
- GPU: the same in finish.wgsl behind a new LUT_SIGNED parameter; the existing encode moved into encode_out so the
  map after the table encodes exactly as before.
- Docs: process-versions.md (V32-V37 none, V38 row), xmp-interop.md (it claimed the signed colour reaches the table;
  now says from process 38), parity-checklist.md (LRC-DEV-PROCESS row and revision line), whats-new.md entry.

## Tests

- New: color_table_tests::in_hdr_a_clipping_table_wider_than_the_output_sees_the_colour_before_the_gamut_map. A green
  sRGB can't hold, a muting Rec. 2020 Clip table, HDR sRGB render: V38 matches the table applied to the colour then
  the gamut map (within 0.01 encoded), V31 is more than 4x further away, the result stays in 0..peak. Without the
  CPU change it fails (got [0.089, 0.342, 0.156], want [0.0, 0.314, 0.081]).
- GPU parity: the existing hdr_float_render_matches cases run on the latest process, so they now cover V38 with wide
  saturated colours; added two V31 cases so the old order stays checked on the GPU. With the shader change reverted
  (CPU kept) it fails: "HDR saturated colour table that clips to a wider space: mean 2.4862, max 71.007 steps".
  Run on llvmpipe with LIGHTCRAFT_GPU_ALLOW_SOFTWARE=1 (no hardware adapter here).

## Checks

Ran: cargo fmt; clippy -D warnings --all-targets on lightcraft-develop, -pipeline, -gpu (clean); lib tests of
develop (103 ok) and pipeline (638 ok, 3 ignored) at RUST_TEST_THREADS=2; gpu lib (75 ok) and gpu integration tests
(61 ok) on llvmpipe; engine lib tests filtered on "process" (22 ok); xtask layers, assets, roots, parity (all
OK); wasm32 cargo check of develop, pipeline and gpu (ok).
Not run: full `cargo xtask wasm` and the full `cargo xtask ci --quick` stopped at clippy on the known
drop_non_drop errors in lightcraft-ui-egui test files (not from this change), so its own test step did not run;
engine/mcp/ui-egui full suites; no hardware GPU.

## Follow-ups

- Possible, not verified: in SDR a Clip table of a wider space can return a colour outside the output's gamut (its
  bake stores the signed encoding, crates/pipeline/src/color_table/batch.rs bake_batch), which is then clamped per
  channel at the store instead of gamut-mapped (finish.rs, the SDR arm of `match &p_lut`). Scenario: a Rec. 2020
  table that saturates, sRGB SDR export, a vivid green. Left alone as the brief asked.
- Merge with #6924 will need a manual resolution in finish.rs and finish.wgsl (both edit the LUT step).

## Draft PR

Title: HDR: look a wide colour table up before fitting colour into the output (process 38)

Body:

In an HDR render, a profile's colour table that clips to its own space received colour that had already been
fitted into the output's gamut. A table made for a wider gamut than the output (Rec. 2020 or ProPhoto in an sRGB
render) then saw saturated colours folded onto the output's edge and could not tell them apart, although its
lookup already covers negative output values for them.

From rendering process 38, such a table sees the colour as the output's linear RGB has it, negative components
included, and the output's gamut map comes after the table. CPU and GPU share the rule (`FinishParams::lut_signed`,
`LUT_SIGNED` in `finish.wgsl`). SDR renders, `.cube` profiles, tables that extend their space, profiles made for SDR
only, and photos on processes 1 to 31 keep the earlier order.

How much it shows: with a made-up table that mutes colour by 40 % in Rec. 2020 or ProPhoto, out-of-sRGB HDR colours
moved by 2.8 to 3.0 OkLab ΔE×100 on average and up to 7.6; a gentle warm table by about 1. On the GPU test scene
the two orders differ by up to 71 8-bit steps.

Process numbers: 32 to 36 are taken by open pull requests and 37 by another one in preparation, so this uses 38;
32 to 37 render as 31 in this build. If those land first or are dropped, the number can move.

Tests: a CPU test that the table now sees the colour before the gamut map (fails without the change), and GPU parity
cases for both orders (the HDR cases on the latest process fail with only the shader change reverted). GPU tests ran
on a software Vulkan adapter. Ran fmt, clippy -D warnings on develop, pipeline and gpu, their tests, layers, assets,
roots, parity and a wasm check of the changed crates. Did not run the ui-egui, engine and mcp full suites.

Fixes #6077

## Diff

```diff
diff --git a/crates/develop/src/settings.rs b/crates/develop/src/settings.rs
index 5a9825616..195e19f42 100644
--- a/crates/develop/src/settings.rs
+++ b/crates/develop/src/settings.rs
@@ -163,13 +163,18 @@ pub enum Process {
     /// Contrast that scales the fitted Blacks displacements in proportion to the slider
     /// (`lightcraft_pipeline::light_v3`, issue #1371); V1 to V30 keep their Blacks.
     V31,
+    /// V31, with an HDR render's colour table that clips to its own space (`Gamut::Clip`) looking the colour up
+    /// before the output's gamut map, so a table wider than the output sees the colour as it is; the gamut map comes
+    /// after the table (`lightcraft_pipeline::finish::FinishParams::lut_signed`, issue #6077). V1 to V31 map into the
+    /// output first. Process numbers 32 to 37 name no process and render as V31 in this build.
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
@@ -193,8 +198,9 @@ impl Process {
         Process::V28,
         Process::V30,
         Process::V31,
+        Process::V38,
     ];
-    pub const LATEST: Process = Process::V31;
+    pub const LATEST: Process = Process::V38;
 
     pub const fn version(self) -> ProcessVersion {
         match self {
@@ -221,6 +227,7 @@ impl Process {
             Process::V28 => ProcessVersion(28),
             Process::V30 => ProcessVersion(30),
             Process::V31 => ProcessVersion(31),
+            Process::V38 => ProcessVersion(38),
         }
     }
 }
diff --git a/crates/gpu/src/params.rs b/crates/gpu/src/params.rs
index d98fe3f19..a9bd1ebf0 100644
--- a/crates/gpu/src/params.rs
+++ b/crates/gpu/src/params.rs
@@ -136,6 +136,9 @@ const FIELDS: &[(&str, usize)] = &[
     // a colour table that clips: linear output RGB to its linear RGB and back (`color_table::ClipSpace`)
     ("LUT_INTO", 9),
     ("LUT_BACK", 9),
+    // from V38, an HDR render's colour table that clips sees the colour before the output's gamut map
+    // (`FinishParams::lut_signed`)
+    ("LUT_SIGNED", 1),
     // soft proofing (matrix proofs; `ProofParams`): working → proof RGB, its luma, proof → output, warnings
     ("PROOF", 1),
     ("PROOF_M", 9),
@@ -578,6 +581,7 @@ pub fn finish_block(
         p.u("LUT_N", l.size as u32);
         p.f("LUT_AMT", *amount);
         p.b("LUT_CLIP", fp.lut_clips());
+        p.b("LUT_SIGNED", fp.lut_signed());
         let (k0, k1) = lightcraft_pipeline::color_table::hdr_knees(l.size, &l.domain_min, &l.domain_max);
         p.u("LUT_KNEE0", k0 as u32);
         p.u("LUT_KNEE", k1 as u32);
diff --git a/crates/gpu/src/wgsl/finish.wgsl b/crates/gpu/src/wgsl/finish.wgsl
index df6c63813..c2fc44f8a 100644
--- a/crates/gpu/src/wgsl/finish.wgsl
+++ b/crates/gpu/src/wgsl/finish.wgsl
@@ -99,6 +99,16 @@ fn srgb_exact(v: f32) -> f32 {
     return 1.055 * pow(v, 1.0 / 2.4) - 0.055;
 }
 
+// Linear output RGB `r`, already in the output's range, sRGB-encoded as the finish stores it: through the table
+// (`encode_srgb`), or for a deep render the exact curve, above 1 for an HDR render's values above SDR white.
+fn encode_out(r: vec3<f32>, deep: bool, hdr: bool) -> vec3<f32> {
+    if (deep) {
+        let q = select(clamp(r, vec3<f32>(0.0), vec3<f32>(1.0)), max(r, vec3<f32>(0.0)), hdr);
+        return vec3<f32>(srgb_exact(q.x), srgb_exact(q.y), srgb_exact(q.z));
+    }
+    return vec3<f32>(encode_srgb(r.x), encode_srgb(r.y), encode_srgb(r.z));
+}
+
 // `srgb_to_linear`.
 fn srgb_linear(v: f32) -> f32 {
     if (v <= 0.04045) {
@@ -1424,14 +1434,20 @@ fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
     if (pu(F_PROOF) != 0u && pu(F_PROOF_DISP_WARN) != 0u && warn == 0u && out_of_gamut(r, tg)) {
         warn = 2u;
     }
-    r = gamut_apply(r, oy, tg, peak);
+    // (from V38 an HDR render's colour table that clips sees the colour before the output's gamut map, which follows
+    // the table: `FinishParams::lut_signed`)
+    let signed = pu(F_LUT) != 0u && pu(F_LUT_SIGNED) != 0u;
+    if (!signed) {
+        r = gamut_apply(r, oy, tg, peak);
+    }
 
     // --- encode, curves, grain
-    var e = vec3<f32>(encode_srgb(r.x), encode_srgb(r.y), encode_srgb(r.z));
-    if (deep) {
-        // the exact curve; an HDR render's values above SDR white encode above 1
-        let q = select(clamp(r, vec3<f32>(0.0), vec3<f32>(1.0)), max(r, vec3<f32>(0.0)), hdr);
-        e = vec3<f32>(srgb_exact(q.x), srgb_exact(q.y), srgb_exact(q.z));
+    var e = encode_out(r, deep, hdr);
+    if (signed) {
+        // signed (the sRGB curve, odd-symmetric), for the colour table
+        for (var k = 0u; k < 3u; k++) {
+            e[k] = sign(r[k]) * srgb_exact(abs(r[k]));
+        }
     }
     if (pu(F_CURVES) != 0u) {
         let e0 = e;
@@ -1489,6 +1505,14 @@ fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
             e = e + (m - e) * pf(F_LUT_AMT);
         }
     }
+    if (signed) {
+        // the output's gamut map, after the colour table
+        var lin = e;
+        for (var k = 0u; k < 3u; k++) {
+            lin[k] = sign(e[k]) * srgb_linear(abs(e[k]));
+        }
+        e = encode_out(gamut_apply(lin, oy, gamut_scale(lin, oy, peak), peak), deep, hdr);
+    }
     if (warn == 1u) {
         e = vec3<f32>(PROOF_DEST_R, PROOF_DEST_G, PROOF_DEST_B);
     } else if (warn == 2u) {
diff --git a/crates/gpu/tests/it/equivalence.rs b/crates/gpu/tests/it/equivalence.rs
index a5abae1fc..30b53e775 100644
--- a/crates/gpu/tests/it/equivalence.rs
+++ b/crates/gpu/tests/it/equivalence.rs
@@ -2449,6 +2449,14 @@ fn hdr_float_render_matches() {
     s.profile.id = "lut:gpu-test-hdr-clip-2020".into();
     s.profile.amount = 100.0;
     check_hdr("HDR colours outside a clipping table's space", &vivid, &with_lut, &s, &req, true);
+    // from V38 the colour reaches that table before the output's gamut map, which follows the table
+    // (`FinishParams::lut_signed`); V1 to V31 map into the output first
+    let mut s = hdr(Process::V31);
+    s.profile.id = "lut:gpu-test-hdr-clip-2020".into();
+    s.profile.amount = 100.0;
+    check_hdr("V31 HDR colours outside a clipping table's space", &vivid, &with_lut, &s, &req, true);
+    saturated(&mut s);
+    check_hdr("V31 HDR saturated colour table that clips to a wider space", &src, &with_lut, &s, &req, true);
     // a profile made for SDR only: the photo's darkening vignette darkens the range up to SDR white and keeps the
     // headroom above it (`VIG_KEEP`), in each style
     // (a look that changes the photo, at Amount 100: an empty one, or one at 0 %, isn't in the render at all, and being
diff --git a/crates/pipeline/src/color_table_tests.rs b/crates/pipeline/src/color_table_tests.rs
index cca3a5c69..fb7b1b7f7 100644
--- a/crates/pipeline/src/color_table_tests.rs
+++ b/crates/pipeline/src/color_table_tests.rs
@@ -688,3 +688,58 @@ fn curve_samples_and_colour_probes_never_bake_the_table() {
         assert_eq!(color_table::computing::count() - before, 1);
     });
 }
+
+/// The middle pixel of a flat photo of linear Rec. 2020 colour `c`, rendered in HDR into `space` (linear, values above
+/// SDR white kept) on `process` with `id` as its profile at 100 %, and the render's peak.
+fn render_hdr_colour(id: &str, c: [f32; 3], space: OutputSpace, process: lightcraft_develop::Process) -> ([f64; 3], f32) {
+    let mut s = DevelopSettings { process: process.version(), ..DevelopSettings::default() };
+    s.profile.id = id.into();
+    s.hdr.enabled = true;
+    s.hdr.max_ev = 2.0;
+    let mut req = RenderRequest::fit(16, 8);
+    req.depth = OutputDepth::F32Hdr;
+    req.space = space;
+    let src = Arc::new(Rgb32f::from_fn(16, 8, |_, _| c));
+    let r = crate::render(&src, &info(), &s, &req);
+    let Some(DeepSamples::F32(v)) = r.deep.map(|d| d.samples) else { panic!("no float render") };
+    let i = (4 * 16 + 8) * 3;
+    ([v[i], v[i + 1], v[i + 2]].map(f64::from), s.hdr.peak())
+}
+
+/// In HDR a colour table that clips to a space wider than the output's sees the colour as it is, outside the output's
+/// gamut too, and the output's gamut map comes after it (from process V38, issue #6077): a table that mutes colour
+/// brings a green the output can't hold back from where the gamut map would have folded it. Before, the colour was
+/// mapped into the output first, and the table muted the folded colour instead. Earlier processes and SDR renders keep
+/// that order.
+#[test]
+fn in_hdr_a_clipping_table_wider_than_the_output_sees_the_colour_before_the_gamut_map() {
+    use lightcraft_develop::Process;
+    let mute = |c: [f64; 3]| {
+        let m = (c[0] + c[1] + c[2]) / 3.0;
+        c.map(|v| m + (v - m) * 0.6)
+    };
+    // Rec. 2020 primaries, sRGB curve, clip
+    let t = color_table::decode(&table(33, mute, (4, 1, 0, 0.0, 2.0))).unwrap();
+    let id = "lut:test-table-hdr-wide-clip";
+    let green = [0.06f32, 0.45, 0.05];
+    // the colour the table should see: the render without a table, in a space that holds it, as linear sRGB
+    let (in2020, peak) = render_hdr_colour("lut:test-table-hdr-wide-none", green, OutputSpace::Rec2020, Process::V38);
+    let to_srgb = REC2020.to_space(&SRGB);
+    let lin = to_srgb.apply(in2020);
+    assert!(lin.iter().any(|v| *v < -0.02), "a colour sRGB can't hold: {lin:?}");
+    // the table applied to it directly, then the gamut map into sRGB
+    let into = REC2020.to_space(&t.primaries.space()).mul(&SRGB.to_space(&REC2020));
+    let back = into.inverse().unwrap();
+    let looked = back.apply(t.apply_encoded(into.apply(lin).map(|v| t.transfer.encode(v)), 1.0).map(|v| t.transfer.decode(v)));
+    let luma = OutputSpace::Srgb.luma();
+    let want = crate::finish::gamut_map_to(looked.map(|v| v as f32), luma, peak).0.map(f64::from);
+    with_table(id, &table(33, mute, (4, 1, 0, 0.0, 2.0)), || {
+        let (now, _) = render_hdr_colour(id, green, OutputSpace::Srgb, Process::V38);
+        let (before, _) = render_hdr_colour(id, green, OutputSpace::Srgb, Process::V31);
+        let off = |a: [f64; 3]| enc(a).iter().zip(enc(want)).map(|(x, y)| (x - y).abs()).fold(0.0, f64::max);
+        assert!(off(now) < 0.01, "V38: the table on the colour, then the map: {now:?}, want {want:?}");
+        assert!(off(before) > 4.0 * off(now).max(0.005), "V31 maps first and the table mutes the folded colour: {before:?}");
+        // within the output's range after the table
+        assert!(now.iter().all(|v| (-1e-4..=f64::from(peak) + 1e-4).contains(v)), "{now:?}");
+    });
+}
diff --git a/crates/pipeline/src/finish.rs b/crates/pipeline/src/finish.rs
index 0945b6293..c29dce5be 100644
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
@@ -355,6 +357,9 @@ pub struct FinishParams {
     /// The colour table of the profile and the Amount it is baked at: [`Self::lut`] resamples it
     /// for `to_out` with its Amount baked in (amount 1), once `to_out` is final.
     pub table: Option<TableAt>,
+    /// From process V38: an HDR render looks a colour table that clips up before the output's gamut map
+    /// ([`Self::lut_signed`]).
+    pub signed_clip_lookup: bool,
     /// [`Self::table`]'s bake, made on first use ([`Self::lut`]) and forgotten when `to_out` changes
     /// ([`Self::for_display`]): a bake per Amount is what an Amount drag costs, so parameters built for
     /// the output space and then turned to a display's (or never asked for their LUT: colour
@@ -527,6 +532,7 @@ impl FinishParams {
             light: crate::light_v3::LightOps::new(s, info),
             cube,
             table,
+            signed_clip_lookup: s.process.process() >= Process::V38,
             baked: std::sync::OnceLock::new(),
             ops: ColorOps::new(s),
             curves: if s.process.process() < Process::V18 { curve_luts(&s.curve) } else { None },
@@ -629,6 +635,17 @@ impl FinishParams {
     pub fn lut_clip_space(&self) -> Option<crate::color_table::ClipSpace> {
         self.table.as_ref().filter(|_| self.lut_clips()).map(|t| t.table.clip_space(&self.to_out))
     }
+
+    /// Whether an HDR render looks its colour table up before the output's gamut map (from process V38, issue #6077):
+    /// with a table that clips to its space ([`Self::lut_clips`]) the colour reaches the table signed, as the
+    /// output's linear RGB has it (a colour of a wider space than the output's has negative components), and the
+    /// output's gamut map comes after the table. Mapping into the output first folds a colour the output can't hold
+    /// onto its edge, so a table of a wider space couldn't tell it from the colour it was folded onto. SDR, a
+    /// `.cube` LUT, a table that extends its space and a profile made for SDR only keep the gamut map before the
+    /// LUT, as V1 to V31 do for every table.
+    pub fn lut_signed(&self) -> bool {
+        self.signed_clip_lookup && self.peak > 1.0 && self.cube.is_none() && self.lut_clips()
+    }
 }
 
 /// A profile's colour table as a render applies it.
@@ -798,14 +815,21 @@ pub fn base_tone(s: &DevelopSettings, info: &SourceInfo, peak: f32) -> ToneMap {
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
 
@@ -969,6 +993,9 @@ fn finish_pixels<const GLOBAL_ONLY: bool, T: Copy + Default + Send>(
     // decode or bake a profile's colour table they don't use)
     let p_lut = if stop == Stop::Output { fp.lut().cloned() } else { None };
     let lut_clip = fp.lut_clip_space();
+    // (from V38 an HDR render's clipping colour table sees the colour before the output's gamut map, which follows
+    // the table: `FinishParams::lut_signed`)
+    let signed = p_lut.is_some() && fp.lut_signed();
     let lut_knees = p_lut.as_ref().map_or((0, 0), |(l, _)| {
         let (k0, k1) = crate::color_table::hdr_knees(l.size, &l.domain_min, &l.domain_max);
         (k0 as u32, k1 as u32)
@@ -1070,7 +1097,7 @@ fn finish_pixels<const GLOBAL_ONLY: bool, T: Copy + Default + Send>(
             // --- gamut map to the output space (desaturate towards luminance until in range);
             // soft proofing maps into the proof space first and shows that in the output space
             let mut warn = None;
-            let mut r = match &fp.proof {
+            let r = match &fp.proof {
                 Some(pp) if pp.table.is_some() => {
                     let (q, dist) = pp.table.as_ref().map_or((d, 0.0), |t| t.sample(d));
                     if pp.dest_warning && dist > crate::output::PROOF_GAMUT_TOLERANCE {
@@ -1092,10 +1119,8 @@ fn finish_pixels<const GLOBAL_ONLY: bool, T: Copy + Default + Send>(
             if fp.proof.as_ref().is_some_and(|pp| pp.display_warning) && warn.is_none() && out_of_gamut(r, t) {
                 warn = Some(crate::output::PROOF_DISPLAY_WARNING);
             }
-            r = mapped;
-            // --- encode, curves, grain
-            let mut e = if hdr {
-                // HDR: the (unbounded) sRGB curve, so values above SDR white encode above 1
+            // HDR: the (unbounded) sRGB curve, so values above SDR white encode above 1
+            let encode_hdr = |r: [f32; 3]| {
                 r.map(|v| {
                     if v > 1.0 {
                         linear_to_srgb(v)
@@ -1105,10 +1130,17 @@ fn finish_pixels<const GLOBAL_ONLY: bool, T: Copy + Default + Send>(
                         encode_srgb(srgb, v)
                     }
                 })
+            };
+            // --- encode, curves, grain
+            let mut e = if signed {
+                // signed (the sRGB curve, odd-symmetric), for the colour table; the gamut map follows it
+                r.map(|v| linear_to_srgb(v.abs()).copysign(v))
+            } else if hdr {
+                encode_hdr(mapped)
             } else if exact {
-                r.map(|v| linear_to_srgb(v.clamp(0.0, 1.0)))
+                mapped.map(|v| linear_to_srgb(v.clamp(0.0, 1.0)))
             } else {
-                r.map(|v| encode_srgb(srgb, v))
+                mapped.map(|v| encode_srgb(srgb, v))
             };
             if let Some(l) = curves {
                 let e0 = e;
@@ -1141,6 +1173,12 @@ fn finish_pixels<const GLOBAL_ONLY: bool, T: Copy + Default + Send>(
                 }
                 None => e,
             };
+            // (the output's gamut map, after the colour table: `FinishParams::lut_signed`)
+            let e = if signed {
+                encode_hdr(gamut_map_to(e.map(|v| lightcraft_color::transfer::srgb_to_linear(v.abs()).copysign(v)), *out_luma, peak).0)
+            } else {
+                e
+            };
             *px = store(vx_u + x, vy_u + y, warn.unwrap_or(e));
         }
     });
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
diff --git a/docs/parity-checklist.md b/docs/parity-checklist.md
index 564884731..a07992559 100644
--- a/docs/parity-checklist.md
+++ b/docs/parity-checklist.md
@@ -752,7 +752,7 @@ From `08-lightroom-classic-extras.md` (Classic-only features) and part 2 of `06-
 | LRC-DEV-CALIB | Calibration panel | P1 | ✅ | `ctl:calibration.*` | |
 | LRC-DEV-TAT | Targeted adjustment tools | P1 | ✅ | `cmd:develop.targeted` (`target`: curve / hue / sat / lum) | |
 | LRC-DEV-DEFAULTS | Per-camera raw defaults | P1 | ✅ | `cmd:library.preferences` (`camera`, `import.perCamera`), `crates/ui-egui/src/dialogs/settings.rs` | Settings → Import: raw default and per-camera presets |
-| LRC-DEV-PROCESS | Process versions, Update to Current Process | P1 | ✅ | `cmd:develop.updateProcess`, `cmd:develop.reset`, `cmd:develop.get`, `crates/develop/src/settings.rs`, `crates/pipeline/src/finish.rs`, `docs/process-versions.md` | Each photo keeps its saved rendering process. V1 is legacy, V2 preserves Highlights/Shadows detail, V3 is pixel-scale sharpening, V4 calibrates camera-look Contrast and Blacks, V5 rolls raw tone curves off into white in stops (#1632), V6 takes colour noise reduction to the joint method (#815), V7 draws film grain from crystal layers, V8 keeps the gaps in dark lettering under Highlights and Shadows (#3460), V10 checks the Bradford white-balance fallback (craft-libs#587), V13 eases global Shadows off at large amounts and has negative Texture and the Global grading wheel act less, as measured against Lightroom exports (#523), V14 pins Heal and Remove spots to the photo on the spot's edge, V17 renders Apple ProRAW in Lightroom's fitted tone chain, V18 measures Whites, the tone curves, the colour mixer and Colour Grading against Lightroom and keeps hue through the master curve, V26 bounds the Bradford white-balance fallback at extreme tint so low-temperature tint stays continuous (#5615), V31 moves raw shadows in even steps under global Blacks (#1371); 25 and 27 name no process and render as V24 and V26 (29 is reserved and renders as V28). New photos and Reset use the latest; Update is one undoable step and never downgrades a future number. Copy/paste/sync preserve the receiving process. Persistent render keys include the resolved process from V3 on; V1/V2 keys remain unchanged. |
+| LRC-DEV-PROCESS | Process versions, Update to Current Process | P1 | ✅ | `cmd:develop.updateProcess`, `cmd:develop.reset`, `cmd:develop.get`, `crates/develop/src/settings.rs`, `crates/pipeline/src/finish.rs`, `docs/process-versions.md` | Each photo keeps its saved rendering process. V1 is legacy, V2 preserves Highlights/Shadows detail, V3 is pixel-scale sharpening, V4 calibrates camera-look Contrast and Blacks, V5 rolls raw tone curves off into white in stops (#1632), V6 takes colour noise reduction to the joint method (#815), V7 draws film grain from crystal layers, V8 keeps the gaps in dark lettering under Highlights and Shadows (#3460), V10 checks the Bradford white-balance fallback (craft-libs#587), V13 eases global Shadows off at large amounts and has negative Texture and the Global grading wheel act less, as measured against Lightroom exports (#523), V14 pins Heal and Remove spots to the photo on the spot's edge, V17 renders Apple ProRAW in Lightroom's fitted tone chain, V18 measures Whites, the tone curves, the colour mixer and Colour Grading against Lightroom and keeps hue through the master curve, V26 bounds the Bradford white-balance fallback at extreme tint so low-temperature tint stays continuous (#5615), V31 moves raw shadows in even steps under global Blacks (#1371), V38 has an HDR render's clipping colour table look the colour up before the output's gamut map (#6077); 25 and 27 name no process and render as V24 and V26 (29 is reserved and renders as V28; 32 to 37 name none and render as V31). New photos and Reset use the latest; Update is one undoable step and never downgrades a future number. Copy/paste/sync preserve the receiving process. Persistent render keys include the resolved process from V3 on; V1/V2 keys remain unchanged. |
 | LRC-DEV-VIEWOPTIONS | Develop view options | P2 | 🟡 | `cmd:view.viewOptions`, `crates/ui-egui/src/dialogs/settings.rs` (`view_options`) | View ▸ Loupe Overlay ▸ View Options… (⌘J), the Loupe View part: Show Info Overlay with Info 1 / Info 2, and the three lines of each (none, file name, capture date, dimensions, exposure, camera, lens, camera + lens) with Use Defaults; Show Briefly When Photo Changes under each Info (one at most): with the overlay off, that Info shows for 3 s each time the loupe changes photo; General's Show message when loading or rendering photos (on by default; off, only a render still on its way after 3 s says "Rendering…"; it waits 0.5 s with the message on: `RENDERING_AFTER_SECS`, `SLOW_RENDERING_AFTER_SECS` in `crates/ui-egui/src/panels/detail/info.rs`); applied as they change, saved with the app settings; `view.viewOptions {info1, info2, briefly, loupeMessages}` sets them for agents. Not yet: the Grid View tab, more fields (ratings, metadata, copy name), the video-frame option |
 | LRC-DEV-LOUPEOVERLAY | Loupe overlay: layout image | P2 | 🟡 | `cmd:view.chooseLayoutImage`, `cmd:view.layoutImage`, `cmd:view.layoutImageOpacity`, `cmd:view.layoutImageMatte`, `crates/ui-egui/src/panels/layout_overlay.rs` | View ▸ Loupe Overlay: a PNG with transparency (a cover layout, a banner's safe areas) fitted and centred over the loupe photo, following zoom and pan; opacity and matte (the photo darkened outside the graphic's box) in steps; ⌥⌘O shows / hides it; read off the UI thread; saved with the UI state. Not yet: the Grid and Guides overlays, moving and resizing the layout with ⌘ held, free opacity / matte sliders |
 | LRC-DEV-VIDEO | Video frame capture | P2 | ⬜ | | |
@@ -832,6 +832,7 @@ GPU equivalence covers V18, V26 and V28 in SDR and HDR.
 
 | Date | Change | Summary |
 |---|---|---|
+| 2026-12-26 | patch | LRC-DEV-PROCESS: from process V38 an HDR render's colour table that clips to its own space sees the colour before the output's gamut map, which follows the table (#6077); V1 to V31 keep their order. Status and counts unchanged. |
 | 2026-12-25 | patch | LR-EDIT-COLOR-GRADING: a menu on each wheel to copy, paste and reset it, or reset all four (`grading.copyWheel`, `grading.pasteWheel`, `grading.resetWheel`, #6524). Status and counts unchanged. |
 | 2026-12-25 | minor | LR-LIB-DELETE: Move Files to Trash… in the app (Photo menu, grid menu, Recently Deleted), in the background with a separate question before erasing; MCP needs `--allow-trash-files` (#2943). Status and counts unchanged. |
 | 2026-12-24 | minor | LR-EDIT-LIGHT-BLACKS, LRC-DEV-PROCESS: from process V31 global Blacks on raws moves the shadows in even steps (#1371); V1 to V30 keep their Blacks; statuses unchanged |
diff --git a/docs/process-versions.md b/docs/process-versions.md
index 3d7449e0d..bd4903552 100644
--- a/docs/process-versions.md
+++ b/docs/process-versions.md
@@ -37,7 +37,9 @@ stronger Light sliders, issue #196) without changing a single photo someone has
 | **V28** | V26 plus: the camera look's chroma is bounded along each colour ray, so no channel falls as scene brightness rises, after the gamut map into any destination containing sRGB (#3865). Details below. |
 | **V29** *(none)* | Reserved by open pull request #5563. A photo saved with 29 renders as V28. |
 | **V30** | V28 with a gentler Dehaze slider. Positive values protect shadows near bright edges. Negative values add haze without lifting pure black (#1237). |
-| **V31** (the latest) | V30 plus even global Blacks steps on raws (#1371). Global Blacks on a raw outside the ProRAW chain, with its own camera curve, the fitted default curve (V18) or the generic curve, is one operator after the tone map and Contrast, before the curve stage's Whites (`light_v3::linear_blacks`): V4's fitted Blacks displacements, scaled in proportion to the slider directly in sRGB-encoded ProPhoto instead of through the fitted amount law, so each quarter of travel moves the shadows by about the same step. Negative drops are capped at 0.16 before scaling, with the same drop at the first two knots, so the black point advances by about ten 8-bit levels per quarter. On the generic curve Blacks leaves the tone map (`finish::base_tone`); Contrast stays where it was on every curve. CPU and GPU share the table through `FinishParams::light`. Masked Blacks, rendered images and the ProRAW chain render as on V30. |
+| **V31** | V30 plus even global Blacks steps on raws (#1371). Global Blacks on a raw outside the ProRAW chain, with its own camera curve, the fitted default curve (V18) or the generic curve, is one operator after the tone map and Contrast, before the curve stage's Whites (`light_v3::linear_blacks`): V4's fitted Blacks displacements, scaled in proportion to the slider directly in sRGB-encoded ProPhoto instead of through the fitted amount law, so each quarter of travel moves the shadows by about the same step. Negative drops are capped at 0.16 before scaling, with the same drop at the first two knots, so the black point advances by about ten 8-bit levels per quarter. On the generic curve Blacks leaves the tone map (`finish::base_tone`); Contrast stays where it was on every curve. CPU and GPU share the table through `FinishParams::light`. Masked Blacks, rendered images and the ProRAW chain render as on V30. |
+| **V32** to **V37** *(none)* | No process has these numbers yet (open pull requests may take them). A photo saved with one renders as V31, and Update to Current Process moves it to the latest. |
+| **V38** (the latest) | V31 plus: in an HDR render, a profile's colour table that clips to its own space (*clip*, [xmp-interop.md](xmp-interop.md)) looks the colour up before the output's gamut map, and the gamut map follows the table (issue #6077, `finish::FinishParams::lut_signed`). The colour reaches the table signed, as the output's linear RGB has it: a colour of a wider space than the output's, such as a saturated Rec. 2020 green in an sRGB render, has negative components there. V1 to V31 map it into the output first, onto the edge of the output's gamut along a line towards its luminance, so a table of a wider space could no longer tell it from the other colours folded onto the same point: a table that mutes colours by 40 % in Rec. 2020 or ProPhoto then gave out-of-sRGB colours 2.8 to 3.0 OkLab ΔE×100 away from the table applied to the colour itself on average, up to 7.6. SDR renders, `.cube` LUTs, tables that extend their space and profiles made for SDR only keep the order of V31 (gamut map, then the LUT), as do colours the output holds (the table sees the same colour either way). CPU (`finish::finish_pixels`) and GPU (`finish.wgsl`, `LUT_SIGNED`) share the rule. |
 
 ### V30 — Dehaze
 
diff --git a/docs/whats-new.md b/docs/whats-new.md
index 0eeaafb93..34db145db 100644
--- a/docs/whats-new.md
+++ b/docs/whats-new.md
@@ -19,6 +19,13 @@
   exported metadata. Copies already in the library are unchanged: remove the keywords there if a copy has them.
 - If the catalog's keywords or captions could not be read at all, a new copy still takes them from its original.
 
+### Wide colour tables keep vivid colours in HDR (process 38)
+- In an HDR render, a profile's colour table made for a wider gamut than the output (Rec. 2020 or ProPhoto in an sRGB
+  render, say) now sees vivid colours as they are, before they are fitted into the output, instead of after (#6077).
+  Such a table's look on saturated greens, blues and reds now follows the table. SDR renders and `.cube` profiles are
+  unchanged. This is rendering process 38: photos you already edited keep their look until you choose Photo ▸
+  Update to Current Process.
+
 ### Blacks moves raw shadows in even steps (process 31)
 - Global Blacks darkens or lifts the shadows of a raw photo in more even steps, with or without a camera look or an
   imported camera profile, and the black point moves from the first small step (#1371). ProRAW photos keep their own
diff --git a/docs/xmp-interop.md b/docs/xmp-interop.md
index f9017a856..e8f088ab4 100644
--- a/docs/xmp-interop.md
+++ b/docs/xmp-interop.md
@@ -483,7 +483,7 @@ over unchanged (also when rendering in HDR: a *clip* table clips only what falls
 above SDR white of the output that its space still holds, such as an sRGB red of 1.2 through a Rec.2020 table, keeps
 its headroom, the table being resampled over as much of the output encoding as its space reaches, up to the render's
 peak and below 0 (a colour of a wider space than the output's, such as a saturated Rec.2020 colour in sRGB, has
-negative output components, and reaches the table as it is), on an SDR render's grid from 0 to SDR white and coarser
+negative output components, and from rendering process 38 reaches the table as it is, the output's gamut map following the table; processes 1 to 31 map it into the output first, onto the edge of its gamut, issue #6077), on an SDR render's grid from 0 to SDR white and coarser
 ones beyond it, so a colour in SDR range comes out the same in an HDR render as in an SDR one — while an *extend* table carries the part above SDR white over; a profile marked `SupportsHighDynamicRange="False"` never
 clips the headroom, whatever its table's rule). The import row says `colorTable: "supported"` — with
 `curveAssumed: true` and the note "its colour table applies with an assumed tone curve (Rec. 2020's)" for a
```
