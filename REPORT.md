# Report 5582-d8 (PR #5582)

Branch: claude/5582-d8
Head: 8a00935609bb9a7d776ed44c1e1efe87b3463f84
Start: claude/5582-d7 2807f7f3f7ec82591bfc183f284fda7b835be120
Base: upstream/main 076d19650933996359858a773f952f6a782fac80, merged as its own commit (24c255ece633c41292b9309c1e907a0f9958732e)
Commits: the merge, then one fix commit (8a0093560).

## Merge of main
Main took catalog format 36 (when a photo moved to Recently Deleted). This pull request's format becomes 37: row 37 in
`FORMATS`, `MASK_BOUNDARY_FORMAT_VERSION = 37`, the fixture `v37-catalog.*` written by `write_this_formats_fixture`
(main's v36 fixture kept byte for byte as main wrote it; the fixture ops add the mask edit from 37 on, after main's
dated deletion from 36 on), the guard tests now also start from a format 36 library (`for version in [34, 35, 36]`),
and docs (`journal.rs` module docs, `catalog-persistence.md`). Conflicts were only in those four places. Another open
pull request of ours also wants 37; whichever lands second moves. Render cache and look versions: not touched by this
pull request.

## Threads
- PRRT_kwDOU1ac_M7JQY8X (wanikhawar 12-27, P3, Alt changed during a live brush drag): fixed. Every send of a live
  stroke takes back what that stroke placed and places it where Alt and the selected mask now send it. The stroke's
  earlier version is now found by the number it carries, so it is taken back even when something else changed the
  same mask meanwhile (an AI result, another sender's stroke). Before this round, a change like that left the earlier
  version in place, so the stroke was stored twice. Suggested reply: "Fixed in 8a0093560: a live stroke carries the
  number its first send returned, and each later send takes back exactly the strokes with that number (and a brush or
  mask it started that holds nothing else), then places the stroke where Alt and the selected mask now send it.
  Changes others made to the mask meanwhile stay; the stroke is stored once."
- Review d7 finding 1 (a change to the same mask doubles the stroke): true. Fixed at the cause (below). Tests:
  a_live_stroke_after_a_change_to_its_own_mask_is_stored_once (the review's probe, numbered and bare `true`),
  an_ai_result_in_mid_drag_keeps_the_live_stroke_once, a_live_stroke_keeps_a_stroke_another_sender_put_on_its_mask
  (was the test asserting the doubling; it now asserts one stroke).
- Review d7 finding 2 (deleting the first shape between two inversions changes the selection): true. Fixed in
  `Mask::remove_component` for every caller, with a representation for "starts from nothing, first shape by its
  operation" (`Mask.first_by_op`), rendered alike on CPU and GPU. Tests below.
- Review d7 finding 3 (eight strokes evict the live stroke's record): true, and gone with the record list: nothing is
  kept per stroke but the number on it. Test: a_live_stroke_survives_twenty_strokes_of_another_sender.
- Review d7 nit (Alt reply claims the preview is always taken back): the reply above says only what holds now.

REVIEW: d7 review findings 1 to 3 fixed at their cause with tests that fail without the fix; the line rule untouched.

## Root cause
Symptoms: (1) an AI result or another sender's change to the live stroke's own mask between two previews stores the
stroke twice (the erase is taken twice); (3) twenty strokes of another sender in between do the same; (2) deleting the
first shape of "Invert, A, Invert, B Subtract" makes the mask select B instead of nothing.
- Why (1): the continue took back its preview only while the whole mask still equalled the snapshot it left
  (`cmd/masks.rs` d7:528 `current.masks.contains(&l.after)`); any other change failed the comparison and the stroke
  was placed again (probe: 2 strokes, review d7).
- Why (3): the snapshots lived in a list bounded at 8 (d7:621); other strokes pushed the record out.
- Why both: "which part of this mask is my last preview" was answered by comparing a stored copy with the current
  state. That was the decision under all three rounds: d5 compared the brush's last stroke, d6 the whole mask list, d7
  the whole mask. Every round narrowed what was compared, and every other change to the compared thing still broke it.
  Stop: below is the plain placement of a stroke, which is right.
- Fix (the brief's preferred design): the number a `mask.brushStroke` returns is put on the strokes it places and on
  a mask it makes (`LiveMark`: session memory only, `#[serde(skip)]`, equal whatever it holds). A continue takes away
  exactly the strokes with that number in the active photo's masks, a stroke-started brush (`from_stroke`) left
  empty by that (through `remove_component`, so its inversion boundary goes back too), and afterwards a mask that
  number made and that holds nothing but empty brushes; then the stroke is routed by the ordinary code. Nothing is
  compared and nothing is evicted, so no change by anyone else can make the preview unrecognisable.
- Deeper look: the mark is "not compared", but one thing in the code does use equality as identity: the catalog's
  shared settings values (`catalog/src/shared.rs`), which hand a photo the value already held when an equal one comes
  in. An agent re-sending a stroke after undoing it produced settings equal to the undone ones, and got their value
  back with the old number on the stroke; its continue then found nothing and stored the stroke twice
  (a_stroke_sent_again_after_its_undo_keeps_its_own_number fails without the rule). Settings carrying a mark are now
  never shared, the rule that already holds for a negative zero. In the same way a fresh session given another
  session's settings got that session's marks (the test setup of a_continue_with_no_preview_never_takes_another_stroke).
- Why (2): `remove_component` cancels the two boundaries around a removed shape; at 0 that left the next shape first
  and "used as is", which ignores its operation, while the two inversions had made it combine with a computed empty
  selection. The mask had no way to say "starts from nothing and combines by the operation". `Mask.first_by_op` says
  it; `Mask::first_as_is` (routing), `masks::evaluate_one` (CPU) and `render.rs` (GPU) read it; the format 37 guard,
  the alpha key and the preset dedupe include it. Saved data never had it, so old masks render as before.
- Other symptoms of the same cause, now covered: a mask copy made mid-drag (its strokes are forgotten by the copy, so
  the continue leaves it alone); a gesture that made a mask and then moved to another one (the made mask goes, by its
  mark); Alt and mask.select mid-drag; a photo switch; undo.

## Cases the brief asks about (each with the number and with a bare `true`)
- Review probes: own-mask change (stored once, both); remove_component probe (selects nothing).
- AI result on the same mask in mid-drag: the result stays, the stroke once (both).
- Another sender's change of the same mask: their stroke stays, the live stroke once (number). With bare `true` the
  last stroke sent to that mask is theirs and is taken, as on main.
- Twenty strokes of another sender between two previews: all stay, the stroke once (number: same mask; bare `true`:
  another mask).
- Undo of the preview: with the number the stroke is placed as new and the earlier stroke stays; with bare `true` the
  last stroke this session sent to that mask that is still there is replaced, as main replaced the brush's last.
- Photo switch: the first photo keeps its preview; the stroke is placed anew (both).
- Alt (once, twice, three times, then undo; both); mask.select: with the number the preview leaves the old mask, which
  is as it was; with bare `true` the old mask keeps the preview and the newly selected mask's last stroke from this
  session is replaced (as main).
- Bare `true` with nothing sent to that mask in this session (or masks read from the library): the stroke is added as
  new. A number never given is refused.

## Neighbour list
- mask.brushStroke continue senders: masks panel live stroke and release (unchanged: sends the number), control
  channel and MCP (same command, covered), released clients with bare `true` (covered). lensBlur.brushStroke (own
  command, strokes unmarked: not affected).
- The mark on saved data: catalog log and snapshot, XMP sidecars, presets, copy/paste/sync (all through JSON:
  `serde(skip)`, covered by the round-trip setup of a_continue_with_no_preview_never_takes_another_stroke), web
  wire (JSON, not affected), render and alpha cache keys (hash fields, `live: _`; not affected), equality (history
  folding, "is edited", version checks: equal whatever the mark; not affected).
- In-memory copies: catalog shared values (changed: marked values never shared), mask.duplicate and component
  duplicate (changed: the copy forgets marks), undo/redo history steps (clones keep marks: a redo restores the
  preview with its number, which a continue then takes back; intended), virtual copies and versions (in-memory
  clones; a continue acts only on the active photo, and a gesture cannot change photo; not affected).
- Session: `live_stroke_serial` per session (unchanged); the record list `live_strokes` removed.
- Inversion boundaries: `remove_component` (changed; callers mask.component delete, take-back of a stroke brush),
  `duplicate_component` (not affected: inserts after index), `append_component`, `toggle_invert` (not affected; a mask
  that loses its last shape clears `first_by_op`), `retain_interior_inversions` (not affected), routing via
  `first_as_is` (changed), CPU `evaluate_one` and GPU `render.rs` (changed, one rule each), `mask.wgsl` (the host
  picks op 0 "as is" for the first shape; no rule in the shader), alpha key (changed), format guard (changed), preset
  dedupe (changed), masks panel "Inverted above" marker (not affected: no marker for a cancelled pair).
- Failure part way: a refused send changes nothing (the masks edit is one closure, applied only on success).

## What changed
- `develop`: `LiveMark` on `BrushStroke` and `Mask`; `Mask::take_back_live`, `made_live_and_empty`,
  `last_live_stroke`, `forget_live`; `DevelopSettings::has_live_marks`; `Mask.first_by_op` and its rule in
  `remove_component` and `first_as_is`.
- `engine`: `mask.brushStroke` marks what it places, a continue takes that back and routes afresh; the record list,
  its bound and the restore/remake code are gone. `mask.duplicate` copies forget marks.
- `catalog`: marked settings are never shared; `first_by_op` is part of the format 37 guard and row.
- `pipeline`, `gpu`: the first shape honours its operation under `first_by_op`; alpha key hashes it.
- `docs/control-protocol.md`: continue and component removal described as they are now.
- Size (code lines, comments and blank lines not counted, fix commit vs d7): engine −65 +23; develop +47 for the mark
  (type 8, fields 6, lookups 12, take-back 10, made-and-empty 3, copies forget 10) and +10 for `first_by_op`; catalog
  +3 −2. The live-stroke mechanism is about even with what it replaces (−67 +71), not smaller: the snapshot state is
  gone, and the lines it adds beyond the replacement are the copies forgetting the mark (10) and the shared-value
  rule (4), which whole-mask snapshots did not need.

## Tests (fail without the change)
- Engine (crates/engine/src/tests/mask_geometry.rs), new: a_live_stroke_after_a_change_to_its_own_mask_is_stored_once,
  an_ai_result_in_mid_drag_keeps_the_live_stroke_once, a_live_stroke_survives_twenty_strokes_of_another_sender,
  a_copy_made_in_mid_drag_keeps_its_strokes, a_stroke_sent_again_after_its_undo_keeps_its_own_number,
  a_live_stroke_after_an_undo_is_added_as_new (was ..._after_another_change_...); changed:
  a_live_stroke_keeps_a_stroke_another_sender_put_on_its_mask (no doubling), mask.select and photo switch tests now
  run numbered and bare; the eviction part of a_continue_with_no_preview_never_takes_another_stroke removed.
- Pipeline: deleting_the_shape_between_two_inversions_at_the_start_keeps_the_selection (review probe 2),
  removing_any_shape_leaves_the_mask_without_it (proptest: random Add/Subtract/Intersect/Invert sequences, each
  shape removed, compared with the expression without it at fractional coverage).
- Catalog: a_live_stroke_mark_is_never_shared. GPU: a_first_shape_combined_by_its_operation_matches_cpu (skips here,
  no adapter).
- Reverted runs: d7's engine code with the new tests: 5 fail (own-mask change, AI result, same-mask sender, twenty
  strokes, undo with bare `true`). `remove_component` rule dropped: both pipeline tests fail. CPU renderer ignoring
  `first_by_op`: both fail. Shared-value rule dropped: the catalog test and 2 engine tests fail (retry after undo,
  fresh session).
- Half-right versions tried, each fails a test: made mask not removed (made-mask test); bare `true` as "the session's
  last number" instead of the mask's (5 tests); emptied stroke brush left in place (the Alt test fails).
- The copy test passes on d7 too (d7 compared whole masks); it guards the mark design.

## Regression pass (whole diff vs main)
As in the d7 review (routing, accumulate, line rule, format guard, preset dedupe, radial invert once, failed
Subject, `Mask::selects`), plus this round:
- `continue: n`: d7 restored a snapshot only if the mask was unchanged; now takes back the strokes marked n whatever
  else changed. Differs from d7 where the mask changed between sends (now once, was twice) and where many strokes came
  in between (now once). Main had no numbers.
- `continue: true`: main replaced the brush's last stroke. Now the strokes of the highest number in the target mask
  (the last this session sent there that is still there). Same as main in ordinary use (first send then continues).
  Differs from main: no stroke from this session in the mask (now added as new; main replaced a stroke loaded from
  the library); the stroke had been re-routed into another brush by Alt (now found, main replaced another brush's last
  stroke). Differs from d7: after an undo of the preview (now replaces the last remaining one, as main; d7 added).
- `remove_component`: differs from main only on masks with boundaries (new in this pull request); without one,
  `first_by_op` is never set, so removing a first Add before a Subtract still leaves the Subtract used as is, as on main.
- Catalog sharing: differs only for settings holding a mark (never saved, so never in a library read).
- Render: `first_by_op` false on every saved mask, so every saved mask renders as before.
Outside reader's pass: no UI-thread wait or folder probe added; replies carry the send's own number; no delayed
cleanup (the take-back runs inside the send); tests drive commands, no waits or frame counts.

## Checks
Run (RUST_TEST_THREADS=2, at 8a0093560):
- cargo fmt --all -- --check: pass.
- cargo clippy -p lightcraft-develop -p lightcraft-pipeline -p lightcraft-catalog -p lightcraft-engine -p lightcraft-gpu
  --all-targets -- -D warnings: pass.
- cargo test -p lightcraft-develop --lib: 110 passed. -p lightcraft-pipeline --lib: 684 passed, 3 ignored.
  -p lightcraft-catalog --lib: 631 passed, 5 ignored (after the merge alone: 630 passed).
- cargo test -p lightcraft-engine --lib -- mask brush stroke undo: 333 passed.
- cargo test -p lightcraft-ui-egui --lib -- tests::masking brush: 212 passed, 1 ignored.
- cargo xtask wasm: pass after adding the wasm32 target (warnings only, in ui-egui files this change does not touch).
- The revert and half-right runs listed under Tests.
- Shader searched: mask.wgsl has no "first shape" rule (the host passes op 0 for a shape used as is), so the rule
  lives in render.rs only.
- Other systems: the changed structs (`BrushStroke`, `Mask`) are built with `..Default` everywhere outside develop;
  the only exhaustive patterns (pipeline `alpha_key`, `hash_shape`) are updated; no cfg(windows/macos/wasm32) code
  builds them field by field (searched); the wasm check compiles the wasm side.
Not run: cargo xtask ci / ci --quick, layers, parity, assets, the full engine and ui-egui suites, the mcp tests, GPU
equivalence (no adapter here; the new case skips), benchmarks, Windows/macOS builds.

## Follow-ups
- XMP sidecars read by an older build compound erase lines and drop accumulate and `first_by_op` (no format gate on
  sidecars; from earlier rounds).
- An agent's mask.add or a stroke with an unknown id changes the session's selected mask (session-wide active_mask;
  main has it too).

## Draft PR title
Masks: Invert between components, brush strokes into the visible selection (#2677)

## Draft PR body
Fixes #2677

## What was wrong
A mask's Invert was applied once, after every component. So a shape added after Invert combined with the selection
before the inversion: Add, Subtract and Intersect acted on what you no longer saw, and brush strokes after Invert
went into a brush that the inversion then reversed.

## What this changes
- Invert between components. A mask stores where Invert sits between its components (`Mask.inverted_prefixes`),
  and the CPU and GPU renderers complement the coverage built so far at those points. Shapes added after Invert
  combine with the visible selection. Duplicating a component keeps the boundaries in step; imported values are cut
  back to valid positions.
- Deleting a component takes it out of the selection. The inversions just before and after it cancel. Where they meet
  before the first shape, what is left still starts from nothing and combines with it by its operation
  (`Mask.first_by_op`), so a Subtract or Intersect there selects nothing, as it did before the delete.
- Brush strokes go into the visible selection. Paint grows what you see and erase takes from it, whatever
  inversions lie under the brush. A stroke that would land in a brush under an inversion starts a new brush past
  it (Add for paint, Subtract for erase). A brush the user made keeps working as before.
- Soft erases add up. An erase on a shape mask is stored as paint in a Subtract brush, marked so that its coverage
  adds up (`BrushStroke.accumulate`), so separate soft erases over one spot keep taking from it.
- A Shift-click line counts once. A tapered Shift-click line is cut into overlapping pieces. Every piece after the
  first is marked (`BrushStroke.joins_previous`), and the renderers take the line's pieces by their maximum and
  combine the line with its brush once, by its rule. This holds for every brush.
- Live strokes follow Alt. While a stroke is painted live, every preview takes the previous one back and places
  the stroke where it now belongs. Pressing or releasing Alt mid-stroke changes the whole stroke between paint and
  erase, and no brush or mask from an earlier preview is left behind. The gesture stays one undo step.
- A live stroke takes back only its own preview, and always all of it. Each stroke carries the number its first send
  returned, in memory only (never saved). A later send takes back exactly the strokes with that number, and a brush
  or mask it started that holds nothing else. Everything else stays as it is: strokes another sender (an agent on the
  control channel or MCP) places meanwhile, on any mask, and AI results that land in the middle of the stroke, also
  on the same mask. The stroke is stored once.
- An inverted mask with no shapes selects the whole photo, and renders that way. Masks saved by earlier versions
  with Invert and no shapes still render as before.
- A failed Find Subject request removes only a mask made for it.
- A radial added with Invert through `mask.addComponent` is inverted once, not twice.
- Preset masks that differ only in whether a stroke started a brush count as the same mask.

## Compatibility
- Libraries this build saves use catalog format 37, which earlier builds refuse to open. Edits that carry an Invert
  between a mask's components (or a pair of them cancelled by a delete), an erase whose coverage adds up, or a
  Shift-click erase line wait until that upgrade is written. Plain strokes, including Shift-click paint lines, save
  as before.
- Saved strokes and masks render exactly as before. Only new erase lines and new edits that use the features above
  render differently.
- No render cache or look version changes.

## Automation
- `mask.brushStroke` answers with a `stroke` number. Sending the growing stroke again with `continue` set to that
  number takes back what that number placed on the active photo, wherever it is now, then places the stroke where
  erase and the selected mask now send it.
- `continue: true` still works: it takes back the last stroke sent in this session to the mask the stroke goes to
  that is still there, as before. With none, the stroke is added as new. A number that was never given is refused.
- `docs/control-protocol.md` describes the inversion boundaries, deleting components, stroke routing, lines and
  live strokes.

## Tests
- Develop, pipeline, engine and catalog tests for boundaries, routing, accumulating erases, the line rule, unmarked
  strokes rendering bit for bit as before, the format 37 guard and fixture, and live strokes with Alt changed once,
  twice and three times, then undo.
- A property test builds masks from random Add, Subtract, Intersect and Invert steps, removes each shape in turn, and
  checks the render against the selection without that shape.
- Engine tests for live strokes beside other changes, each with a number and with `true`: an AI result or another
  sender's stroke on the same mask, twenty strokes of another sender, a change to another mask, another mask
  selected, a photo switch, undo, a mask copied mid-stroke, the same stroke sent again after its undo, and a continue
  with nothing to continue.
- UI tests drag a live stroke on a shape mask and change Alt mid-drag, and send an agent's stroke mid-drag.
- GPU equivalence cases for inverted masks, a first shape combined by its operation, accumulating erases and erase
  lines in a user's brush. They skip without a GPU.

## Checks
fmt, clippy -D warnings on develop, pipeline, catalog, engine and gpu (all targets), the develop, pipeline and catalog library tests, the engine mask, brush, stroke and undo tests, the ui-egui masking and brush tests and the wasm check ran and pass. GPU equivalence tests skip without a GPU here; cargo xtask ci, the mcp tests and the full engine and ui-egui suites were not run.

