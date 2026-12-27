# Report 5582-d9 (PR #5582)

Branch: claude/5582-d9
Head: f2b92113c5b17e31fc6f56dfc4028fe388126233
Start: claude/5582-d8 8a00935609bb9a7d776ed44c1e1efe87b3463f84
Base: upstream/main merge base 076d19650933996359858a773f952f6a782fac80 (current main 22b0853ab merges without a
conflict and still ends at catalog format 36, so main was not merged again)
Commits: 9b7cc1da3 (the fix), then f2b92113c (the property test made stricter, test only). The brief asked for one
commit; the second came because the half-right check below (R2) passed the property test after the first was pushed,
and the rules forbid a force-push. Squash them when landing if one commit is wanted.

## Thread and maintainer
- PRRT_kwDOU1ac_M7JQY8X (Alt changed during a live drag): settled in d8 and untouched here; the made-mask part of a
  live stroke now behaves as described under finding 2.
- The maintainer's review of 12-27 16:18 (threads/5582-maintainer.md, at head 4f7d56df3): (1) catalog version
  collision with main's 36: settled in d8 (format 37); main has not taken 37 since (checked 22b0853ab). (2) Alt mid-drag
  (paint->erase on a radial, erase->paint): settled in d8 by the stroke number; still passes
  (a_live_stroke_goes_where_its_mode_now_sends_it and the ui-egui Alt tests ran green here).

REVIEW: d8 review findings 1 and 2 and the first-by-op nit fixed at their cause (a counted representation of the
Inverts that a delete keeps exactly; the made-mask claim held by the session and ended in the one place every
change passes), with tests that fail without each.

## Root cause
Finding 1 (selection depends on the order of two deletes; review probe: A, Invert, B, Invert, C Subtract):
- Symptom: delete A then B selects nothing; delete B then A selects C (review probe, 0 vs 16).
- Why: d8 `remove_component` (crates/develop/src/settings.rs d8:2205-2211) turned two boundaries that met into
  nothing (`!insert(count) => remove(&count)`), except at position 0 where a flag (`first_by_op`, d8:2201) recorded it,
  and only if they met at 0 at the moment of that delete.
- Why: the field was a set of positions (`BTreeSet<usize>`), which can say "complement here" and nothing else. Two
  Inverts that meet complement nothing, but they still came before the shape after them, and that matters once every
  shape before them is deleted too (the first shape is then combined by its operation, not used as is). A set has no
  value for that, so a delete had to throw it away, and every later delete that needed it went wrong.
