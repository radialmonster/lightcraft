# PR 6997, round d2

Branch: claude/6997-d2
Base: claude/6997-d1 ceb8463de8d3d9c76e030c4ea5f3d46949f32739 (PR head daecc37b8 plus 776e8009b and ceb8463de)
Head: c1126445b67388193adaf22650945058cb3da93a (one commit on top of ceb8463de)
RENDER_CACHE_VERSION is not changed here, as the brief says: main holds 106; the merge takes the next free one.

## What changed, per finding of claude/report-6997-d1-review

1. The web worker dropped the spot basis (P2).
   Root cause: WireJob had no spot_basis field, and WireJob::info() built SourceInfo with ..Default::default(), so
   a worker render fell back to the decoded size and lens. Fix: SpotBasis derives Serialize/Deserialize;
   WireJob::spot_basis (Option, serde default, so a job sent before the field existed still parses and renders as
   before) is filled from job.info.spot_basis in from_job and put into SourceInfo by info(). info_or keeps the
   header's basis, so the worker's own decode lens corrects only the pixels.
   Test: lightcraft-web wire::tests::a_worker_renders_the_spots_the_catalog_counts. A demo photo with 12,000 dots and
   lens correction on: the wire job round-trips through JSON, and the plan keeps exactly spots_rendered's count for a
   decode that finds a File lens the catalog lacks, and for a demo source at two render sizes. Also: a job without the
   field has no basis. Reverted (info() without the basis): fails at wire.rs:1018, the plan keeps 9999 against 994.

2. Cache keys did not cover the spot basis (P3).
   Root cause: which spots render now depends on the catalog's size and lens data, and lens_key leaves out a File lens
   (it changes only with the file). Fix: media::render_lens_key(p, settings) = lens_key(p) when the settings have no
   spots, else lens_key mixed with a hash of spot_basis(p). The render job key and its thumbnail disk key, the snapshot
   (hover preview) key, the variant key and the original view key use it. source_identity keeps lens_key (the decode
   doesn't depend on spots). Photos without spots keep their keys and cached files; photos with spots get new keys
   once, which the merge's cache version bump does anyway.
   Test: engine media::thumbnail_hash_tests::reading_the_files_lens_data_renders_a_photo_with_spots_afresh_and_no_other.
   SetEmbeddedLens with a File lens changes the thumb job key, the thumbnail disk key, the render key and the view key
   of a photo with spots, leaves all four of a photo without spots unchanged, and the undo op gives the first keys
   back. Reverted (render_lens_key returns lens_key always): fails at thumbnail_hash_tests.rs:808.

3. A refused pin drag carried its backlog to another photo (low).
   Fix: Gesture::SpotMove holds photo: Option<PhotoId>. When the active photo differs mid-drag, the gesture becomes
   inert (photo None, backlog dropped) and the drag's interaction is closed with end_drag (a no-op if the arrow-key
   path already closed it). While the button is held, an inert gesture sends nothing and does not start a spot stroke;
   the release clears it without a second endInteraction. The moving-pin outline ignores an inert gesture.
   Test: ui-egui tests::spot_stroke::a_pin_drag_ends_when_another_photo_becomes_active. Two photos with the same spot
   at index 0; drag A's pin, select B mid-drag, keep dragging, release: B's spots are unchanged (nothing moved or
   added), the interaction is closed, and A keeps where the drag left it. Reverted (the photo check disabled): fails at
   spot_stroke.rs:492, B's spot moved to x 0.44.
   Other gestures in detail/retouch.rs: only SpotMove names a spot by index. The Spot stroke and the Eye (red-eye)
   drag add to whichever photo is active at release, so they are follow-ups, not the same by-index bug.

Docs: whats-new.md says the agreement holds in the browser too, and that a photo with spots renders its thumbnails and
previews afresh when the library reads the file's own lens data. control-protocol.md was already right.

## Checks (RUST_TEST_THREADS=2)
- cargo fmt --check on engine, pipeline, ui-egui, web: clean.
- clippy -D warnings: pipeline, engine and web with --lib --tests clean; ui-egui --lib clean. ui-egui --tests not run
  (its known drop_non_drop errors on main).
