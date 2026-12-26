Reviewed: c1126445b67388193adaf22650945058cb3da93a
Verdict: CLEAN

Review of PR 6997 as a whole at claude/6997-d2 (merge base with upstream main 489f49f8), with the most care on the
newest commit c1126445b (web worker basis, cache keys, pin drag photo).

Neighbour list (made before reading the author's report)
- Render job key and its thumbnail disk key (media/session.rs:214, :231); thumb job key (:310) and variant_key (:346)
  used by thumbnails, the hover snapshot and Before variants (:385, :461); original_view_key / view_keys (:551) used by
  the loupe cache, the smart-preview salted key, crop_suggest.rs:58, prep.rs:881 ViewMarker and prep.rs:994
  refresh_preview_sizes; quick_view_job's own key (:712).
- source_identity (quick.rs:204): the decode does not depend on spots, so it must stay on lens_key.
- Ops that change the basis without changing content: Op::SetEmbeddedLens from reload (convert.rs:962), missing.rs:386,
  lens_choice.rs:65, import commit.rs:624, virtual copy convert.rs:524, and their undo; catalog size changes.
- Web: WireJob::from_job (wire.rs:~194), WireJob::info (wire.rs:237), the worker's single render entry info_or
  (wire.rs:383), jobs serialized before the field existed; main-thread fallback renders (native RenderJob).
- Other SourceInfo builders: smart.rs:712 and files/load.rs:299 (None; info_or always takes the header's basis, so
  smart previews still measure on the catalog; a CLI file render has no catalog record and no catalog commands).
- GPU and window paths: they render the plan's truncated settings (pipeline lib.rs:697).
- Pin drag: Interaction.photo (engine lib.rs:529) so end_drag commits the photo the drag began on; arrow-key path
  spot_keys (retouch.rs:110) runs first; inert gesture vs a brush stroke on the new photo; the moving outline; the
  loupe response id is stable (detail.rs:241 "loupe"), so the release reaches the inert gesture and clears it; the
  Remove overlay not shown while the photo changes (grid); active photo None.
The author's list covers all of these that carry a real scenario.

Findings
None. Each point of the newest commit is settled at its root:
- Web: the basis crosses the wire with serde default and reaches every worker render through the one info_or call;
  an old job without the field parses and renders as before. The worker now agrees with spots_rendered for a decode
  with a File lens the catalog lacks and for demo sources at every size.
- Keys: render_lens_key adds the basis (size and catalog lens) only when the settings have spots, at all four key
  sites; source_identity rightly keeps lens_key. Render job thumbnails and thumb job variants still agree (both
  hash the same settings). Photos without spots keep their keys. A photo with spots gets new keys once, which the
  merge's RENDER_CACHE_VERSION bump does anyway (not a finding, as the brief says).
- Pin drag: the photo check runs before any spot.update, the interaction belongs to its photo, so end_drag commits
  the first photo's step, and an inert gesture sends nothing and adds no stroke until the release clears it.
CPU against GPU: unchanged by this commit; both render the plan's truncated list.

Tests: each of the three new tests fails with its fix reverted (I ran them):
- engine reading_the_files_lens_data_renders_a_photo_with_spots_afresh_and_no_other: render_lens_key forced to
  lens_key fails at thumbnail_hash_tests.rs:808. It asserts all four keys, so a fix at one site only also fails.
- web a_worker_renders_the_spots_the_catalog_counts: info() without the basis fails at the plan count (plan keeps
  994, spots_rendered says 9999). A fix in only one of from_job/info() also fails.
- ui-egui a_pin_drag_ends_when_another_photo_becomes_active: the photo check disabled fails at spot_stroke.rs:492.

Nits (do not block)
- crates/ui-egui/src/tests/spot_stroke.rs:494: the pin-drag test does not assert that the gesture is cleared after the
  release (that a stroke on the new photo then adds a spot). It is cleared today (stable loupe id).
- crates/engine/src/media/quick.rs:253: render_lens_key formats SpotBasis with Debug for every key of a photo with
  spots, including the per-photo loops of prep.rs:881 and :994 over a whole view. Small, but hashing the fields
  directly would avoid the string. lens_key already does the same for database profiles.
- apps/lightcraft-web/src/wire.rs:60: the catalog lens now crosses the wire twice per job (lens and spot_basis.lens).
- Author's report, item 1: "the plan keeps 9999 against 994" is the wrong way round (reverted, the plan keeps 994).

Reply lines and PR text
The thread replies, the REVIEW line and the corrected body paragraphs in claude/report-6997-d2 match the code,
including the JIJOG reply for the browser and the K9H1 reply on keys. whats-new.md matches.

Out-of-scope follow-ups
- Spot stroke and red-eye drag across photos: crates/ui-egui/src/panels/detail/retouch.rs Gesture::Spot release
  (~line 190) and Gesture::Eye; a stroke started on one photo and released after the arrow keys pick another is added
  to the new photo. (Already listed by the author.)

Checks
- Ran (RUST_TEST_THREADS=2): cargo fmt --check on engine, pipeline, web, ui-egui: clean. clippy -D warnings:
  engine, web, pipeline --lib --tests clean; ui-egui --lib clean. engine lib (rebuilt after the reverted runs): thumbnail_hash_tests 28, tests::spots 21,
  tests::lens_refresh 50, tests::lens_choice 17, tests::film_defects 31, media:: 76. lightcraft-web lib: 91
  passed. ui-egui lib filtered spot_stroke: 15 passed. The three reverted runs above. CRLF in the diff: none. Other
  vendors' names in new prose and the commit message: none.
- Not run: ui-egui --tests clippy (known drop_non_drop on main), full engine and ui-egui suites (memory), the wasm
  check, cargo xtask ci, GPU paths, a real browser session.
