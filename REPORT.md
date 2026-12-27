Reviewed: c8f9805e30605cb154f519e05ccb15311e11f942
Verdict: NOT CLEAN

Review of pull request #6997 (spot area limit, #2556) at claude/6997-d4, whole diff against merge base 489f49f8b with upstream main, newest commit c8f9805e3 read closely.

## Neighbour list (mine, made before reading the author's)
Spot list consumers: render plan (pipeline frame_for truncation), export prepare snapshot_bytes, smart-preview window reads (media/session.rs), web worker wire (SourceInfo.spot_basis), render/thumbnail cache keys (render_lens_key, cache version 107), photo.inspect, Remove panel count line (ui caches.rs keyed by library generation + catalog revision + Arc), spot.add, spot.update (move, moveSource, source, size, feather, opacity, mode), Find Dust, Find Blemishes, Find Film Defects (add true/false, covered vs source avoidance), sidecar/XMP import of spots, paste/sync/presets (develop.set paths, not refused, counted as left out).
Pin drag (Gesture::SpotMove) neighbours: target and source end; photo switch mid-drag; Delete, Undo, Redo, control-channel spot.delete/spot.update/develop.set during the drag; spots appended during the drag (Find Dust); the app's own edits of the held spot during the drag: `[`/`]` and Shift+`[`/`]` (menus/run.rs:153 adjust_brush), the wheel over the held spot (panels/detail/brush.rs:94), arrow keys on the pin's key handle (retouch.rs spot_keys); the Size/Feather sliders; the release frame; zoom/pan mid-drag; the error toast for spot.add/spot.update.
Compared with the author's list: the same places; the author names the bracket/wheel/arrow case as a behaviour change and judges it acceptable. I don't (finding 1).

