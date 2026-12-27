Reviewed: bb246ed7c0f986b4db35aacd35178581b172cab4
Verdict: NOT CLEAN

PR 6997 (#2556, spot area limit), whole diff against merge base b51c8c56f, newest commits bb246ed7c and merge 6e5c0c2cc read with care.

## Neighbour list (made before reading the author's)
- Render: pipeline plan_with (CPU and GPU both use plan.settings.spots), window_for_reads (media/session.rs), export spot snapshot (export/prepare.rs), smart previews (smart.rs decode_proxy: spot_basis None, header's taken by info_or), web worker wire (spot_basis on WireJob, old jobs default None), files/load.rs (no catalog record).
- Cache keys: render_lens_key in thumb/render/original-view keys, RENDER_CACHE_VERSION 107.
- Admission: spot.add, spot.update (pin drag, arrow keys, Size/Feather sliders, wheel, bracket keys, Enter), spot.findDust, spot.findBlemishes, spot.findFilmDefects in place and the app's background search (ui-egui/film_defects.rs apply).
- Paths that bring spots without admission: develop.set/paste/sync/presets/XMP sidecar/virtual copy/undo-redo/history/snapshots, a crop tightened later, the file's own lens data read into the catalog (narrowing changes).
- Telling the person: Remove panel line (caches.spots_left_out), photo.inspect renderedSpots/spotsLeftOut, refusal toast (ErrorKind::SpotLimit), finder messages.
- Pin drag state: photo switch, Delete key (shortcuts.rs:1548 spot.delete with the button held), Undo/Redo, arrow-key nudge, wheel, bracket keys, release frame, a drag whose spot index goes stale.
- Other systems: new enum variants (EngineError::SpotLimit, ErrorKind::SpotLimit), new pub fields (SourceInfo::spot_basis, Piece::finding, Planned::finding, Gesture::SpotMove fields). Searched cfg(windows)/macos/wasm code: no exhaustive match on ErrorKind/EngineError outside engine, every other SourceInfo literal uses `..`; Piece/Planned literals all carry `finding`.
The author's list misses the Delete-with-a-refused-stretch case (finding 1); it says Delete mid-drag is "main's behaviour", which it is not after a refusal.

## Findings
1. (minor, edit mixed up) crates/ui-egui/src/panels/detail/retouch.rs:206-218 (spot_move: dn = off - at). After the limit holds a pin back, `at` stays behind the pointer by the refused stretch. Delete pressed with the button still held (shortcuts.rs:1548 runs spot.delete on the dragged, selected spot) shifts the next spot into the drag's index; the next pointer move sends the whole refused stretch plus the step to that other spot. Probe (written and run here on bb246ed7c, the setup of a_pin_dragged_back_from_a_refused_stretch_follows_the_pointer: drag from 0.02 to 0.3, refused; spot.delete; pointer to 0.31): the spot the person never touched moved by 0.290 for a 0.01 pointer move. On main the same sequence moves it by the one-frame delta (0.01), so this PR makes the #7122 mixup larger, in code it changes; it is the mrev architecture point ("refused movement carried across deletion") still standing in the new form. The report's "Delete ... not affected by this PR any more" and the PR body's "nothing of the refused move is kept" are not true for this path. Root-cause fix: the offset model needs the held spot's identity; end the drag (or re-anchor from/at) when the spot at its index is not the one it holds, i.e. land #7137's HeldSpot check in this PR or merge #7137 first, and add a test (Delete after a refused stretch moves no other spot). Undo restores it (all in the drag's interaction), but the person sees an untouched spot jump.

## Root cause
- Thread PRRT_..P6Oh / ..QZFq (stale refused offset): the cause was that the drag stored refused movement; the drag now keeps only press point `from`, accepted offset `at` and last tried offset `tried`, and recomputes the move from the pointer each frame. That removes the cause for the reported path (back over the pin sends nothing; the next move carries nothing old). Probed by another path: a change of target (Delete) — the lag `off - at` is still applied to whatever spot holds the index, see finding 1. So the stale-offset class is settled for the same spot, not for a changed target.
- d4 review (bracket/wheel freeze): cause was whole-value equality used as identity (`last`); removed, not special-cased. Settled.
- Nit A (decision by message text): the refusal now has its own kind at the one constructor (masks.rs spot_limit); app.rs:488 decides on kind. Root fix.
- Background Find Film Defects (main's new code): Outcome carries over_limit; complete() false; message tells it. Root fix at the one place counts are read.

## Regression pass (inputs whose result differs from main)
- plan_with: spot lists past 96 renders' worth render a prefix; within it identical. Intended.
- Cache keys: photos with spots get new keys when the catalog's lens data changes; without spots unchanged; v107 re-renders all. Intended.
- spot.add: refused past the limit (SpotLimit); otherwise same, stale index/no photo unchanged.
- spot.update: refused when the rendered count drops; spots_edit inlined, same label, same "no active photo", stale index still BadParams. Intended.
- findDust/findBlemishes: spots past the limit not added, overLimit; when all are past it no undo step (main always wrote one). Intended.
- findFilmDefects: duplicates only against rendering spots (within the limit identical); findings added all-or-none per finding (within the limit all added, identical); no undo step when none added. Intended.
- Background search message: over_limit told and not "complete". Intended.
- Pin drag: moves from press point (release frame now applies its last move, main dropped it); photo switch ends the drag (main moved the same index on the new photo); a refused move not repeated while held still; Delete after a refused stretch: differs (finding 1). Arrow-key nudge, wheel, bracket keys: same as main by reading/tests.
- photo.inspect: two new fields, additive.

## Questions of the brief
- Drag keeps only pointer facts: yes, no copy of the spot anywhere (grep SpotMove: retouch.rs, detail.rs, masks.rs:2042 matches only). The pin follows the pointer in every case main does that I found, and also after a canvas zoom/pan mid-drag.
- Spots reaching a photo: only spot.add/update and the three finders are admitted; paste, sync, presets, sidecars, copies, undo and crop changes are not, and renders (CPU, GPU, window, export, worker, smart preview) leave out the same tail. The person sees it in the Remove panel line and photo.inspect only; there is no notice on paste/sync/preset/crop or export (follow-up below; main's mask limit is silent on settings paste the same way).

## Nits
- film_defects.rs Plan.rendered_spots is measured at plan time on the catalog's embedded lens; the app's apply check (ui-egui/film_defects.rs Read.lens = lens_key) deliberately ignores the file's own lens, which spot_basis now reads. A lens read into the catalog during a background search can make `duplicate` use a stale split; the budget at apply is fresh, so nothing past the limit is added. Include spot_basis in Read when the photo has spots, or recompute the split at apply.

## Follow-ups (code not in this PR, or main-equal)
- Notice when a settings paste, sync, preset or crop change leaves spots out (app.rs:494 only watches mask./tool./lensBlur. for masks; same pattern). Scenario: paste of a long spot list renders a prefix with no message unless the Remove panel is open.
- #7122 itself (Delete/Undo mid-drag moves another spot by index): main, retouch.rs drag; #7137.
- Arrow-key nudge mid-drag opens its own interaction (retouch.rs spot_keys), as on main.

## Checks
Ran (RUST_TEST_THREADS=2, on bb246ed7c): cargo fmt --all --check clean; cargo clippy -p lightcraft-engine -p lightcraft-develop -p lightcraft-pipeline --lib --tests -D warnings clean; ui-egui lib filter spot_stroke 21 passed (plus my probe, removed afterwards); engine lib filters tests::spots tests::film_defects thumbnail_hash errors 104 passed.
Not run: ui-egui clippy, web lib tests, wasm check, pipeline lib tests, revert runs of the newest tests (by reading, the held-still, refused-stretch, photo-switch and kind tests each fail on a half-right drag or a BadParams kind), full suites, GPU, a real window, Windows/macOS builds.
