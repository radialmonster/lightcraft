# 6188: stated 35 mm format on a strip with no visible holes

Branch: claude/6188-fix, head 753ea38f904708b1134b908c0cfb6574a9c0f290, base upstream/main 47d9fef1ba0863ad34ed246e7f08b36e9cc82767 (one commit).

## Root cause
crates/film/src/strip.rs, decide(): with two strip edges and no sprocket holes in view the film width cannot tell 35 mm from 120. With no hint the strip is read as 120; a stated 35 mm, half frame or panoramic format set is_120 = false and the 35 mm scale outright (width / 35 mm). Nothing later checked that scale, and analyze() quietly fell back to the expected 24 mm band when the long edges were not found, so a 120 strip got a confident 35 mm crop at the wrong scale (reproduced: 120 6x4.5 stated as 35 mm cropped with confidence 0.67). #5786 (7e3780759) let stated 35 mm formats compete within the family; it did not cover the scale itself coming only from the hint.

## What changed
- Layout gets a stated flag: 35 mm scale taken from the format asked for, with no holes to confirm it.
- analyze(): in that case the frame's long edges must be found (non-zero share) at the 35 mm image band height (the same 6 % tolerance used to accept the edges); otherwise Declined(FormatMismatch). The holes-confirmed and no-hint paths are unchanged; #6104's other cases untouched.
- docs/convert-negative.md: one sentence on this. No What's New line (the neighbouring #5786 fix had none).

## Tests
New strip::tests::a_stated_35mm_format_on_a_strip_with_no_holes_needs_the_frame_to_fit_35mm (made-up strips): 120 strips (6x4.5, 6x6, 6x7, 6x9) stated as 35 mm, half frame and panoramic are declined; 35 mm full, half and panoramic strips with the holes out of view, stated correctly, still crop within 2 % and name the format. With the new check disabled it fails (120 6x4.5 stated as 35 mm returned Ok). It asserts is_err for the 120 cases, as some are declined as Uncertain by other checks.

## Checks
Ran: cargo fmt; cargo clippy -p lightcraft-film --all-targets -D warnings (clean); cargo test -p lightcraft-film --lib at RUST_TEST_THREADS=2 (79 passed); cargo check --target wasm32-unknown-unknown -p lightcraft-film (clean, after installing the missing wasm target); cargo xtask layers (OK).
cargo xtask ci --quick stopped at clippy on the known drop_non_drop errors in lightcraft-ui-egui test files, so its later steps did not run. Not run: xtask parity (stopped; no command ids changed), full workspace tests, workspace-wide wasm check.

## Follow-ups
- crates/film/src/strip.rs analyze(): a 35 mm strip with hidden holes whose long edges are faded (no density step) is now declined when stated, instead of cropped at the assumed band. A refusal, not a wrong crop; a second confirmation (e.g. the frame pitch) could recover it.

## Draft PR
Title: Decline a stated 35 mm format on a hole-less strip the frame does not fit

Body:
With two strip edges and no sprocket holes in view, the film width alone cannot tell 35 mm from 120. A stated 35 mm, half frame or panoramic format set the 35 mm scale outright, so a 120 strip was cropped confidently at the wrong scale instead of being declined.

Now that scale has to be borne out by the frame's long edges at the 35 mm image band; otherwise the holder detector declines with a format mismatch. A 35 mm strip whose holes are out of view is still cropped when its format is stated. A new test covers 120 strips stated as each 35 mm format and 35 mm strips with hidden holes; it fails without the change.

Fixes #6188

