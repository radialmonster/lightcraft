# Report 5582-d6 (PR #5582)

Branch: claude/5582-d6
Head: 782e0095d (full: 782e0095d8182c167b59a39680ff0c1fba61237f)
Base: 4f7d56df374f7c4f0c687e5452d990d5062a3f40 (claude/5582-d5); no merge of main.
One commit on top of d5.

## Threads
- PRRT_kwDOU1ac_M7JQY8X (wanikhawar 12-27, P3, Alt changed during a live brush drag): true. Reproduced in code: the
  continue path asked brush_for_stroke_mut(erase, again=true), which returned the brush the first preview had made
  (the visible brush) and replaced its last stroke, stored as an erase inside the Add brush. Fixed at its cause (below):
  every preview now takes the previous one back whole and routes the stroke afresh. Tests: engine
  a_live_stroke_goes_where_its_mode_now_sends_it, ui-egui alt_changed_during_a_live_stroke_decides_the_whole_stroke.
- Review finding R1 (claude/report-5582-d5-review, tapered line counts once only for accumulate strokes): true. Fixed
  for the line, not for one kind of stroke (below).

REVIEW: the d5 review's R1 and the maintainer's note are both fixed here at their causes, each with tests that fail
without the fix; no other finding was open.

## Root cause

R1, symptom: a tapered Shift-click erase line in a brush the user made erases more where its pieces overlap (reviewer
probe: 0.060 left instead of 0.597) while the same line on a shape mask counts once.
- Why: connected_strokes (crates/engine/src/cmd/masks.rs) cuts one line into up to 64 overlapping strokes.
- Why does overlap build up: rasterize_brush (crates/pipeline/src/masks.rs) and the GPU brush paths combine stroke by
  stroke; for max paint that is the same as once, for erase (o*(1-a)) and accumulate (o+a-o*a) it is not.
- Why only some lines counted once: d5 marked line pieces (joins_previous) only when the stroke accumulates, and the
  renderers honoured the mark only for accumulate paint (BrushDabs.joins = accumulate && !erase && joins_previous;
  GPU code 3 only for accumulate). The one decision: "a stroke is a line piece" was tied to one stroke kind instead
  of to the line. Stop: below this is the plain per-stroke combine, which is right for strokes that are not lines.
- Other symptoms of the same cause: any later rule that is not idempotent would compound again; the Auto Mask GPU path
  (stroke by stroke) had the same special case; the format guard counted joins_previous as needing format 36 even on
  paint, where it changes nothing (would have made the general mark freeze ordinary paint lines in deferred 34/35
  libraries).
- Fix: one rule type, StrokeRule {Max, Erase, Add} = BrushStroke::rule() in develop, and
  BrushStroke::continues_line() = joins_previous && rule != Max. connected_strokes marks every piece after the first,
  whatever the stroke. CPU, GPU kernel and the GPU Auto Mask path all keep one open line with its rule: a piece that
  continues the line (same rule) is taken by max, anything else ends the line, which then combines with the brush once
  by its rule. A stroke of one piece is a line of one: same arithmetic as before. Max strokes combine directly (taking
  them by max first would be the same, so no buffer). The d5 special case (accumulate-only joins, code 3) is gone.
- Earlier rounds: d5's accumulate flag and joins_previous were each a fix for the one form a review reported; what
  they had in common is that line/combine behaviour was decided per stroke kind in three renderers. Now the rule lives
  in one place (develop) and the line logic is the same for every rule.

Maintainer note, symptom: Alt pressed after the first live preview; the stroke stays in the Add brush the first
preview made, stored as an erase there, and erases nothing of the shape (and the reverse).
- Why: a continue request did not route the stroke; brush_for_stroke_mut(erase, again=true) returned "the brush it
  went into" (visible brush, or the last from_stroke brush) and the command replaced that brush's last stroke.
- Why: the provisional stroke's place was decided once, at its first preview, and a continue only replaced it in
  place; nothing took the first placement back (a brush or a mask it created stays).
- The one decision: `continue` meant "replace in place" instead of "take the last preview back and place anew".
- Other inputs with the same fault (all go through the same path now): erase mode (Alt, or the Erase toggle changed
  by a key), the selected mask (the UI ends the gesture when another mask or photo is picked; an agent's mask.select
  between sends now moves the stroke), Auto Mask / size / feather / flow / density changed by keys (sent with every
  preview, the stroke is replaced whole), the overlay switching between live and tinted mid-drag (the release sends
  continue; the record still matches, so it replaces), an inversion or other mask edit between sends (see below).
  Routing does not depend on a selected component: brush_for_stroke_mut reads only the mask.
- Fix: the engine keeps the masks a brushStroke was placed on and the masks it left (Session.live_stroke, one
  record). A continue whose photo and masks still match that record restores the earlier masks exactly and routes the
  stroke as a new stroke by the same code as any stroke; the again parameter and the in-place replace are removed from
  brush_for_stroke_mut and the command. If anything else changed the masks since (undo, another edit, another photo),
  continue adds the stroke as new: the earlier preview is then part of another step and is not silently removed under
  it. Undo: unchanged, the gesture's interaction folds all previews into one step (tested).
