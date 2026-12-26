# Report: PR #5558 round (claude/5558-c2)

Head: ef00220c6 (branch claude/5558-c2)
Base: 1c26beb9b (claude/5558-c1), one commit on top.

## Root cause
The review of c1 (claude/report-5558-c1-review, finding 1) is right: `monochrome()` in crates/raw/src/wb_estimate.rs asked that EVERY pixel have its channels within 3 codes. A grey preview that is slightly toned (sepia, warm), or has one small coloured accent, failed that test, was taken as a colour preview, and its grey cells became neutral references for a coloured scene (the bias the thread asked to remove). The fault is the all-pixels, zero-chroma test itself: "grey" was judged by absolute chroma per pixel, not by whether the preview shows one chroma at all.

## Change
- `monochrome()` now finds the median chroma (R-G, B-G) of the preview (histograms, no sort) and counts the pixels within 3 codes of it. When 99 % or more share it (`MONO_SHARE` = 990/1000), the preview is monochrome and grey world is used, as for a preview stored as Gray. This catches toning (any constant chroma) and small accents (under 1 %).
- Why this can't make a real colour preview of a grey scene lose its neutral references in a way that matters: with a few per cent of colour or more the cells are used as before (new test). Below 1 %, 99 % of the preview is one chroma, i.e. the scene is (nearly) all that one neutral-rendered content, and grey world over the mosaic measures what its neutral cells would.
- docs/camera-preview-colour.md: one sentence that a grey preview stored as RGB, toned, or with a small accent counts as unusable (review nit).

## Tests
- a_grey_preview_stored_as_rgb_is_not_a_neutral_reference: adds the toned case (R +4, G +2 on the grey preview) and the accent case (one 2x2 red patch); both must give grey world. The existing "every 7th pixel red" case still must use the cells.
- New a_colour_preview_of_a_mostly_grey_scene_keeps_its_neutral_references: grey scene with a red wall in 3 of 64 columns (about 5 %); grey world is biased by the wall, the preview's neutral cells give the exact [2, 1, 4].
- Reverted run (old all-pixels rule back, rest of the commit kept): a_grey_preview_stored_as_rgb_is_not_a_neutral_reference FAILS (at the toned case); with the change it passes. The new colour-preview test passes either way (it guards against an over-broad rule).

## Checks (RUST_TEST_THREADS=2)
Run: cargo fmt --all --check: clean. cargo clippy -p lightcraft-raw --all-targets -- -D warnings: clean. cargo test -p lightcraft-raw --lib: 136 passed.
Not run: engine lib tests (not touched; engine build did not fit the time), raw integration tests, wasm check (only crate-internal code changed, no new dependencies or platform code), cargo xtask ci, Windows/macOS.

## Not taken on
- Review nit on previews.rs:1401/:1278 (legacy proxies at 2 not restamped, so each explicit Build Smart Previews re-sniffs them): left as is, mentioned in the body below.
- Follow-up from c1 still open: craft-raw header_plan/probe taking the file length separately (craft-libs).

## Final reply lines (PR #5558)
PRRT_kwDOU1ac_M7JDhdF: Moved to source version 3 after merging main. CRW, ERF and MEF need 3, and every other raw still needs main's 2. The tests now start from proxies at 2 in a folder already checked at 2. An ARW proxy from 1 is still rebuilt on open and on explicit build.
PRRT_kwDOU1ac_M7JDhdH: Render cache is now 106, one above main's 105 after the merge.
PRRT_kwDOU1ac_M7JDhdJ: A grey preview stored as RGB now uses grey world, as a Gray preview does, also when it is toned or has a small accent in colour: a preview counts as monochrome when 99 % of its pixels share one chroma (R-G, B-G within 3 codes of the median). A colour preview with a few per cent of colour keeps its neutral references. Tests cover plain, toned and accented grey previews and a mostly grey colour preview; the toned case fails with the earlier all-pixels rule.
PRRT_kwDOU1ac_M7JDhdM: The structure read now runs only for originals up to 64 MiB, into a buffer reserved and filled fallibly, with no release-then-allocate window. Larger originals get the 16-byte read, which still tells a CRW. A new test checks buffer size and bytes read on a sparse 160 MiB original. Passing the length separately needs a craft-raw API change.

