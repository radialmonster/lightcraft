# PR #5582 round c2

Branch claude/5582-c2, head ce6c02159401ba582c02b9b0102b9abcf2be009d = claude/5582-r1 (c685e6148fa46c9b8e6d1f19ac0f85295b5eaccc) plus one commit. Not rebased, main not merged. PR head under both: f4a27c25613ca79fea183e24e793283ebddcdf79.

## Finding settled (review of 5582-r1, section (a), medium)
r1 made every erase stroke on a shape mask start its own Subtract brush, so 20 erase dabs along an edge gave 21 components (planes on CPU and GPU, list rows, on-photo pins, split dab budget).

Root cause: separate soft erases stopped accumulating because paint coverage in a brush combines by max (crates/pipeline/src/masks.rs rasterize_brush), not because of where the erase was routed. A deeper look: the stored stroke loses what it meant (an erase kept as paint in a Subtract brush), so the renderer cannot tell it from ordinary paint; that is what the new flag records.

What changed:
- crates/develop/src/settings.rs: BrushStroke gets `accumulate: bool` (serde: absent unless true, so saved edits and older files are unchanged). brush_for_stroke_mut's filter is back to the PR head's rule: a stroke-started brush that is the last component takes every stroke that moves the visible selection its way, so erases share the one Subtract brush the first erase started. Doc comments updated.
- crates/engine/src/cmd/masks.rs (mask.brushStroke): a stroke that means erase but is stored as paint is marked accumulate, on all three paths (new brush, existing brush, connected/shift-click line). Requests can't set the flag. crates/engine/src/cmd/develop.rs: lens blur brush literal sets it false.
- crates/pipeline/src/masks.rs: BrushDabs carries accumulate (never on an erase stroke); rasterize_brush combines it as o + a - o*a, erase and plain paint unchanged.
- crates/gpu/src/render.rs + wgsl/mask.wgsl: the stroke record's erase word is 1 erase, 2 accumulate (kernel adds coverage the same way); the Auto Mask stroke-by-stroke path uses a new combine op 4 (a + v - a*v). Every existing record and op keeps its value, so saved edits render as before on GPU too.
- docs/control-protocol.md: the stroke-routing paragraph says erases go into the one Subtract brush, stored as accumulating paint.

Kept possible for #6117 ("How they merge"): one stroke-started Subtract brush per trailing run, erases accumulating behind a per-stroke flag, built on brush_for_stroke_mut / visible_brush / append_component. A give-back paint stroke there would be stored as an erase stroke (multiplies down), which the renderer already handles; nothing here blocks it.

## Tests (RUST_TEST_THREADS=2)
- separate_soft_erases_on_a_shape_mask_accumulate (engine mask_geometry, extended): two 40 % erases on a radial take more than one; continue takes once; 18 more erases keep taking and the component count stays the same.
- accumulating_paint_adds_its_coverage_and_plain_paint_keeps_max (new): accumulate strokes combine as 1-(1-a)^2, plain paint still by max, the flag is absent from JSON when off.
- erasing_after_a_whole_mask_invert_takes_from_the_selection: back to the PR head's expectation (the second erase joins the Subtract brush), now also checks the stored stroke is accumulate.
- GPU equivalence: new case "radial, then a Subtract brush of soft erases that add up, one an Auto Mask stroke" (covers the shape kernel and the combine op 4).
Revert runs: with the CPU combine back to max, both engine tests above fail (panics at mask_geometry.rs:1325 "a second erase takes more" and :1355). With r1's filter back (every erase its own brush), see the line below.
With r1's filter back (every erase starts its own brush): separate_soft_erases fails at mask_geometry.rs:1330 with 21 components where 2 are expected, and erasing_after_a_whole_mask_invert fails at :829 (3 components, 2 expected). Both pass on the branch.