- engine lib, filtered: the new key test, media:: 76, tests::spots 21, tests::lens_refresh 50, tests::lens_choice 17,
  tests::film_defects 31: all passed.
- pipeline lib filtered "spot": 69 passed.
- lightcraft-web lib: all 91 passed (includes the new test).
- ui-egui lib filtered spot_stroke: 15 passed (includes the new test).
- Reverted runs: the three new tests each failed at the line above.
- cargo check --target wasm32-unknown-unknown for lightcraft-web and lightcraft-ui-egui: clean.
- Not run: full engine and ui-egui suites (memory), cargo xtask ci, GPU paths, a real browser session.

## Follow-ups
- crates/ui-egui/src/panels/detail/retouch.rs (Gesture::Spot, release at ~line 190): a spot stroke started on one photo
  and released after the arrow keys picked another is added to the new photo. Same for Gesture::Eye (red-eye, ~line
  340). Scenario: start a stroke, press the right arrow while holding, release.

## Thread replies (for the final state)
PRRT_kwDOU1ac_M7JIJOG: The catalog and every render, on desktop and in the browser's render workers, now measure the limit on one spot basis: the catalog's size and lens data. It goes to the render as SourceInfo::spot_basis and across the worker boundary with the job; the render still corrects its pixels with the lens its decode found. Tests give the decode a file correction the catalog record lacks, on desktop and through a worker job's round trip, and check that the render keeps exactly the spots spots_rendered counts.
PRRT_kwDOU1ac_M7JIJOM: The Find commands now use a SpotBudget that sums the existing spots once per run and adds each finding's own area. A test counts area evaluations to check this.
PRRT_kwDOU1ac_M7JIJOP: The Remove panel caches the left-out count by library, catalog revision, photo and develop settings, so it is summed again only when one of them changes.
PRRT_kwDOU1ac_M7JIJOR: Kept on purpose: a source reads the pixels before every spot, so the mark under a spot past the limit is still in what a source would read. The comment and docs/film-defects.md now say so.
PRRT_kwDOU1ac_M7JIJOT: A spot at opacity 0 (or not finite) now counts only the least area, 1/128, not its box. It is not 0, so the spot count stays bounded.
PRRT_kwDOU1ac_M7JIJOU: One left-out spot now reads "1 spot past the spot area limit doesn't render".
PRRT_kwDOU1ac_M7JK9H1: Agreed. The merge will take the next free RENDER_CACHE_VERSION past the one main holds then (107 if still free), so caches written by main for photos over the limit rebuild. Beyond that, which spots render now depends on the catalog's size and lens data, so the render, thumbnail and view keys of a photo with spots include that basis: reading the file's own lens data renders it afresh. Photos without spots keep their keys.
REVIEW: Both P2 (one spot basis for the catalog and every render, desktop and web workers, tested with differing decoded lens facts) and P3 (one sum per Find run, tested by counting area evaluations) are fixed. Render and thumbnail keys of photos with spots now cover the spot basis, a refused pin-drag step is made up by the next allowed one, and a pin drag ends when another photo becomes active, each with a test.

## PR title
Spot removal: cap the total spot area a photo renders
(keep the current title if it already says this)

## PR body: corrected paragraphs (the body keeps its `Fixes #2556`)
I could not read the PR body here; these replace or add to the paragraphs on how the limit is measured and cached:
"The limit is measured on the original's size and lens data as the library holds them, on every render (desktop and
the browser's render workers) and in every command, so spot.add, photo.inspect, the preview and the export agree even
when a decode of the file finds a different lens correction (the render still corrects its pixels with that one). A
spot at opacity 0 counts only the least area."
"Render, thumbnail and view keys of a photo with spots include that size and lens data, so when the library reads a
file's own lens data the photo renders afresh; photos without spots keep their keys. This branch keeps
RENDER_CACHE_VERSION as it is: the merge takes the next free version past the one main holds then (main is at 106
now), so thumbnails and previews cached before the spot limit rebuild."
Correct any sentence that says the render measures on the decoded lens or size.
