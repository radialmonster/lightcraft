# 5582-d3 report

Branch: claude/5582-d3
Head: 0c094ab588933af1c9e085ec8aaf582fa5f16835
Base: e9bf770b7f91d795ba83fc878d2a74a4c93bc7da (claude/5582-d2), one commit; no merge of main (merge base with upstream main still 5d65e78e5)

## Finding 1: from_stroke alone is not format-35 content
What an older build does with such a mask: MaskComponent has no deny_unknown_fields, so a format-34 reader drops from_stroke and reads an ordinary Add brush holding paint strokes. It renders the same selection (from_stroke takes no part in evaluation, CPU or GPU). Its own stroke rule then paints later strokes into the last brush as it does with any brush (paint adds, erase erases that brush's paint). If it saves, the flag is gone and this build afterwards treats the brush as the user's: strokes go into it as sent, as on main. Nothing is lost or rendered differently. A from_stroke brush that does change the render always carries a gated field too: an erase on a shape mask is stored as accumulating paint in a Subtract brush (accumulate), a stroke on an inverted mask goes past a boundary (inverted_prefixes), and a tapered line of erases has joins_previous.
Root cause: settings_have_mask_boundaries (crates/catalog/src/journal.rs) counted c.from_stroke, which this build sets on any paint stroke on a mask with shapes.
Change: from_stroke removed from the predicate; format table row 35 lists inverted_prefixes, accumulate and joins_previous, and notes from_stroke needs no snapshot; docs/catalog-persistence.md now says an Invert between components or an erase whose coverage adds up needs the format 35 snapshot, and a brush a stroke started does not.

## Finding 2: presets
crates/develop/src/presets.rs add_masks: back to main's rule (skip a mask with the same name and components, whole-mask invert ignored) plus inverted_prefixes compared on top.

## Inverted above
It already goes through crate::i18n::tr with the English text as key, as AGENTS.md rule 16 asks; feature PRs add English only. Follow-up: craft-i18n entry for "Inverted above".

## Neighbour list
- Journal gates: needs_snapshot_for / append (covered by the predicate), open-time check of older snapshots and replayed log records (same predicate; covered by older_catalogs_already_carrying_mask_boundaries_require_an_upgrade), persist_changes in engine library.rs (changed behaviour through the predicate; engine test added).
- Other ops carrying settings (AddPhoto, SetVersions, SetHistory, PushHistory, Batch): all go through any_settings, covered.
- Presets apply/dedupe: changed (finding 2). Copy/paste and sync: go through presets/extract, covered by the same function. AI paste, crs import, XMP sidecar: do not compare masks; not affected.
- Render, CPU/GPU/web worker wire, alpha cache key: not affected (no render code changed).
- Undo/redo, photo switch: not affected (predicate only decides log vs. snapshot; edits stay queued exactly as before for gated content).
- Failed save part way: a gated edit still stays queued as NotSaved (engine test checks it); an ungated one is appended.

## Tests (RUST_TEST_THREADS=2)
- catalog tests_format_version: mask_boundary_settings now has inverted_prefixes, accumulate and joins_previous cases; mask_boundaries_wait_for_a_durable_upgrade also appends a from_stroke-only brush on a shape mask in a deferred library; older_catalogs_already_carrying_mask_boundaries_require_an_upgrade also opens a v34 library with such a brush in its log without an upgrade while the snapshot can't be written.
- engine tests::persist::a_paint_stroke_on_a_shape_mask_saves_while_the_upgrade_is_deferred: v34 library, snapshot refused; radial + paint stroke saves (unsaved none, on disk with from_stroke); after mask.invert, a stroke past the boundary is NotSaved and not on disk.
- develop presets::tests::a_preset_mask_differing_only_in_its_whole_mask_invert_is_skipped: same mask but invert true is skipped; same shapes with inverted_prefixes [1] is added.
Reverted runs: with journal.rs reverted, both catalog tests and the engine test fail (engine at the first brushStroke, NotSaved). With the invert comparison put back in presets.rs, the new presets test fails at the "skipped" assert.
Half-right versions tried: predicate without joins_previous (catalog tests fail on the joins_previous case); presets comparing neither invert nor inverted_prefixes (new test fails at the "added" assert, as does preset_masks_with_different_inversion_order_are_distinct).

## Other differences from main for masks people already have
Looked over the whole diff again (sidecar/XMP, develop.rs lens-blur brush, segment, presets, journal). Nothing beyond the d2r review's list: existing masks render the same; the remaining differences are the intended edit-routing ones listed there. This commit removes two: an ordinary paint stroke on a shape mask in a deferred library now saves as on main, and preset dedupe ignores the whole-mask invert as on main.

## Checks
Run: cargo fmt --all -- --check (pass); cargo clippy -p lightcraft-catalog -p lightcraft-develop -p lightcraft-engine --lib --tests -D warnings (pass); cargo test -p lightcraft-catalog --lib (622 passed, 4 ignored); cargo test -p lightcraft-develop --lib (108 passed); cargo test -p lightcraft-engine --lib persist mask preset (369 passed, 1 ignored), and persist again after the final edit (72 passed); cargo xtask wasm (pass).
Not run: full engine, pipeline, gpu and ui-egui suites (no code there changed), cargo xtask ci, a native GPU.

## Follow-ups
- craft-i18n: translation of "Inverted above" (crates/ui-egui/src/panels/masking.rs:555).
- Carried over: tapered ⇧-click line of real erase strokes in a plain brush still compounds where pieces overlap (pipeline masks.rs erase branch, mask.wgsl).

REVIEW: A brush a stroke started no longer needs the format 35 upgrade (an older build renders it the same), so a paint stroke on a plain shape mask saves in a library whose upgrade is deferred, as on main; preset masks are skipped by main's rule with only inverted_prefixes compared on top. Both with tests that fail without the change.

## Pull request text
Body sentence (replaces the d2 one): "Libraries this build saves use catalog format 35, which earlier builds refuse to open; edits that carry an Invert between a mask's components, or erases whose coverage adds up, wait until that upgrade is written. Another open pull request may also use 35; whichever merges later takes the next number."
What's New: unchanged.
