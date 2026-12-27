# 5582-d4 report

Branch: claude/5582-d4
Head: 98a649dc6b2da70590f4972d166a95d5055d3dbf (one merge commit)
Parents: 0c094ab588933af1c9e085ec8aaf582fa5f16835 (claude/5582-d3, the PR head) and 1abf8c58199c781359ad4be4105f5ab43277b693 (storytold/lightcraft main)
Merge base before: 5d65e78e5

## Conflicts and how they are settled
- crates/catalog/src/journal.rs: main replaced the format table in the module docs with the FORMATS array (one row per format, VERSION = newest row that is here) and took 35 for Lens Blur bokeh shapes (BOKEH_FORMAT_VERSION, logged under a journal tag older builds refuse; no snapshot needed). Settled: main's FORMATS kept; this branch's row added as format 36; MASK_BOUNDARY_FORMAT_VERSION = 36; VERSION now comes from FORMATS (36). The "upgrade must succeed before opening" sentence keeps both: inverted mask selections (this branch) and a snapshot stating other develop defaults (main). Module intro and needs_snapshot_for doc say "before v36".
- crates/catalog/src/tests_format_version.rs: main rewrote op_variants_are_versioned (reads every Op tag from serde, checks FORMATS flags) and dropped the NEWEST_FIELDS check this branch had bumped to 35. Settled: main's version taken whole (it needs nothing from this branch: no new op). Main's fixture rule (every format from 6 on has a fixture unless in WITHOUT_FIXTURE) would fail for 36: WITHOUT_FIXTURE is 10..=36, as main did for its own 35. Writing a v36 fixture would satisfy the rule instead; left as a follow-up since the brief allows only what the merge needs.
- docs/catalog-persistence.md: both sentences kept in one paragraph (mask boundaries wait for a format 36 snapshot; bokeh shapes don't wait for 35, they use a tag; the stated-defaults upgrade rule), wrapped to the paragraph's width (also the d3 review nit).

## Numbers now
Catalog format: main 35 (bokeh), this branch 36 (mask boundaries). No render cache, look or other version constant changed on either side for masks (main's media cache encode version is for smart previews, unrelated). The alpha cache key changes through the mask hash, as before the merge.

## What merged without a conflict, checked
- New MaskComponent literals on main without from_stroke: crates/pipeline/src/looks.rs (test helper) and crates/catalog/src/tests_stored.rs (fixture library): both now name from_stroke: false. cargo check --workspace --all-targets passes, so there are no others.
- Main's new mask users: lens_blur tests with focus masks, AI mask paste key per selection (segment/paste.rs), looks tests with a full-cover mask. None evaluates masks outside the shared mask code this branch changed; the GPU suite (below) covers lens blur through masks in both orders.
- Presets/copy: main's bokeh to_json_for_merge and LensBlur group; no mask comparison changed there.
- Catalog guards: main's tag chain (BokehShape) runs in append after needs_snapshot_for, so an op with both a bokeh shape and a mask boundary in a library below 36 is refused before tagging; one with a bokeh shape only is tagged as main does. Main's format_version_constants test now also guards 35 vs 36.
- The v7 to v9 fixtures main added read with from_stroke absent (skipped when false), so they open as before.

## Tests
- tests_format_version: mask_boundaries_wait_for_a_durable_upgrade now runs from formats 34 and 35; older_catalogs_already_carrying_mask_boundaries_require_an_upgrade from 33, 34 and 35. New bokeh_shapes_and_mask_boundaries_each_keep_their_format_rule: in a deferred 34 or 35 library an edit with both is refused and the log unchanged, a bokeh shape alone is appended; a 34 or 35 library holding both (snapshot or log) is refused while the upgrade can't be written, untouched, then upgrades and keeps both after reopening.
- presets: a_preset_mask_differing_only_in_its_whole_mask_invert_is_skipped also checks a mask differing only in from_stroke is skipped, both directions.
Half-right versions tried: MASK_BOUNDARY_FORMAT_VERSION left at 35: the new test, both older mask-boundary tests and format_version_constants_are_distinct_and_end_at_version fail. Preset compare back to components ==: the preset test fails.

## Nits of the d3 review
- MASK_BOUNDARY_FORMAT_VERSION doc: reworded (from_stroke came with it but doesn't wait for it).
- BrushStroke.accumulate doc: names the Add brush under a whole-mask Invert too.
- Preset dedupe ignores from_stroke (same_shapes in crates/develop/src/presets.rs), with the test above.
- docs/catalog-persistence.md wrap: done in the merged paragraph.

## Checks (RUST_TEST_THREADS=2)
Run: cargo check --workspace --all-targets (pass); cargo test -p lightcraft-catalog --lib (624 passed, 5 ignored); -p lightcraft-develop --lib (110 passed); -p lightcraft-engine --lib persist mask preset (370 passed, 1 ignored); -p lightcraft-pipeline --lib masks (55 passed); -p lightcraft-ui-egui --lib tests::masking (174 passed, 1 ignored); lightcraft-gpu tests it, whole binary, and mask_geometry on the software adapter (LIGHTCRAFT_GPU_ALLOW_SOFTWARE=1; 67 passed, 2 ignored; 2 passed; no skips; without the variable they skip, no adapter); cargo clippy -p lightcraft-catalog -p lightcraft-develop -p lightcraft-pipeline --all-targets -- -D warnings (pass); cargo fmt --all -- --check (pass); cargo xtask wasm (pass, after adding the wasm32 target here; its warnings are in ui-egui files the merge doesn't change).
Not run: cargo xtask ci, full engine/pipeline/ui-egui suites, a native GPU.

## Follow-ups
- A v36 fixture (tests_stored::write_this_formats_fixture) instead of listing 36 in WITHOUT_FIXTURE.
- Carried over: craft-i18n entry for "Inverted above"; tapered Shift-click line of real erase strokes in a plain brush compounds where pieces overlap.

REVIEW: Merge of main (bokeh took catalog format 35): this change is now format 36 in FORMATS, its guard, docs and tests; both formats' rules hold and a test covers a library with both; main's new MaskComponent literals name from_stroke; review nits done (preset dedupe ignores from_stroke, two doc comments).

## Pull request text
Body sentence (replaces the d3 one): "Libraries this build saves use catalog format 36, which earlier builds refuse to open; edits that carry an Invert between a mask's components, or erases whose coverage adds up, wait until that upgrade is written."
Version numbers at merge: "Catalog format 36 (main is at 35, Lens Blur bokeh shapes). No render cache or look version changes."
Add: "Preset masks that differ only in whether a stroke started a brush count as the same mask."
