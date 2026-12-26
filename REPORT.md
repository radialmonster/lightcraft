# 6117: erase goes to the last brush, not where it lands

Branch: claude/6117-fix
Head: a47c08a9d9f106ea8cee75a5bcfadca4b89383c3 (one commit)
Base: 47d9fef1ba0863ad34ed246e7f08b36e9cc82767 (upstream/main, "Merge pull request #6660")

## Recheck
Not fixed on main: mask.brushStroke (crates/engine/src/cmd/masks.rs, about line 486 on main) still picks the last Brush component anywhere in the mask. Open PR #5582 rewrites the same routing for inverted masks (Mask::brush_for_stroke_mut / new_stroke_brush, MaskComponent::from_stroke), but there a brush the user made still takes a stroke even when shapes follow it (its visible_brush() is "the last brush at or after the latest inversion"), so the issue's steps still fail on that PR too. No other open PR covers it.

## Root cause
All strokes reach the mask through one place, mask.brushStroke (GUI live and committed strokes in crates/ui-egui/src/panels/detail/masks.rs:1587/1613, control channel, CLI, MCP and web dispatch the same command). It sends the stroke into the last Brush component of the mask. An erase stroke only multiplies down that brush's own plane (crates/pipeline/src/masks.rs:1485), and the renderer then combines later components on top (masks.rs:518 area, evaluate_one_with). So with Brush, then Add Radial, the erase hits a brush with no paint there and the radial stays selected. Deeper: only the last component can give a stroke its effect where it lands; any later shape (Add, Subtract or Intersect) recombines over an earlier brush, so paint can be cut by a later Subtract too. A plain "new Subtract brush" is not enough on its own: the next erase would go into that Subtract brush as an erase and give the spot back, so the brush has to remember it was started for a stroke.

## Decision
The panel has no "selected component" (rows only rename or open a menu; nothing is stored), so routing to "the brush selected in the panel" would need a new UI concept. Chosen instead: a new brush at the end.
- The stroke goes into the mask's last component when that is a brush. A brush the user made (brush mask, Add/Subtract/Intersect -> Brush) is painted exactly as before: as sent, following its operation (paint into a Subtract brush subtracts, erase there gives the spot back).
- When the last component is not a brush (a gradient, radial, object, range... came after the brush) the stroke starts a brush after it: paint an Add brush, erase a Subtract brush painted with the stroke. It is marked from_stroke (serde default false, skipped when false) and takes only strokes that mean the same while it is last; any other stroke starts another brush. So erases one after another share one Subtract brush, paint over an erased spot selects it again (new Add brush), and an erase after that unselects again.
- Choosing such a brush's operation or inversion (mask.component op/invert) clears from_stroke: it becomes the user's.
- An empty mask still gets the user's first brush with the stroke as sent (brush masks unchanged).
- ⇧-click (connect) starts from the last stroke of the last brush, also when the stroke starts a new brush.
- Live strokes ("continue") go back into the last brush, which they started or went into on the first send.
Panel: the new brush shows as a normal Brush row with its Add/Subtract mode. Undo: the new component comes with the stroke in one undo step; undo removes both. Saved edits: rendering ignores from_stroke (mask alpha cache key skips it), old JSON reads and writes unchanged, no process version needed because no existing mask renders differently.

## Overlap with PR #5582
Same command and the same names on purpose: from_stroke on MaskComponent (same serde attributes, written first in every struct literal as the PR does, so most of the ~50 literal hunks are identical on both sides), Mask::brush_for_stroke_mut(erase, again), Mask::new_stroke_brush(erase) -> (op, erase, from_stroke), Mask::last_brush_stroke, and the op/invert actions clearing from_stroke. Whichever lands second has to merge: settings.rs method bodies (the PR's version adds inversion boundaries; it should keep this change's rule that a stroke only goes into the last component, i.e. drop the "user brush before later shapes" case from visible_brush), the brushStroke block in cmd/masks.rs (nearly identical structure), and the docs/control-protocol.md paragraph.

