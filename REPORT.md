# 7033-d5 report

Branch claude/7033-d5: head 12d97adf20b2a10ce6f2dec399d44bd73f18540a, base 47939d199ee3edc9d717e680d249d1afeafd6613 (claude/7033-d3), no merge of main. Two commits, not one: 7694b9d0b (the fix) was pushed as soon as it built; reading my own diff afterwards I found an edge case (below) and added 12d97adf2 rather than force-push. Squash them when merging if one commit is wanted (merge base with upstream main: 3d58ba653). The d4 commit (ff9b93c21: KeyMenu, the second menu path, HostOutput::context_requested) is not in this branch.

## Thread lines
PRRT_kwDOU1ac_M7JK9Tu: Fixed: before the shortcuts read the pass's keys, `sync_photo_focus` (crates/ui-egui/src/panels/grid.rs) records the grid's registered Tab stop as the photo focus as soon as it has the focus, so a Right typed in the same batch as the Tab from the control before the grid moves from the active photo to the next one and the focus goes along. `a_photo_key_typed_with_the_tab_into_the_grid_moves_from_the_active_photo` (crates/ui-egui/src/tests/photo_focus.rs) covers Tab+Right, Shift+Tab+Right and Tab+End from beside the grid and fails without the fix.
PRRT_kwDOU1ac_M7JQZ7q: Fixed at the cause: the photo focus was recorded only when the cell draws, after the shortcuts had read the keys. `sync_photo_focus` now runs at the start of shortcut handling (crates/ui-egui/src/shortcuts.rs, `handle`) and counts the registered grid stop as the photo focus as soon as it gains the focus, so `return_photo_moves` gives the Right back to photo navigation in that same pass. The Tab-plus-Right case starting on the preceding control is in `a_photo_key_typed_with_the_tab_into_the_grid_moves_from_the_active_photo`; with the `sync_photo_focus` call removed it and two other same-pass tests fail.

## REVIEW line
REVIEW: A rating typed in the same pass as the Tab that lands on the grid's fallback photo (active photo filtered out) now acts on the photo the focus lands on, which Tab makes the active photo first (`sync_photo_focus` / `enter_by_key`, tested by `tab_into_a_grid_that_hides_the_active_photo_makes_the_focused_photo_the_active_one`). Also since: the Detail ring shows only when Tab brought the focus; the far Tab stop keeps its place in the screen reader's list and asks for no thumbnail; and Enter, Space, Shift+F10 or the Menu key on a focused grid photo that the page keys or the wheel scrolled wholly out of view first brings it back into view, and the next press acts.

