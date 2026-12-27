# 7033-d4 report

Branch claude/7033-d4: head ff9b93c21a529410d6ecd54a94542ffbaa804a5d, base 47939d199ee3edc9d717e680d249d1afeafd6613 (claude/7033-d3), one commit, no merge of main. Merge base with upstream main: 3d58ba653.

## Reply line for the open thread
PRRT_kwDOU1ac_M7JK9Tu Fixed: `sync_photo_focus` (crates/ui-egui/src/panels/grid.rs) runs in the shortcuts before they read the pass's keys and records the registered grid stop as the photo focus as soon as it has the focus, so a Right typed in the same batch as the Tab from outside the grid moves from the active photo and the focus follows it. Tests: `a_photo_key_typed_with_the_tab_into_the_grid_moves_from_the_active_photo` (Tab+Right and Shift+Tab+Right from beside the grid, Tab+End) and `an_arrow_typed_with_the_tab_into_a_grid_that_hides_the_active_photo_moves_from_the_photo_tab_enters_on`, both in crates/ui-egui/src/tests/photo_focus.rs; both pass on the final code.

## REVIEW line (all commits since 43bb6fc09)
REVIEW: A photo key typed in the same pass as the Tab that brings the focus to a grid or Detail photo now acts on the photo the focus lands on (also with the active photo filtered out); the Detail photo's ring shows only when Tab brought the focus there; the grid's far Tab stop keeps its place in the screen reader's list and asks for no thumbnail; a filtered-out active photo is looked up once per view; Shift+F10 or the Menu key on a grid photo that the page keys scrolled away brings it into view and opens its menu there.

## Root cause (d3-review finding 1)
The framework closes a menu whose opener is not shown (craft-libs ui-contract overlay/opener.rs, `Opener.shown`: "an opener a scroll moved out of its view ... closes a layer that hangs from its rect"). The page keys keep the focus on the grid's stop while they scroll its row away (this PR's behaviour), so a key request for its menu opened the layer and closed it in the same pass, and the focus went with it. Deeper cause checked: the key request itself reaches the cell (the framework records it, `context_requested` is true there); only the opener's visibility closes it, so the fix belongs where the photo is out of view, not in the key routing.

Fix: `HostOutput::context_requested` (host.rs) reports the framework's context request. On the grid's stop with the focus and none of its rect in the clip (`ask_menu_out_of_view`, grid.rs), the cell is scrolled into view (`scroll_to_rect`, as Tab does) and the request is remembered (`KeyMenu`); no menu is shown for it meanwhile, so the framework does not open and close it. Each pass `key_menu` opens it once the cell is as far in view as it fits (bound open state, `host::context_menu_open`, same id salt as the ordinary menu) and keeps it open until it closes. The request is dropped, never to open later, when the stop was not drawn in a pass since (photo left the grid, another stop, view change), when the focus left it, or when a key, a press or the wheel came before it opened. In view, or partly in view, nothing changes: the menu opens at once as before.

