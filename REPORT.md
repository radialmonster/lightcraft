Reviewed: 07d4426225e2bb5219339412b983677fc50dab7a
Verdict: NOT CLEAN

Regression pass over PR #7033 (photos as keyboard focus stops, #5713) at claude/7033-d2, whole diff a18cb8c13..07d442622 against merge base 3d58ba653. The earlier review (claude/report-7033-d2-review, CLEAN) is not repeated here. The question was: which key, click, Tab, focus, scroll or screen-reader name does something different from main, and does anyone who never presses Tab see a change?

How I checked: temporary probe tests (not committed), run in the same form on the branch and on the merge base, with headless Headless and the control channel. The rows marked [probed] below come from those runs. Main = merge base 3d58ba653.

Differences from main
1. Grid, Tab: one stop on the active photo (or the first photo when none is active or the active one is filtered out) instead of one stop per built cell. Intended.
2. Grid, non-stop cells: now pointer-only (host.rs Mode::Pointer: no Sense::FOCUS, so no AccessKit Focus action). A click still selects and leaves no focus behind [probed: click, then Right, then Shift+Tab behave exactly as on main: no focus, the arrow moves one photo, Shift+Tab hides the panels]. A screen reader's click still works (tests/it thumb_cells passes). Intended.
3. Grid, arrows/Home/End/PageUp/PageDown with the stop focused: they now move photos and the focus follows (on main they did nothing). Intended.
4. Grid, right-click on the active photo, then Escape (no Tab pressed) [probed]: on both, the context menu gives the focus back to the cell. On main the next ArrowRight did nothing (active stayed at 2). On the branch it moves to 3 and the focus follows. The cell's focus ring is the framework's on both. A change for a non-Tab user, but it fixes dead arrows. Not a finding.
5. Detail, right-click on the photo, then Escape (no Tab pressed) [probed]: on both, the focus goes back to the "loupe" widget. On main: no ring, and the next ArrowRight moved no photo (egui's cardinal move took the focus off the photo). On the branch: a 2 px focus ring appears around the whole photo area, and ArrowRight moves to the next photo, keeping the focus and the ring. Shift+Tab: hides no panels on either. The ring is a change a pointer-only user sees: see finding 1. The arrows are an improvement.
6. Detail, AccessKit Focus action on the photo plus ArrowRight in one pass [probed]: main moved nothing; the branch moves one photo and keeps the focus. Intended.
7. Grid, cell drawn while out of view: the stop cell (the active photo, or photo 0 with none active) is built every pass even when scrolled far away (grid.rs:554). Side effects that main did not have: the control channel's widget list (ui.widgets / inspect) now has "thumb:<active>" when that photo is scrolled far out of view; the AccessKit tree has that list item after the visible cells, so a screen reader walking the list hears it out of order at the end; one more off-screen thumbnail request per pass. See nits.
8. keyboard_owned (shortcuts.rs:755): arrows are not owned only while a photo stop has the focus. For every other focused control (sliders, lists, filmstrip cells, text fields) the result is the same as on main.
9. shortcuts::handle start (shortcuts.rs:923-924): sync_photo_focus and return_photo_moves do nothing unless the focused widget is a registered grid or Detail stop. Dialog, prompt, text-field, name-edit and no-photo cases: the same as main, because the focus is not on a stop then.
10. Shift+Tab with nothing focused (after a click) still hides the panels [probed in the grid]. Escape, Enter, Space, letters, ratings, flags and labels with nothing focused: no code path changed.
11. Filmstrip, Compare, Survey: not touched. Filmstrip cells keep main's behaviour (Tab per cell, arrows owned while focused). Compare and Survey have no stop registered, so photos_have_focus is false there.
12. Develop: the canvas-handle and point-pick focus (separate ids) is unaffected. canvas_keys and point_pick_keys pass (earlier review).
13. Empty grid: stop_at is None and nothing changes. Detail with no photo: the loupe is not drawn, so it registers no stop.

Findings
1. (low) crates/ui-egui/src/panels/detail.rs:498: the Detail photo's focus ring is drawn whenever the photo has egui focus, not only when Tab put it there. Scenario: in Detail, right-click the photo and press Escape (or open the menu with Shift+F10 and press Escape). The menu gives the focus back to the photo, and a blue 2 px ring appears around the whole photo area. It stays until something else is clicked. Main showed nothing here. This breaks the brief's rule that people who never press Tab see no change; whats-new only describes the ring for keyboard focus. Root-cause fix: draw the ring by the framework's own focus-visible rule (the one host targets use through focus_look), or only when the focus arrived by a Tab or Shift+Tab move, not by a menu's focus restore. A test: right-click the photo, Escape, assert no ring, then Tab to the photo and assert the ring. If the ring after a menu's Escape is wanted, say so in whats-new instead.

Nit 1 of the earlier review, settled: dead code. The move_focus(FocusDirection::None) at grid.rs:1241 is redundant. The craft focus service (craft-libs ef61dfc, ui-contract runtime/egui/focus.rs clear_directional_focus, "H7") already clears egui's arrow focus direction whenever the service moves the focus, so a Tab or Shift+Tab into a stop with an arrow in the same pass never reaches egui's cardinal move. I removed the line and ran all 9 photo_focus tests: all pass. I also ran the one other way to gain the focus without the service moving it, an AccessKit Focus action on the Detail photo or the grid stop with an unmodified ArrowRight in the same pass: the results were the same as with the line (Detail moved 0 to 1 and kept the focus; the grid moved 2 to 3 and the focus followed). Drop it, or keep it with a comment that it only guards against a runtime change.

Nits
1. grid.rs:554 (with grid.rs:497): the always-built stop puts an off-screen "thumb:<id>" in the control channel's widget list and an out-of-order list item at the end of the AccessKit list when the active photo is scrolled far away. With no active photo it is always photo 0. Building the far stop at its place in the grid order (or marking it hidden to AccessKit while off screen) would keep the list order; and docs/control-protocol.md could say a thumb widget may be off screen.
2. The earlier review's nits 2 to 4 still stand (the stop_at scan when the active photo is filtered out, the grid.rs comment on the row beyond the edge, three commits for one answer).

Out-of-scope follow-ups
- Detail context menu on main (panels/detail.rs, loupe_context_menu): after Escape the focus returns to the photo and the next arrow does nothing on main. This PR fixes it as a side effect; it deserves its own test (right-click, Escape, ArrowRight moves the photo) so it does not come back.

Checks run (RUST_TEST_THREADS=2)
- Probes on the branch and on the merge base: right-click then Escape (grid and Detail), click then keys (grid), AccessKit Focus plus arrow in one pass (grid and Detail).
- The branch without grid.rs:1241: tests::photo_focus (9 tests) plus the AccessKit probes all pass.
- cargo test -p lightcraft-ui-egui --test it, filtered to thumb_cells, accessibility, photo_name, grid_names, landmarks and filmstrip_names: 22 passed.
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft-ui-egui --lib -- -D warnings: clean.
Not run: the full ui-egui suite, cargo xtask ci, the wasm check (only ui-egui changed), native Shift+Tab or a menu on a real window, a real screen reader.
