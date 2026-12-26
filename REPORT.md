# 6954: undo told a mask edit in place by its label

Branch: claude/6954-fix
Head: e1beb9119567d759913ef4791a2b886d8a519421
Base: storytold/lightcraft main 47d9fef1ba0863ad34ed246e7f08b36e9cc82767 (one commit on top)

## Root cause
After Undo/Redo the Masking panel keeps the Color Range eyedropper on its component without the identity check when the step "edits masks in place". That was decided by the step's label (`IN_PLACE.contains(&s.label)`, crates/ui-egui/src/panels/masking.rs, `edits_masks_in_place`). Labels are caller-chosen in two places: `develop.merge` (`edit_label`, crates/engine/src/cmd/develop.rs ~2237) and `develop.beginInteraction` (its label becomes the label of the drag's single step at `end_interaction`). So a merge or a drag named "Edit Mask" that put another range of the same length in place of the armed one kept the eyedropper armed after Undo, and the next click sampled into the restored range. Deeper: the undo entry recorded nothing about what produced it, so the label was the only thing the panel could read; the fix records it.

Reachable through: automation (engine.execute / control channel / MCP `develop.merge` with `label`), any script beginning an interaction with a mask-edit label and previewing a non-mask edit, and the GUI only indirectly (the GUI itself uses mask commands).

## What changed
- crates/engine/src/lib.rs: `UndoEntry` gets `masks_in_place` (pub(crate)) and a public reader `edits_masks_in_place()`. It is set in `commit_op` from a session flag that only `Session::set_develop_of_masks` turns on; undo, redo and a partly applied step carry it; `merge_undo` keeps it only when every folded step had it. `Interaction` gets `masks_in_place` (starts true; any preview not made through `set_develop_of_masks` clears it); `end_interaction` commits the drag's step with that value, whatever ended the drag.
- crates/engine/src/cmd/masks.rs (`masks_edit`, every mask.* component/mask edit) and crates/engine/src/segment.rs (Object/Subject background fill) commit through `set_develop_of_masks`.
- crates/ui-egui/src/panels/masking.rs: the label list is gone; undo/redo read `UndoEntry::edits_masks_in_place`.
- Test literals of `UndoEntry` (engine tests persist.rs, filesystem_history.rs; ui-egui red_eye_controls_flow_tests.rs Debug string) gain the new field.

Behaviour note: steps of mask commands not in the old list (Brush, Add/Delete/Rename/Invert/Reorder Mask, Mask Point Color, Refine Edges, Mask Adjustment) now count as in place on undo too, matching what the panel already did for those commands when they ran (`id.starts_with("mask.")`). The mask-level ones don't change components, so the eyedropper behaves as before for them. `mask.applyEffect` (adjustments only, its own set_develop) is not marked, as before.

Small overlap with the open 6866 work: none on a branch yet (claude/report-6866 made no code change). If it later adds an `UndoEntry` field, the struct literals will need one more line each.

## Tests
New: `tests::masking::an_undo_is_told_a_mask_edit_by_what_made_it_not_by_its_label` (crates/ui-egui/src/tests/masking.rs). It covers a merge labelled "Edit Mask", the same merge inside a drag labelled "Edit Mask" (eyedropper must be put down after Undo), and a drag labelled "Drag" of only `mask.update` (eyedropper stays on undo and redo).
Run with the panel change reverted: FAILED at masking.rs:3726 (the merge case kept the eyedropper armed). With the fix: passes. (The "Drag" part also fails without the fix, by reading.)

## Checks
Ran (RUST_TEST_THREADS=2):
- cargo fmt --all
- cargo clippy -p lightcraft-engine -p lightcraft-ui-egui --all-targets -D warnings: engine clean; ui-egui lib clean; ui-egui lib test has only the 20 known drop_non_drop errors in untouched test files.
- cargo test -p lightcraft-engine --lib: 4130 passed, 0 failed, 12 ignored.
- cargo test -p lightcraft-ui-egui --lib filtered to tests::masking, panels::mask, red_eye, history, undo: 398 passed, 0 failed, 2 ignored. Also the color_range filter: 19 passed.
- cargo xtask wasm: passed.
Not run: full ui-egui suite (runs out of memory here), cargo xtask ci / ci --quick, engine integration tests, MCP e2e.

