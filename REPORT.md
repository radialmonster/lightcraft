Review of claude/6117-fix at a47c08a9d (one commit on upstream/main 47d9fef1b), issue #6117

Verdict: NOT CLEAN

Findings (most severe first)

1. Paint now escapes Intersect and Subtract shapes that come after the user's brush (regression for existing masks)
   crates/develop/src/settings.rs:1856-1870 (brush_for_stroke_mut: only the last component may take a stroke) with
   crates/engine/src/cmd/masks.rs:533 (new Add brush appended after the shapes).
   Scenario: Brush mask, paint a spot, then Intersect -> Linear Gradient (or Intersect -> Color/Luminance Range, the
   usual "limit my brush to the sky" setup). Paint again, outside the gradient. On main the new paint goes into the
   brush and stays clipped by the intersect: alpha 0 outside the gradient. On this branch it starts an Add brush
   after the intersect: alpha 1 on both sides of the gradient. Same with Brush, then Subtract -> Radial, then paint
   inside the radial: 0 on main, 1 on the branch. Measured with probe tests run on both trees (engine lib,
   evaluate_one_without_guide at 96x64): main "after paint: left 1 right 0" and "paint inside subtracted radial: 0";
   branch "left 1 right 1" and "1". The commit message, PR text and docs say brushes the user made are painted as
   before, but every mask whose brush is followed by any shape changes how paint behaves. None of the 8 new tests
   covers an Intersect or Subtract shape after the brush.
   Root-cause fix: the issue is that an erase cannot cut a later shape; paint has no such problem with Add shapes,
   and Intersect/Subtract are deliberate limits. Keep paint going into the user's last brush as on main, and give
   erases a single trailing stroke-started Subtract brush. A later paint stroke also adds an erase stroke at the same
   spot to that Subtract brush (which gives the spot back), so paint over an erased spot reselects it, still clipped by
   the user's Intersect/Subtract shapes. That also bounds the extra components (finding 2) and matches #5582's rule
   that a user brush in the visible group takes paint even with shapes after it.

2. Every paint/erase alternation over a shape adds a mask component, without limit
   crates/develop/src/settings.rs:1862-1866 (a from_stroke brush only takes strokes of its own meaning) and
   crates/engine/src/cmd/masks.rs:533.
   Scenario: Brush, Add Radial, then 200 strokes alternating erase/paint on the same spot: 202 components (probe on
   the branch). Each is a full-resolution plane in evaluate_one_with and on the GPU path (crates/gpu/src/render.rs
   about 2283), one row in the Masking panel's component list, and one pin on the photo (component_pin,
   crates/ui-egui/src/panels/detail/masks.rs:824 pins any brush with a non-erase stroke, and the stroke-started
   Subtract brush stores erases as paint). Touching up an edge back and forth is ordinary use, so the list, the pins
   and render cost grow with every Alt toggle. The per-brush dab budget (brush_over_budget,
   crates/pipeline/src/masks.rs:1356) is also per component, so splitting strokes over many brushes multiplies it.
   Fix: see finding 1 (at most one stroke-started component per mask). Test: many alternating strokes keep the
   component count constant.

Merging with PR #5582 (fetched pull/5582/head f4a27c256)
- Textual: #5582 already conflicts with current main on its own (mask_geometry.rs tests, pipeline/src/masks.rs,
  tests_local.rs, docs/control-protocol.md). With this branch merged first, it also conflicts in
  crates/develop/src/settings.rs and crates/engine/src/cmd/masks.rs (brushStroke block and the mask.component block,
  where #5582 also rewrites duplicate/remove). Merging this branch first onto main is clean. Both orders are possible
  with a hand merge; the from_stroke field and the literal hunks match.
- Semantic, the real clash: the two PRs disagree about the rule. #5582's visible_brush() lets a user brush before
  later shapes take strokes (as sent); this branch says only the last component may. Whichever lands second has to
  choose, and its brush_for_stroke_mut must also keep #5582's inverted_prefixes/first_as_is in grows_selection
  (this branch's version ignores inversions) and use append_component instead of components.push at
  cmd/masks.rs:533, or a stroke on an inverted mask lands under the inversion. With the fix proposed in finding 1,
  the paint rule agrees with #5582 and only the erase rule (trailing Subtract brush) needs merging.

Checked and fine
- Live strokes: first send without continue creates or picks the last brush; later sends go back to it with the
  same stored flag; one undo step via begin/endInteraction. Undo/redo of a stroke that started a brush removes and
  restores the component (author's test, passing).
- Connected (shift-click) strokes anchor on last_brush_stroke also when starting a new brush.
- Saved edits: field is serde(default, skip_serializing_if false); develop settings have no deny_unknown_fields, so
  older versions read it and render the same (a Subtract brush with paint strokes). alpha_key ignores from_stroke,
  correct since rendering does.
- Copy/paste, sync, presets clone components with the flag; nothing else builds MaskComponent outside tests except
  add_sam_subject and mask.add/addComponent (all set false). A waiting Subject component's index is unaffected
  because new brushes are appended after it.
- No process/look/cache version bump needed: no existing mask renders differently.

Nits
- "duplicate" (cmd/masks.rs:1130) copies from_stroke, so a duplicate of a stroke-started brush is also routed as
  one; probably should clear it like op/invert do.
- Choosing the same op again clears from_stroke and makes a history entry with no visible change.

Out-of-scope follow-ups
- Deleting the first shape turns a trailing Subtract brush into component 0, which renders "as is": erased spots
  become selected. crates/pipeline/src/masks.rs:503-512 on main (first component ignores its op). Pre-existing, but
  this change makes Subtract brushes much more common.
- Erase in a mask with whole-mask Invert still selects the spot (author's note); #5582 is the place.

Hygiene: no CRLF, no scratch files, no other vendors' names in added lines; commit message and PR text match the
diff except the claim "Brushes you made ... are unchanged" (finding 1). What's New entry is fine for a user change.

Checks run (RUST_TEST_THREADS=2)
- cargo fmt --all -- --check: ok
- cargo clippy -p lightcraft-develop -p lightcraft-pipeline -p lightcraft-engine --all-targets -D warnings: ok
- cargo test -p lightcraft-engine --lib stroke_routing: 8 author tests + 3 probes pass on the branch
- probe tests on upstream/main (temporary, not committed): confirm main keeps paint clipped (finding 1)
- trial merges of #5582 and this branch in both orders (scratch worktree)
- cargo test --lib: lightcraft-develop 103 ok, lightcraft-pipeline 637 ok (3 ignored)
Not run: full workspace clippy, engine full lib suite, ui-egui tests, gpu tests, wasm check, mcp e2e, cargo xtask ci,
the author's "7 of 8 fail with old routing" claim (not re-verified), app screenshot.