## Findings
1. (Medium) A drag ends silently when the app's own key or wheel resizes the held spot: `]`/`[` while holding a pin freezes it. crates/ui-egui/src/panels/detail/retouch.rs:194-200 (the `same` check against `last`), with crates/ui-egui/src/menus/run.rs:153 and crates/ui-egui/src/panels/detail/brush.rs:94.
   Scenario (probe run on this head, test zz_probe_bracket_key_while_dragging, not pushed): select spot 2, press its pin and drag right 0.04; run brush.larger (the `]` shortcut) while the button is held: the spot grows 0.020 -> 0.024; drag on 0.15 further and release: the pin stays at x 0.540, the pointer is at 0.69. Nothing tells the user the drag ended; the pointer just stops moving the pin until it is let go.
   On main, adjust_brush sends spot.update with no interaction of its own, so it joined the drag's undo step and the drag went on: grow the spot and keep placing it is a normal two-handed move with a brush tool. Neither #2556 nor #7122 asks for this change; it falls out of how the drag recognises "its" spot.
   Root cause: the drag treats "the spot at my index changed in any field" as "another spot took my index". Value equality is standing in for identity, so every edit of the same spot by another path (bracket keys, wheel, arrow keys, a control-channel size change) looks like a replacement. Fix at that place: tell "same spot, edited" apart from "the list changed under me". Either (a) give the drag a list identity that only add/delete/undo/redo/develop.set/paste change (a spot-list generation the session bumps on those, not on spot.update), and end the drag only when that moves; or (b) at least, when the app itself runs a successful spot.update on the drag's index while the drag is held (run_typed already sees every command), re-read `last` from the result so the drag goes on. With (a) a control-channel spot.update of the held spot also no longer ends it, which matches main and moves no other spot. Test: the probe above, asserting the pin follows the pointer after `]`, plus the existing #7122 tests, which must still pass.
   (For the wheel and the arrow keys, main was already poor: each opens its own interaction, which ends the drag's, and on main the rest of the drag then wrote one undo step per frame. Ending the drag there is better than main, but keeping it going inside one undo step, as for the bracket keys, is what the fix should give.)

## Root cause
- PRRT_kwDOU1ac_M7JP6Oh / PRRT_kwDOU1ac_M7JQZFq (stale refused offset): settled at the root. My own reading of the cause: the d3 drag kept a second copy of the spot's position (the refused backlog) that nothing kept in step. The d4 drag keeps only the press point (`from`), the offset of the last applied move (`at`) and the last tried offset (`tried`) and sends (pointer - from) - at, so no leftover exists to go stale. I tried to reach the fault by another path: refused move after accepted moves, then exactly back to the last accepted spot, then new moves in both axes (probe zz_probe_thread_exact_scenario, below): nothing is sent at the accepted spot, no message, and each later move puts the pin under the pointer within 0.002. A refusal then a different refused point then back (off != tried) only re-sends a refused move, as it should. Zoom or pan mid-drag: offsets are normalized from the current map, so the pin stays under the pointer.
- First architecture finding (deleted spot's index reused, #7122): the index reuse is caught, but by a symptom-level proxy, see finding 1. The real cause is that a spot has no identity, only an index; full-value comparison catches the reported forms (Delete, Undo, Redo, control channel) and also ordinary edits of the same spot. NOT a root fix as it stands.
- Second architecture finding (two indexes of the same points): settled at the root. SpotDiscs splits the list once into the rendered prefix and the rest, each point is indexed once; `covered` reads the prefix, source avoidance reads both, as main read the one full index. a_run_indexes_each_spot_point_once checks the counts at five prefix lengths.
- Nit 1 of d3 (message for every spot error): the toast now shows only when the error text contains SPOT_LIMIT. Works (the update refusal embeds spot_limit()), but see nit A.

## Regression pass (inputs whose result differs from main, whole diff)
- Render (pipeline frame_for, export snapshot_bytes, smart-preview window reads, web wire): a list whose areas sum past 96 now renders its first spots only; a list within it renders as on main (an_honest_large_spot_list_renders_whole). Intended (#2556).
- Cache keys: lens_key -> render_lens_key at all four places, RENDER cache version bump: every preview/thumbnail re-renders once. Intended.
- spot.add: refused when the new spot does not fit. Intended. Under the limit: unchanged.
- spot.update: refused when it lowers the rendered count; an edit of a spot already left out that keeps the count is allowed; a shrink always allowed. Error text for a bad index comes from spot_index as on main. Intended.
- Find Dust / Find Blemishes: findings past the limit are skipped and counted (overLimit); when all are skipped no undo step is written (main always wrote one when something was found). add:false and nothing found: unchanged plus overLimit 0. Intended.
- Find Film Defects: marks under a left-out spot are found again and counted over the limit; source avoidance still avoids every spot. Intended.
- photo.inspect: two new fields; nothing removed.
- Remove panel: a count line when spots are left out; nothing shown at 0, as on main.
- App message: spot.add/spot.update refusals by the limit show a toast (new); other spot errors stay quiet as on main.
- Pin drag: the pin now keeps the grab offset from the press (main dropped the few pixels before egui's drag threshold); same end position otherwise. Ends on photo switch (intended, d2), on a structural change of the list (intended, #7122) and on any edit of the held spot (not intended: finding 1). Release frame sends at most one move, as main.
No other differences found in conditions, filters, lookups, defaults or messages main already had.

## Outside reader's pass (newest commit)
No folder probe or blocking work on the UI thread (the drag clones one spot per frame; spot.update sums the list twice per call, linear in the spots). No success message after partial work. The drag's reply is read from the photo's current settings after its own command, which is the job's own state. No delayed cleanup, no background jobs, no fixed frame counts beyond the existing headless step-per-event tests.

## Nits
A. crates/ui-egui/src/app.rs:487 decides on the error by its message text (`contains(SPOT_LIMIT)`), while run_typed's own doc (app.rs:462) says code that decides on an error should use its kind. A typed kind for the limit refusal (or a code field) would not depend on the wording staying a substring.

## Out-of-scope follow-ups
- Wheel or arrow keys during a pin drag on main (by reading, not run) (brush.rs:82, retouch.rs:312 on main): each opens its own interaction, which ends the drag's, and the rest of the drag then commits one undo step per frame. Scenario: hold a pin, turn the wheel over it once, keep dragging: many undo entries. This PR's head ends the drag instead (see finding 1).
- Size/Feather slider during Undo (crop.rs:1152), as the author listed: main behaves the same.

## Reply lines
PRRT_kwDOU1ac_M7JQZFq: Ran your exact scenario on c8f9805: two accepted moves, a move the limit refuses, back to the last accepted position in one step (nothing sent, no message), then three more moves in both axes; each put the pin under the pointer within 0.002, nothing of the refused move carried. The drag no longer keeps a refused offset at all: it sends where the pointer is from the press minus where the spot already went.

## Checks
Run on c8f9805 (RUST_TEST_THREADS=2): cargo fmt --all --check clean on the head (my probe file aside, not pushed); lightcraft-develop lib 107 passed; lightcraft-pipeline lib filters spots, film_dust 87 passed; lightcraft-engine lib filters tests::film_defects, tests::spots 54 passed; lightcraft-ui-egui lib filter spot_stroke 28 passed (the 26 of the pull request and my 2 probes); two probes (zz_probe_bracket_key_while_dragging shows finding 1; zz_probe_thread_exact_scenario passes). CRLF: none; other vendors' names in new prose: none.
Not run: clippy, wasm check, full engine and ui-egui suites (memory), the author's tests against the d3 code (reverted runs: taken from the author's report, not repeated), GPU paths, a real window.
