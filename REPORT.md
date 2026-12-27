Reviewed: 4f7d56df374f7c4f0c687e5452d990d5062a3f40
Verdict: CLEAN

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
