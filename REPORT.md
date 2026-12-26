# PR 5582, review round c1

Branch: claude/5582-c1
Head: 6e982b2b7734711232552096d9b2fe7c3123ed56
Base: f4a27c25613ca79fea183e24e793283ebddcdf79 (the PR head named by the thread file), plus one commit. Not rebased, main not merged.

## Decisions

### PRRT_kwDOU1ac_M7JDhSb (crates/pipeline/src/masks.rs:180), real, fixed
Root cause: `Mask::selects()` treated every inverted mask with no components as a whole-frame selection, so a mask saved that way by an earlier version (which rendered nothing) brightened the whole photo on open. Both forms were stored the same way, so the render could not tell them apart.
Fix: a whole-frame empty mask now has an explicit stored form: `invert: true` plus an inversion boundary at 0 (`inverted_prefixes: [0]`). New `Mask::toggle_invert` (used by mask.invert and Duplicate and Invert) writes it. `Mask::remove_component` writes it when a mask is left inverted with no shapes (for example a failed Subject on a whole-frame mask). `Mask::selects_whole_frame` reads it. `retain_interior_inversions` keeps that boundary. An empty inverted mask without the boundary (a saved one) selects nothing, as before. `append_component` treats that mask as selecting nothing (the inversion drops and the shape is used as is), and `new_stroke_brush` routes strokes the same way. Every render, overlay, focus-mask and plane-sizing path goes through `selects()`, so all of them follow the change.
Tests: pipeline `tests_local::a_saved_inverted_mask_with_no_components_renders_as_it_did_on_open` checks the render on open after from_json, from_untrusted_json and merged. It FAILS with the old `selects()` (checked by reverting that one line). develop `an_inverted_empty_mask_selects_the_whole_frame_only_when_inverted_as_such` covers the round trip and the legacy append. The PR's existing whole-frame tests (pipeline, lens blur, GPU equivalence, engine mask_geometry, sam segment) now build the mask the way Invert Mask does.

### PRRT_kwDOU1ac_M7JDhSf (crates/engine/src/segment.rs:878), real bug, but on main before this PR: not changed here
On main, `drop_waiting` already removes the failed waiting component from the live settings only. Undo snapshots taken after the component was added keep it, with no pending request. On main, an Intersect Subject added to a mask with shapes (mask.addComponent kind subject, op intersect) gives the same zero-coverage result after undoing a later edit (upstream/main crates/engine/src/segment.rs drop_waiting, the `components.remove(comp)` line). This PR only adds the boundary to the same removal. Listed as a follow-up.

### PRRT_kwDOU1ac_M7JDhSh (crates/develop/src/settings.rs:1791), real, fixed
Root cause: a later erase stroke went into the Subtract brush an earlier erase had started, stored as paint. Strokes in one brush combine by their maximum, so two soft erases over the same spot took from it only once. Erase strokes in a brush multiply instead.
Fix: `brush_for_stroke_mut` gives a brush a stroke started only new paint strokes. Every new erase stroke starts a Subtract brush of its own, and Subtract components multiply. A stroke sent again as it grows (continue) still goes back into its brush.
Test: engine `tests::mask_geometry::separate_soft_erases_over_one_spot_accumulate` runs on a radial and on an inverted radial with a shape added. It FAILS without the fix: the second erase leaves the spot at 0.468 → 0.468 (checked by reverting the one filter line). `erasing_after_a_whole_mask_invert_takes_from_the_selection` now expects the second erase in a third component. docs/control-protocol.md is updated.
Trade-off: each separate erase on a shape mask adds one Subtract brush row to the component list.

## Replies (one per thread)
- PRRT_kwDOU1ac_M7JDhSb: Fixed. A mask Invert Mask leaves with no components now carries an inversion boundary at 0 and only that form selects the whole frame. An inverted empty mask saved without it selects nothing, as before. Added a test that opens such a saved mask (from_json, untrusted read, merge) and checks that the render is unchanged.
- PRRT_kwDOU1ac_M7JDhSf: Real, but it predates this PR. On main, drop_waiting also removes the failed component only from the live settings, and an Intersect Subject on a mask with shapes hides the mask after undoing a later edit in the same way. Tracking it as a separate follow-up so this PR stays on inversion.
- PRRT_kwDOU1ac_M7JDhSh: Fixed. Each new erase stroke now starts its own Subtract brush instead of joining the previous one, so overlapping soft erases multiply like erase strokes in a brush. A stroke sent again with continue still replaces itself. Test covers two overlapping fractional erases on a radial and an inverted radial.