## PR body changes
As in claude/report-5558-c1 (source version 3 for CRW, ERF and MEF, other raws keep 2; render cache 106; bounded structure read), with its grey-preview sentence replaced by:
"A grey embedded preview stored as RGB, also a toned one or one with a small accent in colour, is treated like a Gray one (grey world): when 99 % of its pixels share one chroma, its grey pixels are not taken as neutral references."
Add: "A smart preview stamped with source version 2 that is found current is not restamped, so an explicit Build Smart Previews looks at such Canon, Epson and Mamiya originals' headers again each time (a small read per file)."

## Diff (1c26beb9b..ef00220c6)
```diff
diff --git a/crates/raw/src/wb_estimate.rs b/crates/raw/src/wb_estimate.rs
index c3930064f..3ede5e043 100644
--- a/crates/raw/src/wb_estimate.rs
+++ b/crates/raw/src/wb_estimate.rs
@@ -9,9 +9,14 @@ use crate::{BlackLevel, Cfa, Rect};
 
 /// Preview pixels whose largest and smallest channel differ by less than this (8-bit codes) count as neutral.
 const NEUTRAL_SPREAD: u8 = 12;
-/// A preview whose every pixel has its channels this close (8-bit codes, apart) is monochrome: a grey image stored as
-/// RGB, whose grey says nothing of which parts of the scene were neutral.
-const MONO_SPREAD: u8 = 3;
+/// A preview is monochrome when nearly all its pixels ([`MONO_SHARE`]) carry the same chroma, (R-G, B-G) within this
+/// many 8-bit codes of the preview's median: a grey image stored as RGB, also when it is toned or has a small accent
+/// in colour. Its grey says nothing of which parts of the scene were neutral.
+const MONO_SPREAD: i16 = 3;
+/// Share of the pixels, in thousandths, that must carry the shared chroma for a monochrome preview. A colour preview
+/// of a grey scene that falls under it is nearly all one chroma, so grey world then measures what its neutral cells
+/// would.
+const MONO_SHARE: usize = 990;
 /// Minimum number of independent neutral cells.
 const MIN_NEUTRAL: usize = 64;
 /// Previews larger than this (pixels) are not decoded for the estimate.
@@ -86,9 +91,35 @@ pub(crate) fn as_shot_rgb(px: &[u8], pw: usize, ph: usize, f: &Frame) -> Option<
     from_rgb(px, pw, ph, f).or_else(|| grey_world(f))
 }
 
-/// Whether the RGB pixels `px` are all grey ([`MONO_SPREAD`]).
+/// Whether the RGB pixels `px` show one chroma, whatever its brightness ([`MONO_SPREAD`], [`MONO_SHARE`]): a grey,
+/// toned grey or grey-with-an-accent preview, whose neutral-looking cells are no references.
 fn monochrome(px: &[u8]) -> bool {
-    px.as_chunks::<3>().0.iter().all(|&[r, g, b]| r.max(g).max(b) - r.min(g).min(b) < MONO_SPREAD)
+    let px = px.as_chunks::<3>().0;
+    let chroma = |&[r, g, b]: &[u8; 3]| (i16::from(r) - i16::from(g), i16::from(b) - i16::from(g));
+    // medians of R-G and B-G, from histograms (offset by 255)
+    let mut hist = [[0usize; 511]; 2];
+    for p in px {
+        let (dr, db) = chroma(p);
+        for (h, d) in hist.iter_mut().zip([dr, db]) {
+            if let Some(n) = h.get_mut((d + 255) as usize) {
+                *n += 1;
+            }
+        }
+    }
+    let half = px.len() / 2;
+    let median = |h: &[usize; 511]| {
+        let mut seen = 0;
+        h.iter().position(|&n| {
+            seen += n;
+            seen > half
+        })
+    };
+    let (Some(mr), Some(mb)) = (median(&hist[0]), median(&hist[1])) else {
+        return false;
+    };
+    let (mr, mb) = (mr as i16 - 255, mb as i16 - 255);
+    let shared = px.iter().map(chroma).filter(|&(dr, db)| (dr - mr).abs() <= MONO_SPREAD && (db - mb).abs() <= MONO_SPREAD).count();
+    shared.saturating_mul(1000) >= px.len().saturating_mul(MONO_SHARE)
 }
 
 /// A cell covers the same fractional rectangle in both images. Test the
@@ -309,6 +340,15 @@ mod tests {
         let grey = grey_world(&f);
         assert!(grey.is_some() && from_rgb(&rgb, w, h, &f).is_some_and(|cells| Some(cells) != grey), "the cells would bias it");
         assert_eq!(as_shot_rgb(&rgb, w, h, &f), grey);
+        // a toned grey preview (warm: R +4, G +2) is no more a reference
+        let toned: Vec<u8> = rgb.as_chunks::<3>().0.iter().flat_map(|&[r, g, b]| [r + 4, g + 2, b]).collect();
+        assert_eq!(as_shot_rgb(&toned, w, h, &f), grey, "toned");
+        // nor is one with a small accent in colour (a 2x2 red patch)
+        let mut accent = rgb.clone();
+        for (x, y) in [(40, 10), (41, 10), (40, 11), (41, 11)] {
+            accent[3 * (y * w + x)..3 * (y * w + x) + 3].copy_from_slice(&[190, 65, 60]);
+        }
+        assert_eq!(as_shot_rgb(&accent, w, h, &f), grey, "accent");
         // one coloured region is enough for the preview to count
         let mut coloured = rgb.clone();
         for p in coloured.as_chunks_mut::<3>().0.iter_mut().step_by(7) {
@@ -317,6 +357,27 @@ mod tests {
         assert_ne!(as_shot_rgb(&coloured, w, h, &f), grey);
     }
 
+    /// A colour preview of a mostly grey scene keeps its neutral references: a few per cent of colour is enough.
+    #[test]
+    fn a_colour_preview_of_a_mostly_grey_scene_keeps_its_neutral_references() {
+        // grey (gains [2, 1, 4]) except a red wall in 3 of 64 columns, which pulls grey world off
+        let (w, h) = (64, 32);
+        let mut data = Vec::new();
+        let mut rgb = Vec::new();
+        for y in 0..h {
+            for x in 0..w {
+                let red = x >= w - 3;
+                data.push(if red { [3000, 800, 800, 200] } else { [400, 800, 800, 200] }[2 * (y % 2) + x % 2]);
+                rgb.extend(if red { [190, 65, 60] } else { [110, 110, 110] });
+            }
+        }
+        let cfa = crate::bayer("RGGB");
+        let black = BlackLevel::uniform(0.);
+        let f = Frame { active_origin: (0, 0), data: &data, width: w, crop: Rect::new(0, 0, w, h), cfa: &cfa, black: &black, white: 4095. };
+        assert_ne!(grey_world(&f), Some([2., 1., 4.]), "the wall must bias grey world");
+        assert_eq!(as_shot_rgb(&rgb, w, h, &f), Some([2., 1., 4.]));
+    }
+
     #[test]
     fn odd_active_origin_uses_sensor_cfa_and_active_black() {
         let black = BlackLevel { repeat_rows: 2, repeat_cols: 2, values: vec![50., 100., 200., 400.], ..Default::default() };
diff --git a/docs/camera-preview-colour.md b/docs/camera-preview-colour.md
index d583d0870..fa320d613 100644
--- a/docs/camera-preview-colour.md
+++ b/docs/camera-preview-colour.md
@@ -30,7 +30,10 @@ channel with no gains, neutral with grey world;
 Grey world is exact when the scene's colours balance out; when one hue
 dominates and nothing in the preview is neutral it is off, as any
 estimate from channel ratios is. Without a usable colour preview, grey
-world likewise assumes an approximately neutral scene average.
+world likewise assumes an approximately neutral scene average. A grey
+preview counts as unusable also when it is stored as RGB, toned, or has
+a small accent in colour: nearly all its pixels (99 %) share one
+chroma, so its grey cells say nothing of what was neutral.
 
 A smart preview of a CRW, ERF or MEF from before this estimate is
 rebuilt (`smart::source_version_for`); other raws' smart previews are
```
