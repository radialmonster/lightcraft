Reviewed: 4f7d56df374f7c4f0c687e5452d990d5062a3f40
Verdict: NOT CLEAN

Review of #5582 as a whole at claude/5582-d5 against its merge base with storytold main (1abf8c581). The only new commit is 4f7d56df3 (format 36 fixture, preset nits); everything up to 98a649dc6 was reviewed in the d3 and d4 rounds and is unchanged outside crates/catalog tests/docs and crates/develop/src/presets.rs.

Neighbour list (mine, made before reading the author's report)
- Fixture rule: every_format_has_a_fixture_that_opens_as_it_was, fixture(), WITHOUT_FIXTURE, tests_stored::fixture_ops / fixture_library / write_this_formats_fixture, journal.rs module docs on fixtures.
- Older fixtures v6-v9 that run through fixture_ops(<36).
- The fields the fixture must pin: Mask.inverted_prefixes, BrushStroke.accumulate, BrushStroke.joins_previous, MaskComponent.from_stroke (serde names, skip/default forms).
- Format-36 guard: settings_have_mask_boundaries, needs_snapshot_for, open-time requires_upgrade, append refusal message.
- Where joins_previous is set (engine connected_strokes) and read (pipeline masks.rs, GPU), so ordinary paint lines do not trip the guard in a deferred library.
- Presets: same_shapes / add_masks (dedupe), copy/paste and sync through it.
- Web wire, XMP sidecar, tests_grids literals (from_stroke field).
The author's list covers the fixture test and presets; it does not list the guard or joins_previous's producer, which I checked (below).

New commit, checked closely
- tests_stored.rs:211-255 mask_boundary_ops: one SetDevelop on photo 8 with an inverted_prefixes {1} mask, a Linear Add and a from_stroke Subtract brush of two accumulate paint pieces, the second joins_previous. That is the form the engine writes for a soft erase on a shape mask (masks.rs connected_strokes sets joins_previous only when accumulate, masks.rs:322,333). Gated at version >= 36, so v6-v9 expected libraries are unchanged. Made-up data (names, coordinates, a 2026-12-27 timestamp).
- fixtures/v36-catalog.{snap.json,log.jsonl}: snapshot starts with version 36; log seq 4-13 is fixture_ops(36), the last record holds the mask with all four fields in serialized form (inverted_prefixes [1], accumulate true, joins_previous true, from_stroke true). No CRLF. No ATTRIBUTION entry, as for v6-v9 (xtask assets does not match json/jsonl).
- tests_format_version.rs: 36 arm added; WITHOUT_FIXTURE and its doc identical to main (10..=35). journal.rs fixture doc identical to main.
- presets.rs same_shapes: destructures MaskComponent with from_stroke: _ and compares the same four fields as before; doc comments back on the right functions. Behaviour unchanged.

Regression pass (whole PR vs main)
The d4 list still holds, as no production code changed since: existing masks render the same CPU and GPU (alpha key hash changes once); a legacy invert-only empty mask renders nothing; Add/Subtract/Intersect on inverted masks combine with the visible selection; erases on shape masks go into an accumulating Subtract brush and a tapered erase line counts once; failed Subject removes only a mask made for it; a deferred 34/35 library keeps edits with boundaries or accumulating erases unsaved until the upgrade (NotSaved, as for mask effects) while plain strokes, including tapered Shift-click paint lines (joins_previous stays false without accumulate), save as on main; presets dedupe as main and also ignore from_stroke. All intended by #2677 and the review threads. The new commit adds no difference from main in production code.

Outside reader's pass: no UI-thread work, messages, background jobs or test waits added by this commit.

Findings
None.

Nits
None new.

Out-of-scope follow-ups (as listed before; both are on main in code this PR does not change)
- craft-i18n entry for "Inverted above" (crates/ui-egui/src/panels/masking.rs).
- A tapered Shift-click line of real erase strokes in a plain brush compounds where pieces overlap (pipeline masks.rs erase branch, mask.wgsl), as on main.

Checks run (RUST_TEST_THREADS=2, at 4f7d56df3)
- cargo test -p lightcraft-catalog -p lightcraft-develop --lib: 624 passed (5 ignored), 110 passed.
- cargo clippy -p lightcraft-catalog -p lightcraft-develop --lib --tests -- -D warnings: pass. cargo fmt --all -- --check: pass.
- Half-right runs (each reverted): serde skip_deserializing on BrushStroke.joins_previous, and on MaskComponent.from_stroke: every_format_has_a_fixture_that_opens_as_it_was fails at tests_format_version.rs:1042 each time. (The author reports the same for renames of inverted_prefixes, accumulate and joins_previous; d4 showed a missing fixture fails.)
Not run: engine, pipeline, gpu, ui-egui suites (no code there changed since the reviewed d3/d4 heads), cargo xtask wasm, cargo xtask ci, a native GPU.

Root cause
(Added for the root-cause check at the same head, 4f7d56df3, over the whole pull request. I found each cause from the code before reading the author's report; verdict changed to NOT CLEAN for finding R1.)

R1 (medium) A tapered Shift-click line counts once only in the form this PR added; the cause is still in place.
- Cause: connected_strokes (crates/engine/src/cmd/masks.rs:299-342) stores one Shift-click line as many overlapping strokes, and rasterize_brush (crates/pipeline/src/masks.rs:1482-1523; GPU combine codes in crates/gpu/src/render.rs:2239 and mask.wgsl) combines them stroke by stroke. That only works for max-combined paint. Every combine rule that is not idempotent builds up where the pieces overlap: erase strokes (o*(1-a), the unchanged erase branch at masks.rs:1518) and accumulate strokes.
- What the PR did: it added joins_previous plus the LineCoverage buffer only for accumulate strokes (masks.rs:322 "let joins = to.accumulate"; brush_dabs_within: joins = accumulate && !erase && joins_previous). That fixes the one form the review reported, not the cause. It is a new flag plus a special case. The author's test (a_tapered_soft_erase_counts_once_where_its_pieces_overlap) states the rule in general terms: "the pieces are one erase, so where they overlap it takes what one piece takes".
- Same fault, other path (probe, run at this head and then removed): a brush mask painted full, a soft erase (size 0.04, flow 30), then a Shift-click erase to size 0.12, feather 60, flow 50. That is the same line as the author's test, drawn into a brush the user made, where strokes stay erase. The line is cut into 23 erase pieces, none joins_previous. At pixel (22,17), erasing once (1-max of the pieces) leaves 0.597; the brush renders 0.060. The same input on a shape mask counts once. So the result depends on which kind of brush receives the stroke. The earlier review listed this as a follow-up "as on main". But this PR changes connected_strokes and rasterize_brush and adds the line machinery there, and under the root-cause rule that leaves a symptom fix.
- Fix at the cause: connected_strokes marks every piece after the first of every line as joins_previous, whatever the stroke stores. rasterize_brush and the GPU path take a line's pieces by max (the LineCoverage buffer already does this), then apply the line once by its own rule: max for paint (no change), o*(1-a) for erase, o+a-o*a for accumulate. Saved strokes carry no joins_previous, so they render as before. Only new erase lines change, and the format-36 guard already covers joins_previous. Test: the probe above, for both a user brush and a shape mask, CPU and GPU equivalence.

The other fixes remove their causes, with my reasons:
- Inverted masks (#2677). Cause: one whole-mask invert was applied after every component, so a shape added after Invert combined with the selection before the inversion. Fix: inversion boundaries in the expression (Mask.inverted_prefixes), made where shapes are added (Mask::append_component). I grepped every production components.push/insert. Each add goes through append_component: mask.addComponent, add_sam_subject and the brush stroke. Duplicate and remove go through duplicate_component and remove_component. There is no reorder command. Imported values are cut back by keep_in_range/retain_interior_inversions. The index set is kept in step by hand, but in one type, and no path bypasses it.
- Strokes after an inversion. Cause: a stroke went into the mask's last brush whatever inversions lay over it. Fix: the routing itself (brush_for_stroke_mut, visible_group_start, grows_visible). from_stroke stores where a brush came from, which its op cannot tell (a user's Subtract brush and an erase's Subtract brush look the same). The flag is the state the decision needs, not a patch.
- Soft erases accumulating. Cause: an erase on a shape mask is stored as paint in a Subtract brush, and paint combines by max. accumulate gives such paint the erase rule (same algebra as o*(1-a)). This sits at the representation, so it is a cause fix. R1 is about how lines of any rule combine.
- Empty inverted masks. Cause: "has components" stood in for "selects something". Fix: one predicate (Mask::selects) used by the renderers, overlays, lens blur, grain, haze and the planes. I checked the remaining components.is_empty() uses. detail/masks.rs:1098 is an outline with no shape to draw. cmd/masks.rs:1147 deletes a mask whose last component is deleted, as main does. segment.rs:892 is gated on new_mask. None of them leaves the symptom reachable.
- Failed Subject request. Cause: "empty after removal" stood in for "made for this request". SubjectFill.new_mask records that directly.
- Radial invert applied twice on mask.addComponent. Cause: the invert parameter was read by both the component and the shape. The shape now reads it only for mask.add, at the point where the parameter is read.

Checks for this section: probe test in lightcraft-engine --lib at 4f7d56df3 (fails as described above, then deleted); greps listed above. Nothing else run for this section.
