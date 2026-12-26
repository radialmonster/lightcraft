# 5582-d1 report

Branch: claude/5582-d1
Head: d720ca2fd (on PR head e12a075aec + merge of upstream/main 5d65e78e5)
Commits:
- a31c24bb2 Merge storytold main into the inverted-selection mask components PR (#5582)
- 512469b2e #5582: catalog format 35 for inverted mask selections; a tapered erase line counts once
- d720ca2fd #5582: the format-version table test names format 35's fields
  (the second fix commit exists because the fix commit was already pushed when the catalog
  table test showed it needed the new row; force-push is not allowed. Squash the two on merge.)

## Merge of upstream/main (5d65e78e5)
Conflicted files:
- crates/engine/src/tests/mask_geometry.rs (both sides appended tests: took main's file and re-applied the PR's additions)
- crates/pipeline/src/tests_local.rs (same)
- crates/gpu/src/render.rs (main rewrote brush_aux: 12-word header, flow per dab, pressure kernel; the PR's combine mode now sits in header word 5: 0 max, 1 erase, 2 add coverage)
- crates/gpu/src/wgsl/mask.wgsl (same header change in the shader)
- crates/pipeline/src/masks.rs (main's evaluated_up_to/past_limit/renderable now filter on Mask::selects; evaluate_one keeps the PR's inversion boundaries with main's fallible shape_alpha_with)
- crates/ui-egui/src/panels/masking.rs ("Inverted above" marker kept, main's component_icon used)
- docs/control-protocol.md (both paragraphs kept)
Semantic merge fixes (not conflicts):
- main's new mask alpha cache key (masks::alpha_key) now hashes Mask.inverted_prefixes and BrushStroke.accumulate; without them a changed inversion or accumulate flag would reuse a stale alpha.
- main's new gates for mask Grain, Point Color and mask Dehaze (finish.rs, haze.rs) use Mask::selects, like the PR's other gates, so an inverted mask with no components applies there too.
- from_stroke: false added to main's new MaskComponent literals.

## Finding 1 (P2): version the new persisted mask semantics
Root cause: Mask.inverted_prefixes, MaskComponent.from_stroke and BrushStroke.accumulate are serialized develop settings that an older reader silently drops, but the catalog format was not bumped.
Change: main is already at format 34 (stated defaults), so this takes 35 (MASK_BOUNDARY_FORMAT_VERSION). Guarded like format 33's mask effects: settings_have_mask_boundaries predicate; needs_snapshot_for refuses to journal such a change while the upgrade is deferred (append returns an error and the log is untouched); an older snapshot or replayed record that already carries them requires the upgrade at open. The new fields are omitted when default (skip_serializing_if), so other edits stay readable. Format table, module docs and docs/catalog-persistence.md updated.
Tests (crates/catalog/src/tests_format_version.rs):
- mask_boundaries_wait_for_a_durable_upgrade (refused upgrade: SetDevelop, PushHistory and a Batch each wait, log unchanged; a plain mask does not)
- older_catalogs_already_carrying_mask_boundaries_require_an_upgrade (v33 and v34, in the snapshot and in the log)
- mask_boundaries_survive_reopen_after_the_upgrade (persisted reference: all three fields read back after reopen)
- op_variants_are_versioned updated for 35.
With journal.rs reverted to the merge's version all three new tests fail; with the change they pass.

## Finding 2 (P3): a tapered Shift-click erase compounds its own pieces
Root cause: connected_strokes cuts the line into overlapping pieces, and each accumulating piece added its coverage on its own (CPU rasterize_brush, the GPU brush kernel and the GPU Auto Mask path).
Change: new BrushStroke.joins_previous (omitted when false), set on every piece after the first of an accumulating ⇧-click line (and on the click's own stroke when it has more points). On the CPU (LineCoverage in pipeline masks.rs), in the shape kernel (header mode 3) and in the Auto Mask path, the pieces of one line combine by max and the result is added to the brush once; any other stroke ends the line. Part of the format 35 field set; hashed in the alpha cache key.
Tests:
- engine tests::mask_geometry::a_tapered_soft_erase_counts_once_where_its_pieces_overlap: soft erase on a radial, then a connected erase with changed size, feather and flow; every pixel equals the earlier result times (1 - max piece coverage). With the engine change reverted (no joins_previous, structural assert disabled) it fails: "pixel (26, 15): the line erased 1 → 0.9848469, once is 0.99018747".
- gpu tests/it equivalence gpu_matches_cpu: two new cases (shape kernel; Auto Mask strokes), max 0 LSB. With render.rs and mask.wgsl reverted the shape-kernel case fails (mean 0.56 LSB, max 22 LSB; the run stops at that case, so the Auto Mask case was not run reverted).

## Checks
Run, passing:
- cargo fmt --all -- --check
- cargo clippy -D warnings --lib --tests: lightcraft-catalog, -develop, -pipeline, -engine, -gpu
- cargo clippy -D warnings --lib: lightcraft-ui-egui. With --tests it fails only on the known drop_non_drop lints and one cognitive_complexity lint in red_eye_controls_flow_tests.rs, a file identical to main.
- cargo test --lib: lightcraft-catalog (622 passed), lightcraft-develop (107), lightcraft-pipeline (650)
- cargo test -p lightcraft-engine --lib mask (148) and -- journal segment invert (44)
- LIGHTCRAFT_GPU_ALLOW_SOFTWARE=1 cargo test -p lightcraft-gpu --test it gpu_matches_cpu (software adapter)
- cargo xtask wasm (passes; its warnings are in files this branch does not change)
- cargo test -p lightcraft-ui-egui --lib masking (246 passed)
Not run: the full engine and gpu suites, cargo xtask ci, a native GPU, the merge commit built on its own (only merge + fix together).

## Thread replies
PRRT_kwDOU1ac_M7JDhSb: Addressed in an earlier round: a saved mask with no components and only invert: true still selects nothing; a whole-frame selection is saved as inverted_prefixes [0], which is now part of catalog format 35.
PRRT_kwDOU1ac_M7JDhSf: The failed-Subject undo case is tracked separately as #6866, as the latest review notes; nothing changed here.
PRRT_kwDOU1ac_M7JDhSh: Addressed in an earlier round (erases stored as accumulating paint). This round also makes the pieces of one tapered ⇧-click erase count once, on CPU and GPU.
REVIEW: Both findings are fixed. The catalog format goes to 35 (main is already at 34): changes carrying inverted_prefixes, from_stroke, accumulate or joins_previous wait for a durable upgrade, and an older library that already holds them must upgrade to open, with tests for a refused upgrade, an older library and reopen. The pieces of a tapered ⇧-click erase now combine by maximum and add once, on the CPU, in the GPU brush kernel and in the Auto Mask path, with an engine test and two GPU parity cases. main is merged in.

## Pull request text additions
Add to the body: "Catalog format 35: a library saved with these masks can't be opened by builds from before this change (they would drop where Invert sits between components). Another open pull request may also use 35; whichever merges later takes the next number." There is no What's New entry for this pull request to correct.

## Follow-ups
- crates/pipeline/src/masks.rs rasterize_brush (and the GPU kernel): a tapered ⇧-click line of real erase strokes (erase: true, in a brush the user made) still multiplies each overlapping piece, so it erases more where pieces overlap. Same root cause, older than this pull request (on main). Scenario: brush mask, soft erase, change size, ⇧-click erase.
