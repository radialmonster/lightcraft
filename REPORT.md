# #2556 spots, fourth pass: report

Branch claude/2556-r4, head 49a1e81e19c5ca524f0d343bd2460c0341cbb721, base fd02a656a80fd7e03be8d2de6c4d7e5f21130bc6 (upstream/main), one commit: the change of claude/2556-r3 (e0692b307) with the r3 review (claude/report-2556-r3-review) settled.

The cherry-pick onto current main conflicted only in docs/whats-new.md (another entry landed at the top); both entries are kept, ours after the new camera-import entries.

## What changed against r3
- Finding 1 (Find Dust Spots ignored overLimit): the button's toast now reads overLimit. When it is above 0 the toast says "Healed N of M dust spots: K past the spot area limit", one translatable sentence (English only), so neither "No dust spots found" nor "Healed 3 dust spots" hides the spots left out. Find Blemishes and Find Film Defects have no app buttons.
- Nit (cost on a photo without spots): the plan (pipeline plan_with), the loupe-window check (media/session.rs region_job_of) and Session::spots_rendered (the Remove panel line, every frame) skip building the spot view when the photo has no spots. The export memory estimate already returned early for no spots. Behaviour is unchanged: with no spots there is nothing to cut.
- Not changed: the nit about a photo whose catalog size is still 0 (rare, transient), and the r3 force-push note (no force-push this time; the r4 PR text has no process note).

## Tests
- ui-egui tests::spot_stroke::find_dust_at_the_spot_area_limit_says_how_many_it_did_not_add (new): an in-memory sky with two dust dips; Find Dust first heals them with no limit text, then with the spot area filled by strokes and dots along the bottom edge it adds nothing and the toast names the spot area limit. With the crop.rs change reverted it fails at the final assertion (run).
- The cost guards have no new test: three lines of `if !spots.is_empty()`, checkable by reading, and the existing spot tests cover the paths with spots.

## Checks
Ran (RUST_TEST_THREADS=2): cargo fmt --all --check; clippy -D warnings --all-targets for pipeline and engine (clean); clippy -D warnings for the ui-egui lib (clean); pipeline lib filtered to spots 59 ok; engine lib filtered to spot 43 ok; ui-egui lib filtered to spot 41 ok and remove 56 ok; cargo xtask layers OK.
Not run: develop lib tests (develop unchanged since r3), the wasm check (no wasm32 target here), GPU tests, ui-egui clippy --all-targets, the full ui-egui suite, full cargo xtask ci, cargo xtask parity (no command ids changed), an app screenshot of the toast.

## Follow-ups
Unchanged from r3: points per stroke (pipeline spots.rs stroke_weights, pinned_distances); the engine measuring Auto Upright and lens differently from the render; crop, paste, sync and presets not checked against the limit; a photo whose catalog size is 0 measuring each copy at its own size.

## Draft PR
Title: Limit the area a photo's spots render

Part of #2556

Every spot heals each pixel of its box and nothing limited the list, so a sidecar, preset or agent with thousands of large spots made a render take hours.

Spots now render in order while their boxes add up to 96 times what is rendered. A spot counts its heal box's share of the crop (a render scales the crop up to fill the output) or of the whole photo, whichever is larger, and at least 1/128, so at most 12,288 render. Every render measures on the original photo's size, so a preview of a smaller copy, a zoomed window, the crop tool's whole-photo view, export and the GPU leave out the same spots. The crop is measured as a render keeps it (its angle within 45 degrees); a turned crop counts as the box around it, and a crop that lens or perspective corrections narrow counts as narrowed.

4,000 dust spots, 40 of the largest spots and 20 strokes across the photo use at most 92 of the 96 at any crop, so they render whole. The number of points in one stroke is not limited yet: a stroke with tens of thousands of points across the photo is still slow.

Remove refuses a spot past the limit and an edit of a spot that would leave others out, and the app shows why, whether the edit came from a stroke, a pin's drag, the arrow keys, the Size and Feather sliders, the wheel or the bracket keys. Find Dust, Find Blemishes and Find Film Defects add none past it and return overLimit, and Find Dust Spots in the app says how many it found but did not add. photo.inspect returns renderedSpots and spotsLeftOut, and the Remove panel says how many spots don't render, such as after a tighter crop. The limit is not measured for a photo without spots. The render cache version goes up, so cached thumbnails and previews of photos past the limit are rendered again.

Still open in #2556: the number of points in one spot stroke, and the other parts of the issue.

Checks: fmt; clippy -D warnings --all-targets for pipeline and engine; ui-egui lib clippy; lib tests of pipeline (spots), engine (spot), ui-egui (spot, remove); xtask layers. Not run: wasm check, GPU tests, the full ui-egui suite, full ci.


