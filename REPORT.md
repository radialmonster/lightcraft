# PR 6997, review round c2

Branch claude/6997-c2, head ddf0ab73e1cc23b4e4342755ed71067948344ce8. Base: claude/6997-c1 af753e4046ad71b693ae4c9fa231470f389b72de (PR head 63637f70a365fb019e512187a5e346efa1d58cb3 plus the c1 commit) plus ONE commit. Not rebased; upstream/main was ed55d2f8db8de307cd97dbfdbf71604045f237b2.

## Root causes and what changed

1. Upright (PRRT_kwDOU1ac_M7JE1tu). The render plan (crates/pipeline/src/lib.rs plan_with) measured the spot area limit on the settings after `upright::resolve`, which solves an imported automatic Upright (mode set, no stored transform) from the pixels of the source being rendered. spot.add / spot.update / the finders / photo.inspect / export snapshot / loupe window all measure through `photo_spot_view` on the settings as stored, where that transform is identity. With Constrain Crop the solved transform narrows the crop, so spots count more in the render than at admission: a spot at the boundary was accepted, reported in renderedSpots, and left out. Deeper: the solve depends on each source's pixels (preview level vs original), so even two renders could disagree. Fix: the plan measures `spots::view` on the input settings as stored, like the catalog; the solved transform is still used to draw. So admission, inspection, preview and export use one geometry. Cost: until Perspective Correction is applied and stores the transform, an unsolved automatic Upright's crop narrowing is not counted, as the automatic CA estimate already is not (an auto solve is a moderate rotation, so the undercount is a bounded factor; whole-photo share and the 1/128 floor still hold). Docs (control-protocol, What's New, spots::view) say so.
2. Duplicate coverage (PRRT_kwDOU1ac_M7JE1tx). crates/engine/src/cmd/film_defects.rs built the coverage discs from every saved spot. A spot past the limit renders nothing, but still made the mark under it a duplicate, so the visible defect vanished from the run instead of being counted in overLimit. Fix: Plan carries `rendered_spots` (Session::spots_rendered at plan time) and only that prefix covers a finding. The source-avoidance check (`healed`) still uses every saved spot: a spot left out marks where a defect is, so avoiding it as a source stays conservative.
3. Reply shape (PRRT_kwDOU1ac_M7JE1t0). c1 already returns overLimit: 0 on all three early returns; the new test reads counts with `get(key)?.as_u64()` so a missing key fails, covering add:false, nothing found and adding, for Find Film Defects and Find Dust.
4. c1 review nits: the doc of a_turned_crop_holds_every_spot_it_shows now says "measured in the output's axes"; a_spot_counts_the_box_a_render_lays_out gains an off-centre crop (0.35..0.85 x 0.4..0.75), -14 degrees and an asymmetric stroke.

## Tests
- pipeline tests_geometry::spots_left_out_under_an_unsolved_upright_are_those_the_catalog_counts (new): keystoned grid, Upright Vertical without transform, Constrain Crop, 2400 spots. Asserts the solved settings would leave out more (so the case is real) and that plan() at the original and on a half-size preview (native_size set) keeps exactly the count `spots::view` gives on the stored settings. Fails with the plan reverted to measure the solved settings (renders 1320, catalog counts 1599).
- engine tests::film_defects::a_spot_past_the_area_limit_does_not_cover_a_finding (new): 100 large spots beside a speck, then the speck's own spot; uncropped all render and the speck is a duplicate; a tight crop about the speck puts its spot past the limit, and a run over the crop reports duplicate 0, overLimit > 0, added 0, nothing saved. Fails reverted (duplicate 1).
- engine tests::film_defects::every_reply_counts_what_was_added_and_left_over_the_limit (new): fails with the early returns' overLimit removed (Find Film Defects: overLimit None).
- Find Blemishes' early return still has no test (needs the face model).

## Checks run (RUST_TEST_THREADS=2)
- cargo fmt --all: clean.
- cargo clippy -p lightcraft-pipeline -p lightcraft-engine --all-targets -D warnings: pass.
- lightcraft-develop lib tests: 106 pass. lightcraft-pipeline lib filtered "spots"/"upright": 78 pass, 1 ignored. lightcraft-engine lib filtered film_defects/spot/dust: 64 pass.
- cargo xtask wasm: pass (the ui-egui warnings are not from this commit).
Not run: full pipeline/engine suites, ui-egui tests (not touched), cargo xtask ci, macOS/Windows builds.

## Follow-ups
None new.

## Replies, one per open thread
- PRRT_kwDOU1ac_M7JEBrp (CodeRabbit, turned crop box): Fixed in the previous round: area_in measures the stroke's box with the mode's radius margin in the turned output's axes; the whole-photo share stays the other bound. The test now also covers an off-centre crop and an asymmetric stroke.
- PRRT_kwDOU1ac_M7JEBru (CodeRabbit, overLimit on early returns): Fixed: all three early success returns include "overLimit": 0. A new test reads the counts without defaulting a missing key, for reporting only, nothing found and adding.
- PRRT_kwDOU1ac_M7JEBrv (CodeRabbit, spot.update doc): Fixed: the protocol doc states the two rules separately, spot.add refusing a spot that would not render and spot.update an edit that would leave out spots that render now.
- PRRT_kwDOU1ac_M7JE1tq (turned stroke charged 1/128): Fixed: the box is measured padded and clipped in the crop's output axes, and a test compares the charge with the renderer's layout at many angles, flips, off-centre crops and a perspective correction.
- PRRT_kwDOU1ac_M7JE1tu (imported auto Upright): Fixed: the render now measures the limit on the settings as stored, as adding, inspecting and exporting do. Its solve reads each source's own pixels, so measuring it would also split preview from export. A test covers auto Upright without a stored transform under Constrain Crop, at full and preview size.
- PRRT_kwDOU1ac_M7JE1tx (duplicate coverage): Fixed: only the spots that render cover a finding. A mark under a spot past the limit is found again and counted in overLimit; a test tightens the crop past such a spot.
- PRRT_kwDOU1ac_M7JE1t0 (overLimit on early paths): Fixed: the early success paths return overLimit 0, and a new test checks added and overLimit as numbers that must be present, for Find Film Defects and Find Dust.
- PRRT_kwDOU1ac_M7JE1t5 (spot.update guarantee): Clarified: spot.update guarantees that no spot that renders before the edit is left out after it; spots already left out may stay so. The protocol doc says this.

## PR title/body
Title unchanged. Body: add one line under the description of the limit:
"Every render measures the limit on the photo's settings as stored, as adding and inspecting a spot do, so an automatic Upright imported without its transform counts no crop narrowing until Perspective Correction stores it. Find Film Defects treats only spots that render as covering a mark."

## Diff (af753e404..claude/6997-c2)
```diff
diff --git a/crates/engine/src/cmd/film_defects.rs b/crates/engine/src/cmd/film_defects.rs
index ff8182245..9647a6004 100644
--- a/crates/engine/src/cmd/film_defects.rs
+++ b/crates/engine/src/cmd/film_defects.rs
@@ -39,6 +39,9 @@ pub struct Plan {
     pub px_per_mm: Option<f32>,
     /// The file whose resolution tag [`run`] reads when `px_per_mm` is `None`.
     pub tiff: Option<String>,
+    /// How many of `settings.spots`, from the first, render (the rest are past the spot area limit): only those cover
+    /// a finding.
+    pub rendered_spots: usize,
     pub library: u64,
     pub commits: u64,
 }
@@ -67,7 +70,7 @@ pub struct Detected {
     pub skipped: film_dust::Skipped,
     /// Left out by the limit of a run.
     pub capped: usize,
-    /// Left out because existing spots cover them.
+    /// Left out because existing spots that render cover them.
     pub duplicates: usize,
     /// Healed in part or not at all because no source near them is clear of other defects.
     pub unsourced: usize,
@@ -110,6 +113,7 @@ pub fn plan(s: &mut Session, p: &Value, c: &str) -> Result<Plan> {
         lightcraft_catalog::Source::File { path } if px_per_mm.is_none() => Some(path.clone()),
         _ => None,
     };
+    let (rendered_spots, _) = s.spots_rendered(id, &settings);
     Ok(Plan {
         id,
         settings,
@@ -120,6 +124,7 @@ pub fn plan(s: &mut Session, p: &Value, c: &str) -> Result<Plan> {
         add: bool_or(p, "add", true),
         px_per_mm,
         tiff,
+        rendered_spots,
         library: s.library_generation(),
         commits: s.commits(),
     })
@@ -316,13 +321,18 @@ pub(crate) fn run_capped(
     // cap left out of the first
     // (in the spots' frame, in pixels)
     let at = |n: Point| ((n.x * ow) as f32, (n.y * oh) as f32);
-    let existing = film_dust::Discs::new(plan.settings.spots.iter().filter(|sp| sp.opacity > 0.0).flat_map(|sp| {
-        let r = (sp.size * long) as f32;
-        sp.points.iter().map(move |p| (at(*p).0, at(*p).1, r))
-    }));
+    let discs = |spots: &[lightcraft_develop::Spot]| {
+        film_dust::Discs::new(spots.iter().filter(|sp| sp.opacity > 0.0).flat_map(|sp| {
+            let r = (sp.size * long) as f32;
+            sp.points.iter().map(move |p| (at(*p).0, at(*p).1, r))
+        }))
+    };
+    let existing = discs(&plan.settings.spots);
+    // (a spot past the spot area limit heals nothing: the mark under it is still found, and then counted over the limit)
+    let rendering = discs(plan.settings.spots.get(..plan.rendered_spots).unwrap_or(&plan.settings.spots));
     let duplicates = std::cell::Cell::new(0usize);
     let within = |q: &(f32, f32)| norm(*q).is_some_and(|n| in_convex(&polygon, n));
-    let covered = |q: &(f32, f32)| norm(*q).is_some_and(|n| existing.any_within(at(n), 0.0));
+    let covered = |q: &(f32, f32)| norm(*q).is_some_and(|n| rendering.any_within(at(n), 0.0));
     // where the line between two points outside the area crosses it, when a scan point lies there
     let crossing = |a: (f32, f32), b: (f32, f32)| {
         let (from, to) = clip_line(&polygon, norm(a)?, norm(b)?)?;
@@ -537,7 +547,7 @@ pub fn specs() -> Vec<CommandSpec> {
         "Find Film Defects",
         [],
         None,
-        "{sensitivity?: 0..100 (35; 75 with an area), add?: bool (true), pxPerMm?: pixels per millimeter of film (the TIFF's resolution tag, else the long edge over 36 mm), area?: {x0, y0, x1, y1} (normalized, as spots; search only there) or \"crop\" (the photo's crop, with its straighten angle; the whole scan when there is no crop)} — find dust, hairs and scratches on a film scan (marks that are dark in every channel, read at the scan's full size before the negative is converted) and add a heal spot on each, a dot for a speck and a stroke for a hair or scratch (one undo step, at most 400 spots, and none that would pass the photo's spot area limit; findings inside an existing spot are left out, and a stroke that leaves the area is cut at its edge; refused while the photo is being adjusted in an interaction) → {spots: [{x, y, size, kind, points?}], added, overLimit, skipped: {weak, shape, edge, colored, glow, soft, line, parallel, duplicate, noSource}, capped, truncated} (the counts are of findings, and a long one takes several spots; truncated: the scan has more marks than one run reads, so search an area for the rest)",
+        "{sensitivity?: 0..100 (35; 75 with an area), add?: bool (true), pxPerMm?: pixels per millimeter of film (the TIFF's resolution tag, else the long edge over 36 mm), area?: {x0, y0, x1, y1} (normalized, as spots; search only there) or \"crop\" (the photo's crop, with its straighten angle; the whole scan when there is no crop)} — find dust, hairs and scratches on a film scan (marks that are dark in every channel, read at the scan's full size before the negative is converted) and add a heal spot on each, a dot for a speck and a stroke for a hair or scratch (one undo step, at most 400 spots, and none that would pass the photo's spot area limit; findings inside an existing spot that renders are left out, and a stroke that leaves the area is cut at its edge; refused while the photo is being adjusted in an interaction) → {spots: [{x, y, size, kind, points?}], added, overLimit, skipped: {weak, shape, edge, colored, glow, soft, line, parallel, duplicate, noSource}, capped, truncated} (the counts are of findings, and a long one takes several spots; truncated: the scan has more marks than one run reads, so search an area for the rest)",
         has_active,
         |s, p| {
             let c = "spot.findFilmDefects";
diff --git a/crates/engine/src/tests/film_defects.rs b/crates/engine/src/tests/film_defects.rs
index f044ca8ff..4e201761b 100644
--- a/crates/engine/src/tests/film_defects.rs
+++ b/crates/engine/src/tests/film_defects.rs
@@ -776,3 +776,64 @@ fn a_stopped_search_reports_it() {
     assert_eq!(r.err().as_deref(), Some("cancelled"));
     let _ = std::fs::remove_dir_all(&dir);
 }
+
+/// A count of a reply, as a number (`None`: missing or not a count; a missing key is not read as zero).
+fn count(r: &serde_json::Value, key: &str) -> Option<u64> {
+    r.get(key)?.as_u64()
+}
+
+/// Every successful Find Film Defects and Find Dust reply has `added` and `overLimit`: one that only reports, one that
+/// finds nothing and one that adds (#2556).
+#[test]
+fn every_reply_counts_what_was_added_and_left_over_the_limit() {
+    let (mut s, _id, dir) = session_of("reply-shape-clean", false);
+    for (cmd, p) in [
+        ("spot.findFilmDefects", json!({"pxPerMm": 250})),
+        ("spot.findFilmDefects", json!({"pxPerMm": 250, "add": false})),
+        ("spot.findDust", json!({"add": false})),
+    ] {
+        let r = s.execute(cmd, &p).unwrap();
+        assert_eq!((count(&r, "added"), count(&r, "overLimit")), (Some(0), Some(0)), "{cmd} {p}: {r}");
+    }
+    let _ = std::fs::remove_dir_all(&dir);
+    // (a flat grey photo: no dust to find)
+    let flat = lightcraft_raster::Rgba8 { width: W, height: H, data: vec![[128, 128, 128, 255]; W * H] };
+    let png = lightcraft_codecs::encode_png(&lightcraft_codecs::EncodeImage::rgba8(&flat), &Default::default()).unwrap();
+    let (mut s, _id, dir) = session_with("reply-shape-flat", png);
+    let r = s.execute("spot.findDust", &json!({})).unwrap();
+    assert!(r["spots"].as_array().is_some_and(Vec::is_empty), "{r}");
+    assert_eq!((count(&r, "added"), count(&r, "overLimit")), (Some(0), Some(0)), "{r}");
+    let _ = std::fs::remove_dir_all(&dir);
+    let (mut s, _id, dir) = session("reply-shape");
+    let r = s.execute("spot.findFilmDefects", &json!({"pxPerMm": 250, "add": false})).unwrap();
+    assert!(!r["spots"].as_array().unwrap().is_empty(), "{r}");
+    assert_eq!((count(&r, "added"), count(&r, "overLimit")), (Some(0), Some(0)), "{r}");
+    let r = s.execute("spot.findFilmDefects", &json!({"pxPerMm": 250})).unwrap();
+    assert!(count(&r, "added").is_some_and(|n| n > 0) && count(&r, "overLimit") == Some(0), "{r}");
+    let _ = std::fs::remove_dir_all(&dir);
+}
+
+/// A saved spot that a tighter crop puts past the spot area limit renders nothing, so it covers nothing: the speck under
+/// it is found again (not a duplicate) and, as no spot would render there either, counted over the limit (#2556).
+#[test]
+fn a_spot_past_the_area_limit_does_not_cover_a_finding() {
+    let speck = (150.0, 330.0);
+    let (mut s, id, dir) = session_with("past-limit", scan_of(&[speck], false));
+    let mut d = (*s.develop_of(id).unwrap()).clone();
+    // the speck's own spot comes last; before it, spots beside it (clear of it) whose boxes each cover the crop below
+    let beside = lightcraft_develop::Spot { size: 0.08, ..spot_at(200.0, 300.0) };
+    d.spots = vec![beside; 100];
+    d.spots.push(spot_at(speck.0, speck.1));
+    s.set_develop(id, d.clone(), "spots").unwrap();
+    let r = s.execute("spot.findFilmDefects", &json!({"pxPerMm": 250})).unwrap();
+    assert_eq!((count(&r, "added"), r["skipped"]["duplicate"].as_u64()), (Some(0), Some(1)), "uncropped, all render: {r}");
+    // a crop tight about the speck: the spots beside it cover the most area that renders before its own
+    d.crop.geometry = lightcraft_geom::CropGeometry { rect: lightcraft_geom::Rect::new(0.15, 0.6, 0.35, 0.8), angle: 0.0 };
+    s.set_develop(id, d.clone(), "crop").unwrap();
+    assert!(s.spots_rendered(id, &d).0 < 100, "the speck's spot is left out: {:?}", s.spots_rendered(id, &d));
+    let r = s.execute("spot.findFilmDefects", &json!({"pxPerMm": 250, "area": "crop"})).unwrap();
+    assert_eq!(r["skipped"]["duplicate"].as_u64(), Some(0), "{r}");
+    assert!(count(&r, "overLimit").is_some_and(|n| n > 0) && count(&r, "added") == Some(0), "{r}");
+    assert_eq!(s.develop_of(id).unwrap().spots.len(), d.spots.len(), "nothing that would not render is added");
+    let _ = std::fs::remove_dir_all(&dir);
+}
diff --git a/crates/pipeline/src/lib.rs b/crates/pipeline/src/lib.rs
index db7972324..af821b58f 100644
--- a/crates/pipeline/src/lib.rs
+++ b/crates/pipeline/src/lib.rs
@@ -683,10 +683,12 @@ fn plan_with<'a>(src: &Rgb32f, info: &SourceInfo, s: &'a DevelopSettings, req: &
     };
     visualize::adjust_settings(req.overlay, &mut settings);
     // (spots past the area limit don't render, so no renderer lays them out or picks their sources; measured on the
-    // original, so a preview's smaller copy leaves out the spots its export does; nothing to measure without spots)
+    // original and on the settings as stored, as the catalog measures them when a spot is added or inspected: an
+    // automatic Upright not solved yet counts as none, as its solve reads the pixels of each render's own source, so a
+    // preview's smaller copy leaves out the spots its export does; nothing to measure without spots)
     if !settings.spots.is_empty() {
         let (w, h) = native_size(src, info).unwrap_or((src.width, src.height));
-        let rendered_spots = spots::rendered(&settings, &spots::view(&settings, w, h, info.lens.as_ref())).len();
+        let rendered_spots = lightcraft_develop::rendered_spots(&settings.spots, &spots::view(s, w, h, info.lens.as_ref()));
         if rendered_spots < settings.spots.len() {
             settings.to_mut().spots.truncate(rendered_spots);
         }
diff --git a/crates/pipeline/src/spots.rs b/crates/pipeline/src/spots.rs
index 40d415ea8..f5fbd04ff 100644
--- a/crates/pipeline/src/spots.rs
+++ b/crates/pipeline/src/spots.rs
@@ -773,7 +773,9 @@ const PIXEL_BYTES: usize = 12;
 /// smaller copy of it, so every render of a photo leaves out the same spots) with embedded lens data `lens`: the
 /// photo's shape and the crop, narrowed as the lens and perspective corrections narrow it to keep it on the photo (the
 /// automatic lateral CA estimate, measured from the pixels and narrowing the crop by a fraction of a percent, is left
-/// out).
+/// out). `s` is the settings as stored: an automatic Upright stored without its transform narrows nothing here, as the
+/// render solves it from the pixels of its own source, which differ between a preview and an export (the catalog, which
+/// has no pixels, measures it so too when a spot is added or inspected).
 pub fn view(s: &DevelopSettings, w: usize, h: usize, lens: Option<&lightcraft_develop::EmbeddedLens>) -> lightcraft_develop::SpotView {
     let frame = Frame::with_lens(w.max(1), h.max(1), s, true, lens);
     let set = s.crop.geometry.bounded(frame.ow, frame.oh).rect.width();
@@ -2173,8 +2175,8 @@ mod tests {
         }
     }
 
-    /// A turned crop is measured as the box around it on the photo: a spot anywhere in what the render shows counts
-    /// its share of the crop (#2556).
+    /// A turned crop is measured in the output's axes: a spot anywhere in what the render shows counts its share of the
+    /// crop (#2556).
     #[test]
     fn a_turned_crop_holds_every_spot_it_shows() {
         // (an angle past ±45° turns the render's crop by 45°: `CropGeometry::bounded`)
@@ -2206,12 +2208,16 @@ mod tests {
             size: 0.001,
             ..Spot::default()
         };
-        for angle in [-45.0, -30.0, -7.0, 0.0, 12.0, 45.0] {
+        // (a centred crop, and one off the centre, which a turn the wrong way round would undercount)
+        for (rect, angle) in [Rect::new(0.2, 0.2, 0.8, 0.8), Rect::new(0.35, 0.4, 0.85, 0.75)]
+            .into_iter()
+            .flat_map(|r| [-45.0, -30.0, -14.0, -7.0, 0.0, 12.0, 45.0].map(|a| (r, a)))
+        {
             for (flip_h, flip_v) in [(false, false), (true, false), (false, true), (true, true)] {
                 for upright in [false, true] {
                     for (w, h) in [(600, 600), (600, 400), (400, 600)] {
                         let mut s = DevelopSettings::default();
-                        s.crop.geometry = lightcraft_geom::CropGeometry { rect: Rect::new(0.2, 0.2, 0.8, 0.8), angle };
+                        s.crop.geometry = lightcraft_geom::CropGeometry { rect, angle };
                         (s.crop.flip_h, s.crop.flip_v) = (flip_h, flip_v);
                         if upright {
                             (s.geometry.vertical, s.geometry.constrain_crop) = (40.0, true);
@@ -2224,6 +2230,7 @@ mod tests {
                             stroke(SpotMode::Heal, (0.3, 0.5), (0.7, 0.5)),
                             stroke(SpotMode::Fill, (0.5, 0.3), (0.5, 0.7)),
                             stroke(SpotMode::Clone, (0.3, 0.35), (0.7, 0.65)),
+                            stroke(SpotMode::Heal, (0.45, 0.5), (0.8, 0.7)),
                         ] {
                             let Some(l) = layout(&spot, &frame, ow, oh, ppl) else { continue };
                             // (less a pixel on each side the layout rounds out)
diff --git a/crates/pipeline/src/tests_geometry.rs b/crates/pipeline/src/tests_geometry.rs
index 99ac95a1b..d47468d13 100644
--- a/crates/pipeline/src/tests_geometry.rs
+++ b/crates/pipeline/src/tests_geometry.rs
@@ -481,6 +481,35 @@ fn upright_analysis_is_resolution_independent() {
     assert_eq!(lazy.data, stored.data);
 }
 
+/// An automatic Upright imported without its transform leaves out the spots the catalog counts on the settings as
+/// stored, at the original's size and on a preview's smaller copy alike, though the solve narrows the crop
+/// (Constrain Crop) by a different amount on each (#2556).
+#[test]
+fn spots_left_out_under_an_unsolved_upright_are_those_the_catalog_counts() {
+    let shot = lightcraft_develop::Geometry { vertical: 30.0, rotate: 1.5, ..Default::default() };
+    let fwd = crate::transform::manual(&shot);
+    let (big, small) = (keystoned_grid(1200, 800, fwd, 80.0), keystoned_grid(600, 400, fwd, 40.0));
+    let mut s = DevelopSettings::default();
+    (s.geometry.upright, s.geometry.constrain_crop) = (Upright::Vertical, true);
+    s.spots = vec![lightcraft_develop::Spot { points: vec![Point::new(0.5, 0.5)], size: 0.05, ..Default::default() }; 2400];
+    let stored = lightcraft_develop::rendered_spots(&s.spots, &crate::spots::view(&s, 1200, 800, None));
+    // (the solve narrows the crop: counted on the solved settings, fewer would render, and not as many at each size)
+    let solved = |src: &Rgb32f| {
+        let r = crate::upright::resolve(src, &SourceInfo::default(), &s).into_owned();
+        assert!(r.geometry.upright_transform.is_some_and(|h| h != lightcraft_geom::Homography::IDENTITY));
+        lightcraft_develop::rendered_spots(&s.spots, &crate::spots::view(&r, 1200, 800, None))
+    };
+    let (on_big, on_small) = (solved(&big), solved(&small));
+    assert!(on_big < stored && on_small < stored, "{on_big} {on_small} of {stored}");
+    assert!(stored < s.spots.len(), "the list reaches the limit: {stored}");
+    let preview = SourceInfo { native_size: Some((1200, 800)), ..SourceInfo::default() };
+    for (src, info) in [(&big, SourceInfo::default()), (&small, preview)] {
+        let plan = crate::plan(src, &info, &s, &RenderRequest::fit(300, 200));
+        assert!(plan.settings.geometry.upright_transform.is_some(), "the render solves the Upright");
+        assert_eq!(plan.settings.spots.len(), stored, "{}x{}", src.width, src.height);
+    }
+}
+
 /// Raw decoding keeps negative channels; Upright analyses a dark noisy frame as it did when decoding clipped them at
 /// zero (resampled as they are, they lowered the luminance and changed the correction found).
 #[test]
diff --git a/docs/control-protocol.md b/docs/control-protocol.md
index c43c0ff0d..783e9717c 100644
--- a/docs/control-protocol.md
+++ b/docs/control-protocol.md
@@ -575,7 +575,9 @@ the export's: a built-in demo photo is drawn afresh at each size, so a preview o
 that `appliedMasks` omits, though its export does not.
 Spots in `develop.spots` render in order while their boxes add up to 96 times what is rendered (a render scales the
 crop up to the output), each counting its share of the crop or of the whole photo, whichever is larger, and at least
-1/128. `photo.inspect` returns `renderedSpots` and `spotsLeftOut`: how many render and how many come
+1/128, measured on the original photo and its settings as stored (an automatic Upright imported without its
+transform narrows the crop for this count once Perspective Correction is applied and stores it), so `spot.add`,
+`photo.inspect`, the preview and the export agree. `photo.inspect` returns `renderedSpots` and `spotsLeftOut`: how many render and how many come
 after that and are left out of the preview and the export (from a sidecar, paste, sync, preset or a crop change;
 `spot.add` refuses a spot that would not render, and `spot.update` an edit that would leave out spots that render
 now; an edit that leaves out none of those succeeds while others stay left out).
diff --git a/docs/film-defects.md b/docs/film-defects.md
index 46c36be1f..78c951243 100644
--- a/docs/film-defects.md
+++ b/docs/film-defects.md
@@ -64,7 +64,7 @@ frame, needs `pxPerMm` on the command. A scan finer than a pixel at the smallest
   (a slider drag) is open on the photo, because its spots would be a preview with no undo step of their
   own; run it again after the interaction.
 - At most 400 spots per run. Findings outside the area, outside the photo (Geometry can push a part of the scan
-  out of it), inside an existing spot or without a clear source do not use up the limit, however many they are, and a
+  out of it), inside an existing spot that renders or without a clear source do not use up the limit, however many they are, and a
   second run adds only what the limit left out of the first. A stroke longer than 16 radii is cut
   into several spots.
 - Each spot has its source chosen on the scan, beside the defect and clear of every other finding,
@@ -84,7 +84,8 @@ frame, needs `pxPerMm` on the command. A scan finer than a pixel at the smallest
   soft, line, parallel, duplicate, noSource}, capped, truncated}`. `added` and `overLimit` count spots: those added,
   and those not added because the photo's spots would pass the area that renders (96 times what is rendered in
   all, each spot counting its share of the crop or the whole photo and at least 1/128). The other counts are of
