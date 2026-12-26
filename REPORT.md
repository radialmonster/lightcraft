# PR #5582 review round r1

Branch: claude/5582-r1 = PR head f4a27c25613ca79fea183e24e793283ebddcdf79 plus one commit, c685e6148 (not rebased, main not merged).

## Decisions

Thread PRRT_kwDOU1ac_M7JDhSb (pipeline/masks.rs:180, legacy empty inverted masks): real, fixed.
Root cause: the PR made `Mask::selects` true for `invert && components.is_empty()`, so the stored form that older
versions wrote and the renderer skipped now applied the mask's adjustments to the whole photo when the file opens.
Fix: a mask with no components selects the whole frame only through an explicit inversion boundary at 0
(`inverted_prefixes: [0]`), which the PR's model already defines as "complement of the empty selection".
- `Mask::selects`: components, or (boundary at 0 and not `invert`). A lone `invert: true` with no components selects nothing, as before.
- `Mask::toggle_invert` (used by `mask.invert` and Duplicate and Invert): with no components it switches between nothing and the boundary at 0; otherwise flips `invert`.
- `Mask::shows_inverted`: the Invert button's state (an empty mask shows inverted when it selects the whole frame).
- `retain_interior_inversions` keeps a boundary at 0 on an empty mask, so it survives save and reload.
- `append_component` drops a lone `invert` on an empty mask (it selected nothing), so the first shape is used as is.
- `remove_component`: when the last shape of an inverted expression goes, the whole frame is stored as the boundary at 0.
- `new_stroke_brush` reads "inverted" for an empty mask as `selects()`.
- CPU `evaluate_one` and GPU `masks` fill the whole frame for an empty mask with a boundary at 0.
Tests built the full selection with `invert: true` on empty masks; they now build it with `toggle_invert` / `inverted_prefixes: [0].into()` or `remove_component` (pipeline tests_local, lens_blur, masks/tests, gpu equivalence, engine mask_geometry, segment).

Thread PRRT_kwDOU1ac_M7JDhSf (engine/segment.rs:878, undo brings back a failed Subject): real bug, but on main before this PR, not fixed here.
Proof: upstream/main `drop_waiting` (crates/engine/src/segment.rs:875) also removes the waiting component only from the current settings and leaves the undo history as it was, so undoing a later step restores the waiting component with no request. On main an Intersect Subject waiting on any mask (inverted or not) also hides the mask. This is issue #6866 ("Undo after a failed Subject search brings back an empty Subject that is never filled", left over from this PR's review), open, still present on main; a fix there covers every mask.

Thread PRRT_kwDOU1ac_M7JDhSh (develop/settings.rs:1791, soft erases): real, fixed.
Root cause: `Mask::brush_for_stroke_mut` sent a new erase stroke into the Subtract brush an earlier erase had started, stored as paint, and paint coverage in a brush combines by `max`.
Fix: a brush a stroke started (`from_stroke`) takes a new stroke only when it is paint (Add brush, `max`, as in a brush the user made). Every new erase starts its own Subtract brush, so erases accumulate multiplicatively, like erase strokes in a brush. `continue` (the stroke sent again as it grows) still goes back into its brush.
Looked over the rest of the PR diff for the same mistakes: the other places that read an empty inverted mask all go through `Mask::selects` (render list, overlays, lens blur focus, bridge planes, highlights range, UI overlay checks) and follow the new rule; no other path merges separate erases.

## Tests (RUST_TEST_THREADS=2)
New, each failing with its fix reverted (checked by reverting the one line and running):
- pipeline `tests_local::a_saved_inverted_mask_with_no_components_renders_as_before`: an old-format JSON document (invert, no components, +1 EV) renders unchanged before any edit; a whole-frame selection made with Invert Mask round-trips through JSON and applies everywhere. Fails with the old `selects` (old document brightens every pixel) and with the old `retain` (boundary dropped on reload).
- engine `tests::mask_geometry::separate_soft_erases_on_a_shape_mask_accumulate`: two 40 % flow erases on a radial take more than one; the same stroke sent with `continue` takes once and stays in its brush. Fails with the old filter.
Changed: `erasing_after_a_whole_mask_invert_takes_from_the_selection` now expects the second erase to start its own Subtract brush (the behaviour the thread asked for); segment tests build the explicit whole-frame form.