## Follow-ups
- crates/engine/src/lib.rs:2286 `redo_is_relink` also judges a step by label: a `develop.merge` labelled "Relink Photo" makes the next Redo clear the recipe cache of the library (crates/ui-egui/src/app.rs:660). Harmless (a cache), but the same pattern.
- `develop.beginInteraction` lets a caller name the drag's step anything; History shows that name. Not a bug by itself, noted for consistency with `edit_label`'s "Import" refusal (crates/engine/src/cmd/develop.rs ~2237), which `beginInteraction` does not apply.

## Draft PR
Title: Tell a mask edit in place by what made the undo step, not by its label

Body:
Fixes #6954

After Undo or Redo, the Masking panel keeps the Color Range eyedropper on its component when the step was an edit of the masks in place. It decided that from the step's label, and `develop.merge` and `develop.beginInteraction` let the caller choose the label. A merge called "Edit Mask" that put another range of the same length in place of the armed one therefore kept the eyedropper armed after Undo, and the next click sampled into the restored range.

Each undo step now records whether every edit in it came from a mask command or a mask's background fill. A drag counts when every edit it previewed did. Undo, redo and partly applied steps carry it, and folded steps keep it only when all of them had it. The panel reads that instead of a list of labels, so a drag of mask edits keeps the eyedropper whatever it is called, and a merge or drag of other edits never does.

Steps of mask commands that were not in the old label list (brush strokes, mask-level add, delete, rename, invert and reorder) now count too, which matches how the panel already treats those commands when they run.

Tests: a new headless test covers a merge and a drag labelled "Edit Mask" (the eyedropper is put down after Undo) and a drag with another name made only of mask edits (the eyedropper stays on Undo and Redo). It fails without the change.

