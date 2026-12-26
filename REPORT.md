# 6751: reuse map clusters while the view and points are unchanged

Branch: claude/6751-fix
Head: f6da709b212e999b67ce65f363e7d45322206add
Base: 47d9fef1ba0863ad34ed246e7f08b36e9cc82767 (upstream/main)

## Recheck
Still present on main: show() grouped every point on every frame (crates/ui-egui/src/panels/map.rs:803, `clusters_in(shown, &vp)`), and navigate() grouped again for hit tests on a drag start or double-click (map.rs:1040). No open PR found for #6751 or map clustering.

## Root cause
The grouping result was a local of the frame, so nothing kept it between frames. The point list is already cached (`Points`, refreshed only when the list's generation changes), but its grouping was not. Every way of drawing the map (GUI, the control channel's headless frames, `map.state` reading what was drawn) goes through this one code path.

## What changed
- `Points` keeps the last grouping (`Cell<Option<(ClusterKey, Arc<[Cluster]>)>>`), keyed by exactly what grouping depends on besides the points: whether the pins are shown (Hide Pins, the Untagged filter) and the viewport's centre, zoom, width and height compared bit for bit. The points themselves are covered because a changed point list builds a new `Points` without the cache; when a list refresh finds the same points (a rating or label changed the list) the cache is carried over, as the existing `inside` membership already is.
- `Points::clusters(shown, view)` returns the cached `Arc` or groups and stores. Drawing (show) and the hit tests before navigation (navigate, drag start and double-click) both use it, so a hit test on an unchanged view reuses the frame's grouping too.
- Selection, hover and keyboard focus are computed per frame from the cluster list, as before, so they stay live.
- docs/map.md notes that a still map reuses its grouping and that `clusterMs` is near 0 on such a frame; the `MapDrawn::cluster_ms` doc says the same.
- No What's New line: the neighbouring change (#6229) had none.

## Tests
- New: `a_still_map_reuses_its_grouping_until_the_view_or_the_points_change` (crates/ui-egui/src/tests/map_geotag.rs): a selection change on a still map groups nothing; moving a photo (photo.setGps) moves its pin; a pan groups again and moves the pins; Hide Pins and back shows the pins where they were.
- Tightened: `the_pointer_over_a_still_map_groups_the_pins_once_a_frame` now asserts no grouping while the pointer moves over a still map (was "at most once a frame"; its old `grouped > 0` check described the behaviour this removes).
- Without the fix (map.rs reverted to main, tests kept): both fail ("a still map isn't grouped again", left 9; "20 groupings in 20 passes"). With it: pass.

## Measurement
Release build, headless 1300x1000 map, demo library plus N located photos spread over Europe, zoom 6, pointer moving across a still map for 40 frames. Temporary harness, not committed. Frame times on this shared 4-core container are noisy.
- 10,000 photos (48 pins): before, 4 runs: clustering 0.23-0.36 ms per frame, 40 groupings in 40 frames, frame 3.7 / 4.7 / 5.0 / 6.5 ms. After, 3 runs: clustering 0.000-0.001 ms, 0 groupings, frame 4.2 / 4.4 / 6.3 ms.
- 100,000 photos (256 pins): before: clustering 2.8-4.2 ms, 40 groupings, frame 10.3 / 11.1 / 11.8 / 14.9 ms. After: clustering 0.000-0.001 ms, 0 groupings, frame 6.9 / 8.8 / 12.0 ms.
The clustering cost is gone; at 10,000 photos it was within the frame-time noise, at 100,000 the median frame fell from about 11.5 to about 8.8 ms. The rest of the frame is other work.

## Checks
Ran: cargo fmt --all --check (clean); cargo clippy -p lightcraft-ui-egui -- -D warnings (clean); cargo clippy -p lightcraft-ui-egui --all-targets -- -D warnings (only the 20 known drop_non_drop errors in *_tests.rs files, none in changed files); cargo test -p lightcraft-ui-egui --lib map at RUST_TEST_THREADS=2 (198 tests, the one failure was the tightened test, fixed and rerun: map_geotag 39/39 pass); cargo check --target wasm32-unknown-unknown -p lightcraft-ui-egui (passes, after installing the target).
Not run: the full ui-egui suite (runs out of memory here), cargo xtask ci --quick, the full `cargo xtask wasm` set (only ui-egui was checked for wasm; no other crate changed), the desktop app by hand.

## Follow-ups
- After the fix a still 100,000-photo map frame still costs about 7-12 ms headless; the remaining per-frame work was not profiled. Candidates to measure: draw_pins building `selected` (a HashSet of the whole selection) and cloning each cluster's ids into `map_drawn.pins` every frame (crates/ui-egui/src/panels/map.rs, draw_pins), and the location filter counts (location_state, map.rs:202).
- `Points::points` is a pub field: code that edits it in place, rather than building a new `Points`, would leave a stale grouping. Nothing does today (grep); making it private behind a read accessor would close that.

