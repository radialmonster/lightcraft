6997-d6: pull request #6997 (spot area limit, #2556)

Branch: claude/6997-d6
Head: e584d314d863112360796f46a12694d9ee514c6d
Base: claude/6997-d5 bb246ed7c0f986b4db35aacd35178581b172cab4, then a merge of upstream/main 076d19650933996359858a773f952f6a782fac80 as its own commit (78f5847c6), then the fix ac1070504, then e584d314d (a test-only follow-up: two assertions of the bracket-key and wheel tests). The brief asks for ONE commit; the fix commit was pushed as soon as it compiled, as the brief also asks, and these two tests then failed; amending would have needed a force-push, which the rules forbid. Squash the two when landing if one commit is wanted.

## Merge
One file conflicted: crates/engine/src/cmd/query.rs (photo.inspect's description). Main added `deleted_at`, this branch added `renderedSpots`/`spotsLeftOut`; both are kept in one description. RENDER_CACHE_VERSION: main is still at 106, so this branch keeps 107. No other conflict.

## Root cause
Symptom (both threads, and finding 1 of the last review): after the limit refused a pin move, a later pointer move sent movement that belonged to the refused stretch: to the same spot after going back over the pin (the threads), to another spot after Delete (finding 1). Earlier rounds saw the same with the bracket keys and the wheel.
Why 1: the drag carried a memory of refused movement from one frame to the next (d4: an offset `behind`; d5: `from`/`at`/`tried`, the lag `off - at`). Evidence: d5 retouch.rs spot_move, `dn = off - at`; the review's probe moved an untouched spot by 0.290 for a 0.01 pointer move.
Why 2: that memory existed because the design said a refused move should be "made up" later in the same drag, so the drag had to remember what it still owed.
Why 3: the drag addresses its spot by index only, and the pointer's position is relative to a spot that the limit stopped following. Whatever the drag remembers is a claim about a spot it can't see change (Delete, undo, a key, another photo); each round patched one more of those.
The decision in the code: "a refused move is postponed, not ended". With that gone, there is nothing to remember, so there is nothing to go wrong.
Other symptoms of the same cause, all gone with it: a held-still pointer re-sending the refused move each frame (and its message), a move on the release frame needed to catch up, the photo-switch end needed so the lag did not land on another photo, the bracket-key/wheel freeze of d4 (whole-spot comparison to tell whether the lag still applied).
Third or later round: yes (d1 to d5 each changed what the drag remembers after a refusal). What they had in common: each kept some memory of refused movement and added a check for one more way it could become wrong. This round removes the memory: a refused move ends the drag (the maintainer's decision). The pin stays where the limit last let it go, the drag's undo step is closed with the moves made before, the message says why once, and the pointer still held does nothing until it is let go; a new press goes on.
Removed rather than added: the from/at/tried fields, `photo` on the gesture, the spot_move function, the release-frame move and the photo-switch end. What is added is one bool, `ended`, so the still-held pointer is the ended drag's and does not start a stroke, a selection or anything else. The simpler design (set the gesture to None at the refusal) does not work: the next frame's dragged() would start a brush stroke (remove_overlay's brush path), which the test catches. #7137 needs the same "ended, button still down" state for its own end (held: None), so the two meet in one field.

Nit (split measured at plan time): the background Find Film Defects result was checked against the photo's lens key without the size and lens data the spot area limit is measured on, so a lens read into the library during a search could leave `duplicate` decided on a stale split. The cause is that the app's "did the photo change" check used a different key from renders. It now uses the renders' key (render_lens_key, made public), which includes that data exactly when the photo has spots; nothing else changes for a photo without spots.

## Neighbour list
- retouch.rs remove_overlay pin drag: changed (main's drag plus the refusal rule).
- Gesture::SpotMove users: retouch.rs (moving outline: hidden only while the drag is live), masks.rs:2042 pins_live (matches any SpotMove: pins stay shown while the button is held, harmless), detail.rs enum: changed/covered. No other users (grep SpotMove, including cfg(windows)/macos/wasm code: none).
- spot.update callers besides the drag (arrow-key nudge spot_keys, Size/Feather sliders, wheel brush_wheel, bracket keys, Enter): not affected, because only the drag's own call site ends the drag; they still get the refusal message from run_typed (app.rs), unchanged since d5.
- Undo: the drag's interaction is ended at the refusal, so its undo step holds the accepted moves (test: steps + 1); a drag refused at its first step leaves no step (test).
- Delete with the button held after a refusal: the drag is over, nothing moves (test). Delete/Undo during a live drag (#7122): main's behaviour, left to #7137.
- Photo switch mid-drag: main's behaviour again (the d5 end goes, as the brief asks); #7137's held spot covers it.
- Release frame: main's (no move on the release frame).
- Control channel/MCP: spot.update and its SpotLimit kind unchanged; no drag there.
- Web: no ui-egui drag; render_lens_key visibility change only (engine media, compiled for wasm).
- Find Film Defects in the background: Read.lens changed to render_lens_key (nit). In-place spot.findFilmDefects (engine) plans and applies in one call: not affected.
- render_lens_key: now pub and re-exported from media; its other callers (media/session.rs four places) unchanged.

## What changed
- crates/ui-egui/src/panels/detail/retouch.rs: main's drag back; where spot.update answers with ErrorKind::SpotLimit the gesture becomes `ended` and develop.endInteraction runs; the release closes the interaction only if the drag did not end; the moved spot's outline hides only while the drag is live. Against main: 15 added, 8 removed (d5: 53/17).
- crates/ui-egui/src/panels/detail.rs: SpotMove { spot, source, ended } (d5: photo, from, at, tried). Against main: 3/1 (d5: 10/1).
- crates/ui-egui/src/film_defects.rs: Read.lens is the renders' key; test extended.
- crates/engine/src/media/quick.rs, media.rs: render_lens_key public.
- crates/ui-egui/src/tests/spot_stroke.rs: four d5 drag tests removed (refused stretch made up, photo-switch end, held-still re-send, back over the pin), two added; the bracket-key and wheel tests now check that the pin moves with the pointer from where it was (main's drag loses its first pointer step, 0.01 in these tests, which those two tests asserted away under d5's drag; that is main's behaviour and outside this change).
- docs/whats-new.md: the pin line says the drag ends.
Size against main (crates and apps, files not named *test*): d5 merged 958 added / 102 removed, now 941 / 112. Whole diff: 1869/110 before, 1764/120 now.

## Tests
New (ui-egui spot_stroke):
- a_pin_drag_the_limit_refuses_ends_there: moves along the edge allowed and followed; a refused step leaves the pin, closes the undo step at once (steps + 1), says why; with the button held, moving on, back over the pin, along the edge, held still and letting go away from every spot change nothing, add no spot and say nothing again; a new press drags on (steps + 2).
- delete_after_a_refused_pin_drag_moves_no_other_spot: a drag refused at its first step leaves no undo step; Delete (real key) removes the dragged spot; moving on moves no other spot.
- film_defects a_result_for_another_lens_or_a_deleted_photo_is_refused: with a spot, the file's own correction noted during the search refuses the result; with a spot and nothing changed it is applied.
Run reverted (retouch.rs and detail.rs as on main, Read.lens back to lens_key), same build: a_pin_drag_the_limit_refuses_ends_there FAILS ("the drag's undo step is closed at the refusal"), delete_after_a_refused_pin_drag_moves_no_other_spot FAILS ("no other spot moves"), a_result_for_another_lens_or_a_deleted_photo_is_refused FAILS ("the file's own correction noted on a photo with spots"); the bracket-key and wheel tests PASS on main's drag (they describe main's behaviour).
Half-right tried: ending the drag by setting the gesture to None (no `ended` state): a_pin_drag_the_limit_refuses_ends_there FAILS (the held pointer starts a stroke and its refused spot.add says so again); the Delete test alone still passes for this one, the first test covers it. Not run as a build: ending the interaction only at release (caught by reading: the test asserts interaction.is_none() right after the refusal and steps + 1 before release); a whole-step allowance instead of the refusal (the test asserts the pin stays exactly where the limit last allowed it).
Kept: the bracket-key and wheel drag tests (pass on main's drag, see the revert run), main's own drag tests unchanged (no main test touched; git diff upstream/main shows only additions in spot_stroke.rs).

## #7137 trial merge (not pushed)
`git merge pr7137` on this head: three files conflict, all small: detail.rs (`ended: bool` against `held: Option<HeldSpot>`: take #7137's field; `held: None` means ended), retouch.rs (two hunks: the drag start takes #7137's `held: HeldSpot::of`; at spot.update the combined code is `match app.run_typed(..) { Err(e) if e.kind == SpotLimit => { held = None; gesture = SpotMove { held: None }; endInteraction } _ => gesture = SpotMove { held: HeldSpot::of(app, spot) } }`; release: #7137's `if held.is_some()`), spot_stroke.rs (both sides only add tests at the same place: keep both). brush.rs and whats-new merge cleanly. With that resolution (applied to this tree, not committed), ui-egui spot_stroke: 25 passed, 0 failed (this branch's 18 and #7137's 7, all unchanged).

## Checks
All with RUST_TEST_THREADS=2, on Linux.
- cargo fmt --all --check: clean.
- ui-egui lib, filters spot_stroke remove film_defects, on ac1070504: 90 passed, 2 failed (the bracket-key and wheel tests, which asserted d5's drag); after e584d314d spot_stroke: 18 passed, 0 failed. The other tests of that run (remove, film_defects) are unchanged by e584d314d.
- engine lib, filters tests::spots tests::film_defects thumbnail_hash: 85 passed.
- pipeline lib, filter spot: 69 passed.
- clippy -p lightcraft-ui-egui -p lightcraft-engine --lib --tests -D warnings: only main's known drop_non_drop in ui-egui test files (20, none in files this branch touches); with -A clippy::drop_non_drop and -p lightcraft-pipeline added: clean.
- cargo xtask wasm: passes.
- Revert, half-right and #7137 combination runs: see Tests.
Not run: full suites, ui-egui clippy without --tests separately, develop and web lib tests (not touched since d5), GPU, a real window, Windows and macOS builds (the change touches no cfg-specific code: SpotMove and render_lens_key have no users under cfg(windows), cfg(target_os = "macos") or wasm-only code, by plain-text search).

## Regression pass (inputs whose result differs from main, whole diff)
- Renders: spot lists past the limit render a prefix; within it identical. Intended.
- Cache keys: photos with spots change key when the library's lens data or size changes; v107 re-renders all. Intended.
- spot.add/spot.update: refused past the limit (SpotLimit), else as main. Intended.
- Finders: spots past the limit not added (overLimit), no undo step when none added; background search tells over_limit. Intended.
- Background Find Film Defects: a photo with spots whose library lens data changes during the search now refuses the result ("the photo changed; try again"); without spots as main. Intended (the nit).
- Pin drag: identical to main until a move is refused; then the drag ends (the issue's rule). Photo switch, release frame, Delete/Undo mid-drag: as main.
- photo.inspect: two additive fields.
Outside reader's pass: someone reading retouch.rs sees main's drag and one rule in a comment where spot.update answers; the gesture has one extra bool with a doc line. Nothing refers to rounds, offsets or #7122.

## Thread replies
PRRT_kwDOU1ac_M7JP6Oh: The drag no longer keeps any refused movement: a move the spot area limit refuses ends the drag, the pin stays where the limit last allowed it, and the button still held does nothing until released, so there is no offset left to clear or reuse. Tested by a_pin_drag_the_limit_refuses_ends_there (moving back over the pin and on again with the button held moves nothing).
PRRT_kwDOU1ac_M7JQZFq: Fixed by removing the offset: a refused pin move now ends the drag, so moving back to the last allowed position and on again can no longer jump or be refused because of an earlier step; pressing the pin again starts a fresh drag from where it is. Tested by a_pin_drag_the_limit_refuses_ends_there.
REVIEW: The pin drag is main's again, plus one rule: a move the spot area limit refuses ends the drag with one message, its undo step keeps the moves made before it, and nothing happens until the button is released. Main merged (photo.inspect description combined); the background Find Film Defects now checks the photo with the same lens key renders use, so a lens read in during a search can't leave a stale count of the spots that render.

## Follow-ups
- Main's pin drag loses its first pointer step (about 0.01 of the photo in the tests): the pin lags the pointer by that much for the whole drag. retouch.rs drag start: the drag_started frame's delta is not applied. Scenario: press a pin, drag; the pin trails the pointer by the first step. Not this issue.
- From the last review, still open: a notice when a paste, sync, preset or crop change leaves spots out (app.rs:494 watches only mask./tool./lensBlur.); #7122 itself (#7137).

## What's New (this PR's section, final)
### A limit on the area of a photo's spots
- Every spot heals each pixel of its box, so a sidecar, preset or agent with thousands of large spots could stall a
  preview or export for hours. A photo now renders its spots in order until their boxes add up to 96 times what is
  rendered: each spot counts its share of the crop (which a render scales up to fill the output) or of the whole
  photo, whichever is larger, and at least 1/128 (so at most 12,288 spots; a spot at opacity 0 counts only that). Every
  render measures on the original photo's size and lens data as the library holds them and its settings as stored,
  so a preview leaves out the spots its export does, and the spots that spot removal and `photo.inspect` count, in
  the browser too. When the library reads a file's own lens data, the photo's thumbnails and previews render afresh if
  it has spots.
  4,000 dust spots spread over the photo, 40 of the largest spots and 20 strokes across it used at most 92 of the 96
  at the crops tested; thousands of spots on one place use more in a tight crop around them. The number of points in
  one stroke is not limited yet.
  Spot removal refuses a spot past the limit and an edit of a spot that would leave others out, and the app says
  why; Find Dust, Find Blemishes and Find Film Defects add none past it and say how many they left out. The Remove
  panel and `photo.inspect` count the spots a photo leaves out, such as after a tighter crop.
- A spot's pin dragged where the limit refuses it stops there and the drag ends, with one message; press the pin
  again to go on.

## PR title
Spot removal: limit the area a photo's spots render (#2556)

## PR body
Fixes #2556

A spot heals every pixel of its box, so a sidecar, preset or agent with thousands of large spots could stall a preview or export for hours. This adds a limit on the area a photo's spots render.

What changes
- A photo renders its spots in order until their boxes add up to 96 times what is rendered. Each spot counts its share of the crop (which a render scales up to the output) or of the whole photo, whichever is larger, and at least 1/128, so at most 12,288 spots render; a spot at opacity 0 counts only that. 4,000 dust spots spread over the photo, 40 of the largest spots and 20 strokes across it used at most 92 at the crops tested.
- Every render measures on the original photo's size and lens data as the library holds them and its settings as stored: preview, export, smart previews, the browser worker, `photo.inspect` and spot removal agree. The render and thumbnail cache keys include what the count depends on; RENDER_CACHE_VERSION goes to 107 (main holds 106; if main takes 107 first, the merge takes the next free number and moves its history line).
- `spot.add` refuses a spot that would not render, and `spot.update` an edit that would leave out spots that render now (a shrink is always allowed; an edit of a spot already left out that keeps the count is allowed). The refusal has its own error kind (`ErrorKind::SpotLimit`), with the wording of any refused parameters, and the app shows a message for it and for no other spot error.
- Find Dust, Find Blemishes and Find Film Defects add no spot past the limit and return `overLimit`, the spots they left out; the app says how many, also when Find Film Defects runs in the background. A long finding's spots are added all or none, so a scratch is never healed in part. A spot past the limit renders nothing, so it covers no finding; sources still keep off every spot. A background search whose photo's lens data changes while it runs is not applied (the app asks to try again), since the spots that render may have changed.
- Find Film Defects indexes each existing spot once, telling the spots that render from those that don't.
- The Remove panel and `photo.inspect` (`renderedSpots`, `spotsLeftOut`) count the spots a photo leaves out, such as after a tighter crop.
- Dragging a spot's pin works as before until the limit refuses a move. Then the drag ends: the pin stays where the limit last allowed it, the drag's moves up to there are one undo step, the message says why once, and nothing happens until the button is released. Pressing the pin again drags it on. The bracket keys and the wheel resize a held spot as before.

Not in this change
- Which spot a drag holds when an undo or a script changes the list under it (#7122) is left to its own pull request (#7137). The two meet in one place: a drag ended by the limit is the same "ended, button still down" state as one #7137 ends; merging both leaves three small conflicts and both sets of tests pass together.
- The number of points in one stroke is not limited yet.

Tests
- pipeline: hostile spot lists render only the spots within the limit; turned crops, crops narrowed by a correction and smaller copies count as the original does.
- engine: spot.add and spot.update refusals and their kind; the finders' overLimit counts; a spot past the limit covers nothing; each existing spot point indexed once; cache keys change with what the count reads.
- ui-egui: the Remove panel's count line; the refusal message; a pin drag the limit refuses ends there (pin kept, one undo step, one message, a held pointer moves and adds nothing, a new press drags on); Delete after a refused drag moves no other spot; the bracket keys and the wheel during a drag; Find Film Defects in the background tells spots left out by the limit and refuses a result after the lens data changed on a photo with spots.
- web: a worker renders the spots the catalog counts.

Docs: docs/control-protocol.md, docs/film-defects.md, docs/whats-new.md.
