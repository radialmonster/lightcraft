# PR 6997, round d3

Branch: claude/6997-d3
Base: claude/6997-d2 c1126445b67388193adaf22650945058cb3da93a (the PR head)
Head: 2e77b66e1276d1d7e7a5a4dda5ae287621e31af1 (one commit on top of the base; no merge of main)

## Root causes
1. Pin drag (PRRT_kwDOU1ac_M7JNq8v): retouch.rs built each frame's move as this frame's pointer step plus the refused
   backlog, and sent it whenever that sum was not zero. While the button is held still, egui still reports dragged()
   with a zero step, so the refused backlog alone was sent again every frame, refused again, and the error toast
   (app.rs run(): toast_error_now on every refused spot.add / spot.update) renewed every frame for as long as the
   button was held, keeping the app repainting.
2. Cache version (PRRT_kwDOU1ac_M7JNq8t): main took 106 for another change; this branch also used 106.
3. Nit of claude/report-6997-d2r-review: Find Film Defects admitted a long finding's pieces one by one, so at the
   limit a scratch could be healed in part. Root cause one level deeper: film_dust::pieces returned a flat list with
   no link from a piece to its finding, so apply() could not tell where one finding ended.

## What changed
1. crates/ui-egui/src/panels/detail/retouch.rs: a step is sent only when the pointer moved this frame (step != 0);
   the backlog is kept and is made up by the next step that moves and is allowed. The same code now also runs on the
   release frame (dragged() || drag_stopped()), so a move that comes with the release is applied with the backlog
   rather than dropped. A release with no movement sends nothing (the same state would refuse the same move again).
