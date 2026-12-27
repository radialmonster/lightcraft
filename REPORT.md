Reviewed: 98a649dc6b2da70590f4972d166a95d5055d3dbf
Verdict: NOT CLEAN

Review of #5582 as a whole at claude/5582-d4 against its merge base with storytold main (1abf8c581, which is also the merge's second parent). The only commit no one has reviewed is the merge 98a649dc6; 0c094ab58 and older were reviewed CLEAN in the d3 round and are unchanged by the merge outside the files below.

Neighbour list (mine, before reading the author's report)
- Catalog format: FORMATS table and VERSION (now computed from FORMATS on main), the guard constant, needs_snapshot_for, append's tag chain (main's BokehShape tag for format 35), open-time requires_upgrade (snapshot and replayed log), the refusal message.
- Main's fixture rule (every new format has fixtures/v<N>-catalog.*, WITHOUT_FIXTURE), the v6-v9 fixtures main added (they hold masks; they must open with from_stroke absent), format_version_constants test, op_variants_are_versioned.
- Main's stated-defaults rule (format 34) next to this PR's "upgrade must succeed" rule.
- Main's new MaskComponent literals (looks.rs, tests_stored.rs) and any new code on main reading Mask.invert/components directly (lens blur focus masks, AI mask paste, looks).
- Presets dedupe (from_stroke), copy/paste and sync through it; engine persist test with a deferred v34 library; docs (catalog-persistence, whats-new).
The author's list covers the same places except the fixture rule, which it lists as a follow-up.

Merge resolution, file by file against both parents
- journal.rs: main's FORMATS kept, row 36 added; MASK_BOUNDARY_FORMAT_VERSION 36 next to BOKEH 35; requires_upgrade, needs_snapshot_for and the append message take both sides; the tag chain is main's unchanged (an op with a bokeh shape and a boundary in a <36 library is refused before tagging; bokeh alone is tagged as on main). Correct.
- tests_format_version.rs: main's op_variants_are_versioned taken whole (no new op here, right); this PR's tests moved to 36 and run from 34 and 35; new bokeh+boundary test. WITHOUT_FIXTURE widened to 10..=36 (finding 1).
- docs/catalog-persistence.md: both sentences kept; accurate.
- Merged without conflict: tests_stored.rs and looks.rs literals name from_stroke: false; no new code on main reads Mask.invert or components outside the shared mask code (grep of main's diff since the old base). whats-new line 232 "format 35" is main's bokeh entry, right as it stands.
Version numbers: catalog 36 (main 35). No render cache, look or other version constant changed by either side for masks.

Regression pass (whole PR vs main; d3 list re-checked after the merge)
- Masks people already have: render the same CPU and GPU; alpha key hash changes once; a legacy invert-only empty mask still renders nothing. Intended.
- Edits: Add/Subtract/Intersect on an inverted mask combine with the visible selection; strokes past a boundary; erase on a shape mask goes into an accumulating Subtract brush; a tapered erase line counts once; failed Subject removes only a mask made for it. Intended by #2677 and the review threads.
- Catalog in a deferred library below 36 (34 and now also 35): an edit with a boundary or an accumulating erase is NotSaved (kept in memory, as for mask effects); a plain paint stroke saves as on main; a bokeh shape alone saves under its tag as on main. A 34/35 library already holding boundaries must upgrade to open. Intended.
- Presets: dedupe as main for existing masks; now also ignores from_stroke (same mask from an older build and this one is skipped); inverted_prefixes compared on top. Intended.
- Unchanged from main: strokes into a user's brush, whole-mask Invert on a mask with shapes, sidecar/XMP for existing masks, main's v6-v9 fixtures open as they were.

Findings
1. Medium. crates/catalog/src/tests_format_version.rs:1004 (WITHOUT_FIXTURE = 10..=36) and crates/catalog/src/journal.rs:89-94 ("formats 10 to 36 have none"): main's rule says each new format needs a fixture written by tests_stored::write_this_formats_fixture; the merge adds format 36 and, instead of its fixture, widens the exemption and rewrites the rule's text so every_format_has_a_fixture_that_opens_as_it_was passes (with 10..=35 it fails: "format 36 has no fixture"). That weakens the check the rule exists for. Scenario: a later change renames Mask.inverted_prefixes or changes BrushStroke.accumulate's serde form (e.g. drops skip_serializing_if handling or makes joins_previous imply something else); CI stays green, and a library saved by this build opens with inversions dropped or erases combining by max, so the user's mask selection changes silently. The comment "36 was written before the fixture rule" doesn't make it exempt: the rule is on main and this format lands after it. Fix: add a `version >= 36` arm to tests_stored::fixture_ops with an op carrying a mask with inverted_prefixes, an accumulate stroke with a joins_previous piece and a from_stroke brush; add the 36 arm to tests_format_version::fixture; write the two files once with the ignored writer; put WITHOUT_FIXTURE back to 10..=35 and the module doc to "10 to 35". The author listed this as a follow-up; it is about the format this PR adds, so it belongs here.

Nits
- crates/develop/src/presets.rs:597-600: same_shapes was inserted between add_masks's doc comment and add_masks, so add_masks's doc ("The preset's masks, added to the photo's own ...") now documents same_shapes and add_masks has none. Move same_shapes above that doc.
- crates/develop/src/presets.rs:601: same_shapes names MaskComponent's fields by hand; a field added later is silently left out of the dedupe. Destructuring (`let MaskComponent { from_stroke: _, name, op, invert, shape } = x;`) makes the compiler flag it.

Out-of-scope follow-ups (as the author lists them)
- craft-i18n entry for "Inverted above" (crates/ui-egui/src/panels/masking.rs).
- Tapered Shift-click line of real erase strokes in a plain brush compounds where pieces overlap (pipeline masks.rs erase branch, mask.wgsl), as on main.

Checks run (RUST_TEST_THREADS=2, at 98a649dc6)
- cargo fmt --all -- --check: pass. CRLF in the PR diff: none. No added files; no other vendors' names in added lines.
- cargo test -p lightcraft-catalog -p lightcraft-develop --lib: 624 passed (5 ignored), 110 passed.
- Half-right runs: MASK_BOUNDARY_FORMAT_VERSION at 35 (with WITHOUT_FIXTURE 10..=35): 5 fail (format_version_constants, bokeh+boundary test, both older mask-boundary tests, fixture test). Preset compare back to components ==: a_preset_mask_differing_only_in_its_whole_mask_invert_is_skipped fails. WITHOUT_FIXTURE back to 10..=35 alone: every_format_has_a_fixture_that_opens_as_it_was fails ("format 36 has no fixture").
- cargo clippy -p lightcraft-catalog -p lightcraft-develop --lib --tests -- -D warnings: pass.
Not run: engine, pipeline, gpu and ui-egui suites (the merge changes no code there besides a test literal in pipeline looks.rs; the author reports them passing), clippy of other crates, cargo xtask wasm, cargo xtask ci, a native GPU.
