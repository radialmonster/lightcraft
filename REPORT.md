Reviewed: 2e77b66e1276d1d7e7a5a4dda5ae287621e31af1
Verdict: CLEAN

Pull request #6997 (spot area limit, #2556) reviewed as a whole: claude/6997-d3 against merge base 489f49f8b with upstream main. I read the whole diff, then the d3 commit (2e77b66e1) closely.

Neighbour list (made before reading the author's report)
- The render plan (pipeline plan_with), shared by CPU and GPU: the GPU reads plan.settings.spots, which is already cut. Covered.
- Window preflight (media/session.rs:639) and the export memory estimate (export/prepare.rs:514): measured on the same catalog basis as the plan. Covered.
- Every SourceInfo a catalog photo renders with: source_info, then DecodedSource::info_or (the header's basis wins over the decode's), source_facts, wb_facts, the smart-preview proxy, Fit copies, load.rs. Covered: no path drops the basis. Renders with no catalog record (CLI render, demo CLI) fall back to the decode's size and lens.
- Web worker wire: spot_basis crosses the wire, and a job without the field deserializes as None. Covered and tested.
- Cache keys: render, thumbnail, variant and view keys use render_lens_key; source identity and AI Defringe keep lens_key, since spots don't change a decode. RENDER_CACHE_VERSION is 107 and main is at 106. The UI's Remove-panel count is keyed by library generation, catalog revision, photo and the settings Arc. Covered.
- Commands: spot.add, spot.update, spot.delete (only frees area), Find Dust, Find Blemishes, Find Film Defects (synchronous), photo.inspect. Spots from develop.set, paste, sync, presets or sidecars are not refused: they are reported as left out, as the docs say.
- UI paths that send spot.update: pin drag, arrow keys, wheel, bracket keys, Size/Feather sliders. Brush stroke and Enter send spot.add.
- Undo, interactions, photo switch mid-drag, library switch, a crop or lens change after spots exist, demo photos, a catalog size not known yet (0x0, on both sides alike).

Regression pass (code main already has, compared old and new)
- pipeline plan_with: a list past the limit renders only its prefix. Before, every spot rendered. Intended.
- session.rs window preflight: reads only for the rendered prefix. Before, all spots. Intended; it matches the plan.
- prepare.rs spot snapshot estimate: only the prefix. Intended.
- render/thumb/variant/view keys: change only for photos with spots, and then on catalog size or lens changes. Photos without spots keep lens_key (tested). Intended.
- DecodedSource::info_or: spot_basis is always the header's. Before, the field did not exist. Intended.
- Find Film Defects `covered`: only spots that render now count as duplicates. When a list already has left-out spots, findings under them are no longer "duplicate"; they are refused as overLimit because the budget is spent. Intended and documented. `healed` still uses every spot, which is intended and documented.
- Find Dust / Blemishes / Film Defects: no set_develop (no undo step) when nothing fits. Before, there was always one step when something was found. Intended. Results gain overLimit, also on the add:false and empty early returns.
- spot.update: refused when the rendered prefix gets shorter. An edit of a spot already past the limit, or one that keeps the prefix the same length, still succeeds. A bad index is still an error (get_mut, not a panic). Intended.
- retouch.rs SpotMove: with no refusals the step sent equals main's (behind is 0, so dn = step). The release frame's own movement is now applied, where main dropped it. A switch of the active photo ends the drag. Both intended by d2/d3.
- app.rs: any spot.add/spot.update error now shows a toast. Main showed nothing. Intended for the limit; see nit 1.
- Remove panel: a new line, plus a new Find Dust toast when overLimit > 0. The ordinary toasts are unchanged.

d3 commit
- PRRT_kwDOU1ac_M7JNq8v (held pin): settled at its root. A step goes out only when the pointer moved this frame, and the backlog is kept. Inside and outside the rule: an ordinary drag is unchanged; a still pointer sends nothing; a move after a refusal sends step+backlog; a release with movement applies it; a release with none drops the backlog, and the pin stays where the last allowed step left it. The reply is true.
- PRRT_kwDOU1ac_M7JNq8t (cache version): 107, above main's 106. The reply is true.
- A long film defect all or none: Piece.finding is set in film_dust::pieces (one index per finding; a finding's pieces stay next to each other through retain, the area cut in refine, and the filter_map into Planned). chunk_by plus admit_all sums in the same order and with the same values as rendered_spots, so an admitted spot is one the render keeps. A finding that comes after one that doesn't fit and fits itself is still added. The reply is true.

Findings
None that block.

Nits
1. crates/ui-egui/src/app.rs:487 shows a toast for every spot.add/spot.update error, not only limit refusals. Example: `]` with a stale active_spot gives "no such spot" where main stayed silent. Harmless, but the comment says "a refused spot edit (one past the photo's spot area limit)". Matching on the limit message, or a typed error, would keep it to what the comment says.
2. crates/ui-egui/src/panels/detail/retouch.rs:141 and :161: when the active photo changes and the button is released in the same frame, end_drag runs first, then the drag_stopped branch sends develop.endInteraction again (the destructured photo is still Some). With no interaction open, that only adds a command-journal entry.
3. crates/engine/src/media/quick.rs:253: render_lens_key formats the basis with Debug. With a full file lens (warp plus three stages) that is about 2.8 KB and 17 us per key, measured in release. The grid rebuilds thumbnail jobs every frame for cells that aren't final. That is small, but hashing the fields directly would cost nothing. Measured beside it: spots::view with a lens and Upright constraint takes 0.43 ms, and the sum over 12,288 spots 0.5 ms (release), so the extra work per plan and per spot.update is under 1 ms.
4. A held `]`/`[` or arrow key repeats a refused spot.update on each key repeat and renews the toast. It is event driven, not per frame, and costs well under 1 ms each.

Out-of-scope follow-ups
- Undo during a pin drag. Where: crates/ui-egui/src/panels/detail/retouch.rs (the SpotMove dispatch by index, the same on main). Scenario: Ctrl+Z while the button is held, undoing a spot delete, re-inserts a spot below the dragged index. The next drag frames then move the spot now at that index, which is a different spot. Main does the same: its handler also addresses the spot by index with no undo check. Worth its own issue.
- Already listed by the author, and main's code that this PR doesn't touch: Gesture::Spot and Gesture::Eye released after another photo became active land on the new photo.

Tests
- Both new d3 tests fail without the change. The pin test was run with retouch.rs at c1126445b and panicked at spot_stroke.rs:544. The film test was run with chunk_by replaced by chunks(1), a half-right fix that admits piece by piece, and panicked at film_defects.rs:905.
- The pin test also catches a half-right gate that drops the backlog: the release to 0.99 would land about 0.05 short.
- The "held still" loops step a fixed 5 frames, but they check for an absence that the d2 code broke on every frame, so the count is not a wait.
- No shared globals: the count-areas counter is thread_local and is a dev-dependency feature only.

Checks run (RUST_TEST_THREADS=2, at 2e77b66e1)
- cargo fmt --all --check: clean.
- lightcraft-develop lib: 107 passed.
- lightcraft-pipeline lib, filters spots, film_dust, tests_geometry::spots: 87 passed.
- lightcraft-web lib: 91 passed.
- lightcraft-engine lib, filters tests::spots, tests::film_defects, thumbnail_hash, media::tests, dust_spots: 125 passed.
- lightcraft-ui-egui lib, filters spot_stroke, remove: 72 passed.
- clippy -D warnings: develop, pipeline, engine, web with --lib --tests: clean. ui-egui --lib: clean.
- Revert runs as above. Timing probe as in nit 3, a temporary file that was removed.
- Hygiene: no CRLF, no scratch files, no other vendors' names in the diff or commit messages.
Not run: the wasm check (the author's report says it passes; I did not rerun it), ui-egui clippy --tests, the full engine and ui-egui suites, GPU tests, cargo xtask ci, a real window or browser.