## Diff
```diff
diff --git a/crates/film/src/strip.rs b/crates/film/src/strip.rs
index 15b17c6b8..82b5d3d03 100644
--- a/crates/film/src/strip.rs
+++ b/crates/film/src/strip.rs
@@ -513,6 +513,9 @@ struct Layout {
     trust: f32,
     /// 120 film assumed from two strip edges and no holes, with no format asked for.
     guess: bool,
+    /// 35 mm film taken from the format asked for, with no holes to show it: only the frame's long
+    /// edges at the 35 mm band can confirm the scale.
+    stated: bool,
 }
 
 fn holes_fit(b: &HoleBand, lo: Option<Step>, hi: Option<Step>, w_cells: Option<f32>) -> bool {
@@ -558,6 +561,7 @@ fn decide(lo: Option<Step>, hi: Option<Step>, bands: &[HoleBand], hint: Option<F
             is_120,
             trust: if is_120 { 0.85 } else { 1.0 },
             guess: is_120 && hint.is_none(),
+            stated: !is_120 && fit.is_empty(),
         });
     }
     // one edge or none: the scale comes from the holes
@@ -573,19 +577,19 @@ fn decide(lo: Option<Step>, hi: Option<Step>, bands: &[HoleBand], hint: Option<F
     });
     if let Some((a, b)) = pair {
         let s = (a.pitch + b.pitch) / 2.0 / HOLE_PITCH;
-        return Ok(Layout { s, centres: vec![(a.centre + b.centre) / 2.0], is_120: false, trust: 0.9, guess: false });
+        return Ok(Layout { s, centres: vec![(a.centre + b.centre) / 2.0], is_120: false, trust: 0.9, guess: false, stated: false });
     }
     let [one] = fit[..] else { return Err(Outcome::NotFilm) };
     let s = one.pitch / HOLE_PITCH;
     let half = WIDTH_35 / 2.0 * s;
     if let Some(e) = lo {
-        return Ok(Layout { s, centres: vec![e.pos + half], is_120: false, trust: 0.85, guess: false });
+        return Ok(Layout { s, centres: vec![e.pos + half], is_120: false, trust: 0.85, guess: false, stated: false });
     }
     if let Some(e) = hi {
-        return Ok(Layout { s, centres: vec![e.pos - half], is_120: false, trust: 0.85, guess: false });
+        return Ok(Layout { s, centres: vec![e.pos - half], is_120: false, trust: 0.85, guess: false, stated: false });
     }
     let off = (WIDTH_35 / 2.0 - HOLE_ROW) * s;
-    Ok(Layout { s, centres: vec![one.centre + off, one.centre - off], is_120: false, trust: 0.65, guess: false })
+    Ok(Layout { s, centres: vec![one.centre + off, one.centre - off], is_120: false, trust: 0.65, guess: false, stated: false })
 }
 
 // ---- the frame's long edges --------------------------------------------------------------------
@@ -1008,7 +1012,13 @@ fn analyze(r: &Raster, lay: &Layout, c: f32, hint: Option<Format>, fallback: [f3
     let top = refine_edge(r, &us, vt0, s, true);
     let bot = refine_edge(r, &us, vb0, s, false);
     // the band is about the right height: otherwise the edges found are not the frame's
-    let (vt, vb) = if ((bot.pos - top.pos) / (2.0 * half) - 1.0).abs() < 0.06 { (top.pos, bot.pos) } else { (vt0, vb0) };
+    let band_fits = ((bot.pos - top.pos) / (2.0 * half) - 1.0).abs() < 0.06;
+    // a 35 mm scale that only the format asked for gives (no holes in view) must be borne out by the frame's
+    // long edges, or a wider film such as 120 is cropped at the wrong scale
+    if lay.stated && !(band_fits && top.share > 0.0 && bot.share > 0.0) {
+        return Err(Outcome::Declined(NoFrame::FormatMismatch));
+    }
+    let (vt, vb) = if band_fits { (top.pos, bot.pos) } else { (vt0, vb0) };
     let pr = profile(r, vt, vb, s, fallback).ok_or(Outcome::Declined(NoFrame::Uncertain))?;
     let formats: Vec<Format> = match hint {
         Some(f) if f.is_120() != lay.is_120 => return Err(Outcome::Declined(NoFrame::FormatMismatch)),
@@ -1415,6 +1425,28 @@ mod tests {
         assert!(f(Some(Format::Half)).is_err());
     }
 
+    #[test]
+    fn a_stated_35mm_format_on_a_strip_with_no_holes_needs_the_frame_to_fit_35mm() {
+        let find_as = |s: &Strip, f| find(s, Method::Holder, Some(f));
+        // 120 strips: two film edges and no holes, so the width alone cannot tell the film apart
+        for len in [41.5f32, 56.0, 69.0, 84.0] {
+            let s = Strip { angle: 1.5, start: (240.0 - len * 3.8 / 2.0).max(40.0), ..Strip::mm120(len) };
+            for f in [Format::Mm35, Format::Half, Format::Pano] {
+                let got = find_as(&s, f);
+                assert!(got.is_err(), "120 {len} stated as {f:?}: {got:?}");
+            }
+        }
+        // a 35 mm strip whose holes are out of view (masked by the holder) is still cropped when stated
+        for (len, f, k, start, angle) in
+            [(36.0f32, Format::Mm35, 6.5f32, 130.0f32, 2.0f32), (18.0, Format::Half, 6.5, 130.0, -1.0), (65.0, Format::Pano, 5.0, 78.0, 1.5)]
+        {
+            let s = Strip { holes: false, angle, k, start, centre: 160.0, ..Strip::mm35(len) };
+            let found = find_as(&s, f).unwrap_or_else(|e| panic!("hidden holes, {f:?}: {e:?}"));
+            assert!(miss(&found, s.truth()) < 0.02, "hidden holes, {f:?}: {found:?} against {:?}", s.truth());
+            assert_eq!(found.format, Some(f));
+        }
+    }
+
     #[test]
     fn a_stated_format_that_does_not_fit_the_strip_is_declined() {
         let find_as = |s: &Strip, f| find(s, Method::Holder, Some(f));
diff --git a/docs/convert-negative.md b/docs/convert-negative.md
index 6a1552e39..623bcfd7e 100644
--- a/docs/convert-negative.md
+++ b/docs/convert-negative.md
@@ -183,7 +183,7 @@ function of the scan's pixels (film is a layer 1 crate) with two detectors, chos
   unexposed gaps between them, win. The complete frame nearest the scan's centre is the result, so a faded edge
   is placed from its neighbors. A confidence from the lattice's score and its margin over the next best, and the
   evidence of the long edges, scaled by how well the scale is known (the holes' pitch, the film's width or one
-  edge), must reach 0.55, else the detector declines. A stated format competes with the other formats of its family (35 mm, half frame and panoramic, or the 120 sizes) as with Auto and is declined when another one fits the strip best. It never falls back.
+  edge), must reach 0.55, else the detector declines. A stated format competes with the other formats of its family (35 mm, half frame and panoramic, or the 120 sizes) as with Auto and is declined when another one fits the strip best. A stated 35 mm format on a strip with two edges and no holes in view is cropped only when the frame's long edges sit where 35 mm puts them; otherwise (120 film, say) it is declined. It never falls back.
 - **Picture** reads the picture against the film base, for scans with no film structure visible, such as a flatbed
   scan of one frame. It sorts the cells into holder, film base or light, and picture, keeps the largest connected
   picture area, picks the angle within ±10° that makes its row and column profiles sharpest, and takes the longest
```