## Draft PR
Title: The map reuses its pin grouping while the view and the photos stay the same

Body:
Fixes #6751

The map grouped every located photo into pins and clusters on every frame, even when nothing the grouping depends on had changed. Moving the pointer or changing the selection over a still map regrouped the whole list each frame (about 3 ms a frame with 100,000 located photos).

The last grouping is now kept with the map's point list, keyed by the view (centre, zoom, size) and whether the pins are shown. Drawing and the hit tests before navigation both reuse it. A changed point list (a photo moved, the list changed) starts without one, so it is grouped afresh; a list refresh that finds the same points keeps it.

Measured headless in a release build, pointer moving over a still map for 40 frames: grouping went from 40 passes to none; clustering time per frame from 0.23-0.36 ms to about 0 with 10,000 located photos, and from 2.8-4.2 ms to about 0 with 100,000. Whole-frame times are noisy on the test machine; the median at 100,000 photos fell from about 11.5 ms to about 8.8 ms.

Tests: a new test checks that a still map is not grouped again after a selection change, and that moving a photo, panning and Hide Pins all show the right pins; the existing pointer test now expects no grouping on a still map. Both fail without the change.

Checks run: cargo fmt, clippy -D warnings on lightcraft-ui-egui (lib clean; --all-targets shows only the existing drop_non_drop errors in test files), the map tests at RUST_TEST_THREADS=2, and a wasm32 check of lightcraft-ui-egui. Not run: the full ui-egui test suite, cargo xtask ci.

