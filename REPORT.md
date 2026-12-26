6117-r2: erase where a stroke lands when shapes follow the mask's brush (issue #6117), second round

Branch: claude/6117-r2
Head: c9477db5eaad0e1012186ed514f32b628ef502ba (one commit)
Base: e50f7bf733b6033e0cfe6b11422ca62c047e3d80 (upstream/main, "Merge pull request #6932")
Replaces claude/6117-fix (a47c08a9d), following the review on claude/report-6117-review.

Recheck: not fixed on main; mask.brushStroke (crates/engine/src/cmd/masks.rs) still sends every stroke into the
mask's last Brush component. #5582 is still the only open PR in this code.

Root cause
An erase stroke only multiplies down its own brush's plane, and the renderer then combines later components on top
(pipeline masks.rs, evaluate_one_with). So with Brush, then Add Radial, an erase in the brush leaves the radial
selected. Paint has no such problem with Add shapes, and Intersect/Subtract shapes after the brush are deliberate
limits, so only erases need another place. Every way in (panel live and committed strokes, control channel, CLI,
MCP, web) dispatches mask.brushStroke, so the fix is in that one command.

What changed (taking the reviewer's root-cause fix)
- Paint goes into the user's last brush, as sent, exactly as on main (stroke-made erase brushes are skipped), so
  Intersect and Subtract shapes after it keep limiting it.
- An erase goes into the mask's last component when it is a brush (a user brush: as an erase, as on main). When a
  shape follows, it goes into a Subtract brush at the end of the mask marked from_stroke, stored as paint; it is
  created when the last component is not a brush. Later erases share it while it is last.
- A paint stroke also goes, as an erase, into every from_stroke brush after the brush it paints, which gives an
  erased spot back; the result is still clipped by the user's Intersect/Subtract shapes.
- Components: strokes never add more than that one brush; a second one appears only after the user adds another
  shape behind it. 60 alternating strokes keep the count (test).
- Live strokes ("continue") replace their last stroke in each brush they went into (user brush and give-back);
  connected (shift-click) strokes start from the last stroke of the last brush component.
- mask.component: op (only when it really changes, review nit), invert and duplicate (review nit) clear from_stroke.
- Kept from round 1: the from_stroke field (serde default, skipped when false, ignored by rendering and alpha_key)
  with #5582's name, attributes and literal layout; Mask::new_stroke_brush and last_brush_stroke names. The routing
  method is now Mask::brush_for_stroke(erase) -> (index, stored erase), plus Mask::erases_after(k).
- Docs: docs/control-protocol.md paragraph and the command's help string rewritten; What's New entry rewritten.

Tests (crates/engine/src/tests/stroke_routing.rs, 12, rendered with evaluate_one_without_guide, relations)
New this round: many_alternating_strokes_keep_the_components, an_intersect_shape_after_the_brush_keeps_limiting_paint,
a_subtract_shape_after_the_brush_keeps_limiting_paint, live_paint_over_an_erase_replaces_itself_in_both_brushes,
choosing_the_erase_brushs_inversion_makes_it_the_users; strokes_one_after_another_... now expects paint in the user
brush and 3 components. Reverted runs:
- main's routing put back (any last brush, as sent; Add brush otherwise): 9 of 12 fail. The Intersect/Subtract
  tests and the user-brush guard pass, as they should (they guard main's paint behaviour).
- round 1's paint rule put back (paint only into a last-component brush): 5 fail, including both Intersect and
  Subtract tests and the alternating-strokes count.

Checks run (RUST_TEST_THREADS=2)
- cargo fmt --all -- --check: ok
- cargo clippy --workspace --all-targets -D warnings: clean apart from 20 pre-existing drop_non_drop errors in
  ui-egui test files this change does not touch (icon_button_tests.rs, tests_text_button.rs, date_picker,
  point_color_controls_tests.rs, history_sdk_action_tests.rs)
- cargo test --lib: lightcraft-develop 103 ok, lightcraft-pipeline 637 ok (3 ignored), lightcraft-engine 4174 ok
  (12 ignored)
- cargo test -p lightcraft-ui-egui --lib tests::masking: 171 ok (1 ignored)
- cargo xtask wasm: ok (after installing the wasm32 target)
Not run: cargo xtask ci (full or --quick), full ui-egui suite (memory), gpu tests, catalog/web lib suites (only test
literals changed; they compile under clippy --all-targets), mcp e2e, app screenshot, trial merge with #5582.

Merging with #5582
The paint rule now matches #5582 (a user brush takes paint even with shapes after it). Textual conflicts as in round
1 (settings.rs methods, the brushStroke block, the control-protocol paragraph, many identical literal hunks). Whoever
merges second keeps #5582's inversion handling and append_component, and adds this change's erase rule
(brush_for_stroke erase branch, new_stroke_brush Subtract case, erases_after give-back).

Follow-ups
- Every paint stroke while an erase brush follows the user's brush adds a give-back stroke there, even far from any
  erase, so that brush's stroke count (and the per-component dab budget, pipeline masks.rs brush_over_budget) grows
  with paint. Could skip strokes whose bounds miss all erase strokes. crates/engine/src/cmd/masks.rs brushStroke.
- Deleting the first shape can make the erase brush component 0, which renders as is (erased spots selected):
  crates/pipeline/src/masks.rs first-component handling, pre-existing.
- Erase on a mask with whole-mask Invert still selects the spot; #5582 is the place.
- A user brush that is last after shapes (Brush, Add Radial, Add Brush) still only erases its own paint, as a
  component brush's Erase is documented.

Draft PR
Title: Erase where a stroke lands when shapes follow the mask's brush

Body:
Fixes #6117

An erase stroke went into the mask's last brush even when a gradient, radial or object was added after it, so it only removed that brush's own paint and the later shape stayed selected.

Paint still goes into your last brush, as before, so Intersect and Subtract shapes after it keep limiting it. An erase goes into the mask's last component when that is a brush; when a shape follows the brush, it goes into a Subtract brush at the end of the mask, painted with the stroke, so the spot is unselected whatever lies under it. Later erases share that brush, and paint also erases it at the same spot, so painting over an erased spot selects it again (still limited by your Intersect and Subtract shapes). Strokes add at most that one brush, however often you switch between paint and erase. The brush is marked `from_stroke`; choosing its operation, inverting or duplicating it makes it a normal brush. Rendering ignores the marker and it is not written when false, so existing edits read, write and look the same.

The Masking panel has no selected component to route strokes to, so the erase brush shows up in the component list and comes and goes with the stroke on undo.

Overlap with #5582: it changes the same routing for inverted masks and adds the same `from_stroke` field. The paint rule here matches it (your brush takes paint even with shapes after it); whichever lands second keeps #5582's inversion handling and adds this erase rule (`Mask::brush_for_stroke`, `new_stroke_brush`, `erases_after`).

Tests: `crates/engine/src/tests/stroke_routing.rs`: erase over a radial and a gradient, strokes one after another, 60 alternating strokes keeping the component count, Intersect and Subtract shapes after the brush still limiting paint, live and connected strokes, inverting the erase brush, saved JSON and render. With the old routing 9 of 12 fail; the Intersect/Subtract tests and the user-brush test guard behaviour that stays the same.

Checks: fmt; clippy --workspace --all-targets (only pre-existing drop_non_drop errors in untouched ui-egui test files); lib tests of develop, pipeline and engine; ui-egui tests::masking; wasm check. Not run: cargo xtask ci, the full ui-egui suite, gpu tests, mcp e2e.