## Checks
Run (RUST_TEST_THREADS=2):
- cargo fmt --all
- cargo clippy -D warnings --all-targets for develop, pipeline, engine and gpu: clean
- develop lib: 103 passed
- pipeline lib: 549 passed, 3 ignored
- engine lib: 3441 passed, 11 ignored
- engine --features sam lib segment: 80 passed
- gpu tests it + mask_geometry filtered to "inverted": they compile and pass, but there is no GPU adapter here, so they skip at runtime
- cargo xtask wasm: passes (rust-std for wasm32 installed for it)
- ui-egui lib filtered to "mask": 267 passed, 1 ignored, 1 failed: tests::paste_feedback::selected_settings_refusal_keeps_choices_and_allows_retry_without_masks, the known failure on main when ui-egui is tested alone

Not run: cargo xtask ci (full or --quick), the full ui-egui suite (runs out of memory here), real-GPU equivalence, macOS/Windows.

## Follow-ups
- crates/engine/src/segment.rs drop_waiting (pre-existing on main). Steps: add Subject with op intersect to a mask, change exposure while it waits, inference fails, then Undo. The restored snapshot has the waiting zero-coverage component and no request, so the whole mask stops applying. Fix: remove the component (and any boundary its addition made) from the undo/redo snapshots too, or fail it as an undo step.
- Opening a legacy inverted empty mask and adding a shape drops its Invert toggle (it showed on but selected nothing). The render is unchanged; only the toggle differs.

