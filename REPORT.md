Reviewed: e584d314d863112360796f46a12694d9ee514c6d
Verdict: CLEAN

PR 6997 (#2556, spot area limit) at claude/6997-d6, whole diff against merge base 076d19650 (upstream main), newest commits ac1070504 and e584d314d (and merge 78f5847c6) read with care.

## Neighbour list (made before reading the author's)
- Pin drag state while the button is held after a refusal: pointer moves on/back/still, the release (in the window, outside it, never seen after a focus loss), Delete, Undo, bracket keys, wheel, arrow-key nudge, Space/Escape, photo switch, tool switch, a control command (spot.update, develop.beginInteraction) from an agent.
- The drag's interaction: begin at drag start, end at the refusal, no second end at release; an interaction someone else opened after the refusal.
- Gesture::SpotMove users: retouch.rs (outline hiding, drag block), masks.rs:2042 pins_live, detail.rs enum; cfg(windows)/macos/wasm code (plain text search: none).
- Refusal message: run_typed toast on ErrorKind::SpotLimit, said once.
- render_lens_key: background Find Film Defects Read (ui-egui film_defects.rs:182), render/thumbnail/original-view keys (media/session.rs four places), photos with and without spots; what spot_view reads (settings + spot_basis = catalog size + embedded lens, lib.rs:1103) against what the key covers.
- Engine: spot.add/update admission, finders' overLimit, Find Film Defects SpotDiscs (each point indexed once), web wire spot_basis, cache version 107.
The author's list covers all of these except the release never seen after a focus loss (follow-up 1; not a finding).

## Findings
None.

## Root cause
- Threads PRRT_kwDOU1ac_M7JP6Oh / PRRT_kwDOU1ac_M7JQZFq (stale refused offset reused after going back over the pin) and the bot's architecture point (refused movement carried to another spot after Delete): my own reading before the author's report: the cause was that the drag kept a memory of refused movement (d4 offset, d5 from/at/tried) addressed by spot index, so any change under the drag (going back, Delete, Undo, another photo) turned that memory into a wrong move. The fix removes the memory: a SpotLimit refusal ends the drag (retouch.rs:146-153), the gesture keeps only spot, source and ended, and nothing is sent while ended. That removes the cause, not a symptom: there is no remembered quantity left that any later event could misapply. I tried to reach the same fault by other paths with probes (written, run on e584d314d, then removed): Undo with the button held after a refusal, then moving: nothing moves, interaction stays closed; another photo made active after a refusal with an interaction opened there by a command, then moving and releasing: nothing moves or is added on that photo and the release does not end the other interaction; brush.smaller after a refusal: resizes the selected spot as its own undo step, later moves do nothing. All three pass on the head and fail with retouch.rs/detail.rs as on main. The one added flag (`ended`) is not a symptom patch: it is the state "drag over, button still down", needed so the held pointer does not become a brush stroke (setting the gesture to None lets the next dragged() start a stroke; the author's half-right run shows that).
- When is `ended` let go: at the canvas response's drag_stopped, as main's live drag; a release outside the window still reaches egui as a release. After a focus loss the pinned egui fork clears keys but not the pointer's down state (egui input_state/mod.rs:443), so the gesture stays until the next press is released: on head that press does nothing (ended), on main it moved the old spot. Same lifetime as main, less effect.
- Nit of d5 (split measured at plan time): cause was that the app's "did the photo change" check (Read.lens) used lens_key, which leaves out the embedded lens data the rendered count reads. Now Read.lens = render_lens_key(p, plan.settings), which adds spot_basis exactly when there are spots; spot_view reads only settings (compared by `moved`) and spot_basis, so the check covers every input of plan.rendered_spots. Root fix. Photos without spots: render_lens_key == lens_key, unchanged.

## Regression pass (inputs whose result differs from main, whole diff)
- Renders (CPU, GPU, window, export, smart preview, web worker): spot lists past 96 renders' worth render a prefix; within the limit identical. Intended.
- Cache keys: photos with spots change key when catalog size or embedded lens changes; photos without spots unchanged; version 107 re-renders all once. Intended.
- spot.add / spot.update: refused past the limit with ErrorKind::SpotLimit and a toast; stale index and other errors as main (quiet). Intended.
- Find Dust / Blemishes / Film Defects: none past the limit, overLimit reported, no undo step when none added (main wrote one always); film defects: duplicates only against rendering spots, findings all or none. Within the limit identical. Intended.
- Background Find Film Defects: photo with spots whose catalog size or embedded lens changes during the search: result refused (main applied it); without spots as main. Intended (nit 1).
- Pin drag: identical to main until a SpotLimit refusal (same first-step loss, same release frame, same photo-switch, same Delete/Undo mid live drag); after a refusal: ended, undo step closed, nothing sent until release, release ends no interaction. Intended by the issue's rule.
- Outline of a dragged spot: hidden only while the drag is live (main: while any SpotMove). Intended.
- photo.inspect: renderedSpots and spotsLeftOut added. Additive.

## Questions of the brief
(1) Both threads and the reverse-in-one-step case: after the refusal the drag is over, so reversing to the last accepted place sends nothing and the next move sends nothing (test a_pin_drag_the_limit_refuses_ends_there covers back over the pin and on). Delete, Undo, bracket keys, photo switch, control command: checked by test or probe above. Wheel: brush_wheel resizes the spot under the pointer as its own step (does not read SpotMove). Space/Escape: no SpotMove handling on main or head. Tool switch: remove_overlay stops running, the ended gesture stays until the next canvas release, as main's live one did (on main that left the interaction open; on head it is already closed).
(2) Undo step: moves before the refusal are one step closed at the refusal (steps + 1 asserted), a drag refused at its first step leaves none, the release adds none.
(3) Pin drags otherwise equal main: retouch.rs diff against main is the `ended` guard, the run_typed/SpotLimit branch and the release condition only; bracket-key and wheel tests now assert main's movement (relative to the pin).
(4) render_lens_key: see Root cause; ordinary photos unchanged, photos with spots refuse a result only when an input of the rendered count changed.

## Nits
1. ui-egui/src/film_defects.rs:182: a photo with spots refuses the background result whenever its embedded lens or catalog size changes, even when every spot renders either way (all well under the limit). Only explicit paths write those (import commit, relink, convert, lens choice), so it is rare and the person is asked to try again; comparing plan.rendered_spots with spots_rendered at apply would refuse only on a real change.
2. The new drag tests drag only the target pin; the source pin (moveSource) goes through the same branch, so no half-right fix could split them, but no test drags a source into a refusal.
3. The author's branch has the fix and a test-only follow-up as two commits; squash on landing if one is wanted.

## Out-of-scope follow-ups
- Focus lost with the button held (retouch.rs drag on main and head): egui keeps the pointer down, so any SpotMove (live on main) lasts until the next canvas release; on main the next press moves the old spot by index (#7122 family). Scenario: hold a pin, alt-tab, come back and click elsewhere.
- Main's pin drag drops its first pointer step (retouch.rs drag start on main): the pin trails the pointer by that step for the whole drag.
- A notice when paste, sync, preset or crop change leaves spots out (app.rs:494 watches mask./tool./lensBlur. only).

## Checks
Ran on e584d314d, Linux, RUST_TEST_THREADS=2:
- cargo fmt --all --check: clean.
- cargo test -p lightcraft-ui-egui --lib -- spot_stroke film_defects (Rust 1.98, the repository's toolchain): 40 passed, 0 failed (with my three probes, removed afterwards).
- Revert run: retouch.rs and detail.rs as on main: a_pin_drag_the_limit_refuses_ends_there FAILS, delete_after_a_refused_pin_drag_moves_no_other_spot FAILS, my three probes FAIL.
- rustup update stable -> rustc 1.101.0; cargo +stable clippy -p lightcraft-ui-egui -p lightcraft-engine -p lightcraft-pipeline -p lightcraft-develop -p lightcraft --all-targets -- -D warnings: clean.
- CRLF, other vendors' names in new prose, non-text files in the diff: none.
Not run: engine, pipeline, develop and web lib tests (the newest commits change only render_lens_key's visibility in the engine; author reports 85 + 69 passed), cargo xtask wasm, full suites, GPU, a real window, Windows/macOS builds (no cfg-specific code touched by plain-text search), revert run of the film_defects lens test (read: the new spot case asserts refusal that lens_key cannot give).