Checks run: cargo fmt; clippy -D warnings on lightcraft-engine (all targets) and lightcraft-ui-egui (lib; its test target has only the existing drop_non_drop errors in files this change doesn't touch); lightcraft-engine lib tests; lightcraft-ui-egui lib tests filtered to masking, mask panels, red eye, history and undo; cargo xtask wasm. Not run: the full lightcraft-ui-egui suite and cargo xtask ci.

## Diff
```diff
diff --git a/crates/engine/src/cmd/masks.rs b/crates/engine/src/cmd/masks.rs
index 824eeb755..fd95b312e 100644
--- a/crates/engine/src/cmd/masks.rs
+++ b/crates/engine/src/cmd/masks.rs
@@ -264,7 +264,7 @@ fn masks_edit(s: &mut Session, c: &str, label: &str, f: impl FnOnce(&mut Vec<Mas
     let focus = d.lens_blur.focus_mask.filter(|f| d.masks.iter().any(|m| m.id == *f));
     f(&mut d.masks, &mut active)?;
     d.lens_blur.focus_mask = focus.filter(|f| d.masks.iter().any(|m| m.id == *f));
-    s.set_develop(id, d, label)?;
+    s.set_develop_of_masks(id, d, label)?;
     s.active_mask = active;
     // (a deleted mask's Find Subject request must not fill a later mask that takes its id)
     s.forget_stale_subject_requests();
diff --git a/crates/engine/src/lib.rs b/crates/engine/src/lib.rs
index 13b44e0c4..a8a8fc04c 100644
--- a/crates/engine/src/lib.rs
+++ b/crates/engine/src/lib.rs
@@ -340,6 +340,17 @@ pub struct UndoEntry {
     /// The step brought in what a photo's file says beside a sidecar that was never read (Locate Missing File):
     /// undoing or redoing it writes no sidecar either ([`Session::skip_auto_write`]).
     pub(crate) leave_sidecars: bool,
+    /// Every edit in the step was made by a mask command or a mask's background fill ([`Session::set_develop_of_masks`]):
+    /// it changed the masks that were there, and taking it back or doing it again changes them where they are. Told by
+    /// what made the step, never by its label, which a caller can choose (issue #6954).
+    pub(crate) masks_in_place: bool,
+}
+
+impl UndoEntry {
+    /// The step edits the masks that are there, in place ([`UndoEntry::masks_in_place`]).
+    pub fn edits_masks_in_place(&self) -> bool {
+        self.masks_in_place
+    }
 }
 
 /// An undo or redo step's label, with what could not be done about its files.
@@ -550,6 +561,8 @@ pub struct Interaction {
     /// `requested_wb` holds Auto numbers an edit worked out or a merge set ([`AutoWb::Numbers`]): the end stores them
     /// as they are, where an Auto request is worked out on the pixels.
     pub numbers_wb: bool,
+    /// Every edit previewed in the interaction was a mask edit ([`Session::set_develop_of_masks`]): its step is one too.
+    pub masks_in_place: bool,
 }
 
 /// Whether `op` sets photo `id`'s develop settings, itself or inside a batch.
@@ -841,6 +854,8 @@ pub struct Session {
     /// The file work of a Trash step that Undo or Redo left to the caller.
     trash_history_files: Option<trash_job::HistoryFiles>,
     depth: u32,
+    /// Set while [`Session::set_develop_of_masks`] commits: the step it makes edits masks in place.
+    editing_masks: bool,
     /// [`Session::start_waiting`] is starting tasks (the commands it runs don't start more themselves).
     starting_waiting: bool,
     /// Selected mask (Masking panel), by mask id.
@@ -1119,6 +1134,7 @@ impl Session {
             clock: Box::new(|| "2026-09-30T12:00:00".to_string()),
             trash: std::sync::Arc::new(trash::SystemBin),
             depth: 0,
+            editing_masks: false,
             starting_waiting: false,
             active_mask: None,
             segmenter: segment::Segmenter::default(),
@@ -1532,6 +1548,7 @@ impl Session {
             sort: None,
             preserve_faces,
             leave_sidecars: false,
+            masks_in_place: self.editing_masks,
         });
         self.commits = self.commits.wrapping_add(1);
         if self.undo.len() > UNDO_LIMIT {
@@ -1913,6 +1930,7 @@ impl Session {
         if folded.is_empty() {
             return;
         }
+        let masks_in_place = folded.iter().all(|e| e.masks_in_place);
         let Some(stem_shares) = self.merged_stem_shares(&rename::RealFs, &folded) else { return };
         let tail = self.undo.split_off(self.undo.len() - n);
         let (kept, folded): (Vec<_>, Vec<_>) = tail.into_iter().partition(apart);
@@ -1929,6 +1947,7 @@ impl Session {
             sort: None,
             preserve_faces: None,
             leave_sidecars,
+            masks_in_place,
         };
         if below {
             self.undo.extend(kept);
@@ -2223,6 +2242,7 @@ impl Session {
             sort,
             preserve_faces: e.preserve_faces.clone(),
             leave_sidecars: e.leave_sidecars,
+            masks_in_place: e.masks_in_place,
         });
         Ok(noted(e.label, note))
     }
@@ -2258,6 +2278,7 @@ impl Session {
             sort: None,
             preserve_faces: e.preserve_faces.clone(),
             leave_sidecars: e.leave_sidecars,
+            masks_in_place: e.masks_in_place,
         })
     }
 
@@ -2365,6 +2386,7 @@ impl Session {
             sort,
             preserve_faces: e.preserve_faces.clone(),
             leave_sidecars: e.leave_sidecars,
+            masks_in_place: e.masks_in_place,
         });
         Ok(noted(e.label, note))
     }
@@ -2576,6 +2598,15 @@ impl Session {
         self.set_develop_with(id, settings, label, AutoWb::Refresh)
     }
 
+    /// [`Session::set_develop`] for an edit of the photo's masks by a mask command or a mask's background fill: its undo
+    /// step, or the interaction it is a preview in, edits the masks in place ([`UndoEntry::masks_in_place`]).
+    pub(crate) fn set_develop_of_masks(&mut self, id: PhotoId, settings: DevelopSettings, label: &str) -> Result<()> {
+        let editing_masks = std::mem::replace(&mut self.editing_masks, true);
+        let r = self.set_develop(id, settings, label);
+        self.editing_masks = editing_masks;
+        r
+    }
+
     /// [`Session::set_develop`] for settings that bring their own white balance (a version restore).
     pub(crate) fn set_develop_keeping_wb(&mut self, id: PhotoId, settings: DevelopSettings, label: &str) -> Result<()> {
         self.set_develop_with(id, settings, label, AutoWb::Keep)
@@ -2653,6 +2684,7 @@ impl Session {
             let settings = Arc::new(shown);
             if let Some(i) = &mut self.interaction {
                 i.crop_edited |= crop_edited;
+                i.masks_in_place &= self.editing_masks;
                 // an Auto request that the preview shows as itself has nothing left to work out
                 i.auto_unresolved &= settings.wb != i.requested_wb;
             }
@@ -3148,6 +3180,7 @@ impl Session {
             deferred_sidecar: false,
             crop_edited: false,
             superseded: None,
+            masks_in_place: true,
         });
         Ok(())
     }
@@ -3212,12 +3245,16 @@ impl Session {
         // out on the final positive there (or keeps the start's and says so), one that didn't keeps the requested white
         // balance: Auto Sync reads a white balance change off this commit.
         self.apply_silent(Op::SetDevelop { id: i.photo, settings: start.clone(), label: i.label.clone(), edited: start_edited })?;
-        // numbers a merge set on an Auto photo are stored as they are, as the same merge does outside a drag
-        if i.numbers_wb && cmd::converts_alike(&start, &last) {
-            self.set_develop_with_wb_numbers(i.photo, last, &i.label)?;
+        // numbers a merge set on an Auto photo are stored as they are, as the same merge does outside a drag; the step
+        // edits masks in place when every edit of the drag did, whatever ended it
+        let editing_masks = std::mem::replace(&mut self.editing_masks, i.masks_in_place);
+        let committed = if i.numbers_wb && cmd::converts_alike(&start, &last) {
+            self.set_develop_with_wb_numbers(i.photo, last, &i.label)
         } else {
-            self.set_develop(i.photo, last, &i.label)?;
-        }
+            self.set_develop(i.photo, last, &i.label)
+        };
+        self.editing_masks = editing_masks;
+        committed?;
         if let Some(image) = failed.and_then(|image| image.upgrade()) {
             self.media.remember_unmeasurable(i.photo, &image, frame);
         }
diff --git a/crates/engine/src/segment.rs b/crates/engine/src/segment.rs
index 116149ec2..55af95994 100644
--- a/crates/engine/src/segment.rs
+++ b/crates/engine/src/segment.rs
@@ -993,7 +993,7 @@ impl Session {
                 if let Some(invert) = fill.and_then(|f| f.invert) {
                     c.invert = invert;
                 }
-                match self.set_develop(photo, d, "Object Mask") {
+                match self.set_develop_of_masks(photo, d, "Object Mask") {
                     Ok(()) => {
                         polled.changed = true;
                         // (a Subject's selection is not refined by a zoomed-in pass, which would ask for people again)
diff --git a/crates/engine/src/tests/filesystem_history.rs b/crates/engine/src/tests/filesystem_history.rs
index bfeea434b..8ab2d0a0a 100644
--- a/crates/engine/src/tests/filesystem_history.rs
+++ b/crates/engine/src/tests/filesystem_history.rs
@@ -595,6 +595,7 @@ fn a_partly_applied_step_whose_files_cannot_be_moved_back_keeps_what_is_left_of_
             sort: None,
             preserve_faces: None,
             leave_sidecars: false,
+            masks_in_place: false,
         };
         if redo {
             s.redo.push(entry);
@@ -655,6 +656,7 @@ fn what_is_left_of_a_rollback_moves_no_file_that_is_already_back() {
             sort: None,
             preserve_faces: None,
             leave_sidecars: false,
+            masks_in_place: false,
         };
         if redo {
             s.redo.push(entry);
@@ -766,6 +768,7 @@ fn three_photos_whose_old_names_are_empty(redo: bool, through_rename: bool) {
             sort: None,
             preserve_faces: None,
             leave_sidecars: false,
+            masks_in_place: false,
         };
         if redo {
             s.redo.push(entry);
@@ -887,6 +890,7 @@ fn partial_rollback_follows_a_stranded_original_and_recovers_it() {
                 sort: None,
                 preserve_faces: None,
                 leave_sidecars: false,
+                masks_in_place: false,
             };
             if command == "undo" {
                 s.undo.push(entry);
@@ -941,6 +945,7 @@ fn refused_catalog_rename_with_stranded_file_can_be_undone() {
                 sort: None,
                 preserve_faces: None,
                 leave_sidecars: false,
+                masks_in_place: false,
             };
             if command == "undo" {
                 s.undo.push(entry)
diff --git a/crates/engine/src/tests/persist.rs b/crates/engine/src/tests/persist.rs
index 3a1cabbdd..196b2f51b 100644
--- a/crates/engine/src/tests/persist.rs
+++ b/crates/engine/src/tests/persist.rs
@@ -1279,6 +1279,7 @@ fn an_undo_step_that_cannot_be_rolled_back_whole_is_journaled_and_can_be_taken_b
         sort: None,
         preserve_faces: None,
         leave_sidecars: false,
+        masks_in_place: false,
     });
     let (undo_len, redo_len) = (s.undo.len(), s.redo.len());
 
@@ -1350,6 +1351,7 @@ fn a_partly_applied_undo_step_keeps_its_retry_inverses() {
         sort: None,
         preserve_faces: None,
         leave_sidecars: false,
+        masks_in_place: false,
     });
     assert!(s.execute("edit.undo", &json!({})).is_err());
     let Some(Op::Batch { ops }) = s.redo.last().map(|r| r.op.clone()) else { panic!("the step that takes it back is a batch") };
diff --git a/crates/ui-egui/src/panels/masking.rs b/crates/ui-egui/src/panels/masking.rs
index 0c43708d3..39a771968 100644
--- a/crates/ui-egui/src/panels/masking.rs
+++ b/crates/ui-egui/src/panels/masking.rs
@@ -2400,26 +2400,15 @@ pub(crate) fn color_range_target_after(app: &mut LightcraftApp, id: &str, params
 }
 
 /// Command `id`, or the step it took back or did again, changes the masks that are there. Any other (a paste, a History
-/// step, a preset, or no `id`: what the background finished) can put others in their place under the same ids.
+/// step, a preset, or no `id`: what the background finished) can put others in their place under the same ids. A step
+/// says what made it ([`lightcraft_engine::UndoEntry::edits_masks_in_place`]), not its label: `develop.merge` takes any.
 fn edits_masks_in_place(app: &LightcraftApp, id: &str) -> bool {
     let step = match id {
         "edit.undo" => app.session.redo.last(),
         "edit.redo" => app.session.undo.last(),
         _ => return id.starts_with("mask.") || id == "develop.cancelInteraction",
     };
-    // (the labels of the edits of a mask's components)
-    const IN_PLACE: [&str; 9] = [
-        "Edit Mask",
-        "Color Range",
-        "Refine",
-        "Invert Component",
-        "Duplicate Component",
-        "Delete Component",
-        "Rename Component",
-        "Change Component Mode",
-        "Object Mask",
-    ];
-    step.is_some_and(|s| IN_PLACE.contains(&s.label.as_str()))
+    step.is_some_and(lightcraft_engine::UndoEntry::edits_masks_in_place)
 }
 
 /// Where the component at `at` of `old` is in `new` (`None`: gone, or it could be, or it could be either of two that are
diff --git a/crates/ui-egui/src/panels/right/red_eye_controls_flow_tests.rs b/crates/ui-egui/src/panels/right/red_eye_controls_flow_tests.rs
index df89f3113..99c83c42e 100644
--- a/crates/ui-egui/src/panels/right/red_eye_controls_flow_tests.rs
+++ b/crates/ui-egui/src/panels/right/red_eye_controls_flow_tests.rs
@@ -799,7 +799,7 @@ fn red_eye_actual_parent_post_selection_immediate_enter_belongs_to_observed_catc
         expected_undo.push_str(", ");
     }
     expected_undo.push_str(&format!(
-        "UndoEntry {{ label: {:?}, op: {:?}, folder: None, retry_inverse: [], retry_sidecars: [], stem_shares: {{}}, album_selection: None, trash: None, sort: None, preserve_faces: None, leave_sidecars: false }}",
+        "UndoEntry {{ label: {:?}, op: {:?}, folder: None, retry_inverse: [], retry_sidecars: [], stem_shares: {{}}, album_selection: None, trash: None, sort: None, preserve_faces: None, leave_sidecars: false, masks_in_place: false }}",
         "Catchlight", expected_inverse
     ));
     expected_undo.push(']');
diff --git a/crates/ui-egui/src/tests/masking.rs b/crates/ui-egui/src/tests/masking.rs
index 0ef55800d..6cd37848d 100644
--- a/crates/ui-egui/src/tests/masking.rs
+++ b/crates/ui-egui/src/tests/masking.rs
@@ -3693,6 +3693,51 @@ fn a_paste_taken_back_or_done_again_puts_the_color_range_eyedropper_down() {
     }
 }
 
+/// Issue #6954: whether a step edited the masks in place is told by what made it, not by its label, which
+/// `develop.merge` and `develop.beginInteraction` let a caller choose.
+#[test]
+fn an_undo_is_told_a_mask_edit_by_what_made_it_not_by_its_label() {
+    let target = |h: &Headless| (crate::panels::masking::color_range_component(&h.app), h.app.ui.tool.clone());
+    let armed = (Some(1), "colorRange".to_owned());
+    // another range in place of the armed one, as many as there were, under a mask edit's label
+    let replaced = |h: &Headless| {
+        let mut masks = develop(h).masks;
+        let comp = masks.last_mut().and_then(|m| m.components.get_mut(1)).expect("a second component");
+        comp.shape = MaskShape::ColorRange { samples: vec![[0.3, 0.6, 0.1]], refine: 50.0 };
+        json!({"masks": masks})
+    };
+    for drag in [false, true] {
+        let mut h = second_color_range_armed(true);
+        let settings = replaced(&h);
+        if drag {
+            exec(&mut h, "develop.beginInteraction", json!({"label": "Edit Mask"}));
+        }
+        exec(&mut h, "develop.merge", json!({"settings": settings, "label": "Edit Mask"}));
+        if drag {
+            exec(&mut h, "develop.endInteraction", json!({}));
+        }
+        h.settle(SETTLE);
+        click(&mut h, "button:colorPick1");
+        assert_eq!(target(&h), armed, "Pick on the new range");
+        let before = samples_by_component(&h);
+        exec(&mut h, "edit.undo", json!({}));
+        assert_eq!(samples_by_component(&h).len(), before.len());
+        assert_ne!(samples_by_component(&h), before, "the other range is back");
+        assert!(h.app.ui.tool.is_empty(), "the restored range is not the one Pick was pressed on (drag: {drag})");
+    }
+    // a drag of mask edits is one, whatever it is called
+    let mut h = second_color_range_armed(true);
+    let MaskShape::ColorRange { samples, refine } = develop(&h).masks.last().unwrap().components[1].shape.clone() else { panic!() };
+    exec(&mut h, "develop.beginInteraction", json!({"label": "Drag"}));
+    exec(&mut h, "mask.update", json!({"component": 1, "shape": MaskShape::ColorRange { samples, refine: refine / 2.0 }}));
+    exec(&mut h, "develop.endInteraction", json!({}));
+    assert_eq!(target(&h), armed);
+    for id in ["edit.undo", "edit.redo"] {
+        exec(&mut h, id, json!({}));
+        assert_eq!(target(&h), armed, "{id} of a mask drag");
+    }
+}
+
 /// The undo of its addition also brings back a selection that failed since, so there are as many components as before.
 #[test]
 fn an_undo_past_a_failed_selection_puts_the_color_range_eyedropper_down() {
```
