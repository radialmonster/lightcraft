# PR 6997, round d5

Branch: claude/6997-d5
Base: claude/6997-d4 c8f9805e30605cb154f519e05ccb15311e11f942
Head: bb246ed7c0f986b4db35aacd35178581b172cab4
Commits: 6e5c0c2cc (merge of upstream/main b51c8c56f, its own commit), bb246ed7c (this round's one commit).
Merge base with upstream main now: b51c8c56f.

## Merge of main
- Conflicts: crates/engine/src/cmd.rs (both re-exports kept, ours later removed by the round's commit),
  crates/engine/src/cmd/film_defects.rs (the command doc keeps the limit's words, `overLimit`, and main's sentence on
  the background search), crates/engine/src/media/source.rs (main is still at RENDER_CACHE_VERSION 106: 107 stays
  ours, with its history line).
- What main added that this PR's rule must cover: the app's Find Film Defects now runs in the background
  (crates/ui-egui/src/film_defects.rs). Its apply goes through engine::apply, so the limit holds, but its own
  message read only `added`: a search whose spots all passed the limit toasted "No film defects found". Fixed in the
  merge commit (the merge is wrong without it): Outcome carries `over_limit`, the message says "N healing spots past
  the spot area limit not added", and such a result is not "complete" (the toast stays as one that leaves work).
  docs/film-defects.md says so. Test spots_past_the_area_limit_are_told (fails with the count dropped: left (0, 0),
  right (0, 3)); the_message_tells_every_outcome_apart now covers over_limit. The test fixture `detected` takes the
  `finding` field this PR added to Planned.
- Nothing else of main touches spot lists, the render plan or the cache keys this PR changed.

## Root cause
Finding 1 (d4 review): a bracket key, the wheel or an arrow key pressed during a pin drag freezes the pin.
- Symptom: `]` while holding a pin grows the spot, then the pin no longer follows the pointer until release.
- Why: the drag ended when the spot at its index was not equal to `last` (d4 retouch.rs spot_move, the `same`
  check). Why: d4 used whole-value equality as the spot's identity, to catch another spot taking the index (#7122).
  Why: a spot has no identity besides its index, and the question "is this still the spot I hold" belongs to #7122,
  not to #2556. The decision in the code: this PR's drag kept a copy of the spot (`last`) to answer a question that is
  not its own. Evidence: the two new tests fail on the d4 drag code at spot_stroke.rs:653 (pin stays at x 0.540,
  pointer at 0.57) and :685.
- Other symptoms of the same cause: a size or feather change over the control channel, the wheel and the arrow keys
  all ended the drag; all go with the copy.
- Earlier rounds: d1-d3 kept a refused-movement backlog, d4 replaced it with `last`; each round the drag kept a
  copy of the spot's state that nothing else kept in step, and each copy went stale on some path. Fix: the drag keeps
  no copy of the spot at all, only its own pointer facts (`from`, `at`, `tried`) and the photo it started on. The
  check whether a move changed the spot (for a failed library write) reads before and after that one command, in
  the frame, and stores nothing. Net -100 lines this round (77+, 169-), most of it tests of #7122 cases.
- #7122 itself is left to pull request #7137 (see below).
Nit A: the app decided on the limit refusal by the message text. Cause: the refusal had no kind of its own, only
words (BadParams). Fix at the one place that builds it (masks.rs spot_limit): EngineError::SpotLimit, ErrorKind::SpotLimit,
with the BadParams wording, so CLI, control channel and MCP see the same text. app.rs decides on the kind.

## Neighbour list
- Pin drag target and source end (SpotMove): changed (no `last`); tested by the existing pin tests.
- Photo switch mid-drag: covered, unchanged (`photo`), a_pin_drag_ends_when_another_photo_becomes_active passes.
- Bracket keys (menus/run.rs:153 adjust_brush): changed back to main's behaviour, tested (pin follows, one undo step).
- Wheel (brush.rs:94): as on main (drag goes on; the wheel's own interaction as on main), tested (pin follows).
- Arrow keys on a pin (retouch.rs spot_keys): as on main by reading: one spot.update per key with its own
  interaction; the drag's next move is pointer offset minus `at`, so the nudge stays added, as main's per-frame
  deltas did. Not tested (the key handle needs keyboard focus while the button is held).
- Delete, Undo, Redo, control-channel edits mid-drag: not affected by this PR any more; main's behaviour (#7122).
- Size/Feather sliders: not affected (no drag state).
- The error: spot.add and spot.update refusals (only callers of spot_limit) changed kind; text unchanged; no code
  decided on BadParams for these (grep: point_pick, aidefringe, denoise, reload decide on their own commands).
  CLI (main.rs:152) matches other variants only. MCP and web: no EngineError kind matching.
- Find Film Defects background message (main's new code): changed in the merge.

## #7137 fit (not pushed)
Tried locally: merge of pull/7137/head (5b16eb58d) onto bb246ed7c. Conflicts in detail.rs, retouch.rs, spot_stroke.rs.
Combined lines: SpotMove { spot, source, from, at, tried, held: Option<HeldSpot> }; HeldSpot gains `photo` and
replaces our `photo` field (a photo switch changes HeldSpot::of, so one check ends the drag for both cases);
spot_move runs #7137's take_if check first, then our from/at/tried move, and sets `held = HeldSpot::of(..)` after
each spot.update; the release calls end_drag only when `held` is Some. #7137's brush.rs and its tests unchanged.
Result: ui-egui lib filters spot_stroke and remove, 79 passed, #7137's a_pin_drag_ends_when_the_spots_change_under_it
and the_wheel_resizes_a_dragged_spot_and_the_drag_goes_on among them, with ours (pin drag back from a refused stretch,
held still, photo switch, bracket key, wheel). Not run on the combination: clippy, engine tests (it touches only
ui-egui). The trial merge was not pushed.

## Tests
- ui-egui a_bracket_key_resizes_a_dragged_spot_and_the_drag_goes_on, the_wheel_over_a_dragged_spot_leaves_the_drag_going:
  both fail on the d4 drag code (detail.rs and retouch.rs of the merge commit), pass now.
- Half-right nit A (the app decides on kind BadParams): both a_refused_spot_edit_says_why (:339) and a_pin_dragged_back_from_a_refused_stretch_follows_the_pointer (:747, the
  stale-index toast) fail. Engine spot_add_refuses_a_spot_past_the_area_limit and
  spot_update_refuses_a_change_that_leaves_spots_out check the kind, the wording, and that a stale index stays BadParams.
- Removed: a_drag_ends_when_its_spot_changes and its five uses, undoing_a_delete_mid_drag_moves_no_other_spot,
  a_pin_drag_ends_with_redo, a_pin_drag_goes_on_when_spots_are_added_after_it (all #7122 framing).
- Not run as a half-right version: a drag that compares only points and source (as #7137's HeldSpot does). By
  reading, the bracket and wheel tests pass there, as they should: a resize is not another spot.

## Checks (RUST_TEST_THREADS=2, on bb246ed7c)
- cargo fmt --all --check: clean.
- clippy -D warnings: develop, pipeline, engine, web --lib --tests; ui-egui --lib: clean.
- ui-egui lib, filters spot_stroke, remove, error_kind, film_defects: 97 passed.
- engine lib, filters tests::spots, tests::film_defects, thumbnail_hash, dust, errors: 105 passed.
- pipeline lib, filters spots, film_dust: 87 passed. develop lib: 109 passed. web lib: 91 passed.
- cargo check --target wasm32-unknown-unknown -p lightcraft-web -p lightcraft-ui-egui: passes.
- Not run: ui-egui clippy --tests, full engine and ui-egui suites (memory), cargo xtask ci, GPU paths, a real window.

## Follow-ups
- Arrow keys during a pin drag: each opens its own interaction (retouch.rs:300), which ends the drag's; on main the
  rest of the drag then writes one undo step per frame. #7137 handles the wheel this way; the arrow keys are not.
- Size/Feather slider held during Undo (crop.rs:1151): main behaves the same.
- retouch.rs Gesture::Spot / Gesture::Eye released after another photo became active add to the new photo (earlier rounds).

## Thread replies
PRRT_kwDOU1ac_M7JP6Oh: Fixed at the root instead of clearing the backlog: the drag keeps no refused movement at all. It keeps where the pointer was pressed and how far the spot has gone from there, and each frame sends only the difference to where the pointer is now, so a pointer moved back over the pin sends nothing and the next move carries nothing old. A pointer held still after a refusal still sends nothing. Tested by a_pin_dragged_back_from_a_refused_stretch_follows_the_pointer.
PRRT_kwDOU1ac_M7JQZFq: The same case, settled the same way: after a refused move, going back to the last accepted position sends nothing (no message), and each later move puts the pin under the pointer; nothing of the refused move is kept to be reused. The review of the previous round ran this exact scenario and the pin stayed within 0.002 of the pointer; a_pin_dragged_back_from_a_refused_stretch_follows_the_pointer covers it.
REVIEW: Settled: the drag no longer keeps a copy of its spot, so the bracket keys and the wheel resize a held spot and the drag goes on as on main (tested); which spot a drag holds after an undo is left to #7137, which fits on top as described; the limit's refusal has its own error kind and the app decides on it; main's background Find Film Defects says how many spots the limit left out.

## PR title
Spot removal: limit the area a photo's spots render (#2556)

## PR body
Fixes #2556

A spot heals every pixel of its box, so a sidecar, preset or agent with thousands of large spots could stall a preview or export for hours. This adds a limit on the area a photo's spots render.

What changes
- A photo renders its spots in order until their boxes add up to 96 times what is rendered. Each spot counts its share of the crop (which a render scales up to the output) or of the whole photo, whichever is larger, and at least 1/128, so at most 12,288 spots render; a spot at opacity 0 counts only that. 4,000 dust spots spread over the photo, 40 of the largest spots and 20 strokes across it used at most 92 at the crops tested.
- Every render measures on the original photo's size and lens data as the library holds them and its settings as stored: preview, export, smart previews, the browser worker, `photo.inspect` and spot removal agree. The render and thumbnail cache keys include what the count depends on; RENDER_CACHE_VERSION goes to 107 (main holds 106; if main takes 107 first, the merge takes the next free number and moves its history line).
- `spot.add` refuses a spot that would not render, and `spot.update` an edit that would leave out spots that render now (a shrink is always allowed; an edit of a spot already left out that keeps the count is allowed). The refusal has its own error kind (`ErrorKind::SpotLimit`), with the wording of any refused parameters, and the app shows a message for it and for no other spot error.
- Find Dust, Find Blemishes and Find Film Defects add no spot past the limit and return `overLimit`, the spots they left out; the app says how many, also when Find Film Defects runs in the background. A long finding's spots are added all or none, so a scratch is never healed in part. A spot past the limit renders nothing, so it covers no finding; sources still keep off every spot.
- Find Film Defects indexes each existing spot once, telling the spots that render from those that don't.
- The Remove panel and `photo.inspect` (`renderedSpots`, `spotsLeftOut`) count the spots a photo leaves out, such as after a tighter crop.
- While a pin is dragged, the spot goes where the pointer is from where it was pressed, as far as the limit allows. A move the limit refuses leaves the spot where it was and is not repeated while the pointer is held still; the next move that fits brings it back under the pointer, and nothing of the refused move is kept. The drag ends when another photo becomes active. The bracket keys and the wheel resize a held spot and the drag goes on, as before.

Not in this change
- Which spot a drag holds when an undo or a script changes the list under it (#7122) is left to its own pull request (#7137); this change fits under it (the drag's from/at/tried and #7137's held spot combine without changing either's tests).
- The number of points in one stroke is not limited yet.

Tests
- pipeline: hostile spot lists render only the spots within the limit; turned crops, crops narrowed by a correction and smaller copies count as the original does.
- engine: spot.add and spot.update refusals and their kind; the finders' overLimit counts; a spot past the limit covers nothing; each existing spot point indexed once; cache keys change with what the count reads.
- ui-egui: the Remove panel's count line; the refusal message; a pin dragged past and back from a refused stretch keeps to the pointer; a held pointer sends nothing; a drag ends on a photo switch; the bracket keys and the wheel during a drag; Find Film Defects in the background tells spots left out by the limit.
- web: a worker renders the spots the catalog counts.

Docs: docs/control-protocol.md, docs/film-defects.md, docs/whats-new.md.