2. crates/engine/src/media/source.rs: RENDER_CACHE_VERSION 107, history line "107: a photo's spots render only up
   to the spot area limit (#2556)", with main's 106 line under it so the merge resolution is just this side. No test
   or doc names the number (tests use the constant); nothing else to change.
3. pipeline film_dust::Piece gains `finding` (its index among the findings, set by pieces()); the engine's refine
   keeps it; film_defects::Planned carries it; apply() groups consecutive pieces of one finding (chunk_by) and adds
   them with the new develop SpotBudget::admit_all (all fit, or none are counted). overLimit still counts spots, as
   docs/film-defects.md says; that doc now says a long finding's spots are added all or none. A later, smaller
   finding that still fits is still added.

## Neighbour list
- Pin drag on the canvas (SpotMove, retouch.rs): changed.
- Release frame of the pin drag: changed (its own movement is applied with the backlog).
- Arrow keys on a pin (retouch.rs spot_keys, spot.update per key event, key repeat included): not affected, because
  it sends once per key event, never per frame; each refused press is a new attempt and its message is renewed once.
- Arrow keys placing a new spot and Enter (spot.add): placement is local state, Enter sends once per press: not affected.
- Size / Feather sliders of the selected spot (crop.rs apply_slider_out -> summarize): covered by a new test; held
  still after a refused value, nothing is sent (summarize lands only Update events, and none come while the pointer
  is still). Passes with and without this change: a guard, not a regression test.
- Mouse wheel over a spot (brush.rs, one spot.update per wheel event) and bracket keys (menus/run.rs adjust_brush,
  one per key event): not affected, event driven.
- Spot stroke (Gesture::Spot): spot.add once on release: not affected.
- Find Dust / Find Blemishes: one spot per finding, already all or none: not affected.
- Find Film Defects: changed (item 3). Its refine (film_defects.rs:367) keeps the piece's finding. film_dust tests
  that call pieces() and footprint(): covered (they build no Piece by hand).
- The error toast (app.rs run): unchanged; now reached only by real attempts.
- CLI, control channel, MCP, web worker: no per-frame loop, no film-defects grouping difference beyond item 3, which
  is engine side and shared by all of them.
- Caches: RENDER_CACHE_VERSION moves every render/thumb/view key once; smart preview LOOK_VERSION and camera preview
  keys are not affected (they don't depend on spots).
- Undo: a refused step makes no undo step; the drag's interaction is still closed on release (tested).
- Photo switch mid-drag: unchanged (d2's inert gesture), still covered by its test.

## Tests (all new; run reverted and half-right)
- ui-egui tests::spot_stroke::a_pin_held_still_after_a_refused_step_does_not_send_it_again: drag into the refused
  middle, clear the toast, five still frames: no toast; then a move to 0.99 with the release in one frame: the pin
  lands there and the interaction is closed. Fails on the d2 code at spot_stroke.rs:545 (the refusal message is
  back after the still frames). Half-right versions tried: the d2 send condition (dn != 0) with the release frame
  included: fails at 545; the gate without the release frame: passes, but that is the same as the final code when
  egui reports the release frame as dragged, so I kept the simpler final form (no extra retry at release).
  An earlier version that sent the release as its own frame showed the control channel's "up" carries no move; the
  test now sends the move with the release, as a host does.
- ui-egui tests::spot_stroke::a_size_slider_held_still_after_a_refused_value_does_not_send_it_again: neighbour
  guard (passes before and after).
- engine tests::film_defects::a_long_finding_is_added_whole_or_not_at_all: room for two of a scratch's three pieces;
  the scratch is not added, the speck after it is; added 1, overLimit 3. Fails reverted (one by one: added 2,
  overLimit 2, at film_defects.rs:905); fails with overLimit counted per finding (added 1, overLimit 1, at :907).

## Checks (RUST_TEST_THREADS=2)
- cargo fmt --all --check: clean.
- lightcraft-ui-egui lib, filters spot_stroke and remove: 72 passed (includes both new tests).
- lightcraft-engine lib, filters tests::spots, tests::film_defects, thumbnail_hash: 81 passed (includes the new test).
- lightcraft-develop lib: 107 passed. lightcraft-pipeline lib, filters film_dust and spots: 87 passed.
- lightcraft-web lib: 91 passed.
- clippy -D warnings: develop, pipeline, engine, web with --lib --tests: clean; ui-egui --lib: clean.
- cargo check --target wasm32-unknown-unknown -p lightcraft-web -p lightcraft-ui-egui: passes; its warnings are
  all in files this change does not touch (pre-existing).
- Reverted / half-right runs as listed under Tests.
- Not run: ui-egui clippy --tests (known errors on main), full engine and ui-egui suites (memory), cargo xtask ci,
  GPU paths, a real browser or desktop window.

## Follow-ups
- From earlier rounds, unchanged: retouch.rs Gesture::Spot and Gesture::Eye released after another photo became
  active are added to the new photo.

## Thread replies
PRRT_kwDOU1ac_M7JNq8v: Fixed. A held pin now sends a step only when the pointer moved since the last one, so a refused move is not sent again every frame and its message is not renewed; the refused part is kept and made up by the next allowed step, including a move that comes with the release. A test holds the pointer still after a refusal and checks that nothing is sent, then that the release lands the pin under the pointer. The arrow keys, wheel and bracket keys send once per event, and a test checks that the Size slider held still after a refused value sends nothing either.
PRRT_kwDOU1ac_M7JNq8t: Set to 107 with its history line (main's 106 line kept under it). No test or doc names the number. If main takes 107 before this merges, the merge takes the next free one.
REVIEW: The pin drag no longer resends a refused step every frame while the button is held (tested, with the Size slider checked too), RENDER_CACHE_VERSION is 107, and Find Film Defects now adds a long finding's spots all or none at the spot area limit (tested; it failed before).

## PR body sentences
Add or replace:
"While a pin is dragged, a move the limit refuses is tried again only when the pointer moves, so holding the button
still does not repeat the refused edit or its message; the refused part is made up by the next move that fits."
"Find Film Defects adds a long scratch's spots all or none at the limit, so a scratch is never healed in part."
Version numbers at merge: "This branch sets RENDER_CACHE_VERSION to 107 (main holds 106), so thumbnails and
previews cached before the spot limit rebuild. If main has taken 107 by the time this merges, the merge takes the
next free version and its history line moves with it."