Checks run:
- cargo fmt --all: clean.
- cargo clippy -D warnings --all-targets for lightcraft-develop, -pipeline, -engine (features sam), -gpu: clean.
- cargo clippy -p lightcraft-ui-egui --all-targets: only the 19 known drop_non_drop errors in ui-egui test files (on main too); --lib clean.
- cargo test -p lightcraft-develop --lib: 102 passed. cargo test -p lightcraft-pipeline --lib: 549 passed + new test.
- cargo test -p lightcraft-engine --features sam --lib filtered to mask/segment/brush/stroke/invert: 205 passed.
- cargo test -p lightcraft-gpu --test it -- inverted: 4 passed but all skipped (no GPU adapter here); the GPU change never ran on a GPU.
- cargo xtask wasm: passed.
- cargo test -p lightcraft-ui-egui --lib -- masking mask_: 249 passed, 1 ignored.
Not run: full engine lib suite, full ui-egui suite (runs out of memory here), cargo xtask ci --quick, the Windows leg.

## Follow-ups
- #6866 (thread 2) stays open for its own fix.
- Many separate erases on one mask now add one Subtract component each (crates/develop/src/settings.rs, `brush_for_stroke_mut`); each costs one more mask-plane evaluation and a row in the component list. If that proves heavy, a renderer-side multiplicative erase brush would fold them into one.

## Replies
PRRT_kwDOU1ac_M7JDhSb: Fixed. A mask with no components now selects the whole frame only through an inversion boundary at 0, which Invert Mask writes and which survives reload. A lone `invert: true` with no components, as older versions saved it, renders nothing as before. A new test renders such a saved JSON document before any edit.

PRRT_kwDOU1ac_M7JDhSf: Not changed here: this is on main before this PR. Main's drop_waiting also removes the failed component only from the current settings, so undoing a later step brings it back with no request, for any mask. It is tracked as #6866, whose fix will cover every mask.

PRRT_kwDOU1ac_M7JDhSh: Fixed. Each new erase stroke now starts its own Subtract brush, so two soft erases over one spot both take from it, as erase strokes in a brush do. A stroke sent again as it grows (continue) stays in its brush. Tested with two 40 % flow erases and a continued stroke.

## PR title and body
Title unchanged. Body: add (the current body was not available here, so only the lines to add):
"A mask with no shapes selects the whole frame only after Invert Mask, saved as an inversion before the first shape; an inverted mask with no shapes saved by earlier versions still renders nothing. On a mask with shapes, every erase stroke starts its own Subtract brush, so repeated soft erases keep taking from a spot. A failed Subject brought back by undo is a separate issue on main, #6866."