## PR title/body
The title needs no change. The body could not be read (storytold/lightcraft is outside this session's GitHub scope). If it describes inverted empty masks or erasing, add:

"A mask with no components that Invert Mask inverts selects the whole photo and is saved with an inversion boundary before its first component. An edit saved earlier with an inverted mask and no components still renders as it did (the mask selects nothing). Each separate erase stroke on a mask with shapes starts its own Subtract brush, so overlapping soft erases build up as erase strokes in a brush do."

## Diff
```diff
diff --git a/crates/develop/src/lib.rs b/crates/develop/src/lib.rs
index 04e2d213e..ad4861d8e 100644
--- a/crates/develop/src/lib.rs
+++ b/crates/develop/src/lib.rs
@@ -840,6 +840,39 @@ mod tests {
         assert!(serde_json::from_value::<MaskComponent>(marked).unwrap().from_stroke);
     }
 
+    /// Review of #5582 (round 15): a mask with no components that Invert Mask inverts selects the whole frame and is
+    /// saved with a boundary at 0 that says so; one saved inverted with no components before (no boundary) selects
+    /// nothing, as it did, through a save, a sanitizing read and a shape added to it. Inverting either again leaves a
+    /// plain empty mask.
+    #[test]
+    fn an_inverted_empty_mask_selects_the_whole_frame_only_when_inverted_as_such() {
+        let mut whole = Mask::default();
+        whole.toggle_invert();
+        assert!(whole.invert && whole.selects_whole_frame() && whole.selects(), "{whole:?}");
+        let saved = serde_json::to_value(&whole).unwrap();
+        assert_eq!(saved["inverted_prefixes"], json!([0]));
+        let s = DevelopSettings { masks: vec![whole.clone()], ..Default::default() };
+        let read = DevelopSettings::from_untrusted_json(&s.to_json()).unwrap();
+        assert_eq!(read.masks, vec![whole.clone()], "the boundary survives a sanitizing read");
+        let legacy: Mask =
+            serde_json::from_value(json!({"id": 1, "name": "Mask 1", "visible": true, "invert": true, "components": [], "adjust": {}})).unwrap();
+        assert!(legacy.invert && !legacy.selects_whole_frame() && !legacy.selects(), "{legacy:?}");
+        let s = DevelopSettings { masks: vec![legacy.clone()], ..Default::default() };
+        assert_eq!(DevelopSettings::from_untrusted_json(&s.to_json()).unwrap().masks, vec![legacy.clone()], "kept as saved");
+        let shape = MaskShape::Linear { start: lightcraft_geom::Point::new(0.0, 0.0), end: lightcraft_geom::Point::new(1.0, 0.0) };
+        let gradient = MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape };
+        let mut grown = legacy.clone();
+        grown.append_component(gradient.clone());
+        assert!(!grown.invert && grown.inverted_prefixes.is_empty(), "a shape added to nothing is the shape: {grown:?}");
+        let mut grown = whole.clone();
+        grown.append_component(gradient);
+        assert!(!grown.invert && grown.inverted_prefixes.iter().eq([&0]), "a shape added to the whole frame combines with it: {grown:?}");
+        for mut m in [whole, legacy] {
+            m.toggle_invert();
+            assert!(!m.invert && m.inverted_prefixes.is_empty() && !m.selects(), "{m:?}");
+        }
+    }
+
     #[test]
     fn next_mask_id_after_the_highest_id_is_unused() {
         // ids come from files, pastes and agents: one at the limit must not overflow (a panic in
diff --git a/crates/develop/src/settings.rs b/crates/develop/src/settings.rs
index 10c026c70..04a2434d1 100644
--- a/crates/develop/src/settings.rs
+++ b/crates/develop/src/settings.rs
@@ -1652,7 +1652,9 @@ pub struct Mask {
     /// combining the next shape. Absent on older masks, whose inversion stays last.
     /// A boundary at 0 complements the empty selection: the mask starts from the whole
     /// frame and its first shape combines with that by its operation (Add keeps the
-    /// whole frame, Intersect gives the shape, Subtract its complement).
+    /// whole frame, Intersect gives the shape, Subtract its complement). On an inverted mask
+    /// with no components, a boundary at 0 says it selects the whole frame
+    /// ([`Mask::selects_whole_frame`]); one saved before had none and selected nothing.
     #[serde(skip_serializing_if = "std::collections::BTreeSet::is_empty")]
     pub inverted_prefixes: std::collections::BTreeSet<usize>,
     pub components: Vec<MaskComponent>,
@@ -1697,8 +1699,34 @@ impl Mask {
     /// Only boundaries before an existing component have meaning (one at 0 included: the whole
     /// frame the first shape combines with). A stale entry at the end of an imported mask must not
     /// spring into effect on a later Add.
+    /// The boundary at 0 of an inverted mask with no components stays: it is what makes that mask
+    /// select the whole frame ([`Mask::selects_whole_frame`]).
     pub(crate) fn retain_interior_inversions(&mut self) {
-        self.inverted_prefixes.retain(|&n| n < self.components.len());
+        let (len, invert) = (self.components.len(), self.invert);
+        self.inverted_prefixes.retain(|&n| n < len || (n == 0 && invert));
+    }
+
+    /// Invert the whole mask (Invert Mask). A mask with no components becomes one that selects the
+    /// whole frame, saved as such ([`Mask::selects_whole_frame`]); inverting it again, or a mask
+    /// saved inverted with no components before that existed (which selects nothing), leaves an
+    /// uninverted mask with no components.
+    pub fn toggle_invert(&mut self) {
+        if self.components.is_empty() {
+            let whole = !self.invert;
+            self.invert = whole;
+            self.inverted_prefixes = if whole { std::iter::once(0).collect() } else { Default::default() };
+        } else {
+            self.invert = !self.invert;
+        }
+    }
+
+    /// Whether the mask has no components and selects the whole frame: it was inverted with none
+    /// ([`Mask::toggle_invert`]), which also puts a boundary at 0, where the first shape added
+    /// combines with the whole frame. An inverted mask with no components and no such boundary was
+    /// saved before this existed and selected nothing then: it still does, so opening an old edit
+    /// never changes its render (#5582).
+    pub fn selects_whole_frame(&self) -> bool {
+        self.components.is_empty() && self.invert && self.inverted_prefixes.contains(&0)
     }
 
     /// Add a shape to the visible selection. Inversion belongs to the expression
@@ -1708,6 +1736,12 @@ impl Mask {
     /// it by its operation: Add keeps the whole frame, Intersect gives the shape and
     /// Subtract its complement.
     pub fn append_component(&mut self, component: MaskComponent) {
+        self.retain_interior_inversions();
+        if self.components.is_empty() && !self.selects_whole_frame() {
+            // an inverted mask saved with no components selects nothing ([`Mask::selects_whole_frame`]):
+            // the shape combines with that, as on any mask that selects nothing
+            self.invert = false;
+        }
         if self.invert {
             self.inverted_prefixes.insert(self.components.len());
             self.invert = false;
@@ -1727,12 +1761,12 @@ impl Mask {
         self.inverted_prefixes.range(..=self.components.len()).next_back().copied().unwrap_or(0)
     }
 
-    /// Whether the mask selects anything the renderer must evaluate: it has components, or it is an
-    /// inverted mask with none, which selects everything (the complement of nothing). An uninverted
-    /// mask with no components selects nothing and is skipped. Rendering, the overlays and stroke
-    /// routing ([`Mask::new_stroke_brush`]) all read an inverted empty mask this way.
+    /// Whether the mask selects anything the renderer must evaluate: it has components, or it
+    /// selects the whole frame without any ([`Mask::selects_whole_frame`]). Any other mask with no
+    /// components selects nothing and is skipped, an inverted one saved before included. Rendering,
+    /// the overlays and stroke routing ([`Mask::new_stroke_brush`]) all read an empty mask this way.
     pub fn selects(&self) -> bool {
-        self.invert || !self.components.is_empty()
+        !self.components.is_empty() || self.selects_whole_frame()
     }
 
     /// The index of the last Brush component at or after [`Mask::visible_group_start`]: the brush a
@@ -1774,10 +1808,12 @@ impl Mask {
     /// Subtract brush subtracts). A brush this method's caller added for a stroke
     /// ([`MaskComponent::from_stroke`]) only takes strokes that mean what it was made for: it must
     /// be the mask's last component (a later shape would hide or override the stroke) and painting
-    /// into it must move the visible selection the stroke's way. Such strokes are stored as paint
-    /// (an Add brush collects paint, a Subtract brush collects erases). Any other stroke gets a new
-    /// brush, so painting after an erase never shrinks the selection and erasing after painting
-    /// never grows it.
+    /// into it must move the visible selection the stroke's way. Such strokes are stored as paint:
+    /// an Add brush collects paint. An erase stroke always starts a Subtract brush of its own, even
+    /// after another erase: strokes in one brush combine by their maximum, so two soft erases over
+    /// the same spot would take from it only once, where Subtract brushes take one after the other
+    /// as erase strokes in a brush do. Any other stroke gets a new brush, so painting after an erase
+    /// never shrinks the selection and erasing after painting never grows it.
     ///
     /// `again`: the stroke being painted, sent again as it grows ("continue"): it goes back into the
     /// brush it went into, stored the same way: the last brush at or after the visible group's start,
@@ -1788,7 +1824,7 @@ impl Mask {
         } else {
             self.visible_brush().filter(|&k| {
                 let Some(c) = self.components.get(k) else { return false };
-                !c.from_stroke || (k + 1 == self.components.len() && self.grows_visible(k) != erase)
+                !c.from_stroke || (!erase && k + 1 == self.components.len() && self.grows_visible(k))
             })
         }?;
         // a stroke's own brush stores it as what it does there: paint when painting into the brush moves
@@ -1818,12 +1854,15 @@ impl Mask {
     /// the stroke's, so a later stroke of the other intent starts a brush of its own.
     pub fn new_stroke_brush(&self, erase: bool) -> (MaskOp, bool, bool) {
         let empty = self.components.is_empty();
-        let takes = erase && (self.invert || !empty);
+        // (an empty mask is inverted only when it selects the whole frame: one saved inverted before
+        // that selects nothing, and [`Mask::append_component`] adds to it as to an uninverted one)
+        let inverted = if empty { self.selects_whole_frame() } else { self.invert };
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
@@ -1846,7 +1885,8 @@ impl Mask {
     /// Removing the only shape between two inversions cancels them. If an
     /// inversion now ends the expression, put it back on the whole mask. One
     /// now before the first shape stays there: the mask starts from the whole
-    /// frame, as appending to an inverted mask with no shapes makes it.
+    /// frame, as appending to an inverted mask with no shapes makes it. A mask left inverted with
+    /// no shapes selects the whole frame ([`Mask::selects_whole_frame`]).
     pub fn remove_component(&mut self, index: usize) {
         if index >= self.components.len() {
             return;
@@ -1860,6 +1900,10 @@ impl Mask {
                 self.inverted_prefixes.remove(&count);
             }
         }
+        if self.components.is_empty() && self.invert {
+            // the complement of nothing: the whole frame, said as [`Mask::toggle_invert`] says it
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
index 15ba8fff1..a764ae091 100644
--- a/crates/engine/src/segment.rs
+++ b/crates/engine/src/segment.rs
@@ -1489,7 +1489,7 @@ mod tests {
                 s.set_develop(id, d, "Empty").unwrap();
                 s.execute("mask.invert", &json!({})).unwrap();
                 let m = s.develop_of(id).unwrap().masks[0].clone();
-                assert!(m.invert && m.components.is_empty() && m.inverted_prefixes.is_empty(), "{m:?}");
+                assert!(m.selects_whole_frame() && m.inverted_prefixes.iter().eq([&0]), "{m:?}");
                 let r = s.execute("mask.addComponent", &json!({"kind": kind, "op": op})).unwrap();
                 assert_eq!(r["pending"], true, "{kind} {op}: {r}");
                 let m = s.develop_of(id).unwrap().masks[0].clone();
@@ -1531,7 +1531,7 @@ mod tests {
 
     /// Review of #5582 (round 14): an inverted mask with no shapes selects the whole photo and
     /// carries adjustments. A Subject / Background added to it whose request fails gives that mask
-    /// back exactly as it was (same id, inversion on, no boundary, adjustments kept), never deletes
+    /// back exactly as it was (same id, still selecting the whole photo, adjustments kept), never deletes
     /// it, even though it has no components afterwards; undoing the addition gives the same mask.
     #[cfg(feature = "sam")]
     #[test]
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
+            assert!(before.len() == 1 && before[0].selects_whole_frame(), "{before:?}");
             s.execute("mask.addComponent", &json!({"kind": kind, "op": "add"})).unwrap();
             let mask = before[0].id;
             let fill = s.segmenter.subjects.get(&(id, mask, 0)).copied().expect("the request is recorded");
diff --git a/crates/engine/src/tests/mask_geometry.rs b/crates/engine/src/tests/mask_geometry.rs
index f9013c03e..c6b8c84cf 100644
--- a/crates/engine/src/tests/mask_geometry.rs
+++ b/crates/engine/src/tests/mask_geometry.rs
@@ -773,8 +773,8 @@ fn painting_after_a_whole_mask_invert_grows_the_selection() {
 
 /// An erase stroke takes from the visible selection. Right after a whole-mask Invert (or Duplicate and Invert)
 /// every brush is under the inversion, so there is no brush to erase from: the stroke starts a new Subtract brush
-/// past it, painted with the stroke, and the spot becomes unselected while nothing else changes. A later erase goes
-/// into that brush and takes more; a paint stroke does not (it would take too): see
+/// past it, painted with the stroke, and the spot becomes unselected while nothing else changes. A later erase starts
+/// another Subtract brush and takes more; a paint stroke goes into neither (it would take too): see
 /// `painting_after_an_erase_past_an_inversion_*`. Before, the erase went into a new, empty Add brush: it took
 /// nothing, yet turned the inversion into a boundary and added a component (#5582).
 #[test]
@@ -822,13 +822,15 @@ fn erasing_after_a_whole_mask_invert_takes_from_the_selection() {
             other => panic!("{other:?}"),
         }
 
-        // a later erase goes into that brush (stored as paint there) and takes more, never giving anything back
+        // a later erase starts a Subtract brush of its own (painted with the stroke) and takes more, never giving
+        // anything back
         s.execute("mask.brushStroke", &json!({"points": [[0.5, 0.8]], "size": 0.15, "feather": 0, "erase": true})).unwrap();
         let erased_more = alpha(&s, k);
         let mask = active_dev(&s).masks.remove(k);
-        assert_eq!(mask.components.len(), 2, "duplicate {duplicate}: the erase joins the Subtract brush: {mask:?}");
-        match &mask.components[1].shape {
-            MaskShape::Brush { strokes } => assert!(strokes.len() == 2 && !strokes[1].erase, "duplicate {duplicate}: painted with the stroke"),
+        assert_eq!(mask.components.len(), 3, "duplicate {duplicate}: the erase starts another Subtract brush: {mask:?}");
+        assert_eq!(mask.components[2].op, MaskOp::Subtract, "duplicate {duplicate}");
+        match &mask.components[2].shape {
+            MaskShape::Brush { strokes } => assert!(strokes.len() == 1 && !strokes[0].erase, "duplicate {duplicate}: painted with the stroke"),
             other => panic!("{other:?}"),
         }
         assert!(erased_more[at((10, 16))] < 0.01 && erased_more[at(erased)] < 0.01, "duplicate {duplicate}: both spots are unselected");
@@ -1034,7 +1036,9 @@ fn erasing_a_mask_with_no_shapes_takes_from_what_it_selects() {
         s.execute("mask.brushStroke", &json!({"points": [[0.2, 0.2]], "size": 0.15, "feather": 0})).unwrap();
         let mut d = active_dev(&s);
         d.masks[0].components.clear();
-        d.masks[0].invert = invert;
+        if invert {
+            d.masks[0].toggle_invert();
+        }
         let id = s.active().unwrap();
         s.set_develop(id, d, "Empty").unwrap();
         s.execute("mask.brushStroke", &json!({"points": [[0.8, 0.8]], "size": 0.15, "feather": 0, "erase": true})).unwrap();
@@ -1045,6 +1049,45 @@ fn erasing_a_mask_with_no_shapes_takes_from_what_it_selects() {
     }
 }
 
+/// Review of #5582 (round 15): two separate soft erases over the same spot of a shape mask take from it one after the
+/// other, as two erase strokes in a brush do, on a radial and on an inverted radial; an erase sent again as it grows
+/// (`continue`) still replaces itself and takes once. Before, the second erase went into the Subtract brush the first
+/// started and combined with it by the maximum: the spot lost no more.
+#[test]
+fn separate_soft_erases_over_one_spot_accumulate() {
+    let spot = 10 * 20 + 10;
+    let erase = |s: &mut Session, extra: serde_json::Value| {
+        let mut req = json!({"points": [[0.5, 0.5]], "size": 0.3, "feather": 0, "flow": 50, "erase": true});
+        with_fields(&mut req, extra);
+        s.execute("mask.brushStroke", &req).unwrap();
+        rendered(s, 0)[spot]
+    };
+    for invert in [false, true] {
+        let mut s = big_radial(false);
+        if invert {
+            // an inverted radial whose centre is selected: invert the mask, then add the whole frame back
+            s.execute("mask.invert", &json!({})).unwrap();
+            s.execute("mask.addComponent", &json!({"op": "add", "kind": "radial", "rx": 0.2, "ry": 0.2, "feather": 0})).unwrap();
+        }
+        let start = rendered(&s, 0)[spot];
+        assert!(start > 0.99, "invert {invert}: the spot starts selected: {start}");
+        let once = erase(&mut s, json!({}));
+        assert!(once < start - 0.2 && once > 0.05, "invert {invert}: a soft erase takes part of the spot: {start} → {once}");
+        // the same stroke sent again as it grows replaces itself: it takes no more
+        let again = erase(&mut s, json!({"continue": true}));
+        assert!((again - once).abs() < 0.02, "invert {invert}: a stroke sent again takes once: {once} → {again}");
+        let twice = erase(&mut s, json!({}));
+        assert!(twice < once - 0.1, "invert {invert}: a second erase takes more: {once} → {twice}: {:?}", active_dev(&s).masks[0]);
+    }
+}
+
+/// `extra`'s fields over `req`'s.
+fn with_fields(req: &mut serde_json::Value, extra: serde_json::Value) {
+    if let (Some(r), serde_json::Value::Object(e)) = (req.as_object_mut(), extra) {
+        r.extend(e);
+    }
+}
+
 /// A mask of one radial at the centre (radius 0.45 of the 20 × 20 render, no feather), selected, optionally inverted.
 fn big_radial(invert: bool) -> Session {
     let mut s = Session::with_demo();
@@ -1133,6 +1176,8 @@ fn mixed_strokes_keep_paint_growing_and_erase_shrinking() {
         if start == "inverted, no shapes" {
             let mut d = active_dev(&s);
             d.masks[0].components.clear();
+            // (selecting the whole frame, as Invert Mask leaves a mask with no shapes: `Mask::selects_whole_frame`)
+            d.masks[0].inverted_prefixes.insert(0);
             let id = s.active().unwrap();
             s.set_develop(id, d, "Empty").unwrap();
         }
@@ -1150,6 +1195,8 @@ fn painting_an_inverted_mask_with_no_shapes_unselects_nothing() {
     let mut s = big_radial(true);
     let mut d = active_dev(&s);
     d.masks[0].components.clear();
+    // (selecting the whole frame, as Invert Mask leaves a mask with no shapes: `Mask::selects_whole_frame`)
+    d.masks[0].inverted_prefixes.insert(0);
     let id = s.active().unwrap();
     s.set_develop(id, d, "Empty").unwrap();
     assert!(rendered(&s, 0).iter().all(|a| *a > 0.99), "everything is selected");
diff --git a/crates/gpu/tests/it/equivalence.rs b/crates/gpu/tests/it/equivalence.rs
index f64006617..03ada1154 100644
--- a/crates/gpu/tests/it/equivalence.rs
+++ b/crates/gpu/tests/it/equivalence.rs
@@ -441,7 +441,7 @@ fn an_inverted_mask_with_no_components_applies_everywhere() {
     let src = scene(0, 160, 96);
     let req = RenderRequest::fit(160, 96);
     let mut s = DevelopSettings::default();
-    let mut m = Mask { id: 1, invert: true, ..Default::default() };
+    let mut m = Mask { id: 1, invert: true, inverted_prefixes: [0].into(), ..Default::default() };
     m.adjust.exposure = 1.0;
     s.masks.push(m);
     check("inverted empty mask", &src, &SourceInfo::default(), &s, &req);
@@ -487,7 +487,7 @@ fn clarity_on_an_inverted_empty_mask_matches_a_full_cover() {
     let adjust = lightcraft_develop::LocalAdjustments { clarity: 100.0, ..Default::default() };
     let everywhere = MaskShape::Radial { center: Point::new(0.5, 0.5), rx: 10.0, ry: 10.0, angle: 0.0, feather: 0.0, invert: false };
     let settings = |m: Mask| DevelopSettings { masks: vec![Mask { id: 1, adjust, ..m }], ..Default::default() };
-    let inverted = settings(Mask { invert: true, ..Default::default() });
+    let inverted = settings(Mask { invert: true, inverted_prefixes: [0].into(), ..Default::default() });
     let full = settings(Mask {
         components: vec![MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape: everywhere }],
         ..Default::default()
diff --git a/crates/pipeline/src/lens_blur.rs b/crates/pipeline/src/lens_blur.rs
index 361d0b91e..45c4e0f62 100644
--- a/crates/pipeline/src/lens_blur.rs
+++ b/crates/pipeline/src/lens_blur.rs
@@ -1115,7 +1115,7 @@ mod tests {
     fn an_inverted_mask_with_no_components_keeps_the_whole_frame_in_focus() {
         let (w, h) = (160, 120);
         let img = Rgb32f::from_fn(w, h, |x, _| if x % 4 < 2 { [0.3; 3] } else { [0.1; 3] });
-        let inverted = Mask { id: 9, invert: true, ..Mask::default() };
+        let inverted = Mask { id: 9, invert: true, inverted_prefixes: [0].into(), ..Mask::default() };
         assert!(!awaiting_ai(&inverted), "a mask with no components awaits nothing");
         let render = |m: Mask| {
             let mut s = on(100.0);
diff --git a/crates/pipeline/src/masks/tests.rs b/crates/pipeline/src/masks/tests.rs
index 8086a78fe..a5e52c0e2 100644
--- a/crates/pipeline/src/masks/tests.rs
+++ b/crates/pipeline/src/masks/tests.rs
@@ -493,7 +493,7 @@ fn the_first_shape_on_an_inverted_empty_mask_combines_with_the_whole_frame() {
         assert!(coverage.iter().any(|v| (v - c).abs() < 0.1), "the gradient has a sample near {c}: {coverage:?}");
     }
     for (op, expected) in [(MaskOp::Add, (|_| 1.0) as fn(f32) -> f32), (MaskOp::Intersect, |c| c), (MaskOp::Subtract, |c| 1.0 - c)] {
-        let mut m = Mask { invert: true, ..Default::default() };
+        let mut m = Mask { invert: true, inverted_prefixes: [0].into(), ..Default::default() };
         m.append_component(gradient(op));
         assert!(!m.invert && m.inverted_prefixes.iter().eq([&0]), "{op:?}: the inversion is before the first shape: {m:?}");
         let got = evaluate_one(&m, &f, 8, 8, &img, &l, 0.0, None).data;
diff --git a/crates/pipeline/src/tests_local.rs b/crates/pipeline/src/tests_local.rs
index d5fb744f7..1d1ce034d 100644
--- a/crates/pipeline/src/tests_local.rs
+++ b/crates/pipeline/src/tests_local.rs
@@ -152,16 +152,22 @@ fn local_defringe_desaturates_purple_edges_only() {
     assert!((flat(&on) - flat(&plain)).abs() <= 2.0, "flat purple kept: {} vs {}", flat(&on), flat(&plain));
 }
 
-/// Review of #5582 (round 9): an inverted mask with no components selects everything, so the render applies its
-/// adjustment to every pixel (as a brush stroke on it assumes); an uninverted one selects nothing. Before, the render
-/// skipped both.
+/// Review of #5582 (round 9): a mask with no components that Invert Mask inverted selects everything, so the render
+/// applies its adjustment to every pixel (as a brush stroke on it assumes); an uninverted one selects nothing. Before,
+/// the render skipped both.
 #[test]
 fn an_inverted_mask_with_no_components_applies_everywhere() {
     let src = Rgb32f::from_fn(W, H, |x, y| [0.05 + 0.3 * (x + y) as f32 / (W + H) as f32; 3]);
     let plain = shot(&src, &DevelopSettings::default());
     for invert in [false, true] {
         let mut s = DevelopSettings::default();
-        s.masks.push(Mask { id: 1, invert, adjust: LocalAdjustments { exposure: 1.0, ..Default::default() }, ..Default::default() });
+        let mut m = Mask { id: 1, adjust: LocalAdjustments { exposure: 1.0, ..Default::default() }, ..Default::default() };
+        if invert {
+            m.toggle_invert();
+        }
+        // (as saved and opened again)
+        s.masks.push(m);
+        let s = DevelopSettings::from_json(&s.to_json()).unwrap();
         let img = shot(&src, &s);
         let brighter = img.data.iter().zip(&plain.data).filter(|(a, b)| a[1] > b[1] + 10).count();
         let want = if invert { img.data.len() } else { 0 };
@@ -191,7 +197,9 @@ fn an_inverted_mask_with_no_components_renders_every_slider_as_a_full_cover() {
         let mut adjust = LocalAdjustments::default();
         set(&mut adjust);
         let with = |m: Mask| shot(&src, &DevelopSettings { masks: vec![Mask { id: 1, adjust, ..m }], ..Default::default() });
-        let inverted = with(Mask { invert: true, ..Default::default() });
+        let mut whole = Mask::default();
+        whole.toggle_invert();
+        let inverted = with(whole);
         let full = with(Mask {
             components: vec![MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape: everywhere.clone() }],
             ..Default::default()
@@ -208,3 +216,27 @@ fn an_inverted_mask_with_no_components_renders_every_slider_as_a_full_cover() {
         );
     }
 }
+
+/// Review of #5582 (round 15): an edit saved before the whole-frame selection existed, with an inverted mask that has
+/// no components and an adjustment, renders on open as it did then: the mask is skipped and the photo is unchanged,
+/// whichever way the settings are read. Before, the same saved mask brightened the whole photo before any edit.
+#[test]
+fn a_saved_inverted_mask_with_no_components_renders_as_it_did_on_open() {
+    let src = Rgb32f::from_fn(W, H, |x, y| [0.05 + 0.3 * (x + y) as f32 / (W + H) as f32; 3]);
+    let plain = shot(&src, &DevelopSettings::default());
+    let saved = serde_json::json!({"masks": [{
+        "id": 1, "name": "Mask 1", "visible": true, "invert": true, "components": [],
+        "adjust": {"exposure": 1.0}
+    }]});
+    let read = [
+        DevelopSettings::from_json(&saved).unwrap(),
+        DevelopSettings::from_untrusted_json(&saved).unwrap(),
+        DevelopSettings::default().merged(&saved).unwrap(),
+    ];
+    for s in read {
+        let m = &s.masks[0];
+        assert!(m.invert && m.components.is_empty() && m.adjust.exposure == 1.0, "read as saved: {m:?}");
+        assert!(!m.selects(), "it selects nothing, as before: {m:?}");
+        assert_eq!(shot(&src, &s).data, plain.data, "the render on open is unchanged");
+    }
+}
diff --git a/docs/control-protocol.md b/docs/control-protocol.md
index 957a3a48e..02973c588 100644
--- a/docs/control-protocol.md
+++ b/docs/control-protocol.md
@@ -306,16 +306,17 @@ erase stroke takes from the visible selection: it starts a Subtract brush painte
 area becomes unselected and nothing else changes. Either way the Invert toggle shows off once that stroke is
 painted: the inversion has become a boundary between the components. Such a brush, started by a stroke rather than
 made by you, takes only strokes that mean what it was started for, and only while it is the mask's last component:
-later paint strokes go into an Add one and later erase strokes into a Subtract one (stored there as paint). Any
-other stroke starts another brush, so painting after an erase never takes from the visible selection, and erasing
+later paint strokes go into an Add one. Every erase stroke starts a Subtract brush of its own, so two soft erases
+over the same spot take from it twice, as two erase strokes in a brush do. Any other stroke starts another brush, so painting after an erase never takes from the visible selection, and erasing
 after painting never adds to it: painting over an erased spot selects it again. The same holds for every brush a
 stroke starts on a mask that already has components, inverted or not: on a radial, an erase starts a Subtract
 brush, a paint stroke after it an Add brush, and an erase after that another Subtract brush, so each stroke takes
-effect where it lands. An inverted mask with no components selects everything, and renders that way: its
-adjustment applies to the whole photo. A stroke on it keeps the inversion on the whole mask over the stroke's brush:
-an erase unselects its spot, and a paint stroke (stored as an erase stroke in that brush, so it can be undone and
-continued) leaves the whole photo selected, so the rendered result does not change. An uninverted mask with no
-components selects nothing. Picking
+effect where it lands. A mask with no components that `mask.invert` inverts selects everything, and renders that
+way: its adjustment applies to the whole photo. It is saved with an inversion boundary before its first component
+(`inverted_prefixes: [0]`), and the first shape or stroke combines with the whole photo by its operation: an erase
+unselects its spot, and a paint stroke leaves the whole photo selected. A mask saved inverted with no components
+by an earlier version (no such boundary) selects nothing, as it did then, and shapes added to it combine with
+nothing. An uninverted mask with no components selects nothing. Picking
 such a brush's operation (even the one it has) or inverting it (`mask.component`) makes it yours. A brush you made (a brush mask, or Add, Subtract or Intersect →
 Brush with `mask.addComponent`) is painted as it always was: a stroke takes that brush's operation and inversion. A
 painting stroke into an uninverted Add brush grows the visible selection, and into an uninverted Subtract brush
```