- Stop: the decision is the representation of the Inverts. Below it, the renderers' reading of a list is right.
- Other symptoms of the same cause: the flag stood for the lost fact only at 0 and only at delete time (this finding);
  it gave two forms for "starts from nothing" (a boundary at 0 plus the flag, or the flag alone) and was set where it
  changes nothing (first shape Add), so equal selections compared unequal in the preset dedupe and the format guard
  (the review's nit); a flag left behind after the first shape was later removed again kept a meaning nobody could see.
- Earlier rounds: d7 finding 2 was answered with that flag for the one position the probe used; the d8 review then
  found the same loss at another position. What they had in common: a special case per position instead of a
  representation that keeps what a delete needs. This round removes the flag.
- Fix: `Inversions` (develop settings.rs), the written model in one doc comment: a mask is a list read from the empty
  selection; each Invert complements, each shape combines by its operation, the first is used as is unless an Invert
  came before it; Inverts after the last shape are the mask's own Invert (only odd or even counts there); deleting a
  shape leaves the list without it. Per position only what a count does is kept: 1 (odd, complements) or 2 (even,
  came there, complements nothing); counts that meet add. That is closed under the merge a delete does, so a delete
  is exact and any number of deletes in any order gives the list without those shapes. The map is private, so no
  other form exists. `first_by_op` is gone: "an Invert came before the first shape" is `any_at(0)`
  (`Mask::first_as_is`, now the one rule the CPU, the GPU and routing read). Saved as a list with a position once per
  Invert (`[0, 0]`); a list without repeats, as d8 saved it, reads the same, and masks without inversions are
  untouched. The nit: `Mask::selection_inversions` is the one place that compares inversions by what they select
  (counts that complement, and an even count before a first shape that is not an Add); the preset dedupe and the
  format 37 guard use it.
- Simpler design considered: keep the set and record cancelled pairs in a second set. Two fields that must be kept
  in step is the d8 shape again (a set plus a flag); one map of counts is smaller and has one form.

Finding 2 (a mask the live stroke made is deleted with another sender's changes):
- Symptom: stroke n makes mask 1; an agent runs mask.adjust and mask.rename on mask 1; mask.add selects mask 2; the
  next continue n deletes mask 1 with the agent's exposure and name.
- Why: the continue removed a mask when `Mask::made_live_and_empty(n)` (d8 settings.rs ~2168) held: the mark
  `Mask.live == n` and no strokes left. It looked at components only.
- Why: the claim "n made this mask and nothing else changed it" was stored as a mark inside the mask value. Every
  change copies the mask with its fields (struct update, clones, Undo history Arcs, virtual copies), so no change can
  end the claim; only a longer comparison at the continue could guess, which is the pattern d5 to d7 removed.
- Stop: the decision is where the claim lives and what ends it.
- Fix: the claim lives in the session (`LiveMade { stroke, photo, mask }`, engine lib.rs), never in settings, so
  nothing that copies settings carries it. It is ended in `Session::apply_through`, the one place every catalog change
  of the session passes: commands (all mask.* commands through masks_edit and set_develop: adjust, rename, refine,
  sectionEnabled, pointColor, addComponent, component, invert, duplicate, update, AI results applied through
  apply_silent, paste and sync through their commits, Undo and Redo through apply_with_files). Any SetDevelop of that
  photo that changes that mask (compared old vs new in the op, at the moment of the change) or removes it ends the
  claim, except the stroke's own send (`Session::live_send`). The continue then removes a made mask only while its
  claim stands; otherwise the mask stays, with an empty brush where the stroke was. Claims are also dropped when a
  library is opened or closed. `Mask.live`, `made_live_and_empty` and the mask part of `has_live_marks` are gone.
- Simpler designs considered: (a) photo-level identity (the settings Arc unchanged since the send): too coarse, an AI
  result adding another mask mid-drag would end the claim, and d8's a_live_stroke_that_made_its_mask_makes_it_once
  says the mask still goes then; (b) a stored copy of the made mask compared at the continue: the comparison pattern
  of d5 to d7.
- Other symptoms of the same cause, now gone: an Undo restoring a history step brought the mark back with the mask;
  a mask carrying the mark made the photo's settings unshareable in the catalog.

## Neighbour list
- `Mask.inverted_prefixes` readers: CPU `masks::evaluate_one_with` (changed: `first_as_is`, `complements`), GPU
  `render.rs` (changed, same rule), `mask.wgsl` (not affected: the host picks op 0), alpha key (changed: hashes the map;
  an even interior count keys apart from none, same pixels), `Mask::selects`, `visible_group_start`, `grows_visible`,
  routing (changed to complement positions; even counts do not reverse), Masking panel "Inverted above" marker
  (changed: only where it complements), bridge.rs (not affected: reads `selects`), lens blur and tests_local (not
  affected: `[0].into()`).
- Writers: `toggle_invert`, `append_component` (empty mask: only whether it selects the whole frame is kept),
  `remove_component` (changed), `duplicate_component` (shift kept), `retain_interior_inversions` (settles stale and
  empty-mask counts), presets import and `develop.merge` / `from_untrusted_json` (settle), catalog read (serde, list
  form), XMP sidecars, presets, copy/paste/sync and the web wire (all serde JSON: list with repeats).
- Format: catalog format stays 37; d8's v37 fixture has `[1]` and reads and writes byte for byte; main never had the
  field. Guard by meaning (changed). Preset dedupe by meaning (changed).
- Live stroke: `mask.brushStroke` continue (changed: made mask by session claim; `active` moves to where the stroke
  went if it pointed at the removed mask), take-back of strokes (unchanged, marks on strokes), shared values (stroke
  marks only), UI live stroke and release, control channel and MCP (same command), library open/close (claims
  dropped), photo switch (claim is per photo), two strokes at once (claims per stroke, no bound needed: each is a mask
  on a photo and ends with its first other change).
- cfg(windows), cfg(target_os = "macos"), cfg(target_arch = "wasm32"): searched the whole repository for
  `inverted_prefixes`, `first_by_op`, `LiveMark`, `Mask.live`, `made_live_and_empty`, `live_stroke_serial` and Mask
  literals without `..`; no use under those cfgs. The Session is built in one place (lib.rs).

## What changed
- develop: `Inversions` with the model; `Mask.inverted_prefixes: Inversions`; `first_by_op`, `Mask.live`,
  `made_live_and_empty` removed; `first_as_is` public; `selection_inversions`; append/remove/duplicate/settle on the
  counts; preset dedupe by `selection_inversions`.
- pipeline, gpu: one rule each through `first_as_is` / `complements`; alpha key.
- catalog: format guard by `selection_inversions`; history row text; shared.rs doc.
- engine: `LiveMade`, `live_made`, `live_send`; claims ended in `apply_through`, dropped on library open/close;
  `mask.brushStroke` records and uses them.
- docs: control-protocol.md (the model, `[0, 0]`, when a made mask stays); whats-new.md (a section for the pull
  request, which had none while neighbouring mask features do).

## Tests
New or changed, each failing without its part:
- pipeline `deleting_two_shapes_in_either_order_leaves_the_same_selection` (the review probe, both orders).
- pipeline property test `a_mask_renders_what_its_list_says_through_any_edits`: a build phase (Invert, shapes of each
  operation, inverted or not), then a change phase of any number of deletes in any order with Invert, shapes,
  duplicates and pastes (JSON through `from_untrusted_json`, asserting the paste keeps the mask) between them; after
  every step the render equals the written model's list, at fractional coverage. 1024 cases.
- pipeline `deleting_the_shape_between_two_inversions_at_the_start_keeps_the_selection` asserts `[0, 0]`.
- GPU `a_first_shape_combined_by_its_operation_matches_cpu`: Inverts at `[0, 0]`, `[1, 1]`, `[0, 0, 1]` for each first
  operation (skips here: no adapter).
- presets: preset masks with `[1, 1]` or `[0, 0]` before a first Add are skipped as the same selection; `[0, 0]`
  before a first Subtract is added. catalog: `[0, 0]` before a first Subtract waits for format 37; `[1, 1]` and `[0, 0]`
  before a first Add are appended.
- engine `a_made_mask_someone_else_changed_stays_when_the_stroke_moves`: adjust, rename, refine, section eye, invert,
  addComponent, an AI result (set_develop), Undo, Redo; plus the unchanged case (the mask goes).
- engine `inverted_groups_survive_component_edits_and_reload` now asserts the kept `[3, 3]` and an empty
  `selection_inversions` (it asserted the lossy form).
Reverted and half-right runs (each in the working tree, then restored):
- R1, cancelled pairs dropped everywhere (the d8 behaviour without its flag): 3 pipeline tests fail (both delete
  tests and the property test).
- R2, an even count kept only at position 0 (a pair recorded only where it is first at delete time, as d8 did):
  the two-order test fails; the first property test (512 cases, one mixed phase) passed, so it was made stricter (two
  phases, mostly deletes in the second, 1024 cases): it then failed R2 in 3 of 3 runs and passes the fix in 3 of 3.
- R3, saved once per position (a set): the property test fails (paste step), 3 of 3 runs.
- R4, claims never ended: the engine test fails ("adjust: the made mask was deleted with the change").
- R5, claims ended only by a change of the mask's components: fails at adjust.
- R6, claims ended only inside commands (an AI result applied directly does not end it): fails at "ai result".

## Checks
Rust 1.98.1 (image) for build and tests, RUST_TEST_THREADS=2:
- cargo fmt --all --check: pass.
- cargo test --lib: lightcraft-develop 110 passed; lightcraft-pipeline 685 passed, 3 ignored; lightcraft-catalog 631
  passed, 5 ignored.
- lightcraft-engine --lib filtered (mask brush stroke undo persist paste sync preset segment): 701 tests; one failed
  first (the lossy assertion above), fixed; mask_geometry then 69 passed.
- lightcraft-ui-egui --lib filtered (masking brush inverted_empty mask_): 316 passed, 1 ignored.
- lightcraft-gpu --test it (mask first_shape inverted) with LIGHTCRAFT_GPU_ALLOW_SOFTWARE=1: 9 passed, but they return
  early without an adapter here, so GPU equivalence is not verified.
- cargo +stable clippy (rustc 1.101.0, after rustup update stable) -p develop, pipeline, catalog, engine, gpu,
  ui-egui and the desktop app lightcraft --all-targets -D warnings: pass (one `rfind` lint fixed before the commit).
- wasm32 check (cargo check --target wasm32-unknown-unknown): develop, pipeline, catalog, engine, gpu: pass;
  ui-egui and lightcraft-web: pass (warnings only in files this change does not touch).
Not run: cargo xtask ci, the full engine and ui-egui suites, the mcp tests, GPU on hardware, Windows and macOS builds.
The tests ran before the clippy `rfind` rewrite (same meaning); the develop and pipeline suites ran again after it
through the revert checks.

## Regression pass (what differs from d8, and from main)
- Masks without Inverts between shapes: as main (no field written, rendered as before). Old masks with whole-mask
  Invert: as main.
- Differs from d8: (a) deleting shapes whose Inverts met between shapes, then the shapes before them: the first shape
  now combines by its operation (intended, finding 1); (b) a mask that had d8's `first_by_op` and a first Add: d8
  waited for format 37 and the preset dedupe added it again; now neither (intended, nit); (c) the saved list can repeat a
  position (only after a delete that merged two); (d) an empty mask with both `invert` and a boundary at 0 (no build
  writes it) got a whole-frame start on the next shape in d8; now the shape is used as is, matching what the mask
  rendered (nothing); (e) a made mask changed by anything else stays (intended, finding 2); a made mask the stroke left
  no longer leaves the selection pointing at a removed id.
- Ordinary cases just inside and outside the new rules: an interior even count renders as none (tested on CPU, GPU
  case written); an even count before a first Add renders as none and needs no format 37 (tested); a made mask with
  only another mask changed keeps its claim (d8 test passes); a made mask whose own send changes it keeps its claim
  (Alt tests pass).

## Follow-ups
- None new. (Main's session-wide active mask redirecting a UI stroke, and bare `continue: true` replacing another
  sender's stroke, remain as the d8 review listed them: main does the same.)

## What's New (added in docs/whats-new.md, Unreleased)
### Invert between a mask's parts
- Invert Mask now inverts what the mask selects so far, and a part added after it combines with that (issue #2677):
  a radial, Invert, then a brush paints onto the inverted selection instead of being inverted with it. The Masking
  panel marks where it happened ("Inverted above"). A brush stroke never takes from the visible selection when
  painting and never adds to it when erasing, on an inverted mask or one with shapes, also when ⌥ (Alt) changes its
  mode mid-stroke. Deleting parts leaves what the mask would be without them, in any order. A library with such a
  mask needs this version (library format 37); masks without an Invert between parts render and save as before.

## Draft PR title
Masks: Invert between components, brush strokes into the visible selection (#2677)

## Draft PR body
Fixes #2677

## What was wrong
A mask's Invert was applied once, after every component. So a shape added after Invert combined with the selection
before the inversion: Add, Subtract and Intersect acted on what you no longer saw, and brush strokes after Invert
went into a brush that the inversion then reversed.

## What this changes
- Invert between components. A mask stores how many Inverts came before each component (`Mask.inverted_prefixes`),
  and the CPU and GPU renderers complement the coverage built so far where that count is odd. Shapes added after
  Invert combine with the visible selection. Duplicating a component keeps the counts in step; imported values are
  cut back to valid positions.
- Deleting components is exact, in any order. A mask reads from the empty selection, left to right; the first shape
  is used as is unless an Invert came before it. Deleting a shape leaves that list without it: the Inverts on its two
  sides come together, and two that cancel are still remembered as having come there, so deleting several shapes in
  any order selects what the mask without them says. Saved as a position once per Invert (`[0, 0]`).
- Brush strokes go into the visible selection. Paint grows what you see and erase takes from it, whatever
  inversions lie under the brush. A stroke that would land in a brush under an inversion starts a new brush past
  it (Add for paint, Subtract for erase). A brush the user made keeps working as before.
- Soft erases add up. An erase on a shape mask is stored as paint in a Subtract brush, marked so that its coverage
  adds up (`BrushStroke.accumulate`), so separate soft erases over one spot keep taking from it.
- A Shift-click line counts once. Every piece of a tapered Shift-click line after the first is marked
  (`BrushStroke.joins_previous`); the renderers take the line's pieces by their maximum and combine the line with its
  brush once, by its rule. This holds for every brush.
- Live strokes follow Alt. While a stroke is painted live, every preview takes the previous one back and places
  the stroke where it now belongs, so pressing or releasing Alt mid-stroke changes the whole stroke between paint and
  erase. The gesture stays one undo step.
- A live stroke takes back only its own preview, and always all of it. Each stroke carries the number its first send
  returned, in memory only (never saved); a later send takes back exactly the strokes with that number and a brush it
  started that holds nothing else. Strokes another sender places meanwhile and AI results that land mid-stroke stay.
  A mask the stroke made goes with it only while nothing else has changed that mask; after any other change (its
  sliders, name, Refine, sections, components, Invert, an AI result, a paste, a sync, Undo or Redo) it stays.
- An inverted mask with no shapes selects the whole photo, and renders that way. Masks saved by earlier versions
  with Invert and no shapes still render as before.
- A failed Find Subject request removes only a mask made for it.
- A radial added with Invert through `mask.addComponent` is inverted once, not twice.
- Preset masks that select the same (whether a stroke started a brush, or Inverts that cancel) count as the same mask.

## Compatibility
- Libraries this build saves use catalog format 37, which earlier builds refuse to open. Edits whose Inverts between
  components change what a mask selects, an erase whose coverage adds up, or a Shift-click erase line wait until that
  upgrade is written. Plain strokes, including Shift-click paint lines, save as before. Another open pull request also
  wants format 37; whichever lands second takes the next number.
- Saved strokes and masks render exactly as before. Only new erase lines and new edits that use the features above
  render differently.
- No render cache or look version changes.

## Automation
- `mask.brushStroke` answers with a `stroke` number. Sending the growing stroke again with `continue` set to that
  number takes back what that number placed on the active photo, wherever it is now, then places the stroke where
  erase and the selected mask now send it.
- `continue: true` still works: it takes back the last stroke sent in this session to the mask the stroke goes to
  that is still there. With none, the stroke is added as new. A number that was never given is refused.
- `docs/control-protocol.md` describes the reading of a mask, deleting components, stroke routing, lines and live
  strokes.

## Tests
- Develop, pipeline, engine and catalog tests for Inverts between components, routing, accumulating erases, the line
  rule, unmarked strokes rendering bit for bit as before, the format 37 guard and fixture, and live strokes with Alt
  changed once, twice and three times, then undo.
- A property test builds masks from random Add, Subtract, Intersect and Invert steps, then deletes shapes in any order
  with Invert, new shapes, duplicates and pastes between the deletes, and checks the render after every step against
  the written model.
- Engine tests for live strokes beside other changes, with a number and with `true`: an AI result or another sender's
  stroke on the same mask, twenty strokes of another sender, a change to another mask, another mask selected, a photo
  switch, undo, a mask copied mid-stroke, the same stroke sent again after its undo, a continue with nothing to
  continue, and a mask the stroke made that something else changed.
- UI tests drag a live stroke on a shape mask and change Alt mid-drag, and send an agent's stroke mid-drag.
- GPU equivalence cases for inverted masks, a first shape combined by its operation after Inverts that cancel,
  accumulating erases and erase lines in a user's brush. They skip without a GPU.
