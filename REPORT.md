# PR 6997, round d4

Branch: claude/6997-d4
Base: claude/6997-d3 2e77b66e1276d1d7e7a5a4dda5ae287621e31af1 (the PR head)
Head: c8f9805e30605cb154f519e05ccb15311e11f942 (one commit on top of the base; no merge of main; merge base with upstream main 489f49f8b)

## Root causes
1. Pin drag (PRRT_kwDOU1ac_M7JP6Oh and both architecture findings' first): the drag sent this frame's pointer step
   plus a saved backlog of refused steps. The backlog was a second copy of "where the spot should be" that nothing
   kept in step with the spot: a pointer moved back by exactly the refused amount made step + backlog zero, so nothing
   was sent and the backlog was never cleared, and the next move carried it. One level deeper: the drag named its spot
   by index and checked only the photo, so the same carried movement (and on main every ordinary step, #7122) could go
   to another spot that took the index after Delete, Undo, Redo or a change over the control channel.
2. Find Film Defects (second architecture finding): d2/d3 kept main's index of every existing spot point and built a
   second index of the rendered prefix, so the prefix's points were indexed twice.
3. d3 review nit 1: the app showed a message for every spot.add / spot.update error, not only the limit's.
   Nit 2: on a frame where the drag was ended and the button released, develop.endInteraction was sent a second time.

## What changed
1. crates/ui-egui/src/panels/detail.rs, retouch.rs: Gesture::SpotMove keeps where the pointer was pressed (`from`,
   normalized), the pointer offset its last allowed move reached (`at`, which is where the spot is), the offset last
   tried (`tried`) and the spot as the drag last read or wrote it (`last`). Each frame it sends move = (pointer now -
   from) - at, only when the pointer offset is neither `at` (the pin is under it) nor `tried` (held still after a
   refusal: the same move would be refused again). A refused move changes nothing kept; the next one from the same
   start makes it up, so there is no leftover to go stale. The release lands under the pointer if allowed. Before every
   frame's move the drag reads the spot at its index: when the active photo changed or that spot is not `last`, the
   drag ends (its interaction is closed) and the held pointer does nothing until released. Source ends (moveSource)
   go the same way. A spot.update that returns an error after keeping the move in memory (a failed library write)
   still counts as a move, since the spot changed. The drag step is its own function, spot_move (clippy's
   complexity limit on remove_overlay). The release frame ends the interaction through end_drag, which does nothing when none is open
   (nit 2). There is no clamp at the photo's edge on main (norm is not clamped and spot.update moves by any amount);
   the sum of main's per-frame steps telescopes to the same pointer offset, so a drag with no refusal moves the spot
   where main's did, plus the few pixels between the press and egui's drag threshold, which main dropped (the pin now
   keeps the place it was grabbed at).
2. crates/engine/src/cmd/film_defects.rs: SpotDiscs builds two indexes from one split of the spot list, the rendered
   prefix and the rest; `covered` reads the prefix, sources (`healed`) read both. Every point is indexed once, as on
   main, with add:false too. crates/pipeline/src/film_dust.rs: Discs::len / is_empty (for the count test).
3. crates/engine/src/cmd/masks.rs: `pub const SPOT_LIMIT` (re-exported as lightcraft_engine::cmd::SPOT_LIMIT), the
   text every limit refusal of spot.add and spot.update carries; app.rs shows the message only for those (nit 1).
   The message text itself is unchanged.
4. docs/whats-new.md: one line for the pin drag (keeps to the pointer; ends when its spot is deleted, undone, redone
   or changed).
Nit 3 (render_lens_key formats the basis with Debug): left as is. EmbeddedLens has float fields and no Hash, so hashing
fields directly is not a small change, and lens_key next to it does the same; the d3 review measured 17 us per key.

## Neighbour list
- Pin drag target (SpotMove, move): changed. Source end (moveSource): changed, same path, tested.
- Release frame of the pin drag: changed (lands under the pointer if allowed; sends nothing at `at` or `tried`).
- Photo switch mid-drag: covered by the same check (active photo is part of it); d2's test still passes.
- Undo, Redo, Delete key (spot.delete on the selected spot), spot.delete / spot.update / develop.set over the control
  channel or MCP during a drag: changed, the drag ends; tested for delete (own and earlier spot), control-channel edit,
  undo, redo, and #7122's scenario.
- Spots added after the dragged one (Find Dust, spot.add): not affected, because the spot at the drag's index stays
  the same; the drag goes on and moves nothing else (tested).
- Arrow keys on a pin (retouch.rs spot_keys), wheel (brush.rs:94), bracket keys (menus/run.rs:153): one spot.update
  per event with an index read that frame, so they cannot hit a stale index: not affected. Pressed while a pin is held,
  they change the spot, and the drag ends there (on main the drag went on); nothing else moves.
- Size / Feather sliders (crop.rs:1152): no index, the selected spot at each frame: not affected by this change; see
  follow-ups.
- Gesture::Spot / Gesture::Eye (stroke, red eye): unchanged; follow-up from earlier rounds.
- masks.rs:2042 (pins_live reads SpotMove): not affected (matches any SpotMove).
- The message (app.rs run_typed): changed to limit refusals only; spot.add and spot.update keep their error text,
  so CLI, control channel and MCP see the same errors.
- Find Film Defects covered / healed, add:true and add:false: changed (one split index). Find Dust / Find Blemishes:
  not affected (no index of existing spot points).
- Caches, web worker wire, render plan: not touched by this round.
- A failed or refused spot.update: the drag keeps `at` and `last`; an error because the spot is gone ends the drag on
  the next frame by the identity check.

## Tests (ui-egui tests::spot_stroke, engine tests::film_defects; run on the d3 code and half-right versions)
- a_pin_dragged_back_from_a_refused_stretch_follows_the_pointer (the thread's scenario): a refused move right, back
  over the pin (nothing sent, no message), then left: the pin keeps to the pointer. Fails on the d3 code at :827 (the
  pin stays at 0.02, the old backlog is added). Its last lines: a stale index gives no message; fails with the message
  for every error (half-right nit 1) at :834.
- a_pin_drag_ends_when_its_spot_is_deleted, ..._when_a_spot_before_it_is_deleted_over_the_control_channel,
  ..._when_its_spot_is_changed_over_the_control_channel, a_source_drag_ends_when_a_spot_before_it_is_deleted,
  a_pin_drag_ends_with_undo, a_pin_drag_ends_with_redo, undoing_a_delete_mid_drag_moves_no_other_spot (#7122): all
  fail on the d3 code (another spot moves, :658, :715, :740). The control-channel edit of the dragged spot itself
  checks the whole spot is compared, not only the list length; each also checks the interaction is closed.
- a_pin_drag_goes_on_when_spots_are_added_after_it: guard, passes before and after (spots appended keep the index).
- a_pin_held_still_after_a_refused_step_does_not_send_it_again (d3's): half-right without the `tried` gate fails at
  :544, and the new back test then fails at :820.
- a_pin_drag_ends_when_another_photo_becomes_active and a_pin_dragged_past_a_refused_stretch_ends_under_the_pointer
  (earlier rounds): pass unchanged.
- engine a_run_indexes_each_spot_point_once: point-heavy strokes (10,000 points, one empty spot) at five prefix
  lengths: rendering + rest index each point once, the prefix holds exactly the rendered spots' points, coverage and
  source queries agree. Fails with d3's structure (prefix plus a full index) at film_defects.rs:928.

## Checks (RUST_TEST_THREADS=2)
- cargo fmt --all --check: clean.
- clippy -D warnings: develop, pipeline, engine, web with --lib --tests; ui-egui --lib: clean.
- lightcraft-ui-egui lib, filters spot_stroke and remove: 81 passed (all new tests included).
- lightcraft-engine lib, filters tests::spots, tests::film_defects, thumbnail_hash, dust: 83 passed.
- lightcraft-pipeline lib, filters film_dust and spots: 87 passed. lightcraft-develop lib: 107 passed (before the last
  two engine/ui edits, which don't touch develop). lightcraft-web lib: 91 passed.
- cargo check --target wasm32-unknown-unknown -p lightcraft-web -p lightcraft-ui-egui: passes; its warnings are
  dead-code warnings in files this change does not touch.
- Reverted / half-right runs as listed under Tests (the d3 retouch.rs and detail.rs with the new tests; d3's double
  index; no `tried` gate; the message for every error).
- Not run: ui-egui clippy --tests (known errors on main), the full engine and ui-egui suites (memory), cargo xtask ci,
  GPU paths, a real desktop window or browser.

## Follow-ups
- Not a bug, noted: if the spot at the drag's index is replaced by one equal in every field, the drag goes on with it;
  moving an identical spot gives the same picture.
- Behaviour change to note: an arrow key, the wheel or a bracket key that changes the held spot ends the drag (it is
  no longer the spot the drag wrote); on main the drag went on. Nothing else moves either way.
- Size/Feather slider held during Undo: crates/ui-egui/src/panels/right/crop.rs:1152 sends spot.update with no index
  (the selected spot) every frame of a slider drag; if Undo or a control-channel delete changes which spot is at the
  selected index while the slider is held, the next value goes to that spot. Main does the same in code this PR does
  not touch.
- From earlier rounds, unchanged: retouch.rs Gesture::Spot and Gesture::Eye released after another photo became
  active are added to the new photo.

## Thread replies
PRRT_kwDOU1ac_M7JP6Oh: Fixed at the root instead of clearing the backlog: the drag no longer keeps refused movement at all. It keeps where the pointer was pressed and where its last allowed move left the spot, and each frame sends only the difference to where the pointer is now, so a pointer moved back over the pin sends nothing and the next move carries nothing old. A pointer held still after a refusal still sends nothing. The drag also checks that the spot at its index is the one it last wrote and ends when it isn't (Delete, Undo, Redo, a change over the control channel), so it never moves another spot. Tests cover the move back, the held pointer, and each way the spot can change.
REVIEW: Settled: the pin drag now moves its spot by the difference between the pointer's offset from the press and the last allowed move (no saved refused movement), sends nothing when held still or back over the pin, and ends when the spot at its index is not the one it last wrote (Delete, Undo, Redo, control channel, another photo), which answers the first architecture finding and fixes #7122; Find Film Defects now indexes each existing spot point once (the rendered prefix and the rest apart), which answers the second, with a count test; the message shows only for limit refusals, and no second develop.endInteraction is sent.

## PR body sentences
Replace the d3 pin-drag sentence with:
"While a pin is dragged, the spot goes where the pointer is from where it was pressed, as far as the limit allows: a
move the limit refuses leaves the spot where it was and is not repeated while the pointer is held still, and the next
move that fits brings it back under the pointer. A drag ends when its spot is deleted, undone, redone or changed while
the button is held, so it never moves another spot."
"Only a refusal by the spot area limit shows a message."
"Find Film Defects indexes each existing spot once, telling the spots that render from those that don't."
"Fixes #7122: undoing a delete while a pin is held no longer lets the drag move the spot that comes back at its index
(tested by undoing_a_delete_mid_drag_moves_no_other_spot)."
