# Review of claude/6751-fix at f6da709b2 (#6751)

Verdict: CLEAN

Read against upstream/main (merge base 47d9fef1b). One commit: crates/ui-egui/src/panels/map.rs, tests/map_geotag.rs, docs/map.md.

## What was checked
- Anything that moves or changes a pin without rebuilding the point list: the grouping depends only on the points (clusters_in -> engine map::cluster::cluster(points, view, CLUSTER_CELL)) and the viewport. Points are replaced in refresh_points whenever the list generation changes; the cache is carried over only when the new Vec<MapPoint> == the old one, and MapPoint derives PartialEq over id, pos, fx, fy, so any moved or added/removed/reordered pin drops it. A pin drag draws the moving pin separately (map.rs:858, :1505) and its drop refreshes points (map.rs:1156). No code edits Points::points in place (grep of map_points in ui-egui: only reads in locations.rs:1012-1030). So no stale pin was found.
- The key: ClusterKey = pins shown (Hide Pins, Untagged) + center lat/lon, zoom, width, height as bits. Viewport has exactly those four fields (engine map/mercator.rs:141). Viewport::new already maps NaN to 0 for the size and clamps zoom/latitude; a NaN centre that survived would still compare bit-equal and reuse a grouping computed for the same NaN view, so the answer equals what regrouping would give. -0.0 vs 0.0 only regroups (safe direction).
- navigate's hit test now reads app.map_points directly instead of the pins slice; both come from shown_points/pins_shown over the same app.map_points.points (map.rs:1068), so the same set is hit-tested.
- Two maps or windows: there is one app.map_points; a second view with another viewport would make the single slot alternate and regroup each time, which is main's cost, never a wrong answer (the key is always checked).
- Memory: one Arc<[Cluster]> kept with Points, about the size of the point list's ids; it stays while the map is not shown, as Points itself does. Acceptable.
- Docs (docs/map.md, MapDrawn::cluster_ms) match the code.

## Nits
- map.rs Points::clusters: take() then set() on every call even on a hit; fine, but a comment that the Cell is single-threaded by design (Points is not Sync) would help the next reader.
- Report follow-up already noted: Points::points is pub, so a future in-place edit would bypass the cache. Making it private behind an accessor would close that.

## Out-of-scope follow-ups
None new beyond the author's (draw_pins rebuilding the selection set and cloning ids per frame).

## Checks
Run: reading of the diff and callers (git grep on the branch). Not run (time box, no full suites asked): cargo fmt/clippy/test for lightcraft-ui-egui, the reverted-test run, wasm check, and the 10k/100k measurement; the author reports these ran and the tests failed with map.rs reverted.