-  findings (a long scratch is one finding and several spots): `duplicate` those that existing spots cover, `capped`
+  findings (a long scratch is one finding and several spots): `duplicate` those that existing spots cover (a spot past that area renders nothing and covers nothing: a
+  finding under it is counted in `overLimit` when it would be added), `capped`
   those the limit left out (some of them may have no clear source). The other counts of `skipped` include marks up to 2 mm outside the area, which are
   read to judge the lines that cross it.
 
diff --git a/docs/whats-new.md b/docs/whats-new.md
index eca676e77..bc6783034 100644
--- a/docs/whats-new.md
+++ b/docs/whats-new.md
@@ -29,7 +29,7 @@
   preview or export for hours. A photo now renders its spots in order until their boxes add up to 96 times what is
   rendered: each spot counts its share of the crop (which a render scales up to fill the output) or of the whole
   photo, whichever is larger, and at least 1/128 (so at most 12,288 spots). Every render measures on the original
-  photo, so a preview leaves out the spots its export does. 4,000 dust spots, 40 of the largest spots and 20 strokes
+  photo and its settings as stored, so a preview leaves out the spots its export does. 4,000 dust spots, 40 of the largest spots and 20 strokes
   across the photo use at most 92 of the 96 at any crop. The number of points in one stroke is not limited yet.
   Spot removal refuses a spot past the limit and an edit of a spot that would leave others out, and the app says
   why; Find Dust, Find Blemishes and Find Film Defects add none past it and say how many they left out. The Remove
```