## Tests
New crates/engine/src/tests/stroke_routing.rs (8 tests, render the mask with evaluate_one_without_guide and assert selected / unselected relations):
- an_erase_over_a_shape_after_the_brush_unselects_where_it_lands (the issue's steps; undo)
- an_erase_over_a_gradient_after_the_brush_unselects_where_it_lands
- strokes_one_after_another_each_take_effect_where_they_land
- a_live_erase_replaces_itself_in_the_brush_it_started
- a_connected_erase_starts_from_the_last_stroke
- choosing_a_stroke_brushs_operation_makes_it_the_users
- saved_edits_keep_their_json_and_their_render
- a_last_brush_the_user_made_takes_strokes_as_before (guards unchanged behaviour)
With main's routing put back (brush_for_stroke_mut = last brush anywhere, as sent; new brush only on an empty mask), 7 of 8 fail; the "as before" guard passes on both, as intended.

## Checks (RUST_TEST_THREADS=2)
Ran:
- cargo fmt --all
- cargo clippy --workspace --all-targets -D warnings: clean except the known drop_non_drop errors in lightcraft-ui-egui test files (20, all pre-existing, none in changed files)
- cargo test --lib: lightcraft-develop 103 ok, lightcraft-pipeline 637 ok (3 ignored), lightcraft-engine 4138 ok (12 ignored)
- cargo test -p lightcraft-ui-egui --lib tests::masking: 171 ok (1 ignored)
- cargo xtask wasm: ok (after installing the wasm32-unknown-unknown target; the first try failed only because it was missing)
Not run: cargo xtask ci (full or --quick), the full ui-egui suite (memory), gpu, mcp e2e, catalog and other lib suites whose only change is the added field in test literals (they compile under clippy --all-targets), headless app screenshot.

## Follow-ups
- A brush the user made that is the last component still only erases its own paint: Brush, Add Radial, Add Brush (user), then erase over the radial leaves it selected (crates/develop/src/settings.rs, Mask::brush_for_stroke_mut, the !from_stroke branch). Matches how a component brush's Erase is documented; a maintainer may want it to start a Subtract brush too.
- Whole-mask Invert on main: a stroke-started Subtract brush sits under mask.invert, so an erase on an inverted mask with shapes selects the spot (as erases into the last brush already did on main). PR #5582 is the place for that.

## Draft PR
Title: Erase where a stroke lands when shapes follow the mask's brush

Body:
Fixes #6117

An erase stroke went into the mask's last brush even when a gradient, radial or object was added after it, so it only removed that brush's own paint and the later shape stayed selected.

`mask.brushStroke` now puts a stroke into the mask's last component only when that is a brush. When another shape comes after the last brush, the stroke starts a brush after it: an Add brush for paint, a Subtract brush painted with the stroke for an erase. Such a brush is marked `from_stroke` and takes only strokes that mean the same, so erases one after another keep unselecting and painting over an erased spot selects it again. Choosing its operation or inversion makes it a normal brush. Brushes you made, brush masks, the render and saved edits are unchanged (rendering ignores the new field, and it is not written when false).

The Masking panel has no selected component to route strokes to, so this starts a new brush instead; it shows up in the component list and comes and goes with the stroke on undo.

Overlap with #5582: that PR changes the same routing for inverted masks and adds the same `from_stroke` field and `Mask::brush_for_stroke_mut` / `new_stroke_brush` / `last_brush_stroke` names. This change uses the same names and literal layout so the two merge with small conflicts in `crates/develop/src/settings.rs`, the `mask.brushStroke` block in `crates/engine/src/cmd/masks.rs` and `docs/control-protocol.md`. Whichever lands second should keep the rule that a stroke only goes into the mask's last component.

Tests: `crates/engine/src/tests/stroke_routing.rs` (erase over a radial and a gradient, strokes one after another, live and connected strokes, changing the brush's mode, saved JSON and render). Seven of the eight fail with the old routing; the eighth checks that a brush you made is painted as before.

## Exact diff
```diff
diff --git a/apps/lightcraft-web/src/wire.rs b/apps/lightcraft-web/src/wire.rs
index c8b32a03a..ba38704f3 100644
--- a/apps/lightcraft-web/src/wire.rs
+++ b/apps/lightcraft-web/src/wire.rs
@@ -643,7 +643,13 @@ mod tests {
         use lightcraft_engine::develop::{BrushStroke, Mask, MaskComponent, MaskShape};
         let points = serde_json::from_value(serde_json::json!([{"x": -4000.0, "y": 0.5}, {"x": 4000.0, "y": 0.5}])).unwrap();
         let far = BrushStroke { points, size: 0.05, ..Default::default() };
-        let component = MaskComponent { name: None, op: Default::default(), invert: false, shape: MaskShape::Brush { strokes: vec![far; 10] } };
+        let component = MaskComponent {
+            from_stroke: false,
+            name: None,
+            op: Default::default(),
+            invert: false,
+            shape: MaskShape::Brush { strokes: vec![far; 10] },
+        };
         Arc::make_mut(&mut wire.settings).masks.push(Mask { visible: true, components: vec![component], ..Default::default() });
     }
 
diff --git a/crates/catalog/src/tests_grids.rs b/crates/catalog/src/tests_grids.rs
index cf21c3118..1d6042036 100644
--- a/crates/catalog/src/tests_grids.rs
+++ b/crates/catalog/src/tests_grids.rs
@@ -26,6 +26,7 @@ fn settings_with_seg(seg: SegMask, exposure: f64) -> DevelopSettings {
     s.masks.push(Mask {
         id: 1,
         components: vec![MaskComponent {
+            from_stroke: false,
             name: None,
             op: MaskOp::Add,
             invert: false,
@@ -47,6 +48,7 @@ fn object_mask(id: u32, seg: SegMask) -> Mask {
     Mask {
         id,
         components: vec![MaskComponent {
+            from_stroke: false,
             name: None,
             op: MaskOp::Add,
             invert: false,
diff --git a/crates/develop/src/lib.rs b/crates/develop/src/lib.rs
index 6220a7110..4d1b50673 100644
--- a/crates/develop/src/lib.rs
+++ b/crates/develop/src/lib.rs
@@ -477,6 +477,7 @@ mod tests {
         s.masks.push(Mask {
             id: 1,
             components: vec![MaskComponent {
+                from_stroke: false,
                 name: None,
                 op: MaskOp::Add,
                 invert: false,
@@ -615,7 +616,13 @@ mod tests {
         let mut s = DevelopSettings::default();
         s.masks.push(Mask {
             id: 1,
-            components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape: MaskShape::ColorRange { samples, refine: 50.0 } }],
+            components: vec![MaskComponent {
+                from_stroke: false,
+                name: None,
+                op: MaskOp::Add,
+                invert: false,
+                shape: MaskShape::ColorRange { samples, refine: 50.0 },
+            }],
             ..Default::default()
         });
         s
diff --git a/crates/develop/src/segmask.rs b/crates/develop/src/segmask.rs
index 4cd9e9edf..5b16964be 100644
--- a/crates/develop/src/segmask.rs
+++ b/crates/develop/src/segmask.rs
@@ -229,6 +229,7 @@ mod tests {
         d.masks.push(crate::Mask {
             id: 1,
             components: vec![crate::MaskComponent {
+                from_stroke: false,
                 name: None,
                 op: crate::MaskOp::Add,
                 invert: false,
diff --git a/crates/develop/src/settings.rs b/crates/develop/src/settings.rs
index 5a9825616..72e2420fb 100644
--- a/crates/develop/src/settings.rs
+++ b/crates/develop/src/settings.rs
@@ -1727,6 +1727,13 @@ pub struct MaskComponent {
     #[serde(default)]
     pub invert: bool,
     pub shape: MaskShape,
+    /// A brush `mask.brushStroke` added on the user's behalf because no brush could give the stroke
+    /// its effect where it lands ([`Mask::new_stroke_brush`]): its operation follows what the stroke
+    /// meant (Add to paint, Subtract to erase) rather than a choice the user made, and it takes only
+    /// strokes that mean the same ([`Mask::brush_for_stroke_mut`]). Choosing its operation or
+    /// inversion makes it the user's. Rendering ignores it.
+    #[serde(default, skip_serializing_if = "is_false")]
+    pub from_stroke: bool,
 }
 
 #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
@@ -1824,6 +1831,71 @@ impl Mask {
     pub fn point_colors_are_neutral(&self) -> bool {
         self.point_colors.iter().all(PointColor::is_neutral)
     }
+
+    /// Whether painting into component `k` grows what the mask selects before its whole-mask
+    /// inversion, as the renderer combines it: the first component is used as is whatever its
+    /// operation, a later one is added, intersected or subtracted; its own inversion reverses that.
+    fn grows_selection(&self, k: usize) -> bool {
+        self.components.get(k).is_some_and(|c| (k == 0 || c.op != MaskOp::Subtract) != c.invert)
+    }
+
+    /// The brush a stroke goes into, and the `erase` flag to store the stroke with there; `None`
+    /// when the stroke must start a new brush ([`Mask::new_stroke_brush`]).
+    ///
+    /// Only the mask's last component can give a stroke its effect where it lands: a shape after
+    /// a brush adds to, intersects or subtracts from whatever the brush holds, so an erase in an
+    /// earlier brush leaves a gradient or object after it selected (and paint can be cut away by a
+    /// later Subtract). A brush the user made (a brush mask's brush, Add/Subtract/Intersect →
+    /// Brush) that is the last component is painted as it always was: the stroke goes in as sent
+    /// and follows the brush's operation (painting into a Subtract brush subtracts). A brush a
+    /// stroke started ([`MaskComponent::from_stroke`]) takes only strokes that mean what it was
+    /// made for, stored as paint (its Add brush collects paint, its Subtract brush erases).
+    ///
+    /// `again`: the stroke being painted, sent again as it grows ("continue"): it goes back into
+    /// the last brush, which it went into (or started) when it was first sent.
+    pub fn brush_for_stroke_mut(&mut self, erase: bool, again: bool) -> Option<(&mut Vec<BrushStroke>, bool)> {
+        let k = if again {
+            self.components.iter().rposition(|c| matches!(c.shape, MaskShape::Brush { .. }))?
+        } else {
+            let k = self.components.len().checked_sub(1)?;
+            let c = self.components.get(k)?;
+            let fits = matches!(c.shape, MaskShape::Brush { .. }) && (!c.from_stroke || self.grows_selection(k) != erase);
+            if !fits {
+                return None;
+            }
+            k
+        };
+        let stored = if self.components.get(k)?.from_stroke { self.grows_selection(k) == erase } else { erase };
+        match &mut self.components.get_mut(k)?.shape {
+            MaskShape::Brush { strokes } => Some((strokes, stored)),
+            _ => None,
+        }
+    }
+
+    /// The brush a stroke starts when [`Mask::brush_for_stroke_mut`] has none for it, after the
+    /// last component: `(op, erase, from_stroke)`, its operation, the `erase` flag to store the
+    /// stroke with, and whether it is [`MaskComponent::from_stroke`].
+    ///
+    /// On a mask with no shapes the brush is the user's first one (a brush mask, as always), the
+    /// stroke stored as sent. Otherwise paint starts an Add brush, and an erase a Subtract brush
+    /// painted with the stroke (an erase stroke in a new, empty brush would take nothing), so the
+    /// spot is unselected whatever lies under it.
+    pub fn new_stroke_brush(&self, erase: bool) -> (MaskOp, bool, bool) {
+        if self.components.is_empty() {
+            return (MaskOp::Add, erase, false);
+        }
+        (if erase { MaskOp::Subtract } else { MaskOp::Add }, false, true)
+    }
+
+    /// The last stroke of the mask's last Brush component (where a ⇧-click line starts), whether
+    /// or not the next stroke goes into that brush.
+    pub fn last_brush_stroke(&self) -> Option<&BrushStroke> {
+        let strokes = self.components.iter().rev().find_map(|c| match &c.shape {
+            MaskShape::Brush { strokes } => Some(strokes),
+            _ => None,
+        });
+        strokes?.last()
+    }
 }
 
 impl Default for Mask {
diff --git a/crates/engine/examples/render_bench.rs b/crates/engine/examples/render_bench.rs
index 5bc10fcd0..63d72a1f4 100644
--- a/crates/engine/examples/render_bench.rs
+++ b/crates/engine/examples/render_bench.rs
@@ -89,7 +89,7 @@ fn with_masks(refine: bool) -> DevelopSettings {
     let mut s = typical();
     let mask = |id: u32, shape: MaskShape, exposure: f64, refine: f64| Mask {
         id,
-        components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape }],
+        components: vec![MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape }],
         adjust: LocalAdjustments { exposure, clarity: 10.0, ..Default::default() },
         refine,
         ..Default::default()
diff --git a/crates/engine/src/cmd/color.rs b/crates/engine/src/cmd/color.rs
index d8e3dd75c..3e4dc382b 100644
--- a/crates/engine/src/cmd/color.rs
+++ b/crates/engine/src/cmd/color.rs
@@ -312,7 +312,7 @@ mod tests {
         };
         let shown = |d: &DevelopSettings| lightcraft_pipeline::render(&src, &info, d, &lightcraft_pipeline::RenderRequest::fit(48, 48)).image;
         let shape = MaskShape::Radial { center: Point::new(0.5, 0.5), rx: 0.4, ry: 0.4, angle: 0.0, feather: 10.0, invert: false };
-        let components = vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape }];
+        let components = vec![MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape }];
         let mut d = DevelopSettings { masks: vec![Mask { components, ..Default::default() }], ..Default::default() };
         let (read_before, shown_before) = (read(&d), shown(&d));
         let [_, [lum, chroma, hue]] = read_before;
diff --git a/crates/engine/src/cmd/masks.rs b/crates/engine/src/cmd/masks.rs
index 824eeb755..1a5d6baea 100644
--- a/crates/engine/src/cmd/masks.rs
+++ b/crates/engine/src/cmd/masks.rs
@@ -124,6 +124,7 @@ fn add_sam_subject(s: &mut Session, kind: &str, p: &Value, into: Option<(u32, Ma
     // (not inverted while it waits: an inverted empty component would select the whole photo;
     // the result sets it)
     let waiting = MaskComponent {
+        from_stroke: false,
         name: None,
         op: into.map_or(MaskOp::Add, |(_, op)| op),
         invert: false,
@@ -396,7 +397,7 @@ pub fn specs() -> Vec<CommandSpec> {
                     masks.push(Mask {
                         id: next,
                         name: name.unwrap_or_else(|| format!("Mask {next}")),
-                        components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape }],
+                        components: vec![MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape }],
                         adjust,
                         ..Default::default()
                     });
@@ -437,7 +438,7 @@ pub fn specs() -> Vec<CommandSpec> {
                 let mut comp = 0;
                 let out = masks_edit(s, "mask.addComponent", "Edit Mask", |masks, _| {
                     let i = find(masks, mid, "mask.addComponent")?;
-                    masks[i].components.push(MaskComponent { name: None, op, invert: bool_or(p, "invert", false), shape });
+                    masks[i].components.push(MaskComponent { from_stroke: false, name: None, op, invert: bool_or(p, "invert", false), shape });
                     comp = masks[i].components.len() - 1;
                     Ok(())
                 })?;
@@ -449,7 +450,7 @@ pub fn specs() -> Vec<CommandSpec> {
             "Brush Stroke",
             [],
             None,
-            "{id?: maskId, points: [[x,y],…] normalized, size?: fraction of long edge (0.03), feather?, flow?, density?, erase?: bool, autoMask?: bool, pressure?: [p,…] pen pressure 0..1 per point (scales each dab's size and flow; omitted: full), connect?: bool — start from the last point of the mask's last stroke (⇧-click), size / feather / flow tapering from that stroke's to these, continue?: bool — the stroke being painted, sent again as it grows: it replaces the mask's last stroke, so its effect shows while painting, interaction?: number} → {activeMask, connected, appliedMasks, maxMasks} (as mask.add)",
+            "{id?: maskId, points: [[x,y],…] normalized, size?: fraction of long edge (0.03), feather?, flow?, density?, erase?: bool, autoMask?: bool, pressure?: [p,…] pen pressure 0..1 per point (scales each dab's size and flow; omitted: full), connect?: bool — start from the last point of the mask's last stroke (⇧-click), size / feather / flow tapering from that stroke's to these, continue?: bool — the stroke being painted, sent again as it grows: it replaces the mask's last stroke, so its effect shows while painting, interaction?: number} → {activeMask, connected, appliedMasks, maxMasks} (as mask.add). Goes into the mask's last component when that is a brush; after another shape it starts a new brush (Add to paint, Subtract to erase), so the stroke takes effect where it lands",
             has_active,
             |s, p| {
                 let pts: Vec<Point> = p
@@ -487,42 +488,50 @@ pub fn specs() -> Vec<CommandSpec> {
                         }
                     };
                     let m = &mut masks[i];
-                    if let Some(MaskComponent { shape: MaskShape::Brush { strokes }, .. }) =
-                        m.components.iter_mut().rev().find(|c| matches!(c.shape, MaskShape::Brush { .. }))
-                    {
-                        // the previous stroke's end and its brush values (not its points)
-                        let anchor = strokes.last().filter(|_| connect).and_then(|l| {
-                            Some((
-                                *l.points.last()?,
-                                BrushStroke {
-                                    points: Vec::new(),
-                                    size: l.size,
-                                    feather: l.feather,
-                                    flow: l.flow,
-                                    // the pressure the last dab was painted with, when the stroke recorded any
-                                    pressure: if l.pressure.is_empty() { Vec::new() } else { vec![l.pressure_at(l.points.len().saturating_sub(1))] },
-                                    ..BrushStroke::default()
-                                },
-                            ))
-                        });
-                        match anchor {
-                            Some((from, last)) => {
-                                strokes.extend(connected_strokes(from, &last, stroke));
-                                connected = true;
-                            }
-                            // the stroke being painted, sent again as it grew: it replaces itself
-                            None => match strokes.last_mut() {
+                    // the previous stroke's end and its brush values (not its points), also when this stroke
+                    // starts a brush of its own: the line starts where the last stroke ended
+                    let anchor = m.last_brush_stroke().filter(|_| connect).and_then(|l| {
+                        Some((
+                            *l.points.last()?,
+                            BrushStroke {
+                                points: Vec::new(),
+                                size: l.size,
+                                feather: l.feather,
+                                flow: l.flow,
+                                // the pressure the last dab was painted with, when the stroke recorded any
+                                pressure: if l.pressure.is_empty() { Vec::new() } else { vec![l.pressure_at(l.points.len().saturating_sub(1))] },
+                                ..BrushStroke::default()
+                            },
+                        ))
+                    });
+                    // a stroke takes effect where it lands only in the mask's last component: an erase in a brush
+                    // before a gradient or object leaves them selected. Which brush, and how the stroke is stored
+                    // there: `Mask::brush_for_stroke_mut`, else a new brush past the last component
+                    match (m.brush_for_stroke_mut(stroke.erase, again), anchor) {
+                        (Some((strokes, erase)), Some((from, last))) => {
+                            strokes.extend(connected_strokes(from, &last, BrushStroke { erase, ..stroke }));
+                            connected = true;
+                        }
+                        // the stroke being painted, sent again as it grew: it replaces itself
+                        (Some((strokes, erase)), None) => {
+                            let stroke = BrushStroke { erase, ..stroke };
+                            match strokes.last_mut() {
                                 Some(last) if again => *last = stroke,
                                 _ => strokes.push(stroke),
-                            },
+                            }
+                        }
+                        (None, anchor) => {
+                            let (op, erase, from_stroke) = m.new_stroke_brush(stroke.erase);
+                            let stroke = BrushStroke { erase, ..stroke };
+                            let strokes = match anchor {
+                                Some((from, last)) => {
+                                    connected = true;
+                                    connected_strokes(from, &last, stroke)
+                                }
+                                None => vec![stroke],
+                            };
+                            m.components.push(MaskComponent { from_stroke, name: None, op, invert: false, shape: MaskShape::Brush { strokes } });
                         }
-                    } else {
-                        m.components.push(MaskComponent {
-                            name: None,
-                            op: MaskOp::Add,
-                            invert: false,
-                            shape: MaskShape::Brush { strokes: vec![stroke] },
-                        });
                     }
                     Ok(())
                 })?;
@@ -1107,9 +1116,17 @@ pub fn specs() -> Vec<CommandSpec> {
                     let comps = &mut masks[i].components;
                     let comp = comps.get_mut(k).ok_or_else(|| bad(c, "no such component"))?;
                     match action.as_str() {
-                        "invert" => comp.invert = !comp.invert,
+                        // choosing a brush's inversion or operation makes it the user's: strokes then follow it
+                        // (`Mask::brush_for_stroke_mut`)
+                        "invert" => {
+                            comp.invert = !comp.invert;
+                            comp.from_stroke = false;
+                        }
                         "rename" => comp.name = str_param(p, "name").map(str::trim).filter(|n| !n.is_empty()).map(str::to_string),
-                        "op" => comp.op = op.ok_or_else(|| bad(c, "missing op"))?,
+                        "op" => {
+                            comp.op = op.ok_or_else(|| bad(c, "missing op"))?;
+                            comp.from_stroke = false;
+                        }
                         "duplicate" => {
                             let copy = comp.clone();
                             comps.insert(k + 1, copy);
diff --git a/crates/engine/src/files/tests.rs b/crates/engine/src/files/tests.rs
index ec0c3097d..fc860039a 100644
--- a/crates/engine/src/files/tests.rs
+++ b/crates/engine/src/files/tests.rs
@@ -1980,7 +1980,7 @@ fn dng_sky_matte_drives_the_sky_mask() {
     assert_eq!((img.width, img.height), (8, 16));
     assert!(info.mattes.is_some());
     let sky = Mask {
-        components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape: MaskShape::Sky }],
+        components: vec![MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape: MaskShape::Sky }],
         adjust: LocalAdjustments { exposure: -3.0, ..Default::default() },
         ..Default::default()
     };
diff --git a/crates/engine/src/media/curve_input_tests.rs b/crates/engine/src/media/curve_input_tests.rs
index 7f7d7b526..8226c5d00 100644
--- a/crates/engine/src/media/curve_input_tests.rs
+++ b/crates/engine/src/media/curve_input_tests.rs
@@ -42,7 +42,8 @@ fn an_over_budget_brush_mask_fails_the_curve_input_job() {
     let id = s.active().unwrap();
     // ten far-flung strokes, 640,000 dabs each at 256 px: past the mask's budget of two million
     let far = BrushStroke { points: vec![Point::new(-4000.0, 0.5), Point::new(4000.0, 0.5)], size: 0.05, ..Default::default() };
-    let component = MaskComponent { name: None, op: Default::default(), invert: false, shape: MaskShape::Brush { strokes: vec![far; 10] } };
+    let component =
+        MaskComponent { from_stroke: false, name: None, op: Default::default(), invert: false, shape: MaskShape::Brush { strokes: vec![far; 10] } };
     let mut edit = (*s.develop_of(id).unwrap()).clone();
     edit.masks.push(Mask { visible: true, components: vec![component], ..Default::default() });
     s.set_develop(id, edit, "brush").unwrap();
diff --git a/crates/engine/src/segment.rs b/crates/engine/src/segment.rs
index 116149ec2..25d8ccb4c 100644
--- a/crates/engine/src/segment.rs
+++ b/crates/engine/src/segment.rs
@@ -1330,7 +1330,7 @@ mod tests {
         let mut d = (*s.develop_of(id).unwrap()).clone();
         d.masks.push(Mask {
             id: 5,
-            components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape: waiting() }],
+            components: vec![MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape: waiting() }],
             ..Default::default()
         });
         s.set_develop(id, d, "test").unwrap();
@@ -1355,7 +1355,7 @@ mod tests {
         let mut d = (*s.develop_of(id).unwrap()).clone();
         d.masks.push(Mask {
             id: 5,
-            components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape: waiting() }],
+            components: vec![MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape: waiting() }],
             ..Default::default()
         });
         s.set_develop(id, d, "test").unwrap();
@@ -1374,7 +1374,7 @@ mod tests {
         s.segmenter.background = true;
         let id = s.active().unwrap();
         let waiting = || MaskShape::Object { hint: vec![], exclude: vec![], seg: None, detail: vec![], edge: 0.0 };
-        let comp = |shape| MaskComponent { name: None, op: MaskOp::Add, invert: false, shape };
+        let comp = |shape| MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape };
         let mut d = (*s.develop_of(id).unwrap()).clone();
         let brush = MaskShape::Brush { strokes: vec![] };
         d.masks.push(Mask { id: 4, components: vec![comp(brush.clone()), comp(waiting()), comp(waiting()), comp(waiting())], ..Default::default() });
@@ -1421,7 +1421,7 @@ mod tests {
             let mut d = (*s.develop_of(id).unwrap()).clone();
             d.masks.push(Mask {
                 id: 8,
-                components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape: waiting() }],
+                components: vec![MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape: waiting() }],
                 ..Default::default()
             });
             s.set_develop(id, d, "add").unwrap();
@@ -1452,7 +1452,7 @@ mod tests {
         let mut d = (*s.develop_of(id).unwrap()).clone();
         d.masks.push(Mask {
             id: 6,
-            components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape: waiting }],
+            components: vec![MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape: waiting }],
             ..Default::default()
         });
         s.set_develop(id, d, "test").unwrap();
@@ -1498,7 +1498,7 @@ mod tests {
         let mut d = (*s.develop_of(id).unwrap()).clone();
         d.masks.push(Mask {
             id: 3,
-            components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape: waiting() }],
+            components: vec![MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape: waiting() }],
             ..Default::default()
         });
         s.set_develop(id, d, "test").unwrap();
diff --git a/crates/engine/src/segment/paste/tests.rs b/crates/engine/src/segment/paste/tests.rs
index 91b3e7770..d04a64a85 100644
--- a/crates/engine/src/segment/paste/tests.rs
+++ b/crates/engine/src/segment/paste/tests.rs
@@ -11,12 +11,14 @@ fn settings() -> DevelopSettings {
         name: "People".into(),
         components: vec![
             MaskComponent {
+                from_stroke: false,
                 name: Some("Description".into()),
                 op: MaskOp::Add,
                 invert: false,
                 shape: MaskShape::Prompt { text: "person".into(), seg: Some(source.clone()), detail: vec![source.clone()], edge: 24.0 },
             },
             MaskComponent {
+                from_stroke: false,
                 name: Some("Object".into()),
                 op: MaskOp::Subtract,
                 invert: true,
@@ -29,6 +31,7 @@ fn settings() -> DevelopSettings {
                 },
             },
             MaskComponent {
+                from_stroke: false,
                 name: Some("Manual".into()),
                 op: MaskOp::Intersect,
                 invert: false,
diff --git a/crates/engine/src/sidecar.rs b/crates/engine/src/sidecar.rs
index 53050aa05..c79923193 100644
--- a/crates/engine/src/sidecar.rs
+++ b/crates/engine/src/sidecar.rs
@@ -2568,7 +2568,11 @@ mod tests {
         let samples: Vec<[f64; 3]> = (0..1000).map(|i| [i as f64 / 1000.0, 0.1, -0.1]).collect();
         let mut d = DevelopSettings::default();
         let shape = MaskShape::ColorRange { samples: samples.clone(), refine: 50.0 };
-        d.masks.push(Mask { id: 1, components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape }], ..Default::default() });
+        d.masks.push(Mask {
+            id: 1,
+            components: vec![MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape }],
+            ..Default::default()
+        });
         let xmp = lightcraft_meta::write_xmp(&lightcraft_meta::Metadata::default(), Some(&d.to_json().to_string()));
         let sc = super::parse_sidecar(&xmp, crate::crs::Target::Rendered).unwrap();
         let Some(DevelopPatch::Full(s)) = sc.develop else { panic!("expected full settings") };
diff --git a/crates/engine/src/tests.rs b/crates/engine/src/tests.rs
index e8819992d..e8e3cdbae 100644
--- a/crates/engine/src/tests.rs
+++ b/crates/engine/src/tests.rs
@@ -88,6 +88,7 @@ mod slow_drive;
 #[cfg(not(target_arch = "wasm32"))]
 mod smart_interpretation;
 mod spots;
+mod stroke_routing;
 mod sync;
 mod task_queue;
 mod tracklog;
@@ -3119,7 +3120,13 @@ fn ai_masks_without_the_model_explain_themselves() {
     let mut d = (*s.develop_of(id).unwrap()).clone();
     d.masks.push(lightcraft_develop::Mask {
         id: 1,
-        components: vec![lightcraft_develop::MaskComponent { name: None, op: lightcraft_develop::MaskOp::Add, invert: false, shape }],
+        components: vec![lightcraft_develop::MaskComponent {
+            from_stroke: false,
+            name: None,
+            op: lightcraft_develop::MaskOp::Add,
+            invert: false,
+            shape,
+        }],
         ..Default::default()
     });
     s.set_develop(id, d, "test").unwrap();
diff --git a/crates/engine/src/tests/color.rs b/crates/engine/src/tests/color.rs
index f04754ad6..8da63d7cc 100644
--- a/crates/engine/src/tests/color.rs
+++ b/crates/engine/src/tests/color.rs
@@ -793,6 +793,7 @@ fn masked_sky(hue: f64, saturation: f64, color_sat: f64, exposure: f64) -> Sessi
     let mut d = active_dev(&s);
     let mut mask = Mask::default();
     mask.components.push(MaskComponent {
+        from_stroke: false,
         name: None,
         op: MaskOp::Add,
         invert: false,
diff --git a/crates/engine/src/tests/import.rs b/crates/engine/src/tests/import.rs
index d96bbe791..ba5ff51e8 100644
--- a/crates/engine/src/tests/import.rs
+++ b/crates/engine/src/tests/import.rs
@@ -2828,7 +2828,7 @@ fn smart_previews_keep_the_decoder_facts_offline_edits_need() {
     // an AI mask uses the mattes that came with the file
     let mut sky = DevelopSettings::default();
     sky.masks.push(Mask {
-        components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape: MaskShape::Sky }],
+        components: vec![MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape: MaskShape::Sky }],
         adjust: LocalAdjustments { exposure: 2.0, ..Default::default() },
         ..Default::default()
     });
diff --git a/crates/engine/src/tests/mask_geometry.rs b/crates/engine/src/tests/mask_geometry.rs
index c44d6b6ca..09b6a5d38 100644
--- a/crates/engine/src/tests/mask_geometry.rs
+++ b/crates/engine/src/tests/mask_geometry.rs
@@ -18,6 +18,7 @@ fn radial_at(p: Point) -> Mask {
     Mask {
         id: 1,
         components: vec![MaskComponent {
+            from_stroke: false,
             name: None,
             op: MaskOp::Add,
             invert: false,
@@ -249,6 +250,7 @@ fn a_click_on_an_old_object_mask_goes_onto_the_photo_with_it() {
         id: 1,
         on_photo: false,
         components: vec![MaskComponent {
+            from_stroke: false,
             name: None,
             op: MaskOp::Add,
             invert: false,
@@ -355,6 +357,7 @@ fn old_object_mask() -> (Session, lightcraft_catalog::PhotoId, DevelopSettings,
         id: 1,
         on_photo: false,
         components: vec![MaskComponent {
+            from_stroke: false,
             name: None,
             op: MaskOp::Add,
             invert: false,
diff --git a/crates/engine/src/tests/segment.rs b/crates/engine/src/tests/segment.rs
index 08abdf628..9c5e10e53 100644
--- a/crates/engine/src/tests/segment.rs
+++ b/crates/engine/src/tests/segment.rs
@@ -351,6 +351,7 @@ fn object_clicks_are_capped() {
     d.masks.push(lightcraft_develop::Mask {
         id: 1,
         components: vec![lightcraft_develop::MaskComponent {
+            from_stroke: false,
             name: None,
             op: lightcraft_develop::MaskOp::Add,
             invert: false,
diff --git a/crates/engine/src/tests/stroke_routing.rs b/crates/engine/src/tests/stroke_routing.rs
new file mode 100644
index 000000000..9fcbb180e
--- /dev/null
+++ b/crates/engine/src/tests/stroke_routing.rs
@@ -0,0 +1,180 @@
+//! Where `mask.brushStroke` puts a stroke (issue #6117): a stroke takes effect where it lands, also
+//! when shapes were added after the mask's brush.
+use super::*;
+use lightcraft_develop::{Mask, MaskOp, MaskShape};
+use lightcraft_pipeline::geometry::Frame;
+use lightcraft_pipeline::masks::evaluate_one_without_guide;
+
+const W: usize = 96;
+const H: usize = 64;
+
+fn mask(s: &Session) -> Mask {
+    active_dev(s).masks.first().cloned().expect("a mask")
+}
+
+/// The mask's selection at normalized `(x, y)`, as rendered.
+fn alpha_at(s: &Session, x: f64, y: f64) -> f32 {
+    let d = active_dev(s);
+    let m = d.masks.first().expect("a mask");
+    let frame = Frame::new(W, H, &d, true);
+    let a = evaluate_one_without_guide(m, &frame, W, H, 0.0, None).expect("a mask without image-dependent shapes");
+    a.data[(y * H as f64) as usize * W + (x * W as f64) as usize]
+}
+
+fn stroke(s: &mut Session, x: f64, y: f64, erase: bool) -> Value {
+    s.execute("mask.brushStroke", &json!({"points": [[x, y]], "size": 0.08, "feather": 0, "erase": erase})).unwrap()
+}
+
+/// A brush mask with a spot painted at the top left, then Add → Radial in the middle.
+fn brush_then_radial() -> Session {
+    let mut s = demo();
+    s.execute("mask.add", &json!({"kind": "brush"})).unwrap();
+    stroke(&mut s, 0.15, 0.2, false);
+    s.execute("mask.addComponent", &json!({"op": "add", "kind": "radial", "center": [0.6, 0.5], "rx": 0.3, "ry": 0.3, "feather": 0})).unwrap();
+    s
+}
+
+/// The issue's steps: an erase inside a radial added after the brush unselects the spot; the
+/// painted spot and the rest of the radial stay selected, and undo brings the spot back.
+#[test]
+fn an_erase_over_a_shape_after_the_brush_unselects_where_it_lands() {
+    let mut s = brush_then_radial();
+    assert!(alpha_at(&s, 0.6, 0.5) > 0.9 && alpha_at(&s, 0.15, 0.2) > 0.9);
+    stroke(&mut s, 0.6, 0.5, true);
+    assert!(alpha_at(&s, 0.6, 0.5) < 0.05, "erased spot: {}", alpha_at(&s, 0.6, 0.5));
+    assert!(alpha_at(&s, 0.75, 0.5) > 0.9, "the rest of the radial stays");
+    assert!(alpha_at(&s, 0.15, 0.2) > 0.9, "the painted spot stays");
+    let m = mask(&s);
+    assert_eq!(m.components.len(), 3);
+    let last = m.components.last().unwrap();
+    assert!(last.op == MaskOp::Subtract && last.from_stroke && !last.invert);
+    // the user's brush is untouched by the erase
+    let MaskShape::Brush { strokes } = &m.components[0].shape else { panic!("brush") };
+    assert_eq!(strokes.len(), 1);
+    s.execute("edit.undo", &json!({})).unwrap();
+    assert_eq!(mask(&s).components.len(), 2);
+    assert!(alpha_at(&s, 0.6, 0.5) > 0.9);
+}
+
+/// The same over a gradient, which covers most of the frame.
+#[test]
+fn an_erase_over_a_gradient_after_the_brush_unselects_where_it_lands() {
+    let mut s = demo();
+    s.execute("mask.add", &json!({"kind": "brush"})).unwrap();
+    stroke(&mut s, 0.15, 0.2, false);
+    s.execute("mask.addComponent", &json!({"op": "add", "kind": "linear", "start": [0.0, 0.31], "end": [0.0, 0.3]})).unwrap();
+    assert!(alpha_at(&s, 0.5, 0.7) > 0.9);
+    stroke(&mut s, 0.5, 0.7, true);
+    assert!(alpha_at(&s, 0.5, 0.7) < 0.05);
+    assert!(alpha_at(&s, 0.8, 0.7) > 0.9);
+}
+
+/// Strokes one after another: erases keep unselecting (the second erase does not give back the
+/// first), paint over an erased spot selects it again, and an erase after that unselects again.
+#[test]
+fn strokes_one_after_another_each_take_effect_where_they_land() {
+    let mut s = brush_then_radial();
+    stroke(&mut s, 0.6, 0.5, true);
+    stroke(&mut s, 0.62, 0.5, true);
+    stroke(&mut s, 0.75, 0.5, true);
+    assert_eq!(mask(&s).components.len(), 3, "erases one after another share their brush");
+    for x in [0.6, 0.62, 0.75] {
+        assert!(alpha_at(&s, x, 0.5) < 0.05, "erased at {x}: {}", alpha_at(&s, x, 0.5));
+    }
+    stroke(&mut s, 0.6, 0.5, false);
+    assert!(alpha_at(&s, 0.6, 0.5) > 0.9, "paint selects the erased spot again");
+    assert!(alpha_at(&s, 0.75, 0.5) < 0.05, "the other erase stays");
+    let m = mask(&s);
+    assert_eq!(m.components.len(), 4);
+    assert!(m.components[3].op == MaskOp::Add && m.components[3].from_stroke);
+    stroke(&mut s, 0.6, 0.5, true);
+    assert!(alpha_at(&s, 0.6, 0.5) < 0.05, "erasing after painting unselects again");
+    assert_eq!(mask(&s).components.len(), 5);
+    // paint far from the radial grows the selection as the brush always did
+    stroke(&mut s, 0.1, 0.85, false);
+    assert!(alpha_at(&s, 0.1, 0.85) > 0.9);
+}
+
+/// A stroke sent again as it grows (live painting) stays in the brush it started: one new brush.
+#[test]
+fn a_live_erase_replaces_itself_in_the_brush_it_started() {
+    let mut s = brush_then_radial();
+    s.execute("mask.brushStroke", &json!({"points": [[0.5, 0.5], [0.55, 0.5]], "size": 0.08, "feather": 0, "erase": true})).unwrap();
+    for n in [3, 4] {
+        let pts: Vec<[f64; 2]> = (0..n).map(|i| [0.5 + 0.05 * i as f64, 0.5]).collect();
+        s.execute("mask.brushStroke", &json!({"points": pts, "size": 0.08, "feather": 0, "erase": true, "continue": true})).unwrap();
+    }
+    let m = mask(&s);
+    assert_eq!(m.components.len(), 3);
+    let MaskShape::Brush { strokes } = &m.components[2].shape else { panic!("brush") };
+    assert_eq!(strokes.iter().map(|s| (s.points.len(), s.erase)).collect::<Vec<_>>(), vec![(4, false)]);
+    assert!(alpha_at(&s, 0.65, 0.5) < 0.05);
+}
+
+/// A ⇧-click line starts where the last stroke ended, also when it starts a brush of its own.
+#[test]
+fn a_connected_erase_starts_from_the_last_stroke() {
+    let mut s = brush_then_radial();
+    let r = s.execute("mask.brushStroke", &json!({"points": [[0.6, 0.5]], "size": 0.08, "erase": true, "connect": true})).unwrap();
+    assert_eq!(r["connected"], true);
+    let m = mask(&s);
+    let MaskShape::Brush { strokes } = &m.components[2].shape else { panic!("brush") };
+    assert_eq!(strokes[0].points.first().map(|p| (p.x, p.y)), Some((0.15, 0.2)));
+}
+
+/// A brush the user made and that is the mask's last component is painted as before: an erase is
+/// an erase stroke in it, and paint into a Subtract → Brush subtracts.
+#[test]
+fn a_last_brush_the_user_made_takes_strokes_as_before() {
+    let mut s = demo();
+    s.execute("mask.add", &json!({"kind": "brush"})).unwrap();
+    stroke(&mut s, 0.3, 0.3, false);
+    stroke(&mut s, 0.3, 0.3, true);
+    let m = mask(&s);
+    assert_eq!(m.components.len(), 1);
+    let MaskShape::Brush { strokes } = &m.components[0].shape else { panic!("brush") };
+    assert_eq!(strokes.iter().map(|s| s.erase).collect::<Vec<_>>(), vec![false, true]);
+    assert!(!m.components[0].from_stroke);
+
+    let mut s = brush_then_radial();
+    s.execute("mask.addComponent", &json!({"op": "subtract", "kind": "brush"})).unwrap();
+    stroke(&mut s, 0.6, 0.5, false);
+    assert!(alpha_at(&s, 0.6, 0.5) < 0.05, "painting into the user's Subtract brush subtracts");
+    stroke(&mut s, 0.6, 0.5, true);
+    assert!(alpha_at(&s, 0.6, 0.5) > 0.9, "erasing in it gives the spot back");
+    assert_eq!(mask(&s).components.len(), 3);
+}
+
+/// Picking a stroke's brush's operation makes it the user's: strokes then follow that brush.
+#[test]
+fn choosing_a_stroke_brushs_operation_makes_it_the_users() {
+    let mut s = brush_then_radial();
+    stroke(&mut s, 0.6, 0.5, true);
+    s.execute("mask.component", &json!({"component": 2, "action": "op", "op": "subtract"})).unwrap();
+    assert!(!mask(&s).components[2].from_stroke);
+    stroke(&mut s, 0.6, 0.5, true);
+    assert_eq!(mask(&s).components.len(), 3, "the erase goes into the user's brush");
+    assert!(alpha_at(&s, 0.6, 0.5) > 0.9, "and erases its subtraction there");
+}
+
+/// Saved edits: a mask from before reads and writes as it did, the marker is kept, and it does not
+/// change the render.
+#[test]
+fn saved_edits_keep_their_json_and_their_render() {
+    let mut s = brush_then_radial();
+    let before = serde_json::to_value(mask(&s)).unwrap();
+    assert!(before["components"].as_array().unwrap().iter().all(|c| c.get("from_stroke").is_none()));
+    stroke(&mut s, 0.6, 0.5, true);
+    let m = mask(&s);
+    let json = serde_json::to_value(&m).unwrap();
+    assert_eq!(json["components"][2]["from_stroke"], true);
+    let back: Mask = serde_json::from_value(json).unwrap();
+    assert_eq!(back, m);
+    let mut plain = m.clone();
+    plain.components[2].from_stroke = false;
+    let d = active_dev(&s);
+    let frame = Frame::new(W, H, &d, true);
+    let a = evaluate_one_without_guide(&m, &frame, W, H, 0.0, None).unwrap();
+    let b = evaluate_one_without_guide(&plain, &frame, W, H, 0.0, None).unwrap();
+    assert_eq!(a.data, b.data);
+}
diff --git a/crates/gpu/src/render.rs b/crates/gpu/src/render.rs
index 289a2ebba..c15869027 100644
--- a/crates/gpu/src/render.rs
+++ b/crates/gpu/src/render.rs
@@ -2492,7 +2492,13 @@ mod tests {
                 .enumerate()
                 .map(|(id, strokes)| Mask {
                     id: id as u32,
-                    components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape: MaskShape::Brush { strokes } }],
+                    components: vec![MaskComponent {
+                        from_stroke: false,
+                        name: None,
+                        op: MaskOp::Add,
+                        invert: false,
+                        shape: MaskShape::Brush { strokes },
+                    }],
                     ..Default::default()
                 })
                 .collect(),
@@ -2551,7 +2557,7 @@ mod tests {
             let visible = Mask {
                 id: 1,
                 invert: invert_mask,
-                components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: invert_component, shape }],
+                components: vec![MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: invert_component, shape }],
                 ..Default::default()
             };
             let hidden = Mask { id: 2, visible: false, refine, ..visible.clone() };
@@ -2730,7 +2736,8 @@ mod tests {
         }
 
         let shape = MaskShape::LuminanceRange { lo: 0.2, hi: 0.8, lo_feather: 0.1, hi_feather: 0.1 };
-        let mut mask = Mask { components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape }], ..Mask::default() };
+        let mut mask =
+            Mask { components: vec![MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape }], ..Mask::default() };
         mask.adjust.lens_blur = 50.0;
         let plan = lightcraft_pipeline::plan(&src, &SourceInfo::default(), &s, &RenderRequest::fit(w, h));
         assert!(!lightcraft_pipeline::lens_blur::needs_image(&plan, None), "a fixed focus needs no image");
diff --git a/crates/gpu/tests/fallback.rs b/crates/gpu/tests/fallback.rs
index 78950571b..22d8bbe6d 100644
--- a/crates/gpu/tests/fallback.rs
+++ b/crates/gpu/tests/fallback.rs
@@ -24,6 +24,7 @@ fn masked(s: &mut DevelopSettings, k: usize) {
         s.masks.push(Mask {
             id: i as u32 + 1,
             components: vec![MaskComponent {
+                from_stroke: false,
                 name: None,
                 op: MaskOp::Add,
                 invert: false,
diff --git a/crates/gpu/tests/it/equivalence.rs b/crates/gpu/tests/it/equivalence.rs
index a5abae1fc..880d9adfa 100644
--- a/crates/gpu/tests/it/equivalence.rs
+++ b/crates/gpu/tests/it/equivalence.rs
@@ -506,6 +506,7 @@ fn banded_full_size_render_matches() {
     s.vignette.amount = -30.0;
     s.masks = vec![Mask {
         components: vec![MaskComponent {
+            from_stroke: false,
             name: None,
             op: MaskOp::Add,
             invert: false,
@@ -547,8 +548,11 @@ fn grain_patterns_in_turn_match() {
 fn local_grain(s: &mut DevelopSettings) {
     let radial = MaskShape::Radial { center: Point::new(0.4, 0.6), rx: 0.3, ry: 0.25, angle: 0.0, feather: 50.0, invert: false };
     let linear = MaskShape::Linear { start: Point::new(0.5, 0.0), end: Point::new(0.5, 0.7) };
-    let m =
-        |shape, adjust| Mask { components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape }], adjust, ..Default::default() };
+    let m = |shape, adjust| Mask {
+        components: vec![MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape }],
+        adjust,
+        ..Default::default()
+    };
     use lightcraft_develop::LocalAdjustments as L;
     s.grain.amount = 25.0;
     s.grain.size = 40.0;
@@ -681,6 +685,7 @@ fn cases() -> Vec<(&'static str, Edit)> {
         ("local sharpness", |s| {
             s.masks = vec![Mask {
                 components: vec![MaskComponent {
+                    from_stroke: false,
                     name: None,
                     op: MaskOp::Add,
                     invert: false,
@@ -722,6 +727,7 @@ fn cases() -> Vec<(&'static str, Edit)> {
             s.masks = vec![
                 Mask {
                     components: vec![MaskComponent {
+                        from_stroke: false,
                         name: None,
                         op: MaskOp::Add,
                         invert: false,
@@ -733,12 +739,14 @@ fn cases() -> Vec<(&'static str, Edit)> {
                 Mask {
                     components: vec![
                         MaskComponent {
+                            from_stroke: false,
                             name: None,
                             op: MaskOp::Add,
                             invert: false,
                             shape: MaskShape::Radial { center: Point::new(0.4, 0.6), rx: 0.25, ry: 0.15, angle: 20.0, feather: 60.0, invert: false },
                         },
                         MaskComponent {
+                            from_stroke: false,
                             name: None,
                             op: MaskOp::Intersect,
                             invert: true,
@@ -767,7 +775,13 @@ fn cases() -> Vec<(&'static str, Edit)> {
                 ..Default::default()
             };
             s.masks = vec![Mask {
-                components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape: MaskShape::Brush { strokes: vec![stroke] } }],
+                components: vec![MaskComponent {
+                    from_stroke: false,
+                    name: None,
+                    op: MaskOp::Add,
+                    invert: false,
+                    shape: MaskShape::Brush { strokes: vec![stroke] },
+                }],
                 adjust: lightcraft_develop::LocalAdjustments { exposure: -1.0, ..Default::default() },
                 ..Default::default()
             }];
@@ -784,6 +798,7 @@ fn cases() -> Vec<(&'static str, Edit)> {
             };
             s.masks = vec![Mask {
                 components: vec![MaskComponent {
+                    from_stroke: false,
                     name: None,
                     op: MaskOp::Add,
                     invert: false,
@@ -804,7 +819,13 @@ fn cases() -> Vec<(&'static str, Edit)> {
                 ..Default::default()
             };
             s.masks = vec![Mask {
-                components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape: MaskShape::Brush { strokes: vec![stroke] } }],
+                components: vec![MaskComponent {
+                    from_stroke: false,
+                    name: None,
+                    op: MaskOp::Add,
+                    invert: false,
+                    shape: MaskShape::Brush { strokes: vec![stroke] },
+                }],
                 adjust: lightcraft_develop::LocalAdjustments { exposure: -1.0, ..Default::default() },
                 ..Default::default()
             }];
@@ -819,7 +840,13 @@ fn cases() -> Vec<(&'static str, Edit)> {
                 ..Default::default()
             };
             s.masks = vec![Mask {
-                components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape: MaskShape::Brush { strokes: vec![stroke] } }],
+                components: vec![MaskComponent {
+                    from_stroke: false,
+                    name: None,
+                    op: MaskOp::Add,
+                    invert: false,
+                    shape: MaskShape::Brush { strokes: vec![stroke] },
+                }],
                 adjust: lightcraft_develop::LocalAdjustments { exposure: -1.0, ..Default::default() },
                 ..Default::default()
             }];
@@ -833,7 +860,13 @@ fn cases() -> Vec<(&'static str, Edit)> {
                 ..Default::default()
             };
             s.masks = vec![Mask {
-                components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape: MaskShape::Brush { strokes: vec![stroke] } }],
+                components: vec![MaskComponent {
+                    from_stroke: false,
+                    name: None,
+                    op: MaskOp::Add,
+                    invert: false,
+                    shape: MaskShape::Brush { strokes: vec![stroke] },
+                }],
                 adjust: lightcraft_develop::LocalAdjustments { exposure: -1.0, ..Default::default() },
                 ..Default::default()
             }];
@@ -849,6 +882,7 @@ fn cases() -> Vec<(&'static str, Edit)> {
             s.masks = vec![
                 Mask {
                     components: vec![MaskComponent {
+                        from_stroke: false,
                         name: None,
                         op: MaskOp::Add,
                         invert: false,
@@ -859,6 +893,7 @@ fn cases() -> Vec<(&'static str, Edit)> {
                 },
                 Mask {
                     components: vec![MaskComponent {
+                        from_stroke: false,
                         name: None,
                         op: MaskOp::Add,
                         invert: false,
@@ -869,6 +904,7 @@ fn cases() -> Vec<(&'static str, Edit)> {
                 },
                 Mask {
                     components: vec![MaskComponent {
+                        from_stroke: false,
                         name: None,
                         op: MaskOp::Add,
                         invert: false,
@@ -884,8 +920,9 @@ fn cases() -> Vec<(&'static str, Edit)> {
             s.masks = vec![
                 Mask {
                     components: vec![
-                        MaskComponent { name: None, op: MaskOp::Add, invert: false, shape: MaskShape::Sky },
+                        MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape: MaskShape::Sky },
                         MaskComponent {
+                            from_stroke: false,
                             name: None,
                             op: MaskOp::Subtract,
                             invert: false,
@@ -896,12 +933,18 @@ fn cases() -> Vec<(&'static str, Edit)> {
                     ..Default::default()
                 },
                 Mask {
-                    components: vec![MaskComponent { name: None, op: MaskOp::Intersect, invert: false, shape: MaskShape::Subject }],
+                    components: vec![MaskComponent {
+                        from_stroke: false,
+                        name: None,
+                        op: MaskOp::Intersect,
+                        invert: false,
+                        shape: MaskShape::Subject,
+                    }],
                     adjust: lightcraft_develop::LocalAdjustments { exposure: 0.5, ..Default::default() },
                     ..Default::default()
                 },
                 Mask {
-                    components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: true, shape: MaskShape::Background }],
+                    components: vec![MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: true, shape: MaskShape::Background }],
                     adjust: lightcraft_develop::LocalAdjustments { saturation: -60.0, ..Default::default() },
                     invert: true,
                     ..Default::default()
@@ -912,7 +955,7 @@ fn cases() -> Vec<(&'static str, Edit)> {
             let radial = MaskShape::Radial { center: Point::new(0.4, 0.6), rx: 0.3, ry: 0.25, angle: 0.0, feather: 50.0, invert: false };
             let linear = MaskShape::Linear { start: Point::new(0.5, 0.0), end: Point::new(0.5, 0.7) };
             let m = |shape, adjust| Mask {
-                components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape }],
+                components: vec![MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape }],
                 adjust,
                 ..Default::default()
             };
@@ -948,7 +991,13 @@ fn cases() -> Vec<(&'static str, Edit)> {
                 st(&[(0.5, 0.58)], true, true),
             ];
             s.masks = vec![Mask {
-                components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape: MaskShape::Brush { strokes } }],
+                components: vec![MaskComponent {
+                    from_stroke: false,
+                    name: None,
+                    op: MaskOp::Add,
+                    invert: false,
+                    shape: MaskShape::Brush { strokes },
+                }],
                 adjust: lightcraft_develop::LocalAdjustments { exposure: 1.0, saturation: -50.0, ..Default::default() },
                 ..Default::default()
             }];
@@ -1201,7 +1250,7 @@ fn cached_renders_with_masks_match_uncached() {
     let info = SourceInfo { raw: true, ..Default::default() };
     let cache = StageCache::default();
     let req = RenderRequest::fit(640, 640);
-    let comp = |shape: MaskShape| MaskComponent { name: None, op: MaskOp::Add, invert: false, shape };
+    let comp = |shape: MaskShape| MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape };
     let mask = |id: u32, shape: MaskShape| Mask { id, components: vec![comp(shape)], ..Default::default() };
     let mut s = DevelopSettings::default();
     typical(&mut s);
@@ -1287,6 +1336,7 @@ fn display_exposure_shoulder_matches() {
     let mut s = DevelopSettings { process: Process::V22.version(), ..Default::default() };
     s.masks.push(Mask {
         components: vec![MaskComponent {
+            from_stroke: false,
             name: None,
             op: MaskOp::Add,
             invert: false,
@@ -1305,6 +1355,7 @@ fn display_exposure_shoulder_matches() {
     (s.wb.mode, s.wb.temp) = (WbMode::Custom, 12000.0);
     s.masks.push(Mask {
         components: vec![MaskComponent {
+            from_stroke: false,
             name: None,
             op: MaskOp::Add,
             invert: false,
@@ -1343,6 +1394,7 @@ fn v30_dehaze_matches_cpu() {
 
     let mask = |dehaze| Mask {
         components: vec![MaskComponent {
+            from_stroke: false,
             name: None,
             op: MaskOp::Add,
             invert: false,
@@ -1634,6 +1686,7 @@ fn highlights_shadows_base_matches_on_every_process() {
             check(&format!("{p:?} typical {w}"), &src, &raw, &s, &req);
             s.masks = vec![Mask {
                 components: vec![MaskComponent {
+                    from_stroke: false,
                     name: None,
                     op: MaskOp::Add,
                     invert: false,
@@ -1711,6 +1764,7 @@ fn overlays_match() {
         Mask {
             id: 1,
             components: vec![MaskComponent {
+                from_stroke: false,
                 name: None,
                 op: MaskOp::Add,
                 invert: false,
@@ -1720,13 +1774,20 @@ fn overlays_match() {
         },
         Mask {
             id: 2,
-            components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape: MaskShape::Brush { strokes: vec![stroke] } }],
+            components: vec![MaskComponent {
+                from_stroke: false,
+                name: None,
+                op: MaskOp::Add,
+                invert: false,
+                shape: MaskShape::Brush { strokes: vec![stroke] },
+            }],
             ..Default::default()
         },
         Mask {
             id: 3,
             visible: false,
             components: vec![MaskComponent {
+                from_stroke: false,
                 name: None,
                 op: MaskOp::Add,
                 invert: false,
@@ -1881,7 +1942,7 @@ fn mask_point_color_matches() {
     let radial = |x, rx| MaskShape::Radial { center: Point::new(x, 0.5), rx, ry: 0.4, angle: 0.0, feather: 60.0, invert: false };
     let mask = |id, shape, point_colors| Mask {
         id,
-        components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape }],
+        components: vec![MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape }],
         point_colors,
         ..Default::default()
     };
@@ -2277,6 +2338,7 @@ fn storage_bands_match_the_cpu_and_each_other() {
     s.optics.ca_red = 15.0;
     s.masks = vec![Mask {
         components: vec![MaskComponent {
+            from_stroke: false,
             name: None,
             op: MaskOp::Add,
             invert: false,
@@ -2534,6 +2596,7 @@ fn refine_edges_match() {
         s.masks = vec![
             Mask {
                 components: vec![MaskComponent {
+                    from_stroke: false,
                     name: None,
                     op: MaskOp::Add,
                     invert: false,
@@ -2545,6 +2608,7 @@ fn refine_edges_match() {
             },
             Mask {
                 components: vec![MaskComponent {
+                    from_stroke: false,
                     name: None,
                     op: MaskOp::Add,
                     invert: false,
@@ -2951,6 +3015,7 @@ fn overlapping_geometric_lens_blurs_match_in_both_mask_orders() {
     let mask = |id, x| Mask {
         id,
         components: vec![MaskComponent {
+            from_stroke: false,
             name: None,
             op: MaskOp::Add,
             invert: false,
@@ -2992,7 +3057,8 @@ fn lens_blur_follows_mask_order_in_a_cached_window() {
         max_masks(&p.frame, p.w, p.h)
     };
     let shape = MaskShape::Radial { center: Point::new(0.5, 0.5), rx: 0.2, ry: 0.2, angle: 0.0, feather: 0.0, invert: false };
-    let plain = Mask { components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape }], ..Default::default() };
+    let plain =
+        Mask { components: vec![MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape }], ..Default::default() };
     s.masks = (1..=limit as u32).map(|id| Mask { id, ..plain.clone() }).collect();
     let cache = StageCache::default();
     let draw = |s: &DevelopSettings| {
diff --git a/crates/gpu/tests/it/thumbs_bench.rs b/crates/gpu/tests/it/thumbs_bench.rs
index e3ee63c28..ea03d4d1b 100644
--- a/crates/gpu/tests/it/thumbs_bench.rs
+++ b/crates/gpu/tests/it/thumbs_bench.rs
@@ -23,6 +23,7 @@ fn preset_like() -> DevelopSettings {
     s.grading.shadows.sat = 30.0;
     s.masks = vec![Mask {
         components: vec![MaskComponent {
+            from_stroke: false,
             name: None,
             op: MaskOp::Add,
             invert: false,
diff --git a/crates/gpu/tests/mask_geometry.rs b/crates/gpu/tests/mask_geometry.rs
index c4dfdf842..1c534bb6a 100644
--- a/crates/gpu/tests/mask_geometry.rs
+++ b/crates/gpu/tests/mask_geometry.rs
@@ -34,7 +34,7 @@ fn with_mask(shape: MaskShape) -> DevelopSettings {
     let mut s = DevelopSettings::default();
     s.masks.push(Mask {
         id: 1,
-        components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape }],
+        components: vec![MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape }],
         adjust: LocalAdjustments { exposure: 2.0, ..Default::default() },
         ..Default::default()
     });
diff --git a/crates/pipeline/src/colorops.rs b/crates/pipeline/src/colorops.rs
index f667293ec..46e73ec9b 100644
--- a/crates/pipeline/src/colorops.rs
+++ b/crates/pipeline/src/colorops.rs
@@ -343,6 +343,7 @@ mod tests {
             s.color.saturation = global;
             let mut mask = Mask::default();
             mask.components.push(MaskComponent {
+                from_stroke: false,
                 name: None,
                 op: MaskOp::Add,
                 invert: false,
diff --git a/crates/pipeline/src/curve_input_tests.rs b/crates/pipeline/src/curve_input_tests.rs
index 5cf6c63ab..a3e8675d8 100644
--- a/crates/pipeline/src/curve_input_tests.rs
+++ b/crates/pipeline/src/curve_input_tests.rs
@@ -200,7 +200,7 @@ fn input_uses_the_display_primaries_and_effective_edit() {
 /// A visible brush mask of `strokes`.
 fn brush(strokes: Vec<lightcraft_develop::BrushStroke>) -> lightcraft_develop::Mask {
     use lightcraft_develop::{Mask, MaskComponent, MaskShape};
-    let component = MaskComponent { name: None, op: Default::default(), invert: false, shape: MaskShape::Brush { strokes } };
+    let component = MaskComponent { from_stroke: false, name: None, op: Default::default(), invert: false, shape: MaskShape::Brush { strokes } };
     Mask { visible: true, components: vec![component], ..Default::default() }
 }
 
diff --git a/crates/pipeline/src/finish.rs b/crates/pipeline/src/finish.rs
index 0945b6293..ba531d0c8 100644
--- a/crates/pipeline/src/finish.rs
+++ b/crates/pipeline/src/finish.rs
@@ -1873,9 +1873,10 @@ mod tests {
         let plain = crate::render(&src, &SourceInfo::default(), &settings, &req);
         use lightcraft_develop::{Mask, MaskComponent, MaskShape};
         let shape = MaskShape::Linear { start: lightcraft_geom::Point::new(0.1, 0.5), end: lightcraft_geom::Point::new(0.9, 0.5) };
-        settings
-            .masks
-            .push(Mask { components: vec![MaskComponent { name: None, op: Default::default(), invert: false, shape }], ..Default::default() });
+        settings.masks.push(Mask {
+            components: vec![MaskComponent { from_stroke: false, name: None, op: Default::default(), invert: false, shape }],
+            ..Default::default()
+        });
         let masked = crate::render(&src, &SourceInfo::default(), &settings, &req);
         assert_eq!(plain.image, masked.image);
         let bits = |deep: Option<crate::DeepImage>| match deep.map(|image| image.samples) {
@@ -1926,9 +1927,10 @@ mod tests {
         settings.detail.sharpen_amount = 65.0;
         let mut masked = settings.clone();
         let shape = MaskShape::Linear { start: Point::new(0.1, 0.5), end: Point::new(0.9, 0.5) };
-        masked
-            .masks
-            .push(Mask { components: vec![MaskComponent { name: None, op: Default::default(), invert: false, shape }], ..Default::default() });
+        masked.masks.push(Mask {
+            components: vec![MaskComponent { from_stroke: false, name: None, op: Default::default(), invert: false, shape }],
+            ..Default::default()
+        });
         // a camera curve with a chroma correction, which takes V28's bound in the tone stage
         let knots = std::array::from_fn(|i| [(i + 1) as f32 / 33.0; 2]);
         let curve = crate::tone::CameraTone::new(knots).unwrap().with_chroma([1.3, 1.2, 1.1, 1.0, 0.9, 0.7, 0.5, 0.4]);
@@ -2063,6 +2065,7 @@ mod tests {
         let plain = crate::render(&src, &SourceInfo::default(), &s, &req).image;
         s.masks.push(Mask {
             components: vec![MaskComponent {
+                from_stroke: false,
                 name: None,
                 op: MaskOp::Add,
                 invert: false,
@@ -2086,6 +2089,7 @@ mod tests {
         (s.wb.mode, s.wb.temp) = (WbMode::Custom, 12000.0);
         s.masks.push(Mask {
             components: vec![MaskComponent {
+                from_stroke: false,
                 name: None,
                 op: MaskOp::Add,
                 invert: false,
@@ -2149,6 +2153,7 @@ mod tests {
             let mut s = DevelopSettings { process: p.version(), ..Default::default() };
             s.masks.push(Mask {
                 components: vec![MaskComponent {
+                    from_stroke: false,
                     name: None,
                     op: MaskOp::Add,
                     invert: false,
diff --git a/crates/pipeline/src/lens_blur.rs b/crates/pipeline/src/lens_blur.rs
index a7eea4906..46a1dd084 100644
--- a/crates/pipeline/src/lens_blur.rs
+++ b/crates/pipeline/src/lens_blur.rs
@@ -882,6 +882,7 @@ mod tests {
     fn centre_mask(id: u32, r: f64) -> Mask {
         let mut m = Mask { id, ..Mask::default() };
         m.components.push(MaskComponent {
+            from_stroke: false,
             name: None,
             op: MaskOp::Add,
             invert: false,
@@ -954,7 +955,11 @@ mod tests {
         use crate::{RenderRequest, SourceInfo, StageCache, render, render_cached};
         let src = std::sync::Arc::new(Rgb32f::from_fn(96, 64, |x, y| if (x / 4 + y / 4) % 2 == 0 { [0.6; 3] } else { [0.3; 3] }));
         let shape = MaskShape::LuminanceRange { lo: 0.5, hi: 1.0, lo_feather: 0.1, hi_feather: 0.1 };
-        let range = Mask { id: 7, components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape }], ..Mask::default() };
+        let range = Mask {
+            id: 7,
+            components: vec![MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape }],
+            ..Mask::default()
+        };
         let mut focused = on(60.0);
         focused.lens_blur.focus_mask = Some(7);
         focused.lens_blur.transition = 0.0;
@@ -1253,7 +1258,7 @@ mod tests {
         let mut s = on(100.0);
         let mut m = Mask { id: 9, ..Mask::default() };
         let pending = MaskShape::Object { hint: vec![], exclude: vec![], seg: None, detail: vec![], edge: 0.0 };
-        m.components.push(MaskComponent { name: None, op: MaskOp::Add, invert: false, shape: pending });
+        m.components.push(MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape: pending });
         assert!(awaiting_ai(&m));
         s.masks.push(m);
         s.lens_blur.focus_mask = Some(9);
@@ -1311,6 +1316,7 @@ mod tests {
         // the left half (a linear gradient with a short ramp in the middle)
         let mut m = Mask { id: 2, ..Mask::default() };
         m.components.push(MaskComponent {
+            from_stroke: false,
             name: None,
             op: MaskOp::Add,
             invert: false,
@@ -1353,6 +1359,7 @@ mod tests {
         // the left third selected
         let mut m = Mask { id: 2, ..Mask::default() };
         m.components.push(MaskComponent {
+            from_stroke: false,
             name: None,
             op: MaskOp::Add,
             invert: false,
diff --git a/crates/pipeline/src/mask_space.rs b/crates/pipeline/src/mask_space.rs
index 1fba87c8c..ecd9356e2 100644
--- a/crates/pipeline/src/mask_space.rs
+++ b/crates/pipeline/src/mask_space.rs
@@ -334,7 +334,7 @@ mod tests {
     use lightcraft_develop::{BrushStroke, DevelopSettings, MaskComponent, MaskOp};
 
     fn comp(shape: MaskShape) -> MaskComponent {
-        MaskComponent { name: None, op: MaskOp::Add, invert: false, shape }
+        MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape }
     }
 
     fn mask(shape: MaskShape) -> Mask {
diff --git a/crates/pipeline/src/masks.rs b/crates/pipeline/src/masks.rs
index 6ad354dee..6f807f77b 100644
--- a/crates/pipeline/src/masks.rs
+++ b/crates/pipeline/src/masks.rs
@@ -420,7 +420,7 @@ pub fn alpha_key(m: &Mask, keys: AlphaKeys, ev: f32) -> u64 {
     // each component's op, invert and shape, as `evaluate_one` reads them (not its name)
     components.len().hash(&mut h);
     for c in components {
-        let MaskComponent { name: _, op, invert, shape } = c;
+        let MaskComponent { name: _, from_stroke: _, op, invert, shape } = c;
         (std::mem::discriminant(op), invert).hash(&mut h);
         hash_shape(shape, &mut h);
     }
diff --git a/crates/pipeline/src/masks/tests.rs b/crates/pipeline/src/masks/tests.rs
index 79ea51a77..029c3c6e1 100644
--- a/crates/pipeline/src/masks/tests.rs
+++ b/crates/pipeline/src/masks/tests.rs
@@ -160,6 +160,7 @@ fn refine_edges_on_an_enlarged_ai_mask_neither_halos_nor_tightens() {
     let f = frame(n, n);
     let mask = |refine: f64| Mask {
         components: vec![MaskComponent {
+            from_stroke: false,
             name: None,
             op: MaskOp::Add,
             invert: false,
@@ -224,7 +225,7 @@ fn radial_inside_and_invert() {
     let shape = MaskShape::Radial { center: Point::new(0.5, 0.5), rx: 0.2, ry: 0.2, angle: 0.0, feather: 20.0, invert: false };
     let a = shape_alpha(&shape, &f, 100, 100, &img, &l, 0.0, None);
     assert!(a.get(50, 50) > 0.99 && a.get(5, 5) < 0.01);
-    let m = Mask { components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: true, shape }], ..Default::default() };
+    let m = Mask { components: vec![MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: true, shape }], ..Default::default() };
     let e = evaluate(&[m], &f, 100, 100, &img, &l, 0.0, None);
     assert!(e[0].alpha.get(50, 50) < 0.01);
 }
@@ -414,7 +415,13 @@ fn brush_and_subtract() {
     let stroke = BrushStroke { points: vec![Point::new(0.1, 0.5), Point::new(0.9, 0.5)], size: 0.05, ..Default::default() };
     let erase = BrushStroke { points: vec![Point::new(0.5, 0.5)], size: 0.05, erase: true, feather: 0.0, ..Default::default() };
     let m = Mask {
-        components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape: MaskShape::Brush { strokes: vec![stroke, erase] } }],
+        components: vec![MaskComponent {
+            from_stroke: false,
+            name: None,
+            op: MaskOp::Add,
+            invert: false,
+            shape: MaskShape::Brush { strokes: vec![stroke, erase] },
+        }],
         ..Default::default()
     };
     let e = evaluate(&[m], &f, 200, 100, &img, &l, 0.0, None);
@@ -583,6 +590,7 @@ fn refine_edges_follows_the_photo() {
     let f = Frame::new(w, h, &Default::default(), true);
     let soft = Mask {
         components: vec![MaskComponent {
+            from_stroke: false,
             name: None,
             op: MaskOp::Add,
             invert: false,
@@ -796,7 +804,7 @@ fn evaluate_caps_visible_masks_at_max_masks() {
         Mask {
             id: 100,
             visible: false,
-            components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape: shape.clone() }],
+            components: vec![MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape: shape.clone() }],
             ..Default::default()
         },
         Mask { id: 101, visible: true, components: Vec::new(), ..Default::default() },
@@ -805,7 +813,7 @@ fn evaluate_caps_visible_masks_at_max_masks() {
         masks.push(Mask {
             id,
             visible: true,
-            components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape: shape.clone() }],
+            components: vec![MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape: shape.clone() }],
             ..Default::default()
         });
     }
@@ -826,7 +834,7 @@ fn evaluate_cached_caps_visible_masks_at_max_masks() {
     let masks: Vec<Mask> = (1..=20u32)
         .map(|id| Mask {
             id,
-            components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape: shape.clone() }],
+            components: vec![MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape: shape.clone() }],
             ..Default::default()
         })
         .collect();
@@ -849,7 +857,10 @@ fn intersect_first_component_selects_its_shape() {
     let img = Rgb32f::new(100, 100);
     let l = Plane::new(100, 100);
     let shape = MaskShape::Radial { center: Point::new(0.5, 0.5), rx: 0.2, ry: 0.2, angle: 0.0, feather: 20.0, invert: false };
-    let m = Mask { components: vec![MaskComponent { name: None, op: MaskOp::Intersect, invert: false, shape }], ..Default::default() };
+    let m = Mask {
+        components: vec![MaskComponent { from_stroke: false, name: None, op: MaskOp::Intersect, invert: false, shape }],
+        ..Default::default()
+    };
     let a = evaluate_one(&m, &f, 100, 100, &img, &l, 0.0, None);
     assert!(a.get(50, 50) > 0.99 && a.get(5, 5) < 0.01, "intersect first: {} {}", a.get(50, 50), a.get(5, 5));
 }
@@ -1050,7 +1061,7 @@ fn a_saved_process_keeps_its_brush_look() {
 #[test]
 fn alpha_keys_change_with_every_input_of_the_alpha() {
     let keys = AlphaKeys { geo: 1, image: 2 };
-    let comp = |shape| MaskComponent { name: None, op: MaskOp::Add, invert: false, shape };
+    let comp = |shape| MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape };
     let one = |shape| Mask { components: vec![comp(shape)], ..Default::default() };
     let radial = one(MaskShape::Radial { center: Point::new(0.5, 0.5), rx: 0.3, ry: 0.2, angle: 0.0, feather: 50.0, invert: false });
     let lum = one(MaskShape::LuminanceRange { lo: 0.3, hi: 0.7, lo_feather: 0.1, hi_feather: 0.1 });
@@ -1085,7 +1096,7 @@ fn alpha_keys_change_with_every_input_of_the_alpha() {
         },
         |m| {
             let shape = MaskShape::Linear { start: Point::new(0.0, 0.0), end: Point::new(0.0, 1.0) };
-            m.components.push(MaskComponent { name: None, op: MaskOp::Subtract, invert: false, shape });
+            m.components.push(MaskComponent { from_stroke: false, name: None, op: MaskOp::Subtract, invert: false, shape });
         },
     ];
     for (i, edit) in edits.iter().enumerate() {
diff --git a/crates/pipeline/src/spots.rs b/crates/pipeline/src/spots.rs
index 853086729..c0e2b50d1 100644
--- a/crates/pipeline/src/spots.rs
+++ b/crates/pipeline/src/spots.rs
@@ -1910,7 +1910,13 @@ mod tests {
         let stroke =
             |auto| BrushStroke { points: vec![Point::new(0.30, 0.38), Point::new(0.5, 0.38)], size: 0.01, auto_mask: auto, ..Default::default() };
         let mask = |auto| Mask {
-            components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape: MaskShape::Brush { strokes: vec![stroke(auto)] } }],
+            components: vec![MaskComponent {
+                from_stroke: false,
+                name: None,
+                op: MaskOp::Add,
+                invert: false,
+                shape: MaskShape::Brush { strokes: vec![stroke(auto)] },
+            }],
             ..Default::default()
         };
         let plain = DevelopSettings { masks: vec![mask(false)], ..Default::default() };
diff --git a/crates/pipeline/src/tests.rs b/crates/pipeline/src/tests.rs
index 3ee711c4d..7d86f021e 100644
--- a/crates/pipeline/src/tests.rs
+++ b/crates/pipeline/src/tests.rs
@@ -159,6 +159,7 @@ fn mask_brightens_only_inside() {
     let mut s = DevelopSettings::default();
     s.masks.push(Mask {
         components: vec![MaskComponent {
+            from_stroke: false,
             name: None,
             op: MaskOp::Add,
             invert: false,
@@ -358,7 +359,7 @@ fn stage_cache_does_not_keep_the_mattes_alive() {
     let mut s = typical_edits();
     s.masks.push(Mask {
         id: 1,
-        components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape: MaskShape::Sky }],
+        components: vec![MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape: MaskShape::Sky }],
         ..Default::default()
     });
     let cache = StageCache::default();
@@ -428,7 +429,7 @@ fn drafts_keep_wide_planes_across_a_noise_reduction_change_and_full_renders_do_n
 fn masked_edits() -> DevelopSettings {
     use lightcraft_develop::{BrushStroke, LocalAdjustments, Mask, MaskComponent, MaskOp, MaskShape};
     use lightcraft_geom::Point;
-    let comp = |op: MaskOp, shape: MaskShape| MaskComponent { name: None, op, invert: false, shape };
+    let comp = |op: MaskOp, shape: MaskShape| MaskComponent { from_stroke: false, name: None, op, invert: false, shape };
     let mask = |id: u32, components: Vec<MaskComponent>, refine: f64| Mask {
         id,
         components,
@@ -601,7 +602,7 @@ fn stage_cache_bytes_count_mask_alphas_and_the_chroma_plane() {
     let shape = MaskShape::Radial { center: Point::new(0.5, 0.5), rx: 0.3, ry: 0.3, angle: 0.0, feather: 50.0, invert: false };
     s.masks.push(Mask {
         id: 1,
-        components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape }],
+        components: vec![MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape }],
         adjust: LocalAdjustments { noise: 40.0, ..Default::default() },
         ..Default::default()
     });
@@ -653,6 +654,7 @@ fn color_range_sampling_respects_disabled_sections() {
         s.masks.push(lightcraft_develop::Mask {
             id: 1,
             components: vec![lightcraft_develop::MaskComponent {
+                from_stroke: false,
                 name: None,
                 op: lightcraft_develop::MaskOp::Add,
                 invert: false,
@@ -1595,7 +1597,7 @@ fn overlay_alphas_all_caps_masks_and_reuses_or_evaluates_planes() {
     s.masks.push(Mask {
         id: 100,
         visible: false,
-        components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape: shape.clone() }],
+        components: vec![MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape: shape.clone() }],
         ..Default::default()
     });
     s.masks.push(Mask { id: 101, visible: true, components: Vec::new(), ..Default::default() });
@@ -1603,7 +1605,7 @@ fn overlay_alphas_all_caps_masks_and_reuses_or_evaluates_planes() {
         s.masks.push(Mask {
             id,
             visible: true,
-            components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape: shape.clone() }],
+            components: vec![MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape: shape.clone() }],
             ..Default::default()
         });
     }
diff --git a/crates/pipeline/src/tests_blacks.rs b/crates/pipeline/src/tests_blacks.rs
index cf3595857..c6a7ac715 100644
--- a/crates/pipeline/src/tests_blacks.rs
+++ b/crates/pipeline/src/tests_blacks.rs
@@ -112,6 +112,7 @@ fn v31_blacks_move_raw_shadows_evenly() {
 fn gradient(adjust: lightcraft_develop::LocalAdjustments) -> lightcraft_develop::Mask {
     lightcraft_develop::Mask {
         components: vec![lightcraft_develop::MaskComponent {
+            from_stroke: false,
             name: None,
             op: lightcraft_develop::MaskOp::Add,
             invert: false,
diff --git a/crates/pipeline/src/tests_dehaze_v30.rs b/crates/pipeline/src/tests_dehaze_v30.rs
index 6950658d1..2c640c0cc 100644
--- a/crates/pipeline/src/tests_dehaze_v30.rs
+++ b/crates/pipeline/src/tests_dehaze_v30.rs
@@ -23,6 +23,7 @@ fn shot(src: &Rgb32f, amount: f64, req: &RenderRequest) -> Rgba8 {
 fn gradient(start: f64, end: f64, amount: f64) -> Mask {
     Mask {
         components: vec![MaskComponent {
+            from_stroke: false,
             name: None,
             op: MaskOp::Add,
             invert: false,
diff --git a/crates/pipeline/src/tests_light.rs b/crates/pipeline/src/tests_light.rs
index 9d304e86a..05f8a36a4 100644
--- a/crates/pipeline/src/tests_light.rs
+++ b/crates/pipeline/src/tests_light.rs
@@ -476,6 +476,7 @@ fn section_bypass_and_local_adjustments_keep_v2_behavior() {
     s.disabled_sections.clear();
     s.masks = vec![lightcraft_develop::Mask {
         components: vec![lightcraft_develop::MaskComponent {
+            from_stroke: false,
             name: None,
             op: lightcraft_develop::MaskOp::Add,
             invert: false,
diff --git a/crates/pipeline/src/tests_local.rs b/crates/pipeline/src/tests_local.rs
index 5b4b3c448..da4c2f4a5 100644
--- a/crates/pipeline/src/tests_local.rs
+++ b/crates/pipeline/src/tests_local.rs
@@ -23,7 +23,12 @@ fn noise(x: usize, y: usize, k: u32) -> f32 {
 fn left_mask(adjust: LocalAdjustments) -> DevelopSettings {
     let shape = MaskShape::Linear { start: Point::new(0.45, 0.5), end: Point::new(0.46, 0.5) };
     let mut s = DevelopSettings::default();
-    s.masks.push(Mask { id: 1, components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape }], adjust, ..Default::default() });
+    s.masks.push(Mask {
+        id: 1,
+        components: vec![MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape }],
+        adjust,
+        ..Default::default()
+    });
     s
 }
 
diff --git a/crates/pipeline/src/tests_mask_geometry.rs b/crates/pipeline/src/tests_mask_geometry.rs
index 08b084cf8..fbcedbf19 100644
--- a/crates/pipeline/src/tests_mask_geometry.rs
+++ b/crates/pipeline/src/tests_mask_geometry.rs
@@ -28,7 +28,7 @@ fn with_mask(shape: MaskShape) -> DevelopSettings {
     let mut s = DevelopSettings::default();
     s.masks.push(Mask {
         id: 1,
-        components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape }],
+        components: vec![MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape }],
         adjust: LocalAdjustments { exposure: 2.0, ..Default::default() },
         ..Default::default()
     });
diff --git a/crates/pipeline/src/tests_sharpen.rs b/crates/pipeline/src/tests_sharpen.rs
index 13d725d1c..ff8f70b7e 100644
--- a/crates/pipeline/src/tests_sharpen.rs
+++ b/crates/pipeline/src/tests_sharpen.rs
@@ -233,6 +233,7 @@ fn local_sharpness_uses_the_sharpen_band() {
     let mut s = DevelopSettings {
         masks: vec![Mask {
             components: vec![MaskComponent {
+                from_stroke: false,
                 name: None,
                 op: MaskOp::Add,
                 invert: false,
diff --git a/crates/pipeline/src/tests_window.rs b/crates/pipeline/src/tests_window.rs
index f5f5722dc..a12ee415e 100644
--- a/crates/pipeline/src/tests_window.rs
+++ b/crates/pipeline/src/tests_window.rs
@@ -255,7 +255,7 @@ fn mask_edge_refinement_does_not_depend_on_the_window() {
     let mut s = DevelopSettings::default();
     s.masks.push(Mask {
         id: 1,
-        components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape }],
+        components: vec![MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape }],
         adjust: LocalAdjustments { exposure: 1.5, ..Default::default() },
         refine: 100.0,
         ..Default::default()
@@ -282,7 +282,7 @@ fn a_mask_overlay_window_matches_the_whole_render() {
         let mut s = DevelopSettings::default();
         s.masks.push(Mask {
             id: 3,
-            components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape }],
+            components: vec![MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape }],
             adjust: LocalAdjustments { exposure: 1.0, ..Default::default() },
             refine,
             ..Default::default()
@@ -315,7 +315,7 @@ fn an_all_masks_overlay_window_matches_the_whole_render() {
     for (id, shape, refine) in shapes {
         s.masks.push(Mask {
             id,
-            components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape }],
+            components: vec![MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape }],
             adjust: LocalAdjustments { exposure: 1.0, ..Default::default() },
             refine,
             ..Default::default()
@@ -544,7 +544,7 @@ fn auto_mask_strokes_match_the_whole_render() {
     let strokes = vec![st(&[(0.2, 0.55), (0.5, 0.6), (0.8, 0.5)], true, false), st(&[(0.5, 0.58)], true, true)];
     let s = DevelopSettings {
         masks: vec![Mask {
-            components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape: MaskShape::Brush { strokes } }],
+            components: vec![MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape: MaskShape::Brush { strokes } }],
             adjust: LocalAdjustments { exposure: 1.0, saturation: -50.0, ..Default::default() },
             ..Default::default()
         }],
@@ -569,7 +569,7 @@ fn lens_blur_window_matches(depth: OutputDepth) {
     let mut s = DevelopSettings {
         masks: vec![Mask {
             id: 4,
-            components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape: radial }],
+            components: vec![MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape: radial }],
             ..Default::default()
         }],
         ..Default::default()
diff --git a/crates/pipeline/src/visualize.rs b/crates/pipeline/src/visualize.rs
index 1f5dab509..58991ac6d 100644
--- a/crates/pipeline/src/visualize.rs
+++ b/crates/pipeline/src/visualize.rs
@@ -779,7 +779,11 @@ mod tests {
         let info = SourceInfo::default();
         let shape = MaskShape::Radial { center: Point::new(0.25, 0.5), rx: 0.15, ry: 0.15, angle: 0.0, feather: 10.0, invert: false };
         let mut s = DevelopSettings::default();
-        s.masks.push(Mask { id: 7, components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape }], ..Default::default() });
+        s.masks.push(Mask {
+            id: 7,
+            components: vec![MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape }],
+            ..Default::default()
+        });
         let plain = render(&src, &info, &s, &RenderRequest::fit(80, 40)).image;
         let shot = |s: &DevelopSettings, view: MaskView| {
             let o = Overlay::Mask { id: 7, view, color: [255, 0, 0], opacity: 100 };
@@ -1065,13 +1069,13 @@ mod tests {
         s.masks.push(Mask {
             id: 1,
             visible: true,
-            components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape: left }],
+            components: vec![MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape: left }],
             ..Default::default()
         });
         s.masks.push(Mask {
             id: 2,
             visible: true,
-            components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape: right }],
+            components: vec![MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape: right }],
             ..Default::default()
         });
         let o = Overlay::AllMasks { view: MaskView::WhiteOnBlack, color: [255, 0, 0], opacity: 100 };
diff --git a/crates/ui-egui/examples/thumb_request_bench.rs b/crates/ui-egui/examples/thumb_request_bench.rs
index f827aaab9..d4977411e 100644
--- a/crates/ui-egui/examples/thumb_request_bench.rs
+++ b/crates/ui-egui/examples/thumb_request_bench.rs
@@ -78,7 +78,13 @@ fn settings(points: usize) -> DevelopSettings {
             ..Default::default()
         };
         s.masks.push(Mask {
-            components: vec![MaskComponent { name: None, op: Default::default(), invert: false, shape: MaskShape::Brush { strokes: vec![stroke] } }],
+            components: vec![MaskComponent {
+                from_stroke: false,
+                name: None,
+                op: Default::default(),
+                invert: false,
+                shape: MaskShape::Brush { strokes: vec![stroke] },
+            }],
             ..Default::default()
         });
     }
diff --git a/crates/ui-egui/src/tests/curve.rs b/crates/ui-egui/src/tests/curve.rs
index 6d4b95a8c..c92c34725 100644
--- a/crates/ui-egui/src/tests/curve.rs
+++ b/crates/ui-egui/src/tests/curve.rs
@@ -834,7 +834,8 @@ fn an_over_budget_brush_mask_leaves_the_input_histogram_unavailable() {
         size: 0.05,
         ..Default::default()
     };
-    let component = MaskComponent { name: None, op: Default::default(), invert: false, shape: MaskShape::Brush { strokes: vec![far; 10] } };
+    let component =
+        MaskComponent { from_stroke: false, name: None, op: Default::default(), invert: false, shape: MaskShape::Brush { strokes: vec![far; 10] } };
     let mut edit = (*h.app.session.develop_of(PhotoId(1)).unwrap()).clone();
     edit.masks.push(Mask { visible: true, components: vec![component], ..Default::default() });
     h.app.session.set_develop(PhotoId(1), edit, "brush").unwrap();
diff --git a/crates/ui-egui/src/tests/masking.rs b/crates/ui-egui/src/tests/masking.rs
index 0ef55800d..5001201ec 100644
--- a/crates/ui-egui/src/tests/masking.rs
+++ b/crates/ui-egui/src/tests/masking.rs
@@ -4254,12 +4254,12 @@ fn the_sky_button_shows_the_legacy_notice_long_enough_to_read() {
 fn sam_sky_component_rows_read_sky_like_legacy_ones() {
     use crate::panels::masking::component_label;
     use lightcraft_develop::{MaskComponent, MaskOp};
-    let comp = |shape| MaskComponent { name: None, op: MaskOp::Add, invert: false, shape };
+    let comp = |shape| MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape };
     let prompt = |text: &str| MaskShape::Prompt { text: text.into(), seg: None, detail: vec![], edge: 0.0 };
     assert_eq!(component_label(&comp(MaskShape::Sky)), "Sky");
     assert_eq!(component_label(&comp(prompt("sky"))), "Sky");
     assert_eq!(component_label(&comp(prompt("red car"))), "“red car”");
-    let named = MaskComponent { name: Some("Clouds".into()), ..comp(prompt("sky")) };
+    let named = MaskComponent { from_stroke: false, name: Some("Clouds".into()), ..comp(prompt("sky")) };
     assert_eq!(component_label(&named), "Clouds");
 }
 
@@ -4490,7 +4490,7 @@ fn a_mask_hidden_with_o_stays_hidden_after_o_shows_another() {
 fn the_all_masks_overlay_waits_for_an_ai_selection() {
     use lightcraft_develop::{Mask, MaskComponent, MaskOp, MaskShape};
     use lightcraft_geom::Point;
-    let component = |shape| MaskComponent { name: None, op: MaskOp::Add, invert: false, shape };
+    let component = |shape| MaskComponent { from_stroke: false, name: None, op: MaskOp::Add, invert: false, shape };
     let linear = component(MaskShape::Linear { start: Point::new(0.5, 0.2), end: Point::new(0.5, 0.7) });
     let mut d = lightcraft_develop::DevelopSettings::default();
     d.masks.push(Mask { id: 1, components: vec![linear], visible: true, ..Default::default() });
@@ -4980,6 +4980,7 @@ fn legacy_subject_says_so_once_per_session() {
 fn a_sam_subject_reads_subject_and_inverted_background() {
     use lightcraft_develop::{MaskComponent, MaskOp};
     let c = |invert| MaskComponent {
+        from_stroke: false,
         name: None,
         op: MaskOp::Add,
         invert,
diff --git a/crates/ui-egui/src/tests/paste_feedback.rs b/crates/ui-egui/src/tests/paste_feedback.rs
index d0baaf429..685748ebe 100644
--- a/crates/ui-egui/src/tests/paste_feedback.rs
+++ b/crates/ui-egui/src/tests/paste_feedback.rs
@@ -31,6 +31,7 @@ impl Fixture {
             name: "Cached source sky".into(),
             on_photo: true,
             components: vec![MaskComponent {
+                from_stroke: false,
                 name: None,
                 op: MaskOp::Add,
                 invert: false,
diff --git a/docs/control-protocol.md b/docs/control-protocol.md
index da03195f2..d4401350c 100644
--- a/docs/control-protocol.md
+++ b/docs/control-protocol.md
@@ -301,6 +301,14 @@ painting on the current mask. `{"new": true}` creates a separate brush mask; `{"
 `{"op": "subtract"}` appends a brush component to the selected mask. Creating either starts in
 paint mode with the overlay visible. Brush Erase (or Alt while painting) removes strokes' coverage
 within that brush component; it is distinct from subtracting the component from the whole mask.
+`mask.brushStroke` paints into the mask's last component when that is a brush. When a gradient, object or other
+shape was added after the last brush, a stroke there could not take effect where it lands (an erase in the earlier
+brush would leave the shape selected), so the stroke starts a new brush after it: a paint stroke an Add brush, an
+erase a Subtract brush painted with the stroke, so the erased spot becomes unselected. Such a brush, started by a
+stroke rather than made by you, takes only strokes that mean the same while it is the last component: later erases
+go into the Subtract one, and a paint stroke after them starts an Add brush, so painting over an erased spot selects
+it again. Picking its operation or inverting it (`mask.component`) makes it yours. A brush you made is painted as it
+always was: a stroke into a Subtract brush subtracts, and an erase there gives the spot back.
 `tool.linear` and `tool.radial` place a gradient at once and reply with `mask.add`'s result (`activeMask`), as
 before. With `{"draw": true}` they instead pick the gradient for drawing, as a click on its tile in Create New
 Mask does: nothing is made until a drag on the photo draws it (from the press to the release), and `{"draw": true,
diff --git a/docs/whats-new.md b/docs/whats-new.md
index 0eeaafb93..7a2701039 100644
--- a/docs/whats-new.md
+++ b/docs/whats-new.md
@@ -2,6 +2,13 @@
 
 ## Unreleased
 
+### Brush strokes take effect where they land after other mask shapes
+- Erasing over a gradient, radial or object you added to a mask after its brush now unselects the spot. Before, the
+  erase went into the earlier brush and could only remove that brush's own paint, so nothing changed (#6117).
+- Such a stroke starts a brush of its own after the last shape: a Subtract brush for an erase, an Add brush for
+  paint, shown in the Masking panel's component list. Erases one after another share it, and painting over an erased
+  spot selects it again. A brush you added yourself is painted as before. Existing edits look the same.
+
 ### Move Files to Trash in the app
 - On macOS and other Unix systems, choose **Photo ▸ Move Files to Trash…** or use a photo's grid menu. The app asks
   first, then moves the files and their unshared XMP sidecars in the background. ✕ on the activity row stops after
```