## Neighbour list
- Grid stop in view: unchanged path (`None` from key_menu), covered by the new test (pages 0).
- Stop partly in view: framework counts it shown; opens at once, no scroll: covered (wheel half a row).
- Stop one page away (built cell, fully outside the clip) and far away (the far stop): changed, covered, largest and smallest thumbnails, Day groups and none, Shift+F10 and the Menu key.
- Date groups with the sticky header: covered (Day cases assert the cell is in view and the menu beside it).
- Reduce motion (scroll jumps instead of easing): not affected; the menu opens when the cell is shown, however the scroll gets there. Not tested separately.
- Photo leaves the grid before the menu opens (filter) and comes back: covered; with the menu open and the photo filtered out under it: covered (closes, does not come back).
- Removal or trash of the photo before the menu opens: same path as the filter (the stop moves or goes, focus lost); not tested separately.
- Right click: a pointer cannot reach a cell outside the clip, so unchanged; a right click while a key menu waits drops the key menu and opens the ordinary one.
- Screen reader's ShowContextMenu on the focused stop out of view: now scrolls and opens like the keys (it is the same framework request). On a stop without the focus: unchanged (no menu).
- Stack badge menu, filmstrip, Compare, Detail photo menus: not affected (the change is only on the grid's stop; other HostOutput users ignore the new flag).
- Carrying photos: `context_menu_open` shows nothing then, as `context_menu` does.
- Second window, control channel `ui.widgets`, AccessKit list order, thumbnails: not affected (no change to what is built or painted).
- Undo, catalog, sidecars, presets, CLI, MCP, web worker: not affected (UI focus and menu only; wasm check below).
- A menu row that removes the photo (Remove, trash) while the menu is open: the menu closes with its opener; the stale record cannot reopen (pass rule), covered by the filter case.

## Same class (brief item 2), by reading
With the focused stop out of view after the page keys:
- Rating, flag and label keys: act on the active photo, as the page keys with nothing focused do on main; the photo stays out of view, the change is only heard (the focused node's name) or seen in the filter bar counts. Same as main's unfocused case.
- Enter and Space: activate the focused cell, which selects that photo alone (as a click on it). Other selected photos in view lose their highlight, the photo itself stays out of view; no file or edit touched. Open item below.
- Drag: pointer only, cannot start on a cell outside the clip.
- Rename (F2), Delete: app commands on the selection that open their own dialog (visible); not changed by this PR.

## Tests (crates/ui-egui/src/tests/photo_focus.rs)
- `the_menu_key_on_a_focused_grid_photo_out_of_view_scrolls_it_into_view_and_opens_its_menu_there`: in view (opens at once, no scroll), one page (built cell), far (far stop), largest and smallest thumbnails (the smallest in a small window so 24 demo photos are more than a page), Day groups and none, Shift+F10 and the Menu key; asserts the menu opens, the cell is in view, the menu's row starts within the cell's width and inside the grid, Escape closes it and the photo keeps the focus; partly in view (wheel): opens at once, the grid does not move. FAILS without the fix (menu never opens at one page).
- `a_menu_asked_for_out_of_view_never_opens_once_its_photo_left_the_grid`: key, then a filter hides the photo before it scrolled in: no menu, and none when the photo comes back with the focus; then the menu open by key and the photo filtered out under it: it closes and does not reopen when the photo comes back. FAILS without the fix (the second part's menu never opens).
Half-right versions tried: scrolls but never opens (first test fails); opens at once without waiting for the photo to be shown, the menu at its old place (first test fails: the framework closes it, no menu); no expiry rules at all (second test fails: a later surprise menu); only the "drawn every pass" rule left out (second test fails: the menu comes back with the photo). The focus and input rules alone: not separately caught by a test (the focus rule is what the first part of the second test exercises).
Waits: `frames_until` steps at most 300 frames until a condition (the headless settle stops at a quiet spell, which a scroll's easing is). "Opens at once" in view is checked after the file's `key`-style 3 steps of one key pass.

## Regression pass (my commit vs d3, and the whole PR vs main where main has the code)
- cell_interaction's photo menu (main-owned code): the ordinary `host::context_menu` runs for every input except: (a) the pass a key request arrives on the focused stop wholly outside the clip and the passes until it opens: no ordinary menu (main and d3 opened nothing there either: it closed at once); (b) once open, the menu is the bound one with the same id salt and body. Every other cell, the badge, a right click: identical to main.
- HostOutput: a new read-only flag; no behaviour change for other targets.
- The rest of the PR vs main (from the d3 review, rechecked against the final code): grid Tab is one stop on the active photo; arrows, Home, End, page keys act with a focused cell and the focus follows (main: dead keys); Tab into a grid that hides the active photo selects the first shown photo (What's New now says so); the Detail photo is a stop with a ring after Tab and a polite live region; Shift+Tab from a focused photo moves the focus instead of hiding the panels. All intended by #5713.

## Outside reader's pass (final diff)
No file, folder or catalog work; no background jobs; per-pass work is one temp-data read on the stop. The delayed open is the one delayed action: it is guarded by photo, widget, an unbroken run of passes, focus and no other input, so it cannot act on a reused widget. Tests use relations (in view, beside, open/closed), no timings; one fixed count noted above.

## Nits done
- render.rs: `thumb_asked` has its doc line back; `thumb_was_asked` keeps only its own.
- parity-checklist.md: the LR-BEHAV-ACCESS log row is now dated 2026-12-27, at the top of the log, and says the ring shows when Tab brings the focus and that the menu key on a photo out of view opens its menu there; the feature row says the same.
- whats-new.md: says that Tab into a grid that hides the active photo selects the photo it lands on, replacing a selection of several; and the menu key line.

## Checks
Run (CARGO_TARGET_DIR=target/agent-c, RUST_TEST_THREADS=2):
- cargo test -p lightcraft-ui-egui --lib -- tests::photo_focus shortcuts tests::scroll panels::grid: 205 passed.
- cargo test -p lightcraft-ui-egui --test it -- thumb_cells accessibility photo_name grid_names landmarks filmstrip_names: 22 passed.
- The two new tests with grid.rs and host.rs reverted: both fail (messages above). Half-right versions as listed.
- cargo fmt --all --check: clean. cargo clippy -p lightcraft-ui-egui --lib -- -D warnings: clean. With --tests: only the known errors in untouched files (icon_button_tests, tests_text_button, red_eye_controls_flow_tests, point_color_controls_tests, history_sdk_action_tests, date_picker interaction_tests), which may stop it before it lints the other test files.
- cargo xtask wasm: passed (after installing the wasm32 target; its warnings are in untouched files).
- git diff --check: clean; no CRLF; no other vendor names in added lines.
Not run: the full ui-egui suite (runs out of memory here), cargo xtask ci, clippy --all-targets to completion, any test on main, a native window, a real screen reader.

## Open items / follow-ups
- Enter or Space on the focused grid photo out of view (after the page keys) selects it alone with the photo out of view and nothing scrolls. Reachable on main too by scrolling a focused cell away with the wheel; the page keys make it easier. A next round could scroll the stop into view on any activation, as for the menu. crates/ui-egui/src/panels/grid.rs cell_interaction (`resp.clicked()`).
- Detail photo: Shift+F10 and the Menu key open no menu (plain egui widget), from d3; not checked on main.

## PR body draft
Title: Photos as keyboard focus stops in the grid and Detail

Fixes #5713
Part of #5837

The grid's photos are now one Tab stop, on the active photo (the first photo shown when none is active or the active one is filtered out; Tab then makes that photo the active one, so the keys act on the photo you hear). With it focused, or with the photo in Detail focused, the arrows, Home, End, Page Up and Page Down move between photos as they do with nothing focused, and the rating, flag and label keys act on the focused photo, also when typed in the same moment as the Tab. In the grid the focus moves with the active photo, so a screen reader reads the photo you moved to; in Detail a polite live region announces the new photo.

The Detail photo shows a focus ring when Tab or Shift+Tab brings the focus to it, not after a click or when its menu closes. Shift+Tab from a focused photo moves to the control before it; with nothing focused, Shift+Tab still hides the panels.

The grid builds its Tab stop even when the active photo is scrolled far away, so Tab still reaches it and brings it into view; there it keeps its place in the screen reader's list and requests no thumbnail. Shift+F10 or the Menu key on the focused photo after the page keys scrolled it away brings it back into view and opens its menu there; in view it opens at once as before.

Tests: crates/ui-egui/src/tests/photo_focus.rs and a unit test in crates/ui-egui/src/panels/grid.rs. Run: the photo_focus, shortcuts, scroll and grid tests, the thumb_cells, accessibility, photo_name, grid_names, landmarks and filmstrip_names integration tests, fmt, clippy for the library, the wasm check. Not run: the full ui-egui suite, a real screen reader.