- Simpler design considered: re-route only when erase changed, removing the stroke from its brush (and the brush or
  mask if it made one). It needs to know what the preview created and undo append_component's invert-to-boundary
  move, which remove_component does not reverse exactly; restoring the snapshot is exact and is less code.

## Neighbour list
- connected_strokes (engine): changed (marks every piece).
- rasterize_brush + LineCoverage (pipeline CPU): changed.
- GPU kernel mask.wgsl kind 4 and brush_aux header codes: changed (rule code + 4 for joins; by_rule).
- GPU Auto Mask stroke-by-stroke path (render.rs): changed, same rule.
- BrushDabs fields erase/accumulate/joins: replaced by rule + joins; no other reader (spots.rs reads only dabs: not
  affected, healing strokes have no rule).
- ui-egui brush_live (tinted live stroke): not affected, draws the one stroke being painted, never a line.
- Alpha cache key (pipeline masks.rs alpha_key): covered, already hashes joins_previous and erase/accumulate.
- Format 36 guard (catalog journal settings_have_mask_boundaries): changed to accumulate || continues_line; paint line
  marks are harmless for older readers (they combine by max either way), erase line marks need format 36.
- Older versions / files: saved strokes carry no mark on erase lines: render byte for byte as before (pipeline test).
  An older build drops joins_previous: erase lines would compound there, so the guard keeps them out of a deferred
  34/35 library until the upgrade; paint lines render the same there and are saved as on main.
- Presets/copy/paste/sync, XMP sidecar, web wire: copy strokes whole with serde; covered.
- mask.brushStroke callers of continue: only the masks panel (detail/masks.rs live_stroke and release); lens blur
  brush uses its own command. MCP and control channel go through the same command: covered.
- Undo/redo and interactions: covered by the gesture's interaction; tested.
- Failure part way: on a failed edit the record is kept (not consumed), so a later continue still takes the last
  successful preview back.

## Cost
- CPU: an erase line of 2+ pieces now uses the LineCoverage plane, as accumulate lines did in d5: one f32 plane the
  size of the brush plane, allocated once per brush render and reused by later lines (a 24 MP mask: about 96 MB while
  that brush rasterizes). Single erase strokes keep their cropped plane (no extra buffer). Work: each piece merges
  only its bounds; one pass over the line's bounds at its end.
- GPU: kernel path no extra buffer (one register); Auto Mask path one n-sized buffer, as d5 for accumulate lines.
- Live stroke: each brushStroke clones the photo's mask list twice more (record) and compares it once; masks_edit
  already clones the whole develop settings per call.
Not measured with a benchmark run (not run here).

## Tests (fail without the fix)
- engine a_tapered_soft_erase_counts_once_where_its_pieces_overlap: shape mask and a user brush (reviewer probe).
- engine a_tapered_paint_line_renders_as_its_pieces_did: paint line marked, renders as max of pieces.
- engine a_live_stroke_goes_where_its_mode_now_sends_it: shape mask and brush mask; Alt paint->erase, erase->paint,
  changed twice, three times; result equals the last stroke sent alone (masks and render), one undo restores.
- engine a_live_stroke_after_another_change_is_added_as_new.
- ui-egui alt_changed_during_a_live_stroke_decides_the_whole_stroke: real pointer drag with ModifiersChanged mid-drag.
- pipeline unmarked_strokes_combine_one_by_one_and_an_erase_line_once: unmarked mixed strokes bit-identical to the
  stroke-by-stroke combine; two marked erase pieces take their max once.
- catalog: format guard cases (erase line piece needs format 36; a paint line piece saves into 34/35).
- gpu equivalence: two new cases (erase lines in a user brush, plain and Auto Mask).
Half-right / reverted runs:
- Renderer joins only for accumulate (d5 rule): pipeline test fails (erase line assertion).
- Guard kept as accumulate || joins_previous: catalog mask_boundaries_wait_for_a_durable_upgrade and
  older_catalogs_already_carrying_mask_boundaries_require_an_upgrade fail.
- connected_strokes marking only accumulate pieces, plus continue not restoring: engine tapered tests (both), the
  live-stroke test and three d5 continue tests fail (6 of 55).
Not run reverted: the ui-egui test (its build takes about 25 minutes here); the engine test covers the same path.