## Checks
Ran: cargo fmt --all --check clean; cargo clippy -D warnings --all-targets -p lightcraft-develop -p lightcraft-pipeline -p lightcraft-engine -p lightcraft-gpu clean; cargo test --lib lightcraft-develop 102 ok, lightcraft-pipeline 549 ok (3 ignored); lightcraft-engine --lib filtered mask_geometry/stroke/segment/invert 79 ok; lightcraft-gpu --test it equivalence 54 ok, but there is no GPU adapter here so the CPU/GPU comparisons skip: the new shader branch and combine op never ran on a GPU.
Not run: GPU on hardware, ui-egui suites (out of memory here), full engine lib suite, wasm check, cargo xtask ci, other platforms.

## Follow-ups
- Older versions opening an edit made with this one ignore `accumulate` and render a second soft erase over one spot by max (takes nothing more). Rendering of everything they saved is unchanged.
- From the review, still open and outside this finding: deleting the first shape can leave a stroke-started Subtract brush as component 0, rendering erased spots selected (crates/pipeline/src/masks.rs first-component handling, on main). Scenario: Radial, erase, delete the radial.
- Connected (shift-click) erase lines with a size/flow taper are split into pieces whose ends overlap; with accumulate the overlaps take a little more, exactly as the same pieces do as erase strokes in a user brush.

## Replies (one per thread of threads/5582.md, true after this change)
PRRT_kwDOU1ac_M7JDhSb: Fixed. A mask with no components selects the whole frame only through an inversion boundary at 0, which Invert Mask writes and which survives reload. A lone `invert: true` with no components, as older versions saved it, renders nothing as before. A test renders such a saved document before any edit.

PRRT_kwDOU1ac_M7JDhSf: Not changed here: it is on main before this PR. Main's drop_waiting also removes the failed component only from the current settings, so undoing a later step brings it back with no request, for any mask. It is tracked as #6866, whose fix will cover every mask.

PRRT_kwDOU1ac_M7JDhSh: Fixed. Erases on a shape mask go into the one Subtract brush the first erase started, stored as paint marked `accumulate`, whose coverage adds up (CPU and GPU), so two soft erases over one spot both take from it and touching up an edge adds no components. Saved strokes render as before. Tested with overlapping 40 % erases and a continued stroke.

## PR title and body
Title unchanged. Body: add (the current body was not available here, so only the lines to add):
"A mask with no shapes selects the whole frame only after Invert Mask, saved as an inversion before the first shape; an inverted mask with no shapes saved by earlier versions still renders nothing, and the Invert button shows it off. On a mask with shapes, erase strokes share one Subtract brush and are stored there as paint whose coverage adds up (a new `accumulate` stroke flag, CPU and GPU), so repeated soft erases keep taking from a spot; strokes saved before render as they did, and earlier versions render a second soft erase over one spot by max. A failed Subject brought back by undo is a separate issue on main, #6866. The GPU paths for the whole-frame empty mask and accumulating strokes are covered by equivalence tests that were not run on a GPU here."

