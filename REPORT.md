# PR 6997, review round d1

Branch: claude/6997-d1
Base (PR head): daecc37b88aa83e71bdd494645428ff2445c5196
Head: ceb8463de8d3d9c76e030c4ea5f3d46949f32739
Two commits on the PR head rather than one: the second (keeping SourceInfo small) was pushed after the first, and the
rules forbid a force-push, so squash them when merging.

## What changed, per finding

1. Catalog and render measure the spot limit on different inputs (maintainer P2, thread JIJOG).
   Root cause: the render measured on the decoded lens (pinned_lens prefers the file's own correction) and the decoded
   size, while photo_spot_view measured on the catalog's lens and size. Fix: a single SpotBasis (catalog size and catalog
   lens data) in crates/pipeline/src/spots.rs, built by media::spot_basis(p) (crates/engine/src/media/quick.rs). It is
   carried to every render as SourceInfo::spot_basis (set by media::source_info, kept by DecodedSource::info_or).
   plan_with measures on it, and photo_spot_view uses the same function. The render still corrects its pixels with
   info.lens. With an unknown catalog size (0x0), both sides now measure the same 1x1 shape, so they agree. Demo photos
   also get the basis, so their renders measure at the catalog size at every render size. SourceInfo holds it as an
   Arc: a cached source is charged size_of::<SourceInfo>(), and a second inline EmbeddedLens (about 1.8 KB) broke
   media::tests::retained_camera_color_evicts_the_oldest_thumbnail_source.
   Test: engine tests::spots::a_render_leaves_out_the_spots_the_catalog_counts_whatever_lens_its_decode_finds. The decode
   has a File lens correction that the catalog record lacks, the render corrects with it, and the plan at two render
   sizes keeps exactly the spots spots_rendered counts. It fails without the fix (plan keeps fewer).

2. The Find commands sum the spot list again for every candidate (maintainer P3, thread JIJOM).
   spot_renders_after is replaced by develop::SpotBudget: new() sums the list once (stopping past the limit), and
   admit() adds one spot's area if it fits. Find Dust, Find Blemishes and Find Film Defects each build one budget per run.
   spot.add uses it for its single check. The order of addition is the same as before, so the results are unchanged.
   Test: engine tests::film_defects::adding_findings_sums_the_existing_spots_once. It counts Spot::area_in calls through a
   per-thread counter behind a new develop feature, count-areas, which only the engine's dev-dependency turns on, and
   asserts fewer than two walks of a 2000-spot list to add 3 or more findings. It fails with a per-finding sum put back.

3. The Remove panel recomputes the limit every frame (low, thread JIJOP). Caches::spots_left_out is keyed on library
   generation, catalog revision, photo id and the develop settings Arc (ptr_eq). Checked by reading; the existing
   the_remove_panel_counts_spots_past_the_area_limit test still passes through the cache.

4. Film Defects rates sources with spots past the limit as healed (low, thread JIJOR): not changed.
   A source reads the pixels as they were before every spot, so the mark a spot was put on is in those pixels whether
   or not the spot renders; avoiding it is right. The reasoning is now a comment at crates/engine/src/cmd/film_defects.rs
   (the healed closure) and a clause in docs/film-defects.md.

5. Opacity-0 spots use up the limit (low, thread JIJOT). Spot::area_in counts MIN_SPOT_AREA for opacity <= 0 or not
   finite, matching what the renderer drops. It is not 0, so the 12,288-spot bound on list length still holds: a
   window render still picks a source for every spot. Test: develop tests::a_spot_at_no_opacity_counts_the_least, which
   fails without the fix.

6. "1 past the spot area limit don't render" (low, thread JIJOU). For one spot the label now reads "1 spot past the spot
   area limit doesn't render". Checked by reading.

