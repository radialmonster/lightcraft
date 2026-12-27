Reviewed: 96fe1de3cbf13084622b1ae8a137777d8a008c41
Verdict: CLEAN

Final review of PR #7033 (photos as keyboard focus stops) at claude/7033-d7. FINISH NOW scope: only commit 96fe1de3c since the last review (16f02bdd4, d6 review: NOT CLEAN, one finding), and the direct callers of the lines it changes.

## Neighbour list (mine, before the author's)
return_photo_moves (Move + keyed Activate given back; screen reader Click kept), keyboard_owned (focused photo owns only Tab), egui's own Enter/Space fake click (egui context.rs:1910-1917) on a focused widget: grid cell (grid.rs:1555 keyword painter, 1562 select) and Detail photo (detail.rs click_zoom_and_pan, point_pick branch, space_hand.rs:93), the menu jump (State::load offset, into_view, vertical_scroll_offset) against page keys, wheel, follow glide. Control channel / MCP use the same events. Author's list covers all of these.

## d6 finding 1 (Enter/Space meaning depends on the frame during the glide)
Settled. The brief's decision (a focused photo never owns Enter/Space) is implemented: photo_focus_unseen, PhotoStop.seen and the unseen branches are gone; keyboard_owned (shortcuts.rs:775) owns only Tab on a photo; return_photo_moves (shortcuts.rs:453-454) gives back every keyed Activate. The Detail photo's egui fake click is filtered by photo_clicked (detail.rs:2201), pointer click and a screen reader's Click kept. Grid cell: Enter and Space both leave the grid (Enter opens Detail, Space = view.zoomToggle, shortcuts.rs:319), so the cell's own resp.clicked() cannot select alone after them; the author's six frame tables confirm "=" at 0-40 frames.

## Root cause
The cause of d6 finding 1 was that a focused photo owned Enter and Space, so every round needed a condition (seen, pending, last drawn frame) for when to give them back, and each condition read a state with a gap. This commit removes the ownership itself, so there is no moment and no frame where the photo owns them; that is the cause, not a layer above it. The remaining menu-key rule needs no stored state (it reads the scroll area's own offset for this pass and brings the photo wholly into view at once), so it does not reintroduce the timing gap.

## Regression pass (this commit vs d6 and main)
- Enter/Space on a focused grid or Detail photo, in view, partly, one page, far: now as with nothing focused (main: Enter selected alone / toggled Detail zoom). Intended (#5713, brief).
- Shift+F10 / Menu / Show Menu on the grid stop: menu at every frame; wholly out of view -> jump into view first (d6: nothing out of view). Intended.
- Detail point pick with picker armed: Enter no longer picks at the last pointer place. Intended (same cause).
- Pointer click, double click, drag, right click: unchanged (photo_clicked keeps clicked_by(Primary); double_clicked untouched).
- Screen reader Click: kept on the photo (selects alone).

## Findings
None blocking.

## New issues (not blocking)
- Shift+F10 in the same input pass as Down/End on a focused grid photo: the move is lost, menu opens on the old photo. Reached only by a batched control/MCP send (not by hand). shortcuts.rs return_photo_moves / grid.rs:513 menu_at. Main: no photo focus, n/a. Already in the author's known limits.
- Screen reader Click and a typed Enter in the same pass: `pressed` is false, so the Enter stays on the photo and selects it alone (shortcuts.rs:454). Exotic timing; PR-only code.

## Notes
- Doc comment of return_photo_moves still named "moves" though it now returns Enter/Space too; harmless.

## Checks
Run (Linux, RUST_TEST_THREADS=2): cargo test -p lightcraft-ui-egui --lib -- photo_focus zoom point_pick returned_photo the_stop_lookup: 141 passed. Revert probe (keyboard_owned keeping Enter/Space, Activate not given back, Detail using resp.clicked()): a_photo_key_on_the_focused_photo_does_what_it_does_with_nothing_focused and enter_and_space_on_the_focused_detail_photo_do_what_they_do_with_nothing_focused both FAIL; restored. cargo fmt --all --check: clean. cargo +stable clippy (rustc 1.101.0) -p lightcraft-ui-egui --lib -D warnings: clean. No CRLF; commit trailer present.
Not run: clippy --all-targets, the desktop app crate, xtask wasm/ci, full ui-egui suite (memory), macOS/Windows, a real screen reader. Cross-platform grep: photo_clicked, menu_asked, into_view, PhotoStop only in crates/ui-egui, no cfg(windows/macos/wasm32) uses.