## Exact diff (c685e6148 to ce6c02159)
```diff
diff --git a/crates/develop/src/settings.rs b/crates/develop/src/settings.rs
index 99daa5f21..846b4b0fe 100644
--- a/crates/develop/src/settings.rs
+++ b/crates/develop/src/settings.rs
@@ -1498,6 +1498,13 @@ pub struct BrushStroke {
     /// end of a shorter list takes the last value.
     #[serde(skip_serializing_if = "Vec::is_empty")]
     pub pressure: Vec<f32>,
+    /// A paint stroke whose coverage adds to what the brush has (`o + a - o·a`) instead of
+    /// combining by `max`: an erase stored as paint in the Subtract brush a stroke started
+    /// ([`Mask::brush_for_stroke_mut`]), so separate soft erases over one spot keep taking from
+    /// it, as erase strokes in a brush do. Off (absent) everywhere else, so saved edits render as
+    /// before. Ignored on an erase stroke.
+    #[serde(skip_serializing_if = "std::ops::Not::not")]
+    pub accumulate: bool,
 }
 
 impl BrushStroke {
@@ -1510,7 +1517,17 @@ impl BrushStroke {
 
 impl Default for BrushStroke {
     fn default() -> Self {
-        Self { points: Vec::new(), size: 0.03, feather: 50.0, flow: 100.0, density: 100.0, erase: false, auto_mask: false, pressure: Vec::new() }
+        Self {
+            points: Vec::new(),
+            size: 0.03,
+            feather: 50.0,
+            flow: 100.0,
+            density: 100.0,
+            erase: false,
+            auto_mask: false,
+            pressure: Vec::new(),
+            accumulate: false,
+        }
     }
 }
 
@@ -1809,12 +1826,12 @@ impl Mask {
     /// Subtract brush subtracts). A brush this method's caller added for a stroke
     /// ([`MaskComponent::from_stroke`]) only takes strokes that mean what it was made for: it must
     /// be the mask's last component (a later shape would hide or override the stroke) and painting
-    /// into it must move the visible selection the stroke's way. Such strokes are stored as paint,
-    /// whose coverage combines by `max`: so only paint goes into an Add brush this way, as paint in
-    /// a brush the user made does. A new erase stroke always starts a Subtract brush of its own, so
-    /// separate soft erases over one spot take from it again each time, as erase strokes in a brush
-    /// do. Any other stroke gets a new brush, so painting after an erase never shrinks the
-    /// selection and erasing after painting never grows it.
+    /// into it must move the visible selection the stroke's way. Such strokes are stored as paint
+    /// (an Add brush collects paint, a Subtract brush collects erases); an erase stored as paint
+    /// there is an [`BrushStroke::accumulate`] stroke, so separate soft erases over one spot keep
+    /// taking from it, as erase strokes in a brush do. Any other stroke gets a new brush, so
+    /// painting after an erase never shrinks the selection and erasing after painting never grows
+    /// it.
     ///
     /// `again`: the stroke being painted, sent again as it grows ("continue"): it goes back into the
     /// brush it went into, stored the same way: the last brush at or after the visible group's start,
@@ -1825,7 +1842,7 @@ impl Mask {
         } else {
             self.visible_brush().filter(|&k| {
                 let Some(c) = self.components.get(k) else { return false };
-                !c.from_stroke || (!erase && k + 1 == self.components.len() && self.grows_visible(k))
+                !c.from_stroke || (k + 1 == self.components.len() && self.grows_visible(k) != erase)
             })
         }?;
         // a stroke's own brush stores it as what it does there: paint when painting into the brush moves
diff --git a/crates/engine/src/cmd/develop.rs b/crates/engine/src/cmd/develop.rs
index 605406d38..cf156c5b8 100644
--- a/crates/engine/src/cmd/develop.rs
+++ b/crates/engine/src/cmd/develop.rs
@@ -792,6 +792,7 @@ pub fn specs() -> Vec<CommandSpec> {
                     density: num("amount", d.density, 1.0, 100.0),
                     erase: bool_or(p, "erase", false),
                     auto_mask: bool_or(p, "autoMask", false),
+                    accumulate: false,
                 };
                 edit(s, C, if focus { "Lens Blur Focus Brush" } else { "Lens Blur Blur Brush" }, |d| {
                     let strokes = if focus { &mut d.lens_blur.focus_strokes } else { &mut d.lens_blur.blur_strokes };
diff --git a/crates/engine/src/cmd/masks.rs b/crates/engine/src/cmd/masks.rs
index 291041f88..9d6027d09 100644
--- a/crates/engine/src/cmd/masks.rs
+++ b/crates/engine/src/cmd/masks.rs
@@ -455,6 +455,7 @@ pub fn specs() -> Vec<CommandSpec> {
                     erase: bool_or(p, "erase", false),
                     auto_mask: bool_or(p, "autoMask", false),
                     pressure: pressure_list(p.get("pressure"), pts_len)?,
+                    accumulate: false,
                 };
                 let connect = bool_or(p, "connect", false);
                 let again = bool_or(p, "continue", false);
@@ -491,14 +492,18 @@ pub fn specs() -> Vec<CommandSpec> {
                     // paint goes into the visible selection: a brush under an inversion would take it away. Which
                     // brush, and how the stroke is stored there, follows what the stroke means (paint grows the
                     // visible selection, erase takes from it): `Mask::brush_for_stroke_mut`
+                    // an erase stored as paint (in the Subtract brush a stroke started) adds its coverage to what that
+                    // brush takes, so separate soft erases over one spot keep taking from it (`BrushStroke::accumulate`)
+                    let means_erase = stroke.erase;
+                    let stored = |erase: bool, stroke: BrushStroke| BrushStroke { erase, accumulate: means_erase && !erase, ..stroke };
                     match (m.brush_for_stroke_mut(stroke.erase, again), anchor) {
                         (Some((strokes, erase)), Some((from, last))) => {
-                            strokes.extend(connected_strokes(from, &last, BrushStroke { erase, ..stroke }));
+                            strokes.extend(connected_strokes(from, &last, stored(erase, stroke)));
                             connected = true;
                         }
                         // the stroke being painted, sent again as it grew: it replaces itself
                         (Some((strokes, erase)), None) => {
-                            let stroke = BrushStroke { erase, ..stroke };
+                            let stroke = stored(erase, stroke);
                             match strokes.last_mut() {
                                 Some(last) if again => *last = stroke,
                                 _ => strokes.push(stroke),
@@ -508,7 +513,7 @@ pub fn specs() -> Vec<CommandSpec> {
                         // its operation following the stroke (`Mask::new_stroke_brush`)
                         (None, anchor) => {
                             let (op, erase, from_stroke) = m.new_stroke_brush(stroke.erase);
-                            let stroke = BrushStroke { erase, ..stroke };
+                            let stroke = stored(erase, stroke);
                             let strokes = match anchor {
                                 Some((from, last)) => {
                                     connected = true;
diff --git a/crates/engine/src/tests/mask_geometry.rs b/crates/engine/src/tests/mask_geometry.rs
index df207c07d..6da3de6e3 100644
--- a/crates/engine/src/tests/mask_geometry.rs
+++ b/crates/engine/src/tests/mask_geometry.rs
@@ -822,15 +822,15 @@ fn erasing_after_a_whole_mask_invert_takes_from_the_selection() {
             other => panic!("{other:?}"),
         }
 
-        // a later erase starts a Subtract brush of its own (so soft erases keep taking from one spot) and takes
-        // more, never giving anything back
+        // a later erase goes into that brush (stored as paint there, adding up) and takes more, never giving anything back
         s.execute("mask.brushStroke", &json!({"points": [[0.5, 0.8]], "size": 0.15, "feather": 0, "erase": true})).unwrap();
         let erased_more = alpha(&s, k);
         let mask = active_dev(&s).masks.remove(k);
-        assert_eq!(mask.components.len(), 3, "duplicate {duplicate}: the erase starts another brush: {mask:?}");
-        assert_eq!(mask.components[2].op, MaskOp::Subtract, "duplicate {duplicate}: a Subtract one");
-        match &mask.components[2].shape {
-            MaskShape::Brush { strokes } => assert!(strokes.len() == 1 && !strokes[0].erase, "duplicate {duplicate}: painted with the stroke"),
+        assert_eq!(mask.components.len(), 2, "duplicate {duplicate}: the erase joins the Subtract brush: {mask:?}");
+        match &mask.components[1].shape {
+            MaskShape::Brush { strokes } => {
+                assert!(strokes.len() == 2 && !strokes[1].erase && strokes[1].accumulate, "duplicate {duplicate}: painted with the stroke, adding up")
+            }
             other => panic!("{other:?}"),
         }
         assert!(erased_more[at((10, 16))] < 0.01 && erased_more[at(erased)] < 0.01, "duplicate {duplicate}: both spots are unselected");
@@ -1295,9 +1295,10 @@ fn a_first_shape_added_to_an_inverted_empty_mask_combines_with_the_whole_frame()
 }
 
 /// Review of #5582: separate soft erases over one spot of a shape mask keep taking from it, as erase strokes in a
-/// brush do (each takes its share of what is left). Before, the second erase went into the Subtract brush the first
-/// one started, as paint, whose coverage combines by `max`: an equal second erase took nothing more. One erase sent
-/// again as it grows ("continue") still takes once.
+/// brush do (each takes its share of what is left), and they share the one Subtract brush the first erase started, so
+/// touching up an edge adds no component per dab. Before, the later erases went into that brush as plain paint, whose
+/// coverage combines by `max`: an equal second erase took nothing more. One erase sent again as it grows
+/// ("continue") still takes once.
 #[test]
 fn separate_soft_erases_on_a_shape_mask_accumulate() {
     use lightcraft_pipeline::{geometry::Frame, masks::evaluate_one};
@@ -1322,4 +1323,36 @@ fn separate_soft_erases_on_a_shape_mask_accumulate() {
     s.execute("mask.brushStroke", &erase).unwrap();
     let twice = at_centre(&s);
     assert!(twice < once - 0.05, "a second erase takes more: {twice} after {once}");
+    for _ in 0..18 {
+        s.execute("mask.brushStroke", &json!({"points": [[0.45, 0.5], [0.55, 0.5]], "size": 0.05, "flow": 40, "erase": true})).unwrap();
+    }
+    assert!(at_centre(&s) < twice, "every erase keeps taking: {} after {twice}", at_centre(&s));
+    assert_eq!(active_dev(&s).masks[0].components.len(), comps, "and all of them share the one Subtract brush");
+}
+
+/// The coverage of an erase stored as paint in a stroke-started Subtract brush adds up (`BrushStroke::accumulate`),
+/// on the CPU as erase strokes in a brush multiply down; plain paint still combines by `max`, so a saved brush renders
+/// as before.
+#[test]
+fn accumulating_paint_adds_its_coverage_and_plain_paint_keeps_max() {
+    use lightcraft_develop::BrushStroke;
+    use lightcraft_pipeline::{geometry::Frame, masks::evaluate_one};
+    use lightcraft_raster::{Plane, Rgb32f};
+    let frame = Frame::new(20, 20, &Default::default(), true);
+    let stroke =
+        |accumulate| BrushStroke { points: vec![Point::new(0.5, 0.5)], size: 0.15, feather: 0.0, flow: 40.0, accumulate, ..BrushStroke::default() };
+    let centre = |strokes: Vec<BrushStroke>| {
+        let mask = Mask {
+            components: vec![MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape: MaskShape::Brush { strokes } }],
+            ..Mask::default()
+        };
+        evaluate_one(&mask, &frame, 20, 20, &Rgb32f::new(20, 20), &Plane::new(20, 20), 0.0, None).data[10 * 20 + 10]
+    };
+    let one = centre(vec![stroke(false)]);
+    assert!(one > 0.01 && one < 0.99, "{one}");
+    assert!((centre(vec![stroke(false), stroke(false)]) - one).abs() < 1e-6, "plain paint keeps max");
+    let two = centre(vec![stroke(true), stroke(true)]);
+    assert!((two - (1.0 - (1.0 - one) * (1.0 - one))).abs() < 1e-4, "accumulating paint adds up: {two} from {one}");
+    let back: BrushStroke = serde_json::from_value(serde_json::to_value(stroke(false)).unwrap()).unwrap();
+    assert!(!back.accumulate && !serde_json::to_string(&stroke(false)).unwrap().contains("accumulate"), "absent unless set");
 }
diff --git a/crates/gpu/src/render.rs b/crates/gpu/src/render.rs
index aa6e1890d..933da508f 100644
--- a/crates/gpu/src/render.rs
+++ b/crates/gpu/src/render.rs
@@ -1705,7 +1705,8 @@ fn prepare(cx: &mut Cx<'_>, lin: &Buf, plan: &Plan<'_>, req: &RenderRequest, pla
 const MAX_DABS: usize = 4096;
 
 /// The `shape` kernel's brush data for `dabs`: stroke records (13 words: dab offset, dab count,
-/// r, hard, flow, density, erase, bbox x0 y0 x1 y1, auto, the edge feathered by stroke (process
+/// r, hard, flow, density, erase (1; 2: paint that adds its coverage, [`lightcraft_pipeline::masks::BrushDabs::accumulate`]),
+/// bbox x0 y0 x1 y1, auto, the edge feathered by stroke (process
 /// V16, [`lightcraft_pipeline::masks::stroke_feather`])) then each dab's centre and the flow it
 /// adds (3 words; the stroke's flow before process V15, [`lightcraft_pipeline::masks::BrushDabs::dab`]).
 fn brush_aux(dabs: &[&lightcraft_pipeline::masks::BrushDabs], erase: bool) -> Vec<f32> {
@@ -1716,7 +1717,13 @@ fn brush_aux(dabs: &[&lightcraft_pipeline::masks::BrushDabs], erase: bool) -> Ve
         for q in &d.dabs {
             (x0, y0, x1, y1) = (x0.min(q.x - d.r), y0.min(q.y - d.r), x1.max(q.x + d.r), y1.max(q.y + d.r));
         }
-        aux.extend([off as f32, d.dabs.len() as f32, d.r as f32, d.hard as f32, d.flow, d.density, (erase && d.erase) as u8 as f32]);
+        let combine = match (erase, d.erase, d.accumulate) {
+            (false, ..) => 0.0,
+            (true, true, _) => 1.0,
+            (true, false, true) => 2.0,
+            (true, false, false) => 0.0,
+        };
+        aux.extend([off as f32, d.dabs.len() as f32, d.r as f32, d.hard as f32, d.flow, d.density, combine]);
         aux.extend([x0, y0, x1, y1].map(|v| v as f32));
         aux.push(d.auto as u8 as f32);
         aux.push(d.feather_by_stroke as u8 as f32);
@@ -1869,7 +1876,13 @@ fn masks(cx: &mut Cx<'_>, lin: &Buf, prep: &Prep, plan: &Plan<'_>, host: &mut Ho
                                 let (sigma, eps) = lightcraft_pipeline::masks::auto_refine(d.r);
                                 guided_cross(cx, &prep.log_l, &stroke, w, h, sigma, eps, Combine::Max)
                             });
-                            let op = if d.erase { 2 } else { 1 };
+                            let op = if d.erase {
+                                2
+                            } else if d.accumulate {
+                                4
+                            } else {
+                                1
+                            };
                             cx.run(
                                 "combine",
                                 &[n as u32, 0, 0, op],
diff --git a/crates/gpu/src/wgsl/mask.wgsl b/crates/gpu/src/wgsl/mask.wgsl
index 4fe1ac502..73baf8c7c 100644
--- a/crates/gpu/src/wgsl/mask.wgsl
+++ b/crates/gpu/src/wgsl/mask.wgsl
@@ -77,7 +77,8 @@ fn shape(@builtin(global_invocation_id) g: vec3<u32>) {
         }
         v = 1.0 - sstep(tol * 0.5, tol, best);
     } else if (kind == 4u) {
-        // stroke record: dab offset, dab count, r, hard, flow, density, erase, bbox x0 y0 x1 y1, auto,
+        // stroke record: dab offset, dab count, r, hard, flow, density, erase (1; 2: paint that adds its
+        // coverage, masks::BrushDabs::accumulate), bbox x0 y0 x1 y1, auto,
         // the edge feathered by stroke (process V16: build-up times the highest dab falloff)
         let px = f32(g.x) + 0.5;
         let py = f32(g.y) + 0.5;
@@ -132,7 +133,9 @@ fn shape(@builtin(global_invocation_id) g: vec3<u32>) {
                 // masks::stroke_coverage
                 sa = min((1.0 - keep) * edge, aux[o + 5u]);
             }
-            if (aux[o + 6u] != 0.0) {
+            if (aux[o + 6u] > 1.5) {
+                v = v + sa - v * sa;
+            } else if (aux[o + 6u] != 0.0) {
                 v = v * (1.0 - sa);
             } else {
                 v = max(v, sa);
@@ -145,7 +148,8 @@ fn shape(@builtin(global_invocation_id) g: vec3<u32>) {
     c[i] = v;
 }
 
-// Combine `c` into mask plane P[2]: P[3] = 0 copy, 1 add (max), 2 subtract, 3 intersect.
+// Combine `c` into mask plane P[2]: P[3] = 0 copy, 1 add (max), 2 subtract, 3 intersect, 4 add
+// coverage (a + v - a·v, masks::BrushDabs::accumulate).
 @compute @workgroup_size(256)
 fn combine(@builtin(global_invocation_id) g: vec3<u32>, @builtin(num_workgroups) nw: vec3<u32>) {
     let i = lin_index(g, nw);
@@ -163,6 +167,8 @@ fn combine(@builtin(global_invocation_id) g: vec3<u32>, @builtin(num_workgroups)
         alpha[j] = max(a, v);
     } else if (op == 2u) {
         alpha[j] = a * (1.0 - v);
+    } else if (op == 4u) {
+        alpha[j] = a + v - a * v;
     } else {
         alpha[j] = a * v;
     }
diff --git a/crates/gpu/tests/it/equivalence.rs b/crates/gpu/tests/it/equivalence.rs
index db229d234..3467bce8c 100644
--- a/crates/gpu/tests/it/equivalence.rs
+++ b/crates/gpu/tests/it/equivalence.rs
@@ -823,6 +823,37 @@ fn cases() -> Vec<(&'static str, Edit)> {
                 ..Default::default()
             }];
         }),
+        ("masks (radial, then a Subtract brush of soft erases that add up, one an Auto Mask stroke)", |s| {
+            // erases a stroke started over a shape are stored as accumulating paint (`BrushStroke::accumulate`)
+            let stroke = |y: f64, auto_mask: bool| BrushStroke {
+                points: vec![Point::new(0.3, y), Point::new(0.7, y + 0.05)],
+                size: 0.08,
+                flow: 40.0,
+                auto_mask,
+                accumulate: true,
+                ..Default::default()
+            };
+            s.masks = vec![Mask {
+                components: vec![
+                    MaskComponent {
+                        from_stroke: false,
+                        name: None,
+                        op: MaskOp::Add,
+                        invert: false,
+                        shape: MaskShape::Radial { center: Point::new(0.5, 0.5), rx: 0.4, ry: 0.35, angle: 0.0, feather: 30.0, invert: false },
+                    },
+                    MaskComponent {
+                        from_stroke: true,
+                        name: None,
+                        op: MaskOp::Subtract,
+                        invert: false,
+                        shape: MaskShape::Brush { strokes: vec![stroke(0.45, false), stroke(0.47, false), stroke(0.5, true)] },
+                    },
+                ],
+                adjust: lightcraft_develop::LocalAdjustments { exposure: -1.0, ..Default::default() },
+                ..Default::default()
+            }];
+        }),
         ("masks (brush, process V16: an Auto Mask stroke keeps V15 accumulation)", |s| {
             s.process = lightcraft_develop::Process::V16.version();
             let stroke = BrushStroke {
diff --git a/crates/pipeline/src/masks.rs b/crates/pipeline/src/masks.rs
index 815437873..71f44564e 100644
--- a/crates/pipeline/src/masks.rs
+++ b/crates/pipeline/src/masks.rs
@@ -557,6 +557,9 @@ pub struct BrushDabs {
     pub flow: f32,
     pub density: f32,
     pub erase: bool,
+    /// Paint that adds its coverage to what is there (`o + a - o·a`) instead of combining by `max`
+    /// ([`BrushStroke::accumulate`]).
+    pub accumulate: bool,
     /// Auto Mask: paint only pixels like the one under each dab, then snap to edges.
     pub auto: bool,
     /// Pen pressure (0..1) of each dab, parallel to `dabs`; empty when the stroke has no pressure data (full pressure).
@@ -744,6 +747,7 @@ pub fn brush_dabs_within(s: &BrushStroke, frame: &Frame, w: usize, h: usize, max
         flow: (s.flow / 100.0).clamp(0.0, 1.0) as f32,
         density: (s.density / 100.0).clamp(0.0, 1.0) as f32,
         erase: s.erase,
+        accumulate: s.accumulate && !s.erase,
         auto: s.auto_mask,
         pressure,
         flows: Vec::new(),
@@ -1041,7 +1045,8 @@ fn stamp_stroke(bd: &BrushDabs, bounds: (usize, usize, usize, usize), origin: (u
     }
 }
 
-/// Stamp brush strokes into `out` (max-combine; erase strokes subtract). Auto Mask strokes weight
+/// Stamp brush strokes into `out` (max-combine; erase strokes subtract; accumulating paint adds
+/// its coverage, [`BrushDabs::accumulate`]). Auto Mask strokes weight
 /// each dab by [`auto_similarity`] to the pixel under its centre and are refined with
 /// [`guided_cross`] on log luminance.
 fn rasterize_brush(strokes: &[BrushStroke], frame: &Frame, w: usize, h: usize, img: &Rgb32f, log_l: &Plane, out: &mut Plane) {
@@ -1078,7 +1083,13 @@ fn rasterize_brush(strokes: &[BrushStroke], frame: &Frame, w: usize, h: usize, i
         }
         for (y, row) in alpha.data.chunks_exact(alpha.width).enumerate() {
             for (o, &a) in out.row_mut(top + y)[left..right].iter_mut().zip(row) {
-                *o = if bd.erase { *o * (1.0 - a) } else { o.max(a) };
+                *o = if bd.erase {
+                    *o * (1.0 - a)
+                } else if bd.accumulate {
+                    *o + a - *o * a
+                } else {
+                    o.max(a)
+                };
             }
         }
     }
diff --git a/docs/control-protocol.md b/docs/control-protocol.md
index 18a07b17a..db4ecbce0 100644
--- a/docs/control-protocol.md
+++ b/docs/control-protocol.md
@@ -306,9 +306,9 @@ erase stroke takes from the visible selection: it starts a Subtract brush painte
 area becomes unselected and nothing else changes. Either way the Invert toggle shows off once that stroke is
 painted: the inversion has become a boundary between the components. Such a brush, started by a stroke rather than
 made by you, takes only strokes that mean what it was started for, and only while it is the mask's last component:
-later paint strokes go into an Add one. Every new erase stroke starts a Subtract brush of its own, so separate soft
-erases over one spot keep taking from it, as erase strokes in a brush do; a stroke sent again as it grows
-(`continue`) stays in its brush. Any other stroke starts another brush, so painting after an erase never takes from the visible selection, and erasing
+later paint strokes go into an Add one and later erase strokes into a Subtract one (stored there as paint marked
+`accumulate`, whose coverage adds up, so separate soft erases over one spot keep taking from it, as erase strokes in
+a brush do). Any other stroke starts another brush, so painting after an erase never takes from the visible selection, and erasing
 after painting never adds to it: painting over an erased spot selects it again. The same holds for every brush a
 stroke starts on a mask that already has components, inverted or not: on a radial, an erase starts a Subtract
 brush, a paint stroke after it an Add brush, and an erase after that another Subtract brush, so each stroke takes
```