7. A refused pin-drag step loses its delta (bot review body). Gesture::SpotMove carries `behind`, the part of the drag
   not yet applied. A refused spot.update keeps the step, and the next step adds it, so the pin catches up with the
   pointer. Test: ui-egui tests::spot_stroke::a_pin_dragged_past_a_refused_stretch_ends_under_the_pointer. It fails
   without the fix (the pin stays far behind).

Docs: control-protocol.md and whats-new.md now say the limit is measured on the catalog's size and lens data, and that
an opacity-0 spot counts only the least area. film-defects.md has the source clause.

## Checks (RUST_TEST_THREADS=2)
- cargo fmt on the four crates: clean.
- lightcraft-develop lib tests: all 107 passed.
- lightcraft-pipeline lib tests filtered "spot": 69 passed.
- lightcraft-engine lib tests filtered: tests::spots 21, tests::film_defects 31, media:: 75, smart 123, preview_only 9,
  tests::lens_refresh 50, tests::lens_choice 17, renders_know_the_original_size 1: all passed. The first media:: run
  failed one test before the Arc change (see 1). After the change it passed, and so did spots, film_defects, smart and
  preview_only. lens_refresh and lens_choice ran only before the Arc change.
- lightcraft-ui-egui lib tests filtered spot_stroke: 14 passed.
- Run with the fixes reverted: the four new tests each failed at their main assertion (develop lib.rs:517, engine
  spots.rs:547, film_defects.rs:859, ui-egui spot_stroke.rs:457).
- clippy -D warnings, --lib --tests, on develop, pipeline and engine: clean. ui-egui --lib: clean. ui-egui --tests fails only
  on the 20 known drop_non_drop errors in its test files (icon_button_tests, tests_text_button and others), which also
  fail on main. None of them is in a file this change touches.
- cargo check --target wasm32-unknown-unknown for develop, pipeline, engine, ui-egui and lightcraft-web: clean.
- Not run: the full engine and ui-egui suites (memory), cargo xtask ci, GPU paths, real exports at the limit.

## Thread replies
PRRT_kwDOU1ac_M7JIJOG: The catalog and every render now measure on one SpotBasis, the catalog's size and lens data, carried to the render as SourceInfo::spot_basis; the render still corrects pixels with the decode's lens. A new test gives the decode a file correction that the catalog record lacks and checks that the render keeps exactly the spots spots_rendered counts.
PRRT_kwDOU1ac_M7JIJOM: The Find commands now use a SpotBudget that sums the existing spots once per run and adds each finding's own area. A test counts area evaluations to check this.
PRRT_kwDOU1ac_M7JIJOP: The Remove panel caches the left-out count by library, catalog revision, photo and develop settings, so it is summed again only when one of them changes.
PRRT_kwDOU1ac_M7JIJOR: Kept on purpose: a source reads the pixels before every spot, so the mark under a spot past the limit is still in what a source would read. The comment and docs/film-defects.md now say so.
PRRT_kwDOU1ac_M7JIJOT: A spot at opacity 0 (or not finite) now counts only the least area, 1/128, not its box. It is not 0, so the spot count stays bounded.
PRRT_kwDOU1ac_M7JIJOU: One left-out spot now reads "1 spot past the spot area limit doesn't render".
REVIEW: Both P2 (one spot-budget view for catalog and render, with a test on differing decoded lens facts) and P3 (one sum per Find run, tested by counting area evaluations) are fixed. The refused pin-drag step is fixed too: the drag keeps what was refused and the next allowed step makes it up, and a UI test drags across a refused stretch.

## PR body
I could not read the PR body here, so this is a paragraph to add to it, not the full text:
"The limit is measured on the original's size and lens data as the library holds them, on every render and in every
command, so spot.add, photo.inspect, the preview and the export agree even when a later decode of the file finds a
different lens correction (the render still corrects its pixels with that one). A spot at opacity 0 counts only the
least area."
Correct any sentence in the body that says the render measures on the decoded lens or size.

## Follow-ups
- None new beyond the threads above.