## Diff
```diff
diff --git a/crates/ui-egui/src/panels/map.rs b/crates/ui-egui/src/panels/map.rs
index 87ea04595..7f08c18a7 100644
--- a/crates/ui-egui/src/panels/map.rs
+++ b/crates/ui-egui/src/panels/map.rs
@@ -32,6 +32,7 @@ pub mod tracks;
 
 use craft::theme::TypeRole;
 use std::collections::HashSet;
+use std::sync::Arc;
 
 use egui::{Align2, Color32, Painter, Pos2, Rect, Sense, Stroke, StrokeKind, pos2, vec2};
 use lightcraft_catalog::PhotoId;
@@ -99,6 +100,33 @@ pub struct Points {
     /// The photos each location folder holds (every location inside it, at any depth, each photo
     /// once), found with [`Points::inside`] for the same key: its count and checkbox.
     folder_inside: std::collections::HashMap<u64, Vec<u64>>,
+    /// The last grouping of these points into pins and clusters ([`Points::clusters`]) and what it was found
+    /// for: drawn and hit-tested again on every frame whose view and pin visibility are the same, not grouped
+    /// again (grouping walks every point). Points that change make a new [`Points`], which starts without it.
+    clusters: std::cell::Cell<Option<(ClusterKey, Arc<[Cluster]>)>>,
+}
+
+/// What a grouping of [`Points::points`] depends on besides the points: whether the pins are shown (Hide
+/// Pins, the Untagged filter) and the view, bit for bit.
+#[derive(Clone, Copy, Debug, PartialEq, Eq)]
+struct ClusterKey {
+    shown: bool,
+    view: [u64; 5],
+}
+
+impl Points {
+    /// The pins and clusters of the points in `view` (none unless `shown`, as [`pins_shown`] says): the last
+    /// grouping when it was found for the same, else grouped now and kept.
+    fn clusters(&self, shown: bool, view: &Viewport) -> Arc<[Cluster]> {
+        let (c, z) = (view.center, view.zoom);
+        let key = ClusterKey { shown, view: [c.lat, c.lon, z, view.width, view.height].map(f64::to_bits) };
+        let clusters = match self.clusters.take() {
+            Some((k, clusters)) if k == key => clusters,
+            _ => clusters_in(if shown { &self.points } else { &[] }, view).into(),
+        };
+        self.clusters.set(Some((key, Arc::clone(&clusters))));
+        clusters
+    }
 }
 
 /// The current list's points (recomputed only when the list changed).
@@ -120,7 +148,9 @@ fn refresh_points(app: &mut LightcraftApp) {
     let same = points == app.map_points.points;
     let inside = if same { app.map_points.inside.take() } else { None };
     let folder_inside = if same { std::mem::take(&mut app.map_points.folder_inside) } else { Default::default() };
-    app.map_points = Points { generation: Some(generation), points, without, inside, folder_inside };
+    // …and neither is how they group
+    let clusters = std::cell::Cell::new(if same { app.map_points.clusters.take() } else { None });
+    app.map_points = Points { generation: Some(generation), points, without, inside, folder_inside, clusters };
 }
 
 /// The area the map shows now (`None` before it was first drawn): the whole world's width when the
@@ -201,7 +231,12 @@ fn choose_location(m: &mut crate::state::MapUi, mode: LocationFilter) {
 /// position) or with Hide Pins. Drawing and the drag that moves a pin both use this, so a pin that
 /// isn't drawn can't be clicked, hovered or dragged.
 fn shown_points<'a>(points: &'a [MapPoint], map_ui: &crate::state::MapUi) -> &'a [MapPoint] {
-    if map_ui.filter == LocationFilter::Untagged || !map_ui.show_pins { &[] } else { points }
+    if pins_shown(map_ui) { points } else { &[] }
+}
+
+/// Whether the map draws its pins (not with Hide Pins or the Untagged filter).
+fn pins_shown(map_ui: &crate::state::MapUi) -> bool {
+    map_ui.filter != LocationFilter::Untagged && map_ui.show_pins
 }
 
 /// The location filter's choices as the menus list them: (mode, label).
@@ -303,7 +338,7 @@ pub struct MapDrawn {
     /// Photos with and without a position in the current list.
     pub with_gps: usize,
     pub without_gps: usize,
-    /// Time the clustering took this frame (ms).
+    /// Time the clustering took this frame (ms; near 0 when the last grouping was reused).
     pub cluster_ms: f64,
     /// The saved locations drawn (circles in view).
     pub locations: Vec<locations::DrawnLocation>,
@@ -797,10 +832,10 @@ pub fn show(app: &mut LightcraftApp, ui: &mut egui::Ui) {
     let drop = drop_photos(app, ui, zone, |p| vp.to_lat_lon(local(p)));
     refresh_points(app);
 
-    // 2. Cluster the pins of the view (world-anchored cells: panning never regroups them)
+    // 2. Cluster the pins of the view (world-anchored cells: panning never regroups them; a still view
+    // reuses the last grouping)
     let started = web_time::Instant::now();
-    let shown = shown_points(&app.map_points.points, &map_ui);
-    let clusters = clusters_in(shown, &vp);
+    let clusters = app.map_points.clusters(pins_shown(&map_ui), &vp);
     app.map_drawn.cluster_ms = started.elapsed().as_secs_f64() * 1e3;
     app.map_drawn.with_gps = app.map_points.points.len();
     app.map_drawn.without_gps = app.map_points.without;
@@ -1034,10 +1069,11 @@ fn navigate(
     if map_ui.pin_drag.is_some_and(|d| !pins.iter().any(|p| p.id == d.id)) {
         map_ui.pin_drag = None;
     }
-    // the pins as they were before this frame's navigation, grouped only for an event that hit-tests them
-    // (grouping walks every point, and drawing does it once a frame anyway)
+    // the pins as they were before this frame's navigation, looked up only for an event that hit-tests them
+    // (the last frame's grouping when the view is unchanged; drawing keeps the one it finds)
     let start = vp;
-    let before = || clusters_in(pins, &start);
+    let (points, shown) = (&app.map_points, pins_shown(map_ui));
+    let before = || points.clusters(shown, &start);
     if canvas_response.drag_started() {
         map_ui.pin_drag = None;
         map_ui.zoom_box = None;
diff --git a/crates/ui-egui/src/tests/map_geotag.rs b/crates/ui-egui/src/tests/map_geotag.rs
index ba7f61716..50a32bb78 100644
--- a/crates/ui-egui/src/tests/map_geotag.rs
+++ b/crates/ui-egui/src/tests/map_geotag.rs
@@ -413,8 +413,8 @@ fn the_first_showing_fits_the_photos_and_counts_those_without_gps() {
     e.app.run("map.fit", json!({})).unwrap();
 }
 
-/// Grouping the pins walks every point of the list, so a still map does it only to draw, wherever the pointer
-/// goes: hit testing before the frame's navigation groups them again only for an event that needs it (#6229).
+/// Grouping the pins walks every point of the list, so a still map doesn't do it again, wherever the pointer
+/// goes: drawing and hit testing reuse the last grouping (#6229, #6751).
 #[test]
 fn the_pointer_over_a_still_map_groups_the_pins_once_a_frame() {
     let (mut h, ids) = demo();
@@ -427,8 +427,42 @@ fn the_pointer_over_a_still_map_groups_the_pins_once_a_frame() {
     glide(&mut h, empty, pin);
     glide(&mut h, pin, empty);
     let (grouped, drawn) = (grouped() - grouped_before, drawn(&h) - drawn_before);
-    assert!(grouped > 0, "the pins were drawn");
-    assert!(grouped <= drawn, "{grouped} groupings in {drawn} passes");
+    assert!(drawn > 0, "the map was drawn");
+    assert_eq!(grouped, 0, "{grouped} groupings in {drawn} passes");
+}
+
+/// A still map reuses its last grouping of the pins (#6751), and groups them again whenever what they depend on
+/// changes: the view, a photo's position, Hide Pins.
+#[test]
+fn a_still_map_reuses_its_grouping_until_the_view_or_the_points_change() {
+    let (mut h, ids) = demo();
+    view(&mut h, 48.857, 2.32, 14.0);
+    let pin = xy(&pin_of(&state(&mut h), ids[0]));
+    let grouped = || crate::panels::map::CLUSTER_PASSES.with(std::cell::Cell::get);
+    let before = grouped();
+    // a new selection leaves the view and the points as they were
+    h.app.run("library.select", json!({"ids": [ids[1]]})).unwrap();
+    frames(&mut h, 3);
+    assert_eq!(grouped(), before, "a still map isn't grouped again");
+    assert!(!pins(&state(&mut h)).is_empty(), "its pins are still drawn");
+    // a photo moved while the map is still: its pin is drawn where it went
+    h.app.run("photo.setGps", json!({"ids": [ids[0]], "lat": 48.8600, "lon": 2.3200})).unwrap();
+    frames(&mut h, 3);
+    let moved = xy(&pin_of(&state(&mut h), ids[0]));
+    assert!(moved.distance(pin) > 10.0, "the moved photo's pin follows it: {pin:?} → {moved:?}");
+    // a pan groups the view again
+    let still = grouped();
+    view(&mut h, 48.857, 2.35, 14.0);
+    assert!(grouped() > still, "a new view is grouped again");
+    let panned = xy(&pin_of(&state(&mut h), ids[0]));
+    assert!(panned.x < moved.x, "the pins moved with the view: {moved:?} → {panned:?}");
+    // Hide Pins: none drawn, and back again
+    h.app.run("map.showPins", json!({"on": false})).unwrap();
+    frames(&mut h, 3);
+    assert!(pins(&state(&mut h)).is_empty(), "no pins while hidden");
+    h.app.run("map.showPins", json!({"on": true})).unwrap();
+    frames(&mut h, 3);
+    assert_eq!(xy(&pin_of(&state(&mut h), ids[0])), panned, "the pins come back where they were");
 }
 
 /// A double-click zooms the map in when no pin is under it; a cluster's goes further in, and a single pin's
diff --git a/docs/map.md b/docs/map.md
index 64038b100..6cbd43e54 100644
--- a/docs/map.md
+++ b/docs/map.md
@@ -12,7 +12,8 @@ valid GPS position as pins. A position that is out of range or not a number coun
 - **Pins and clusters.** Pins closer than about 60 points merge into a cluster with their count. The
   groups are cells anchored to the world, not the screen, and each zoom's cells nest in the one above, so
   panning never regroups the pins and zooming in only splits clusters. Positions are projected once per
-  change of the photo list; clustering then costs one hash lookup per photo in view (see Performance).
+  change of the photo list; clustering then costs one hash lookup per photo in view (see Performance), and
+  only when the view, the photos' positions or Hide Pins changed: a still map reuses its last grouping.
 - **Selection.** Selected photos' pins are yellow. A cluster holding selected photos is yellow and carries a
   small blue bubble with how many of its photos are selected. A click on a pin selects its photo; a click on
   a cluster selects all its photos, the first one active. The filmstrip shows them selected and scrolls to
@@ -95,7 +96,7 @@ As in Lightroom Classic's Map module:
 `map.state` reports the view (`lat`, `lon`, `zoom`, `maxZoom`, `source`, `offline`, `attribution`), the map
 canvas, whether the filmstrip is drawn, every pin or cluster drawn in the last frame (`pins`: `ids`, `count`,
 `selected`, screen `x` / `y`, `lat` / `lon`; at most 500 listed, `clusterCount` counts them all),
-`clusterMs`, `withGps` / `withoutGps`, `lockMarkers`, `movingPin` (`{id, x, y}` while a pin is dragged),
+`clusterMs` (near 0 on a frame that reused the last grouping), `withGps` / `withoutGps`, `lockMarkers`, `movingPin` (`{id, x, y}` while a pin is dragged),
 `hovered` (the hovered pin's photos), `hoverCard` (`{ids, index}`: the card shown) and `hoverPhoto` (the photo on it), `stripHover` (`{id, x, y}`: the photo hovered in the filmstrip and its pin) and `drop` (`{count, x, y, lat, lon}` while photos are carried over the
 map). Widgets: `map:canvas`, `map:pin:<first photo id>`, `map:fit`, `map:lockMarkers`, `map:withoutGps`,
 `map:hoverThumb`, `icon:map:hoverThumb:<prev|next>`, `map:pinMenu:<addGps|pasteCoordinates|copyCoordinates|createAlbum|removeGps>`, `map:attribution`.
```
