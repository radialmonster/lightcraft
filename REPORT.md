Reviewed: c1126445b67388193adaf22650945058cb3da93a
Verdict: CLEAN

Regression pass over the whole diff of PR 6997 (claude/6997-d2, 7 commits) against its merge base with upstream main
489f49f8. Not a repeat of claude/report-6997-d2-review (CLEAN).

Neighbour list (made before reading the author's report)
The render plan (pipeline lib.rs plan_with) and everything that renders from it: CPU lin stage, GPU spots
(gpu render.rs:1719 reads plan.settings), windowed loupe renders (session.rs window_for_reads_checked), export
spot snapshot (export/prepare.rs spot_snapshot_bytes), smart previews (smart.rs decode_proxy, merged by info_or),
thumbnails, the web worker (wire.rs), the CLI file render (no catalog record) and MCP. Every SourceInfo builder in
engine (source_info, info_or, source_facts, wb_facts, source_info_of, files/load.rs, smart.rs). The commands that add
or change spots (spot.add, spot.update, Find Dust, Find Blemishes, Find Film Defects) and those that don't refuse
(paste, sync, presets, sidecars, crop, orientation turn, undo). Keys: render, thumb, variant and view keys, pre-NR key.
Undo of refused edits, interaction begin/end, the pin drag, the Remove panel, photo.inspect.

Inputs whose result differs from main
- Photos whose spots sum to at most 96 (few or many ordinary spots, plain or brushed): same picture on CPU, GPU, web
  worker, smart previews, thumbnails, exports, CLI and MCP (the truncation is a no-op); same stored list; spot.add and
  spot.update succeed as before. Their render/thumb/variant/view keys change once (the basis is hashed in when the
  settings have spots); RENDER_CACHE_VERSION 105 -> 106 re-renders everything once anyway. Photos without spots keep
  their keys apart from that bump. Intended.
- Photos past the limit (thousands of spots, very large spots, many long strokes, a tight crop, a crop a correction
  narrows): the later spots no longer render, the same ones in every render path (all measure on the catalog's size
  and lens; the CLI without a record on the file's own size and decoded lens). Intended by #2556.
- spot.add past the limit: refused with a message, nothing stored, no undo step (main: added). Intended.
- spot.update that lowers the count that renders: refused, no step (main: applied). Edits that keep the count (edits
  of spots already past the limit, source moves, shrinking) behave as on main. The arrow-key path's begin/end
  interaction around a refused step adds no step (end_interaction returns when unchanged). Intended.
- Find Dust / Find Blemishes / Find Film Defects: findings that would pass the limit are not added and counted in a
  new overLimit field (also 0 in the add:false branches); when every finding is refused no undo step is made (main:
  one). Film Defects counts a finding as a duplicate only under a spot that renders (identical under the limit).
  Intended.
- photo.inspect gains renderedSpots and spotsLeftOut; command descriptions change. Additive.
- App: any error of spot.add / spot.update now shows a toast (main: silent). The UI's callers guard selection and
  points, so in practice only the limit refusal reaches it. Remove panel shows a left-out line; Find Dust toast has an
  "N of M ... past the limit" form. Intended.
- Pin drag: another photo made active mid-drag ends the drag (main: kept moving the same index on the new photo, a
  bug).
- Web: a job without spot_basis (older client) renders on the decoded size and lens, as before.
- Not changed: paste, sync, presets, sidecars, crop and orientation are never refused; they may leave spots out,
  which the panel line reports.
- Timing: plans with spots build one extra Frame and sum the list: measured about 70 us per render (50 spots, Upright,
  distortion, constrain crop, 6000x4000, release). spot.update sums twice per step; the Remove panel line is cached.

Findings
None.

Nits
- crates/engine/src/cmd/film_defects.rs:523-536: the budget admits a long finding's pieces one by one, so at the limit
  a scratch can be healed in part (some pieces added, the rest overLimit), and a smaller later finding can still be
  admitted after a larger one was refused. Admitting a finding's pieces all or none would avoid a half-healed scratch.
- A photo whose catalog size is still 0 is measured as a 1x1 square (SpotView::new); once the size is learned, the
  count can drop (renders and catalog agree throughout, keys change with it).
- The loupe still draws pins for spots past the limit like the others; only the panel line says they don't render.

Out-of-scope follow-ups
None new beyond the earlier review's (spot stroke / red-eye drag across photos, retouch.rs Gesture::Spot release).

Checks
- Ran (RUST_TEST_THREADS=2): cargo fmt --check develop, pipeline, engine: clean. lightcraft-develop lib: 107 passed.
  lightcraft-pipeline lib filter spots: 61 passed. lightcraft-engine lib filters tests::spots, tests::film_defects,
  thumbnail_hash_tests: 80 passed. A throwaway timing probe in pipeline (removed, not pushed).
- Not run: clippy, web and ui-egui tests, wasm check, cargo xtask ci, GPU paths, a real browser; no revert runs
  (the earlier review did them).
