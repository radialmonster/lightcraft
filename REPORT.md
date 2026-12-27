# 5582-d5 report

Branch: claude/5582-d5
Head: 4f7d56df374f7c4f0c687e5452d990d5062a3f40
Base: 98a649dc6b2da70590f4972d166a95d5055d3dbf (claude/5582-d4, which merges main 1abf8c581); main not merged again. One commit.

Root cause (d4 review finding 1): the merge gave this PR catalog format 36 but no fixture, and widened WITHOUT_FIXTURE to 10..=36 so main's fixture rule passed.

What changed
- crates/catalog/src/tests_stored.rs: mask_boundary_ops(), added to fixture_ops from version 36 on: a SetDevelop on photo 8 with a mask holding inverted_prefixes {1}, a Linear Add component and a from_stroke Subtract brush with two accumulate strokes, the second joins_previous. Made-up data only.
- crates/catalog/src/fixtures/v36-catalog.snap.json and .log.jsonl: written once by the ignored write_this_formats_fixture (from empty files).
- tests_format_version.rs: fixture arm for 36; WITHOUT_FIXTURE back to 10..=35 with main's doc text (now identical to main). journal.rs module docs back to "formats 10 to 35 have none" (identical to main).
- crates/develop/src/presets.rs (nits): same_shapes moved above add_masks's doc comment; it destructures MaskComponent { from_stroke: _, name, op, invert, shape }, so a new field is a compile error there.

Neighbour list: the fixture test (every_format_has_a_fixture_that_opens_as_it_was) is the only reader of fixture() and fixture_ops beyond the writer: changed. Older fixtures (6-9) use fixture_ops(<36): not affected, because the new ops are gated at >= 36. same_shapes has one caller (add_masks): behaviour unchanged, same fields compared. No ATTRIBUTION entry: the v6-v9 catalog fixtures have none and xtask assets does not match .json/.jsonl.

Half-right runs (each reverted after): serde rename of inverted_prefixes, of accumulate, of joins_previous, and serde(skip) on accumulate: each makes every_format_has_a_fixture_that_opens_as_it_was fail at its loaded == expected assert (tests_format_version.rs:1042). The d4 review already showed WITHOUT_FIXTURE 10..=35 without a fixture fails ("format 36 has no fixture").

Checks run (RUST_TEST_THREADS=2, at 4f7d56df3)
- cargo test -p lightcraft-catalog -p lightcraft-develop --lib: 624 passed (5 ignored), 110 passed.
- cargo test -p lightcraft-engine --lib -- persist mask preset: 370 passed, 1 ignored.
- cargo check --workspace --all-targets: pass.
- cargo fmt --all -- --check: pass. cargo clippy -p lightcraft-catalog -p lightcraft-develop --all-targets -- -D warnings: pass.
- cargo xtask wasm: pass (warnings in ui-egui files this commit does not touch).
Not run: cargo xtask ci, full engine/pipeline/gpu/ui-egui suites (no code there changed), a native GPU.

Follow-ups (carried over): craft-i18n entry for "Inverted above"; tapered Shift-click line of real erase strokes in a plain brush compounds where pieces overlap.

REVIEW: d4 merged main (this change is format 36, beside main's bokeh 35) and d5 adds format 36's fixture (inverted_prefixes, an accumulating from_stroke brush with a joins_previous piece), puts WITHOUT_FIXTURE and its docs back to main's 10..=35, and fixes the two preset nits.

PR body sentences of report-5582-d4, checked against 4f7d56df3
- "Libraries this build saves use catalog format 36, which earlier builds refuse to open; edits that carry an Invert between a mask's components, or erases whose coverage adds up, wait until that upgrade is written." True (MASK_BOUNDARY_FORMAT_VERSION 36, tests unchanged and passing).
- "Catalog format 36 (main is at 35, Lens Blur bokeh shapes). No render cache or look version changes." True.
- "Preset masks that differ only in whether a stroke started a brush count as the same mask." True (same_shapes ignores from_stroke; preset test passes).
- Add: "Format 36 has a fixture library that later builds must open as it was."