## Exact diff (PR head to claude/5582-r1)
```diff
diff --git a/crates/develop/src/settings.rs b/crates/develop/src/settings.rs
index 10c026c70..99daa5f21 100644
--- a/crates/develop/src/settings.rs
+++ b/crates/develop/src/settings.rs
@@ -1652,7 +1652,9 @@ pub struct Mask {
     /// combining the next shape. Absent on older masks, whose inversion stays last.
     /// A boundary at 0 complements the empty selection: the mask starts from the whole
     /// frame and its first shape combines with that by its operation (Add keeps the
-    /// whole frame, Intersect gives the shape, Subtract its complement).
+    /// whole frame, Intersect gives the shape, Subtract its complement). On a mask with no
+    /// components a boundary at 0 is how a selection of the whole frame is saved
+    /// ([`Mask::toggle_invert`]); `invert` alone there selects nothing, as such masks always rendered.
     #[serde(skip_serializing_if = "std::collections::BTreeSet::is_empty")]
     pub inverted_prefixes: std::collections::BTreeSet<usize>,
     pub components: Vec<MaskComponent>,
@@ -1694,11 +1696,37 @@ impl Default for Mask {
 }
 
 impl Mask {
-    /// Only boundaries before an existing component have meaning (one at 0 included: the whole
-    /// frame the first shape combines with). A stale entry at the end of an imported mask must not
-    /// spring into effect on a later Add.
+    /// Only boundaries before an existing component have meaning, and one at 0: the whole frame
+    /// the first shape combines with, or, with no components, the whole frame selected
+    /// ([`Mask::selects`]). A stale entry at the end of an imported mask must not spring into
+    /// effect on a later Add.
     pub(crate) fn retain_interior_inversions(&mut self) {
-        self.inverted_prefixes.retain(|&n| n < self.components.len());
+        let len = self.components.len();
+        self.inverted_prefixes.retain(|&n| n == 0 || n < len);
+    }
+
+    /// Invert what the mask selects (Invert Mask). A mask with shapes complements its whole
+    /// expression ([`Mask::invert`]). One with none goes between selecting nothing and selecting
+    /// the whole frame, which it stores as a boundary at 0, never as `invert`: an inverted mask with
+    /// no components was saved by earlier versions, which skipped it, and it must still render
+    /// nothing when such a file is opened (#5582).
+    pub fn toggle_invert(&mut self) {
+        if self.components.is_empty() {
+            let all = self.selects();
+            self.invert = false;
+            self.inverted_prefixes.clear();
+            if !all {
+                self.inverted_prefixes.insert(0);
+            }
+        } else {
+            self.invert = !self.invert;
+        }
+    }
+
+    /// Whether the mask is shown inverted (the Invert Mask button's state): its whole-mask
+    /// inversion, or, with no components, whether it selects the whole frame.
+    pub fn shows_inverted(&self) -> bool {
+        if self.components.is_empty() { self.selects() } else { self.invert }
     }
 
     /// Add a shape to the visible selection. Inversion belongs to the expression
@@ -1706,8 +1734,13 @@ impl Mask {
     /// On an inverted mask with no shapes that selection is the whole frame (the
     /// complement of nothing), so the boundary goes at 0 and the shape combines with
     /// it by its operation: Add keeps the whole frame, Intersect gives the shape and
-    /// Subtract its complement.
+    /// Subtract its complement. The selection of the whole frame on a mask with no shapes is that
+    /// boundary at 0 already ([`Mask::toggle_invert`]); `invert` alone there selects nothing
+    /// ([`Mask::selects`]) and is dropped, so the shape is used as is.
     pub fn append_component(&mut self, component: MaskComponent) {
+        if self.invert && self.components.is_empty() && !self.inverted_prefixes.contains(&0) {
+            self.invert = false;
+        }
         if self.invert {
             self.inverted_prefixes.insert(self.components.len());
             self.invert = false;
@@ -1727,12 +1760,14 @@ impl Mask {
         self.inverted_prefixes.range(..=self.components.len()).next_back().copied().unwrap_or(0)
     }
 
-    /// Whether the mask selects anything the renderer must evaluate: it has components, or it is an
-    /// inverted mask with none, which selects everything (the complement of nothing). An uninverted
-    /// mask with no components selects nothing and is skipped. Rendering, the overlays and stroke
-    /// routing ([`Mask::new_stroke_brush`]) all read an inverted empty mask this way.
+    /// Whether the mask selects anything the renderer must evaluate: it has components, or it has
+    /// none and a boundary at 0 (not undone by `invert`), which selects everything (the complement of
+    /// nothing; [`Mask::toggle_invert`]). Any other mask with no components selects nothing and is
+    /// skipped: one with `invert` alone is how earlier versions saved a mask they skipped, and it
+    /// renders as it did (#5582). Rendering, the overlays and stroke routing
+    /// ([`Mask::new_stroke_brush`]) all read an empty mask this way.
     pub fn selects(&self) -> bool {
-        self.invert || !self.components.is_empty()
+        !self.components.is_empty() || (self.inverted_prefixes.contains(&0) && !self.invert)
     }
 
     /// The index of the last Brush component at or after [`Mask::visible_group_start`]: the brush a
@@ -1774,10 +1809,12 @@ impl Mask {
     /// Subtract brush subtracts). A brush this method's caller added for a stroke
     /// ([`MaskComponent::from_stroke`]) only takes strokes that mean what it was made for: it must
     /// be the mask's last component (a later shape would hide or override the stroke) and painting
-    /// into it must move the visible selection the stroke's way. Such strokes are stored as paint
-    /// (an Add brush collects paint, a Subtract brush collects erases). Any other stroke gets a new
-    /// brush, so painting after an erase never shrinks the selection and erasing after painting
-    /// never grows it.
+    /// into it must move the visible selection the stroke's way. Such strokes are stored as paint,
+    /// whose coverage combines by `max`: so only paint goes into an Add brush this way, as paint in
+    /// a brush the user made does. A new erase stroke always starts a Subtract brush of its own, so
+    /// separate soft erases over one spot take from it again each time, as erase strokes in a brush
+    /// do. Any other stroke gets a new brush, so painting after an erase never shrinks the
+    /// selection and erasing after painting never grows it.
     ///
     /// `again`: the stroke being painted, sent again as it grows ("continue"): it goes back into the
     /// brush it went into, stored the same way: the last brush at or after the visible group's start,
@@ -1788,7 +1825,7 @@ impl Mask {
         } else {
             self.visible_brush().filter(|&k| {
                 let Some(c) = self.components.get(k) else { return false };
-                !c.from_stroke || (k + 1 == self.components.len() && self.grows_visible(k) != erase)
+                !c.from_stroke || (!erase && k + 1 == self.components.len() && self.grows_visible(k))
             })
         }?;
         // a stroke's own brush stores it as what it does there: paint when painting into the brush moves
@@ -1818,12 +1855,14 @@ impl Mask {
     /// the stroke's, so a later stroke of the other intent starts a brush of its own.
     pub fn new_stroke_brush(&self, erase: bool) -> (MaskOp, bool, bool) {
         let empty = self.components.is_empty();
-        let takes = erase && (self.invert || !empty);
+        // with no shapes, inverted means selecting the whole frame ([`Mask::selects`])
+        let inverted = if empty { self.selects() } else { self.invert };
+        let takes = erase && (inverted || !empty);
         let op = if takes { MaskOp::Subtract } else { MaskOp::Add };
         // used as is only as the first shape of an uninverted mask: a pending whole-mask inversion
         // becomes a boundary before the new brush ([`Mask::append_component`]), never over it
-        let grows_visible = (empty && !self.invert) || op != MaskOp::Subtract;
-        (op, grows_visible == erase, self.invert || !empty)
+        let grows_visible = (empty && !inverted) || op != MaskOp::Subtract;
+        (op, grows_visible == erase, inverted || !empty)
     }
 
     /// The last stroke of the mask's last Brush component, before an inversion or not (where a
@@ -1860,6 +1899,12 @@ impl Mask {
                 self.inverted_prefixes.remove(&count);
             }
         }
+        // with no shape left, a whole frame the expression selected is stored as a boundary at 0
+        // ([`Mask::toggle_invert`]): `invert` alone would select nothing
+        if self.components.is_empty() && self.invert {
+            self.invert = false;
+            self.inverted_prefixes.insert(0);
+        }
     }
 }
 
diff --git a/crates/engine/src/cmd/masks.rs b/crates/engine/src/cmd/masks.rs
index 2a979ba33..291041f88 100644
--- a/crates/engine/src/cmd/masks.rs
+++ b/crates/engine/src/cmd/masks.rs
@@ -858,7 +858,7 @@ pub fn specs() -> Vec<CommandSpec> {
             let mid = mask_id(p, s.active_mask, "mask.invert")?;
             masks_edit(s, "mask.invert", "Invert Mask", |masks, _| {
                 let i = find(masks, mid, "mask.invert")?;
-                masks[i].invert = !masks[i].invert;
+                masks[i].toggle_invert();
                 Ok(())
             })
         }),
@@ -888,7 +888,7 @@ pub fn specs() -> Vec<CommandSpec> {
                     m.id = next;
                     m.name = format!("{} copy", m.name);
                     if invert {
-                        m.invert = !m.invert;
+                        m.toggle_invert();
                     }
                     masks.insert(i + 1, m);
                     *active = Some(next);
diff --git a/crates/engine/src/segment.rs b/crates/engine/src/segment.rs
index 15ba8fff1..00f6539e7 100644
--- a/crates/engine/src/segment.rs
+++ b/crates/engine/src/segment.rs
@@ -1489,7 +1489,7 @@ mod tests {
                 s.set_develop(id, d, "Empty").unwrap();
                 s.execute("mask.invert", &json!({})).unwrap();
                 let m = s.develop_of(id).unwrap().masks[0].clone();
-                assert!(m.invert && m.components.is_empty() && m.inverted_prefixes.is_empty(), "{m:?}");
+                assert!(!m.invert && m.components.is_empty() && m.inverted_prefixes.iter().eq([&0]), "{m:?}");
                 let r = s.execute("mask.addComponent", &json!({"kind": kind, "op": op})).unwrap();
                 assert_eq!(r["pending"], true, "{kind} {op}: {r}");
                 let m = s.develop_of(id).unwrap().masks[0].clone();
@@ -1546,11 +1546,11 @@ mod tests {
             s.execute("mask.brushStroke", &json!({"points": [[0.5, 0.5]], "size": 0.15, "feather": 0})).unwrap();
             let mut d = (*s.develop_of(id).unwrap()).clone();
             d.masks[0].components.clear();
-            d.masks[0].invert = true;
+            d.masks[0].toggle_invert();
             d.masks[0].adjust.exposure = 0.75;
             s.set_develop(id, d, "Inverted empty").unwrap();
             let before = s.develop_of(id).unwrap().masks.clone();
-            assert!(before.len() == 1 && before[0].invert && before[0].components.is_empty(), "{before:?}");
+            assert!(before.len() == 1 && before[0].selects() && before[0].components.is_empty(), "{before:?}");
             s.execute("mask.addComponent", &json!({"kind": kind, "op": "add"})).unwrap();
             let mask = before[0].id;
             let fill = s.segmenter.subjects.get(&(id, mask, 0)).copied().expect("the request is recorded");
diff --git a/crates/engine/src/tests/mask_geometry.rs b/crates/engine/src/tests/mask_geometry.rs
index f9013c03e..df207c07d 100644
--- a/crates/engine/src/tests/mask_geometry.rs
+++ b/crates/engine/src/tests/mask_geometry.rs
@@ -822,13 +822,15 @@ fn erasing_after_a_whole_mask_invert_takes_from_the_selection() {
             other => panic!("{other:?}"),
         }
 
-        // a later erase goes into that brush (stored as paint there) and takes more, never giving anything back
+        // a later erase starts a Subtract brush of its own (so soft erases keep taking from one spot) and takes
+        // more, never giving anything back
         s.execute("mask.brushStroke", &json!({"points": [[0.5, 0.8]], "size": 0.15, "feather": 0, "erase": true})).unwrap();
         let erased_more = alpha(&s, k);
         let mask = active_dev(&s).masks.remove(k);
-        assert_eq!(mask.components.len(), 2, "duplicate {duplicate}: the erase joins the Subtract brush: {mask:?}");
-        match &mask.components[1].shape {
-            MaskShape::Brush { strokes } => assert!(strokes.len() == 2 && !strokes[1].erase, "duplicate {duplicate}: painted with the stroke"),
+        assert_eq!(mask.components.len(), 3, "duplicate {duplicate}: the erase starts another brush: {mask:?}");
+        assert_eq!(mask.components[2].op, MaskOp::Subtract, "duplicate {duplicate}: a Subtract one");
+        match &mask.components[2].shape {
+            MaskShape::Brush { strokes } => assert!(strokes.len() == 1 && !strokes[0].erase, "duplicate {duplicate}: painted with the stroke"),
             other => panic!("{other:?}"),
         }
         assert!(erased_more[at((10, 16))] < 0.01 && erased_more[at(erased)] < 0.01, "duplicate {duplicate}: both spots are unselected");
@@ -1034,7 +1036,10 @@ fn erasing_a_mask_with_no_shapes_takes_from_what_it_selects() {
         s.execute("mask.brushStroke", &json!({"points": [[0.2, 0.2]], "size": 0.15, "feather": 0})).unwrap();
         let mut d = active_dev(&s);
         d.masks[0].components.clear();
-        d.masks[0].invert = invert;
+        if invert {
+            // (a selection of the whole frame, as Invert Mask makes it: `Mask::toggle_invert`)
+            d.masks[0].toggle_invert();
+        }
         let id = s.active().unwrap();
         s.set_develop(id, d, "Empty").unwrap();
         s.execute("mask.brushStroke", &json!({"points": [[0.8, 0.8]], "size": 0.15, "feather": 0, "erase": true})).unwrap();
@@ -1132,7 +1137,7 @@ fn mixed_strokes_keep_paint_growing_and_erase_shrinking() {
         let mut s = big_radial(start != "radial");
         if start == "inverted, no shapes" {
             let mut d = active_dev(&s);
-            d.masks[0].components.clear();
+            d.masks[0].remove_component(0);
             let id = s.active().unwrap();
             s.set_develop(id, d, "Empty").unwrap();
         }
@@ -1149,7 +1154,7 @@ fn mixed_strokes_keep_paint_growing_and_erase_shrinking() {
 fn painting_an_inverted_mask_with_no_shapes_unselects_nothing() {
     let mut s = big_radial(true);
     let mut d = active_dev(&s);
-    d.masks[0].components.clear();
+    d.masks[0].remove_component(0);
     let id = s.active().unwrap();
     s.set_develop(id, d, "Empty").unwrap();
     assert!(rendered(&s, 0).iter().all(|a| *a > 0.99), "everything is selected");
@@ -1288,3 +1293,33 @@ fn a_first_shape_added_to_an_inverted_empty_mask_combines_with_the_whole_frame()
         close(&s, "read back");
     }
 }
+
+/// Review of #5582: separate soft erases over one spot of a shape mask keep taking from it, as erase strokes in a
+/// brush do (each takes its share of what is left). Before, the second erase went into the Subtract brush the first
+/// one started, as paint, whose coverage combines by `max`: an equal second erase took nothing more. One erase sent
+/// again as it grows ("continue") still takes once.
+#[test]
+fn separate_soft_erases_on_a_shape_mask_accumulate() {
+    use lightcraft_pipeline::{geometry::Frame, masks::evaluate_one};
+    use lightcraft_raster::{Plane, Rgb32f};
+    let frame = Frame::new(20, 20, &Default::default(), true);
+    let at_centre = |s: &Session| {
+        let mask = active_dev(s).masks.remove(0);
+        evaluate_one(&mask, &frame, 20, 20, &Rgb32f::new(20, 20), &Plane::new(20, 20), 0.0, None).data[10 * 20 + 10]
+    };
+    let erase = json!({"points": [[0.5, 0.5]], "size": 0.15, "feather": 0, "flow": 40, "erase": true});
+    let mut s = big_radial(false);
+    assert!(at_centre(&s) > 0.99, "the radial selects the centre");
+    s.execute("mask.brushStroke", &erase).unwrap();
+    let once = at_centre(&s);
+    assert!(once < 0.99 && once > 0.01, "a soft erase takes part of the spot: {once}");
+    let comps = active_dev(&s).masks[0].components.len();
+    let mut again = erase.clone();
+    again["continue"] = json!(true);
+    s.execute("mask.brushStroke", &again).unwrap();
+    assert!((at_centre(&s) - once).abs() < 1e-4, "the same stroke sent again takes once: {} vs {once}", at_centre(&s));
+    assert_eq!(active_dev(&s).masks[0].components.len(), comps, "and stays in its brush");
+    s.execute("mask.brushStroke", &erase).unwrap();
+    let twice = at_centre(&s);
+    assert!(twice < once - 0.05, "a second erase takes more: {twice} after {once}");
+}
diff --git a/crates/gpu/src/render.rs b/crates/gpu/src/render.rs
index 32e017325..aa6e1890d 100644
--- a/crates/gpu/src/render.rs
+++ b/crates/gpu/src/render.rs
@@ -1913,6 +1913,10 @@ fn masks(cx: &mut Cx<'_>, lin: &Buf, prep: &Prep, plan: &Plan<'_>, host: &mut Ho
             let k = [n as u32, 0, mi as u32, op];
             cx.run("combine", &k, &[None, None, None, Some(cbuf), Some(&alpha)], groups1(n));
         }
+        if m.components.is_empty() && m.inverted_prefixes.contains(&0) {
+            // no shapes after a boundary at 0: the whole frame (`masks::evaluate_one`)
+            cx.run("finalize", &[n as u32, 0, mi as u32, 1, 1f32.to_bits()], &[None, None, None, Some(&comp_plane), Some(&alpha)], groups1(n));
+        }
         if m.refine > 0.0 {
             // Refine Edges (`masks::evaluate_one`): the combined alpha follows the photo's edges,
             // before the mask's invert and amount
diff --git a/crates/gpu/tests/it/equivalence.rs b/crates/gpu/tests/it/equivalence.rs
index f64006617..db229d234 100644
--- a/crates/gpu/tests/it/equivalence.rs
+++ b/crates/gpu/tests/it/equivalence.rs
@@ -441,7 +441,7 @@ fn an_inverted_mask_with_no_components_applies_everywhere() {
     let src = scene(0, 160, 96);
     let req = RenderRequest::fit(160, 96);
     let mut s = DevelopSettings::default();
-    let mut m = Mask { id: 1, invert: true, ..Default::default() };
+    let mut m = Mask { id: 1, inverted_prefixes: [0].into(), ..Default::default() };
     m.adjust.exposure = 1.0;
     s.masks.push(m);
     check("inverted empty mask", &src, &SourceInfo::default(), &s, &req);
@@ -463,7 +463,7 @@ fn a_first_shape_on_an_inverted_empty_mask_matches_cpu() {
     let req = RenderRequest::fit(160, 96);
     for op in [MaskOp::Add, MaskOp::Subtract, MaskOp::Intersect] {
         for refine in [0.0, 32.0] {
-            let mut m = Mask { id: 1, invert: true, refine, ..Default::default() };
+            let mut m = Mask { id: 1, inverted_prefixes: [0].into(), refine, ..Default::default() };
             m.adjust.exposure = 1.5;
             m.adjust.amount = 72.0;
             let shape = MaskShape::Linear { start: Point::new(0.0, 0.0), end: Point::new(1.0, 0.0) };
@@ -487,7 +487,7 @@ fn clarity_on_an_inverted_empty_mask_matches_a_full_cover() {
     let adjust = lightcraft_develop::LocalAdjustments { clarity: 100.0, ..Default::default() };
     let everywhere = MaskShape::Radial { center: Point::new(0.5, 0.5), rx: 10.0, ry: 10.0, angle: 0.0, feather: 0.0, invert: false };
     let settings = |m: Mask| DevelopSettings { masks: vec![Mask { id: 1, adjust, ..m }], ..Default::default() };
-    let inverted = settings(Mask { invert: true, ..Default::default() });
+    let inverted = settings(Mask { inverted_prefixes: [0].into(), ..Default::default() });
     let full = settings(Mask {
         components: vec![MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape: everywhere }],
         ..Default::default()
diff --git a/crates/pipeline/src/lens_blur.rs b/crates/pipeline/src/lens_blur.rs
index 361d0b91e..f0b083241 100644
--- a/crates/pipeline/src/lens_blur.rs
+++ b/crates/pipeline/src/lens_blur.rs
@@ -1115,7 +1115,7 @@ mod tests {
     fn an_inverted_mask_with_no_components_keeps_the_whole_frame_in_focus() {
         let (w, h) = (160, 120);
         let img = Rgb32f::from_fn(w, h, |x, _| if x % 4 < 2 { [0.3; 3] } else { [0.1; 3] });
-        let inverted = Mask { id: 9, invert: true, ..Mask::default() };
+        let inverted = Mask { id: 9, inverted_prefixes: [0].into(), ..Mask::default() };
         assert!(!awaiting_ai(&inverted), "a mask with no components awaits nothing");
         let render = |m: Mask| {
             let mut s = on(100.0);
diff --git a/crates/pipeline/src/masks.rs b/crates/pipeline/src/masks.rs
index 67cb6d1a8..815437873 100644
--- a/crates/pipeline/src/masks.rs
+++ b/crates/pipeline/src/masks.rs
@@ -221,6 +221,10 @@ pub fn evaluate_one(m: &Mask, frame: &Frame, w: usize, h: usize, img: &Rgb32f, l
         }
         first = false;
     }
+    if m.components.is_empty() && m.inverted_prefixes.contains(&0) {
+        // no shapes after a boundary at 0: the whole frame (`Mask::selects`)
+        alpha.data.iter_mut().for_each(|v| *v = 1.0 - *v);
+    }
     if m.refine > 0.0 {
         // Refine Edges: the mask's edges follow the photo's (window up to ~4 % of the long edge,
         // the width of a soft brush edge or gradient)
diff --git a/crates/pipeline/src/masks/tests.rs b/crates/pipeline/src/masks/tests.rs
index 8086a78fe..2d0d7f893 100644
--- a/crates/pipeline/src/masks/tests.rs
+++ b/crates/pipeline/src/masks/tests.rs
@@ -493,7 +493,8 @@ fn the_first_shape_on_an_inverted_empty_mask_combines_with_the_whole_frame() {
         assert!(coverage.iter().any(|v| (v - c).abs() < 0.1), "the gradient has a sample near {c}: {coverage:?}");
     }
     for (op, expected) in [(MaskOp::Add, (|_| 1.0) as fn(f32) -> f32), (MaskOp::Intersect, |c| c), (MaskOp::Subtract, |c| 1.0 - c)] {
-        let mut m = Mask { invert: true, ..Default::default() };
+        let mut m = Mask::default();
+        m.toggle_invert();
         m.append_component(gradient(op));
         assert!(!m.invert && m.inverted_prefixes.iter().eq([&0]), "{op:?}: the inversion is before the first shape: {m:?}");
         let got = evaluate_one(&m, &f, 8, 8, &img, &l, 0.0, None).data;
diff --git a/crates/pipeline/src/tests_local.rs b/crates/pipeline/src/tests_local.rs
index d5fb744f7..7cedf9b3f 100644
--- a/crates/pipeline/src/tests_local.rs
+++ b/crates/pipeline/src/tests_local.rs
@@ -161,7 +161,11 @@ fn an_inverted_mask_with_no_components_applies_everywhere() {
     let plain = shot(&src, &DevelopSettings::default());
     for invert in [false, true] {
         let mut s = DevelopSettings::default();
-        s.masks.push(Mask { id: 1, invert, adjust: LocalAdjustments { exposure: 1.0, ..Default::default() }, ..Default::default() });
+        let mut m = Mask { id: 1, adjust: LocalAdjustments { exposure: 1.0, ..Default::default() }, ..Default::default() };
+        if invert {
+            m.toggle_invert();
+        }
+        s.masks.push(m);
         let img = shot(&src, &s);
         let brighter = img.data.iter().zip(&plain.data).filter(|(a, b)| a[1] > b[1] + 10).count();
         let want = if invert { img.data.len() } else { 0 };
@@ -191,7 +195,7 @@ fn an_inverted_mask_with_no_components_renders_every_slider_as_a_full_cover() {
         let mut adjust = LocalAdjustments::default();
         set(&mut adjust);
         let with = |m: Mask| shot(&src, &DevelopSettings { masks: vec![Mask { id: 1, adjust, ..m }], ..Default::default() });
-        let inverted = with(Mask { invert: true, ..Default::default() });
+        let inverted = with(Mask { inverted_prefixes: [0].into(), ..Default::default() });
         let full = with(Mask {
             components: vec![MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape: everywhere.clone() }],
             ..Default::default()
@@ -208,3 +212,29 @@ fn an_inverted_mask_with_no_components_renders_every_slider_as_a_full_cover() {
         );
     }
 }
+
+/// Review of #5582: an inverted mask with no components as earlier versions saved it (`invert` alone) was skipped by
+/// the render, and opening such a file must not change the photo: its adjustment applies nowhere. A selection of the
+/// whole frame with no shapes, as Invert Mask now makes it, is saved as a boundary at 0 and reads back as one: it
+/// applies everywhere after a save and reload.
+#[test]
+fn a_saved_inverted_mask_with_no_components_renders_as_before() {
+    let src = Rgb32f::from_fn(W, H, |x, y| [0.05 + 0.3 * (x + y) as f32 / (W + H) as f32; 3]);
+    let plain = shot(&src, &DevelopSettings::default());
+    let brighter = |s: &DevelopSettings| {
+        let img = shot(&src, s);
+        img.data.iter().zip(&plain.data).filter(|(a, b)| a[1] > b[1] + 10).count()
+    };
+    let saved =
+        serde_json::json!({"masks": [{"id": 1, "name": "Mask 1", "visible": true, "invert": true, "components": [], "adjust": {"exposure": 1.0}}]});
+    let legacy = DevelopSettings::from_untrusted_json(&saved).unwrap();
+    assert!(legacy.masks[0].invert && legacy.masks[0].components.is_empty(), "{:?}", legacy.masks[0]);
+    assert_eq!(brighter(&legacy), 0, "an old inverted mask with no components still changes nothing");
+    let mut whole = DevelopSettings::default();
+    let mut m = Mask { id: 1, adjust: LocalAdjustments { exposure: 1.0, ..Default::default() }, ..Default::default() };
+    m.toggle_invert();
+    whole.masks.push(m);
+    let reloaded = DevelopSettings::from_untrusted_json(&whole.to_json()).unwrap();
+    assert_eq!(reloaded.masks, whole.masks, "the whole-frame selection reads back as saved");
+    assert_eq!(brighter(&reloaded), plain.data.len(), "and applies everywhere");
+}
diff --git a/crates/ui-egui/src/panels/masking.rs b/crates/ui-egui/src/panels/masking.rs
index aec8e4b33..60d3a8518 100644
--- a/crates/ui-egui/src/panels/masking.rs
+++ b/crates/ui-egui/src/panels/masking.rs
@@ -553,7 +553,7 @@ fn shape_tools(app: &mut LightcraftApp, ui: &mut egui::Ui, id: PhotoId, m: &ligh
             opener_menu(ui, &sub, "maskSubComp", "Subtract", |ui| component_menu(app, ui, "subtract", "maskSubComp"));
             let int = mask_action(ui, "maskIntComp", Icon::MaskIntersect, size, false, "Intersect", true);
             opener_menu(ui, &int, "maskIntComp", "Intersect", |ui| component_menu(app, ui, "intersect", "maskIntComp"));
-            if craft::ui::contract::clicked(&mask_action(ui, "maskInvert", Icon::Invert, size, m.invert, "Invert", false)) {
+            if craft::ui::contract::clicked(&mask_action(ui, "maskInvert", Icon::Invert, size, m.shows_inverted(), "Invert", false)) {
                 let _ = app.run("mask.invert", json!({}));
             }
         });
diff --git a/docs/control-protocol.md b/docs/control-protocol.md
index 957a3a48e..18a07b17a 100644
--- a/docs/control-protocol.md
+++ b/docs/control-protocol.md
@@ -306,16 +306,18 @@ erase stroke takes from the visible selection: it starts a Subtract brush painte
 area becomes unselected and nothing else changes. Either way the Invert toggle shows off once that stroke is
 painted: the inversion has become a boundary between the components. Such a brush, started by a stroke rather than
 made by you, takes only strokes that mean what it was started for, and only while it is the mask's last component:
-later paint strokes go into an Add one and later erase strokes into a Subtract one (stored there as paint). Any
-other stroke starts another brush, so painting after an erase never takes from the visible selection, and erasing
+later paint strokes go into an Add one. Every new erase stroke starts a Subtract brush of its own, so separate soft
+erases over one spot keep taking from it, as erase strokes in a brush do; a stroke sent again as it grows
+(`continue`) stays in its brush. Any other stroke starts another brush, so painting after an erase never takes from the visible selection, and erasing
 after painting never adds to it: painting over an erased spot selects it again. The same holds for every brush a
 stroke starts on a mask that already has components, inverted or not: on a radial, an erase starts a Subtract
 brush, a paint stroke after it an Add brush, and an erase after that another Subtract brush, so each stroke takes
-effect where it lands. An inverted mask with no components selects everything, and renders that way: its
-adjustment applies to the whole photo. A stroke on it keeps the inversion on the whole mask over the stroke's brush:
-an erase unselects its spot, and a paint stroke (stored as an erase stroke in that brush, so it can be undone and
-continued) leaves the whole photo selected, so the rendered result does not change. An uninverted mask with no
-components selects nothing. Picking
+effect where it lands. `mask.invert` on a mask with no components makes it select the whole frame, and it renders
+that way: its adjustment applies to the whole photo. It is saved as an inversion boundary before the first
+component (`inverted_prefixes: [0]`), and a stroke or shape added to it combines with the whole frame: an erase
+unselects its spot, and a paint stroke leaves the whole photo selected. A mask with no components and only
+`invert: true` (as earlier versions saved one) selects nothing, as it always rendered, and so does an uninverted
+mask with no components. Picking
 such a brush's operation (even the one it has) or inverting it (`mask.component`) makes it yours. A brush you made (a brush mask, or Add, Subtract or Intersect →
 Brush with `mask.addComponent`) is painted as it always was: a stroke takes that brush's operation and inversion. A
 painting stroke into an uninverted Add brush grows the visible selection, and into an uninverted Subtract brush
```