## Exact diff against e0692b307 (the r3 commit cherry-picked onto the base, then this commit; git diff of the two)
```diff
diff --git a/crates/engine/src/lib.rs b/crates/engine/src/lib.rs
index d1f094c15..c11dcf61b 100644
--- a/crates/engine/src/lib.rs
+++ b/crates/engine/src/lib.rs
@@ -2590,6 +2590,9 @@ impl Session {
     /// How many of photo `id`'s spots, under settings `d`, its renders apply (the first ones, within the spot area
     /// limit), and how many they leave out.
     pub fn spots_rendered(&self, id: PhotoId, d: &DevelopSettings) -> (usize, usize) {
+        if d.spots.is_empty() {
+            return (0, 0);
+        }
         let n = lightcraft_develop::rendered_spots(&d.spots, &self.spot_view(id, d));
         (n, d.spots.len().saturating_sub(n))
     }
diff --git a/crates/engine/src/media/session.rs b/crates/engine/src/media/session.rs
index a705f86ad..1eaa760d1 100644
--- a/crates/engine/src/media/session.rs
+++ b/crates/engine/src/media/session.rs
@@ -640,10 +640,12 @@ impl crate::Session {
         );
         let ppl = frame.px_per_long(full_w);
         // (as the render's plan: only the spots within the area limit render)
-        let rendered = lightcraft_pipeline::spots::rendered(&job.settings, &crate::photo_spot_view(p, &job.settings)).len();
         let mut reads = std::borrow::Cow::Borrowed(&*job.settings);
-        if rendered < reads.spots.len() {
-            reads.to_mut().spots.truncate(rendered);
+        if !reads.spots.is_empty() {
+            let rendered = lightcraft_pipeline::spots::rendered(&reads, &crate::photo_spot_view(p, &reads)).len();
+            if rendered < reads.spots.len() {
+                reads.to_mut().spots.truncate(rendered);
+            }
         }
         lightcraft_pipeline::spots::window_for_reads_checked(&reads, &frame, full_w, full_h, ppl, window.clamped(full_w, full_h))?;
         job.request.window = Some(window);
diff --git a/crates/pipeline/src/lib.rs b/crates/pipeline/src/lib.rs
index 40a4fc3b1..db7972324 100644
--- a/crates/pipeline/src/lib.rs
+++ b/crates/pipeline/src/lib.rs
@@ -683,11 +683,13 @@ fn plan_with<'a>(src: &Rgb32f, info: &SourceInfo, s: &'a DevelopSettings, req: &
     };
     visualize::adjust_settings(req.overlay, &mut settings);
     // (spots past the area limit don't render, so no renderer lays them out or picks their sources; measured on the
-    // original, so a preview's smaller copy leaves out the spots its export does)
-    let (w, h) = native_size(src, info).unwrap_or((src.width, src.height));
-    let rendered_spots = spots::rendered(&settings, &spots::view(&settings, w, h, info.lens.as_ref())).len();
-    if rendered_spots < settings.spots.len() {
-        settings.to_mut().spots.truncate(rendered_spots);
+    // original, so a preview's smaller copy leaves out the spots its export does; nothing to measure without spots)
+    if !settings.spots.is_empty() {
+        let (w, h) = native_size(src, info).unwrap_or((src.width, src.height));
+        let rendered_spots = spots::rendered(&settings, &spots::view(&settings, w, h, info.lens.as_ref())).len();
+        if rendered_spots < settings.spots.len() {
+            settings.to_mut().spots.truncate(rendered_spots);
+        }
     }
     // a window must not choose a spot's source from the pixels it happens to hold: fix them
     // from a fixed-size render of the whole frame first
diff --git a/crates/ui-egui/src/panels/right/crop.rs b/crates/ui-egui/src/panels/right/crop.rs
index 0d8dd91a0..cef38b6ce 100644
--- a/crates/ui-egui/src/panels/right/crop.rs
+++ b/crates/ui-egui/src/panels/right/crop.rs
@@ -1053,9 +1053,21 @@ pub(super) fn remove(app: &mut LightcraftApp, ui: &mut egui::Ui, id: PhotoId) {
                 match app.run("spot.findDust", json!({})) {
                     Ok(r) => {
                         let n = r["added"].as_u64().unwrap_or(0);
+                        // (spots past the photo's spot area limit are found but not added: say how many)
+                        let over = r["overLimit"].as_u64().unwrap_or(0);
                         app.toast(
                             ui.ctx(),
-                            if n == 0 {
+                            if over > 0 {
+                                let found = n.saturating_add(over);
+                                let s = crate::i18n::plural_s(usize::try_from(found).unwrap_or(usize::MAX));
+                                crate::i18n::tr_format!(
+                                    "Healed {n} of {found} dust spot{s}: {over} past the spot area limit",
+                                    n = n,
+                                    found = found,
+                                    s = s,
+                                    over = over
+                                )
+                            } else if n == 0 {
                                 crate::i18n::tr("No dust spots found").to_string()
                             } else {
                                 crate::i18n::tr_format!("Healed {n} dust spot{}", if n == 1 { "" } else { "s" }, n = n)
diff --git a/crates/ui-egui/src/tests/spot_stroke.rs b/crates/ui-egui/src/tests/spot_stroke.rs
index 8b1722b2a..70607922d 100644
--- a/crates/ui-egui/src/tests/spot_stroke.rs
+++ b/crates/ui-egui/src/tests/spot_stroke.rs
@@ -338,3 +338,77 @@ fn a_refused_spot_edit_says_why() {
     let toast = h.app.ui.toast.clone().map(|t| t.0).unwrap_or_default();
     assert!(toast.contains("spots that render now"), "{toast:?}");
 }
+
+/// Find Dust Spots on a photo at its spot area limit says in the app how many of the spots it found it did not add,
+/// not "No dust spots found" (#2556).
+#[test]
+fn find_dust_at_the_spot_area_limit_says_how_many_it_did_not_add() {
+    let (w, h) = (900usize, 600usize);
+    // soft dark spots on a smooth sky, as sensor dust leaves them
+    let dust = [(180.0f32, 140.0f32), (600.0, 300.0)];
+    let mut sky = lightcraft_raster::Rgb32f::filled(w, h, [0.0, 0.0, 0.0]);
+    for (i, px) in sky.data.iter_mut().enumerate() {
+        let (x, y) = ((i % w) as f32, (i / w) as f32);
+        let mut v = 0.5 + 0.3 * (y / h as f32);
+        for (cx, cy) in dust {
+            v -= 0.07 * (-((x - cx).powi(2) + (y - cy).powi(2)) / 50.0).exp();
+        }
+        *px = [v * v, v * v, (v * 1.15).min(1.0).powi(2)];
+    }
+    let mut s = lightcraft_engine::Session::new();
+    let id = s.catalog.alloc_photo_id();
+    let photo = lightcraft_catalog::Photo::new(
+        id,
+        lightcraft_catalog::Source::Demo { scene: 0 },
+        "Sky.jpg",
+        "JPEG",
+        w as u32,
+        h as u32,
+        "2026-12-01T00:00:00",
+    );
+    s.catalog.apply(lightcraft_catalog::Op::AddPhoto { photo: Box::new(photo) }).expect("add photo");
+    let sky = std::sync::Arc::new(sky);
+    for level in [lightcraft_engine::SourceLevel::Thumb, lightcraft_engine::SourceLevel::Preview, lightcraft_engine::SourceLevel::Full] {
+        s.media.insert(id, level, sky.clone());
+    }
+    s.selection = lightcraft_engine::Selection::single(id);
+    let mut hl = Headless::new(LightcraftApp::new(s, Services { png: None, ..Default::default() }), [1200.0, 800.0], 1.0);
+    for (req, params) in [("ui.set", json!({"view": "detail"})), ("engine.execute", json!({"command": "panel.remove"}))] {
+        let r = hl.request(req, params, T);
+        assert_eq!(r["ok"], true, "{r}");
+    }
+    let find = |hl: &mut Headless| {
+        hl.app.ui.toast = None;
+        let r = hl.request("ui.clickWidget", json!({"id": "button:findDust"}), T);
+        assert_eq!(r["ok"], true, "{r}");
+        hl.step();
+        hl.step();
+        hl.app.ui.toast.clone().map(|t| t.0).unwrap_or_default()
+    };
+    // first on the bare photo: the dust is found and healed
+    let healed = find(&mut hl);
+    assert!(!spots(&hl).is_empty() && !healed.contains("limit"), "{healed:?}");
+    // then with the photo's spot area full of strokes across it (with no spots of its own over the dust)
+    let stroke = lightcraft_develop::Spot {
+        points: vec![lightcraft_geom::Point::new(0.0, 1.0), lightcraft_geom::Point::new(1.0, 0.95)],
+        size: 0.01,
+        source_offset: Some(lightcraft_geom::Point::new(0.0, -0.02)),
+        ..Default::default()
+    };
+    let mut d = (*hl.app.session.develop_of(id).expect("settings")).clone();
+    let view = hl.app.session.spot_view(id, &d);
+    d.spots.clear();
+    let dot = lightcraft_develop::Spot { points: vec![lightcraft_geom::Point::new(0.95, 0.97)], ..stroke.clone() };
+    let mut total = 0.0;
+    for spot in [stroke, dot] {
+        while total + spot.area_in(&view) <= lightcraft_develop::MAX_SPOT_AREA {
+            total += spot.area_in(&view);
+            d.spots.push(spot.clone());
+        }
+    }
+    let full = d.spots.len();
+    hl.app.session.set_develop(id, d, "spots").expect("set");
+    let refused = find(&mut hl);
+    assert_eq!(spots(&hl).len(), full, "none added past the limit");
+    assert!(refused.contains("past the spot area limit"), "{refused:?}");
+}
```
