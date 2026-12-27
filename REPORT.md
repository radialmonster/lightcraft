Reviewed: 12d97adf20b2a10ce6f2dec399d44bd73f18540a
Verdict: NOT CLEAN

Review of pull request #7033 (photos as keyboard focus stops) as a whole at claude/7033-d5, against merge base 3d58ba653. Newest commits read with care: 47939d199, 7694b9d0b, 12d97adf2.

## My neighbour list (made before reading the author's)
Grid stop in view / partly / one page away (built cell) / beyond the prefetch (far stop); focus that came by Tab vs. focus a closing menu gives back after a right-click; plain left click; fallback stop when the active photo is hidden (filter) with a menu on it; Detail photo after a click and after Tab; filmstrip cell scrolled out of view; same-pass Tab + key; screen reader Click / Show Menu; held key; control channel ui.key (same egui events). Missing from the author's list with a real scenario: the menu-restored focus out of view (finding 1) and the far stop out of view (finding 2: the author tested only one page away).

## Findings
1. (P2, mouse users change) A focus given back by a right-click menu now survives scrolling, and Enter/Space no longer open the photo.
   crates/ui-egui/src/panels/grid.rs:1153 (press_brings_into_view call) with the far stop built at grid.rs:534-569.
   Scenario (run on this head and on main, headless probe): click a photo, right-click it, press Escape (the menu gives the keyboard focus back to the cell), scroll far down with the wheel, press Enter. Main: the cell is not built, the focus drops, Enter opens Detail (view.detail); Space toggles to Detail too. This head: the far stop keeps the focus, the first Enter only scrolls part way back, the next scrolls in, the next selects the photo alone; Detail never opens. Space the same. Shift+F10 on main did nothing; here it ends with a menu (acceptable).
   Root-cause fix: keep the stop's "out of view" handling and the far stop's hold on the focus only for a focus the keyboard gave (the focus-visible state the Detail ring already reads, scroll_focus::focus_by_keys); a pointer-made focus out of view should leave the keys to the app as on main. Test: right-click, Escape, wheel far away, Enter opens Detail.
2. (P2, newest commit) Out of view beyond the prefetch, the first press is lost: it scrolls only part way.
   grid.rs:1164-1168 (scroll_to_rect for the far stop); test helper photo_focus.rs:592 page_away.
   Scenario: Tab to the active photo (three selected), Page Down 3 times (stop is the far stop), press Enter: grid offset 2286 -> 977, cell still wholly out of view, nothing else; second Enter brings it into view; third selects it alone. Same for Shift+F10 (menu on the third press) and Space (6 pages). One page away it works in one press (the case the tests cover).
   The tests stop paging at the first page where the cell leaves the view, so they never reach the far stop: a half-right fix passes them. Fix: scroll the far stop into view in one go (e.g. through the grid's own follow scroll, scroll_to = the stop's cell, as Follow::Active does at grid.rs:516, instead of a scroll_to_rect from a cell built outside the built rows) and add a test case that pages past the prefetch. Tab entry from far away uses the same call; check it too (not probed).

## Root cause
- Threads PRRT_kwDOU1ac_M7JK9Tu / PRRT_kwDOU1ac_M7JQZ7q (Tab + Right in one batch from the control before the grid): cause = the photo focus was recorded only when the cell draws, after the shortcuts read the keys. sync_photo_focus (grid.rs, called at the start of shortcuts::handle) records the registered stop from its focus, before the keys: that removes the cause, for the grid and Detail alike. Ran on this head: a_photo_key_typed_with_the_tab_into_the_grid_moves_from_the_active_photo (Tab+Right, Shift+Tab+Right, Tab+End) passes; with the sync call removed it and two other same-pass tests fail. Both threads settled. Reply lines are true.
- Maintainer's P2 (digit typed with the Tab onto the fallback stop): settled (tab_into_a_grid_that_hides... passes, fails without the sync). Other path probed: right-click the fallback photo with the hidden photo active and three selected, Escape: selection kept, a digit rates the selection, as main does. No finding.
- 7694b9d0b/12d97adf2 (press on a focused photo out of view): cause = the focus stays on a stop the person cannot see (far stop) while page keys and the wheel only scroll. The rule at one place, reading the state, is the right level, but it treats every focus the same (finding 1: a focus the pointer left) and its scroll does not reach the far stop (finding 2). Not settled at the root.

## Regression pass (whole diff vs main, inputs whose result differs)
- keyboard_owned: arrows not owned with a photo focus (main: dead keys). Intended.
- One Tab stop on the active cell; other cells pointer-only (screen reader Click still works; AccessKit Focus on another cell no longer). Intended.
- Tab into a grid with the active photo hidden selects the first shown alone. Intended, documented.
- Focused grid photo scrolled out of view, keys (probe, this head vs main): Right/Down/Shift+Right move from the focused photo and keep the focus (on main, with a cell focused, Page Down did not move the grid in the probe, so this state was not reachable by keys; scrolled by the wheel the cell was unbuilt and the focus dropped); Home/End move as with nothing focused; Page Up/Down scroll; digits rate the active photo (same); Escape drops the focus; Tab/Shift+Tab leave to the next/previous control; Enter/Space/Shift+F10/Menu: scroll back first (findings 2). Intended except the findings.
- Mouse, no menu: click leaves no focus; Enter, Space, arrows, digits, Page Down identical to main (probe). Mouse after a right-click menu: differs (finding 1).
- Detail after a click: no focus, Right/Down move, Space toggles zoom, Enter nothing: identical to main.
- Filmstrip: not changed; a focused filmstrip cell scrolled away keeps the focus as on main (tests::scroll::a_filmstrip_cell_scrolled_out_of_view_keeps_keyboard_focus passes).
What an ordinary user expects: keyboard user, arrows/Home/End/rating from an unseen photo: fine. Enter needing two or three presses from far away: not expected (finding 2). Mouse user after dismissing a menu: expects Enter to open the photo as before (finding 1).

## Nits
- photo_focus.rs key()/one_pass() step a fixed 3 frames; effects are synchronous so not flaky, but the newer helpers settle.
- Enter on a focused grid photo selects it alone, never opens Detail (as main for a focused cell); worth a follow-up decision.

## Checks
Run (RUST_TEST_THREADS=2): lib tests photo_focus, returned_photo_moves, the_stop_lookup, tests::scroll: 38 passed. Revert of the sync_photo_focus call: 3 same-pass tests fail. Headless probes (not committed) on this head and on main with the PR's ui-egui files reverted. cargo fmt --all --check: clean. cargo clippy -p lightcraft-ui-egui --lib -D warnings: clean.
Not run: clippy --tests (known failures on main), cargo xtask wasm, full ui-egui suite (memory), cargo xtask ci, macOS/Windows, real screen reader. Cross-platform search: changes are UI-only, no cfg(windows/macos/wasm32) uses of the changed functions found by grep.