## Root cause
Symptom (d3-review finding 1, d4-review finding 1): after Page Down scrolled the focused grid photo away, Shift+F10 / the Menu key opened no menu, and Enter or Space selected that photo alone while it stayed out of view (a selection of three dropped to one, nothing scrolled).
Why, step by step:
1. The key reaches the photo's own target wherever the photo is. Enter and Space route to the focused stop as `Intent::Activate`, Shift+F10 and Menu as `Intent::ContextMenu` (craft-libs ui-contract runtime/keys/route.rs `press_route` -> `PressRoute::Activate` / `Intent(ContextMenu)`); the cell's `host::target` reads the activation (detail/host.rs `finish`, `cx.activation()`) and `host::context_menu` the menu request (contract/steps/update.rs:140, overlay/popups.rs:310).
2. The focused stop can be wholly out of view: Page Up/Down scroll only (shortcuts.rs `grid:pageDown`, kept as on main by decision), and this pull request keeps the focus on the active photo's cell wherever it is (the far stop, grid.rs `show_inner`). The wheel does the same.
3. Out of view, the menu cannot show: the framework closes a menu whose opener is not shown (ui-contract contract/overlay/opener.rs:134, `shown`), and an activation acts on a photo the person cannot see.
The one decision in this code: nothing stood between "a request that acts on the photo itself" and "the photo is out of view". d3 left it; d4 added a pending-menu state for one key (KeyMenu, ~110 lines, a second menu path, a HostOutput flag), which treated one key of a state every key meets.
Fix: one rule at the one place every such request reaches the photo, the grid's stop just before its target reads its keys (`press_brings_into_view`, grid.rs): when the stop has the focus and its cell is wholly outside the grid's clip, the pass's requests that act on the photo itself (key-made activations, and menu requests) are taken and the grid scrolls to the cell, the same `scroll_to_rect` Tab uses. No state, no waiting: the rule reads the focus and the cell's place in the pass of the press. Partly in view: untouched.
Other symptoms of the same cause, covered by this rule because it reads the state, not the key: Space (same activation as Enter), the Menu key and Shift+F10, any wheel or scrollbar scroll instead of the page keys, the far stop and a built cell a page away, a screen reader's Show Menu (it would open and close at once). Not covered on purpose: rating, flag, label, F2 and Delete act on the active photo with or without a focus (app shortcuts, as on main); a screen reader's Click selects at once (it names the photo; selecting needs no view).
Earlier rounds in common: d3 and d4 each looked at the menu key. This round removes d4's state instead of extending it; the rule is in one function with one caller.
Simpler design considered: make Page Up/Down move the active photo (d4-review's first option). Not taken: the brief keeps the page keys scrolling only, as on main.

## Decisions asked for in the brief
- A held (repeating) key: the first press is taken and starts the scroll; repeats that arrive while the cell is still wholly out of view are taken too; the first repeat after any part is in view acts. For Enter/Space that selects the photo alone once (selecting the same photo again changes nothing); for the menu key it opens the menu, which then has the focus.
- A screen reader: the focus stays on the same node, so nothing new is announced; the node's bounds move into view. The press is not acted on, so no selection change is announced either. The next press acts as usual.
- A screen reader's Click on the stop out of view: acts at once, selects the photo alone (the person asked for that photo by name). Its Show Menu: brings the photo into view like the menu keys, and the next Show Menu opens the menu. It cannot open in the same pass: the framework closes a menu whose opener is out of view (opener.rs:134), and opening it a pass later needs the pending state this round removes. On main the focused cell scrolled away is not built at all, so neither request reached it there.

## Neighbour list
- Grid stop fully in view: unchanged (rule returns at once), tested for all four keys.
- Stop partly in view (trackpad scroll so its top half is cut off): unchanged, acts at once, grid does not move; tested for all four keys.
- Stop that only touches the view's edge (no area inside; page steps can land a row exactly on the edge): counted out of view, as the menu framework counts its opener (opener.rs:134, interact rect with no area), so the press brings it in instead of a menu that opens and closes. Second commit 12d97adf2; reading `Rect::intersects` (inclusive edges) in my own diff found it. Not covered by a test of its own (an exact edge is hard to reach in a headless scroll); the tests use the same relation.
- Stop wholly out of view, built cell a page away and the far stop: changed, tested (Page Down until wholly out of view, largest thumbnails).
- Scrolled away by the wheel or the scroll bar instead of the page keys: same rule (it reads the view, not the key); not tested separately.
- Date groups with the sticky header: the clip is the scroll area's; a cell hidden only under the sticky header counts as partly in view and acts. Not changed by this commit.
- Non-stop cells: pointer-only, never focused; not affected (rule runs only on the stop).
- Right click, drag, keyword painter: pointer input, not intents; a pointer cannot reach a cell outside the clip. Not affected.
- Detail photo stop: always shown; not affected. Filmstrip, Compare, Survey: not stops of this PR; not affected.
- App shortcuts (ratings, flags, labels, F2, Delete, Home/End/arrows/page keys): not routed to the stop as Activate/ContextMenu; unchanged.
- Same-pass Tab into the grid plus Enter: the stop gains the focus that pass; Tab's own scroll runs, and Enter is taken only if the cell is wholly out of view, so it acts on the next press. Not tested separately.
- Measuring and sizing passes: `host::live` guard, nothing taken.
- Undo, catalog, sidecars, presets, CLI, control channel commands, MCP, web worker: not affected (UI input routing only). Control channel `ui.key` goes through the same egui events, so scripts see the same rule.
- Wasm: UI crate only, built by the wasm check.

## What changed (this commit)
- crates/ui-egui/src/panels/grid.rs: `press_brings_into_view` (new, ~25 lines; "in view" = some area of the cell inside the clip) and its call in `cell` before `host::target`; the Tab scroll and this one share one `scroll_to_rect`.
- crates/ui-egui/src/tests/photo_focus.rs: three tests and small helpers.
- docs/whats-new.md: the page keys scroll on a grid photo, Detail takes the arrows only, Tab into a grid that hides the active photo (filter or collapsed stack) selects the photo it lands on, and the new out-of-view rule.
- docs/parity-checklist.md: feature row says the same; the log row is dated 2026-12-27 and sits at the top of the log (d3-review nit).
- crates/ui-egui/src/render.rs: `thumb_asked` has its doc line back (d3-review nit).

## Tests (crates/ui-egui/src/tests/photo_focus.rs)
- `a_key_for_the_focused_photo_out_of_view_brings_it_into_view_and_the_next_one_acts`: Tab to the active photo with three photos selected, Page Down until the cell is wholly out of view; for Enter, Space, Shift+F10 and the Menu key: the photo comes into view, the three stay selected, no menu, focus kept; the next press acts (selected alone, or menu open with the selection kept).
- `a_key_for_the_focused_photo_in_view_or_partly_in_view_acts_at_once`: in view and partly in view, all four keys act at once and the grid does not move.
- `a_screen_readers_click_on_the_focused_photo_out_of_view_acts_and_its_show_menu_brings_it_into_view`.
No fixed frame counts in the new code: each press is followed by `settle` until the UI is still, and the page-away loop runs until the relation holds (bounded by MAX_PRESSES). The file's older helpers `key`/`activate` still step 3 frames for keys whose effect is synchronous.
Without the fix (rule returns false): the out-of-view test and the screen-reader test fail ("Enter: the photo is brought into view", "Show Menu brings the photo into view"); the in-view test passes, as it should.
Half-right versions, each failing at least one test:
- only the menu keys taken (no activation): out-of-view test fails at Enter.
- requests taken but no scroll: out-of-view and screen-reader tests fail.
- "out of view" read as "not wholly in view" (slack in the limit): the in-view/partly test fails (grid moves), and the out-of-view test fails.
- a screen reader's Click taken too: the screen-reader test fails.

## Regression pass (whole diff vs main 3d58ba653)
- shortcuts.rs keyboard_owned: with a photo stop focused the arrows are not owned by the focus (main: owned, dead keys). Any other focused control: same as main. Intended (#5713).
- shortcuts.rs handle: `sync_photo_focus` and `return_photo_moves` act only when a registered photo stop has the focus; otherwise no change.
- grid.rs show_inner: one Tab stop on the active photo's cell (main: every built cell was a stop); the stop is built even outside the prefetch (far stop: no paint, no thumbnail request, listed in ui.widgets as documented). Intended.
- grid.rs enter_by_key: Tab into a grid whose active photo is not shown (filter, collapsed stack, none active) selects the first shown photo alone, replacing a multi-selection. Intended; What's New now says so.
- grid.rs cell: Enter/Space/menu keys or a screen reader's Show Menu on the focused stop wholly out of view now scroll it into view and do nothing else (main: that cell was not built, nothing happened; d3: Enter selected alone out of view, the menu opened and closed). In view or partly in view: same as main. Intended by the brief.
- detail.rs: the photo is a stop with a ring only after Tab, polite live region, keeps the arrows. Intended.
- render.rs: test-only accessor.
- Empty grid: no stop, Tab passes by, as main.
Outside reader's pass: no file or folder work, no background job, no delayed action (the d4 delayed menu is gone), no message; per-pass cost is one focus check on the stop, and on a focused stop out of view one read of the pass's events. Tests: relations only (in view, selected count, menu open), no timings.
Line count, non-test code vs main: about +363 / -15 (grid.rs +256/-10, detail.rs +60/-1, shortcuts.rs +47/-4). This round: +35/-3 in grid.rs, where d4 added about 110 lines of state plus a host flag.

## Checks
Run (RUST_TEST_THREADS=2):
- cargo test -p lightcraft-ui-egui --lib -- photo_focus grid shortcuts detail menus: 454 passed, 1 ignored (on 7694b9d0b). After 12d97adf2: tests::photo_focus 15 passed.
- Revert (rule disabled) and the four half-right versions above, each with the three new tests: each fails as listed (on 7694b9d0b's rule).
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft-ui-egui --lib -- -D warnings: clean (final head).
- cargo clippy -p lightcraft-ui-egui --lib --tests -- -D warnings: fails only with the known errors in untouched files (drop_non_drop in icon_button_tests, tests_text_button, point_color_controls_tests, history_sdk_action_tests, date_picker interaction_tests; cognitive_complexity in red_eye_controls_flow_tests); none in grid.rs or photo_focus.rs.
- cargo xtask wasm: passed (on 7694b9d0b; the second commit changes one condition in the same function).
- git diff --check style: no CRLF; no other vendors' names in added lines.
Not run: the full ui-egui suite (runs out of memory here), cargo xtask ci, clippy --all-targets of other crates, the tests/it integration binary, a native window, a real screen reader, macOS (the Menu key does not exist there; Shift+F10 is tested).

## Follow-ups
- Detail photo: Shift+F10 and the Menu key open no menu (crates/ui-egui/src/panels/detail.rs, loupe context menu is a plain egui widget). Not checked on main.
- A screen reader's Show Menu on a photo out of view needs a second request (see above); opening it in one would need the menu framework to anchor a menu to a scrolled-in opener (craft-libs), not app state.

## Pull request text
Title: Photos as keyboard focus stops in the grid and Detail

Fixes #5713
Part of #5837

The grid's photos are now one Tab stop, on the active photo (the first photo shown when none is active, or when the active one is not shown because a filter hides it or it is inside a collapsed stack; Tab then makes that photo the active one, selected alone, so the keys act on the photo you hear). On a focused grid photo the arrows, Home and End move between photos and Page Up and Page Down scroll the grid, as they do with nothing focused; on the focused photo in Detail the arrows move between photos. The rating, flag and label keys act on the focused photo, also when typed in the same moment as the Tab. In the grid the focus moves with the active photo, so a screen reader reads the photo you moved to; in Detail a polite live region announces the new photo.

The Detail photo shows a focus ring when Tab or Shift+Tab brings the focus to it, not after a click or when its menu closes. Shift+Tab from a focused photo moves to the control before it; with nothing focused, Shift+Tab still hides the panels.

The grid builds its Tab stop even when the active photo is scrolled far away, so Tab still reaches it and brings it into view; there it keeps its place in the screen reader's list and requests no thumbnail. When the page keys or the wheel have scrolled the focused photo wholly out of view, Enter, Space, Shift+F10, the Menu key or a screen reader's request for its menu first brings it back into view and does nothing else; the next press acts on it. Partly in view, they act at once as before. A screen reader's Click selects the photo at once.

Tests: crates/ui-egui/src/tests/photo_focus.rs and a unit test in crates/ui-egui/src/panels/grid.rs. Run: the photo focus, grid, shortcuts, Detail and menu tests of the UI crate, fmt, clippy for the library, the wasm check. Not run: the full UI test suite, a real screen reader.