## Checks
Run (RUST_TEST_THREADS=2, at the head except where noted):
- cargo fmt --all -- --check: pass.
- cargo clippy -p lightcraft-develop -p lightcraft-pipeline -p lightcraft-catalog -p lightcraft-engine -p lightcraft-gpu --all-targets -- -D warnings: pass.
- cargo clippy -p lightcraft-ui-egui --all-targets -- -D warnings: fails with errors in test files this change does not touch (std::mem::drop on non-Drop values, one cognitive-complexity) from this toolchain; none in crates/ui-egui/src/tests/masking.rs. Not fixed here (unrelated).
- cargo test --lib: lightcraft-develop 110 passed; lightcraft-pipeline 673 passed; lightcraft-catalog 624 passed (5 ignored).
- cargo test -p lightcraft-engine --lib -- mask: 152 passed (after the last edit).
- cargo test -p lightcraft-ui-egui --lib -- tests::masking brush: 211 passed, 1 ignored (before the last engine edit, which only keeps the live record when an edit fails and parses the mask id first; the engine tests ran after it).
- cargo test -p lightcraft-gpu --test it -- equivalence: 67 passed in 0.05 s; with no GPU adapter here the equivalence cases skip, so CPU/GPU equivalence of the new cases is NOT verified.
- cargo xtask layers: OK. cargo xtask parity: OK. cargo xtask wasm: pass (after adding the wasm32 target to the toolchain).
Not run: cargo xtask ci / ci --quick, cargo xtask assets, the full engine and ui-egui suites, a native GPU, benchmarks, the Windows leg, the ui-egui test reverted.

## Follow-ups
- docs: none beyond docs/control-protocol.md (updated).
- Out of scope (as before): craft-i18n entry for "Inverted above".

## Draft PR body
Fixes #2677

## What was wrong
A mask's Invert was applied once, after every component. So a shape added after Invert combined with the selection
before the inversion: Add, Subtract and Intersect acted on what you no longer saw, and brush strokes after Invert
went into a brush that the inversion then reversed.

## What this changes
- Invert between components. A mask stores where Invert sits between its components (`Mask.inverted_prefixes`),
  and the CPU and GPU renderers complement the coverage built so far at those points. Shapes added after Invert
  combine with the visible selection. Duplicating or removing a component keeps the boundaries in step; imported
  values are cut back to valid positions.
- Brush strokes go into the visible selection. Paint grows what you see and erase takes from it, whatever
  inversions lie under the brush. A stroke that would land in a brush under an inversion starts a new brush past
  it (Add for paint, Subtract for erase). A brush the user made keeps working as before.
- Soft erases add up. An erase on a shape mask is stored as paint in a Subtract brush, marked so that its coverage
  adds up (`BrushStroke.accumulate`), so separate soft erases over one spot keep taking from it.
- A Shift-click line counts once. A tapered Shift-click line is cut into overlapping pieces. Every piece after the
  first is marked (`BrushStroke.joins_previous`), and the renderers take the line's pieces by their maximum and
  combine the line with its brush once, by its rule: paint by maximum, erase strokes take, adding strokes add. This
  holds for every brush. Before, overlapping pieces of an erase line erased more where they crossed.
- Live strokes follow Alt. While a stroke is painted live, every preview takes the previous one back and places
  the stroke where it now belongs. Pressing or releasing Alt mid-stroke changes the whole stroke between paint and
  erase, and no brush or mask from an earlier preview is left behind. The gesture stays one undo step.
- An inverted mask with no shapes selects the whole photo, and renders that way. Masks saved by earlier versions
  with Invert and no shapes still render as before.
- A failed Find Subject request removes only a mask made for it.
- A radial added with Invert through `mask.addComponent` is inverted once, not twice.
- Preset masks that differ only in whether a stroke started a brush count as the same mask.

## Compatibility
- Libraries this build saves use catalog format 36, which earlier builds refuse to open. Edits that carry an Invert
  between a mask's components, an erase whose coverage adds up, or a Shift-click erase line wait until that upgrade
  is written. Plain strokes, including Shift-click paint lines, save as before.
- Saved strokes render exactly as before. Only new erase lines and new edits that use the features above render
  differently.
- No render cache or look version changes.

## Automation
- `mask.brushStroke` with `continue: true` replaces the stroke sent last. The earlier version is taken back whole,
  while the masks are as it left them, and the stroke goes where erase and the selected mask now send it. If
  something else changed the masks in between, the stroke is added as a new one.
- `docs/control-protocol.md` describes the inversion boundaries, stroke routing and lines.

## Tests
- Develop, pipeline, engine and catalog tests for boundaries, routing, accumulating erases, the line rule (a
  shape mask and a user's brush, CPU), unmarked strokes rendering bit for bit as before, the format 36 guard and
  fixture, and live strokes with Alt changed once, twice and three times, then undo.
- A UI test drags a live stroke on a shape mask and changes Alt mid-drag.
- GPU equivalence cases for inverted masks, accumulating erases and erase lines in a user's brush. They skip here
  without a GPU.

## Checks
fmt, clippy -D warnings (develop, pipeline, catalog, engine, gpu), the develop, pipeline and catalog lib tests, the engine mask tests, the ui-egui mask and brush tests, cargo xtask layers, parity and wasm ran and pass. The GPU equivalence tests skip without a GPU here; cargo xtask ci was not run.

