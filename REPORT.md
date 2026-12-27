# 7033-d6 report

Branch claude/7033-d6: head 16f02bdd4f1b66b4252462587cbd97ab61e231ee, base 12d97adf20b2a10ce6f2dec399d44bd73f18540a (claude/7033-d5).
Commits:
- 5c36cabfe: merge of upstream main 076d19650 (its own commit).
- 64b37aad1: the fix (removes d5's "first press only scrolls back" rule; the new rule).
- 6cf593453: tests only: wait for the grid's scroll glide; the Detail Tab+arrow test follows main's #7023.
- 16f02bdd4: tests only: the mouse-only regression test, one doc line.
The fix is one commit; the two after it touch only crates/ui-egui/src/tests/photo_focus.rs (pushed as follow-ups because a pushed commit is not rewritten). Squash 64b37aad1..16f02bdd4 if one commit is wanted.

## Merge of main (5c36cabfe)
Conflicts, both sides kept:
- crates/ui-egui/src/panels/detail.rs: our `loupe_focus` call stays beside main's new `loupe_context_menu(.., &painted_at)`.
- crates/ui-egui/src/panels/grid.rs: main's `deleted_note` (Recently Deleted date in the cell's name and tooltip) kept in the cell's target, then our `pointer_only` for non-stop cells; our stop/focus functions and main's `deleted_note` both kept.
- crates/ui-egui/src/shortcuts.rs `keyboard_owned`: main now lets a focused control own only the arrows its KeyUse declares (`owns_pressed_arrow`); our rule that a focused photo leaves the arrows to photo navigation is applied on top (`arrows && owns_pressed_arrow(..)`).
- docs/parity-checklist.md: both log rows.
Main's new keys and handlers checked against the photo focus: `tab_batch_end` (#7023) now runs a Left/Right press in the pass after a Tab. `sync_photo_focus` is still needed for every other photo key typed with the Tab (Home, End, digits); the grid test for Tab+Right/Shift+Tab+Right/Tab+End passes. The Detail test "an arrow typed with the Tab is not announced as a move" no longer holds: the arrow now arrives a pass after the focus, so it is a real move and its photo is announced; the test now asserts that (6cf593453). Main's Delete-to-Trash (`trash_files::local_delete`) and undo-label change act on the selection with or without a focus: not affected. Main's loupe right-click hit test: Detail menu tests pass.

## Thread lines
PRRT_kwDOU1ac_M7JK9Tu: Fixed: the grid's Tab stop counts as the focused photo from the moment it has the focus, before the shortcuts read the keys of that moment (`sync_photo_focus`, called first in `shortcuts::handle`), so a Right sent together with the Tab moves to the next photo and the focus follows. The app now also runs a Left or Right press after a Tab as a separate step (main's #7023); `a_photo_key_typed_with_the_tab_into_the_grid_moves_from_the_active_photo` covers Tab+Right, Shift+Tab+Right and Tab+End from the control beside the grid and passes on the merged head.
PRRT_kwDOU1ac_M7JQZ7q: Fixed at the cause: the focused photo was only recorded when the cell drew, after the shortcuts had read the keys. It is now recorded as soon as the grid's stop has the focus (`sync_photo_focus`), so the Right goes to photo navigation; the Tab-plus-Right case starting on the preceding control is in the test named above.

## REVIEW line
REVIEW: A focused grid photo that the page keys or the wheel scrolled wholly out of view now keeps the focus only so that Tab and Shift+Tab go on from its place; every other key does what it does with nothing focused (Enter opens the active photo, Space toggles the view, a rating rates the selection, Shift+F10 and the Menu key open no menu), at the first press. Tab back to it brings it wholly into view in one press. Partly in view it acts as before. The earlier rule (the first press only scrolled back) is removed. A mouse user sees no change.

## Root cause
Symptoms (d5 review): (1) after a right-click menu closed and the wheel scrolled far away, Enter no longer opened the photo (three presses, then it only selected it alone); (2) from far away the first Enter/Space/Shift+F10 was lost and the grid scrolled "part way".
Why, step by step:
1. Both came from d5's rule `press_brings_into_view` (grid.rs, removed): a press for the focused photo wholly out of view was taken and turned into a scroll. Evidence for (2): a probe stepping frame by frame after one Tab onto the far stop shows the scroll is one animated glide, offset 1524 -> 40 over 17 frames, the cell going from top -1390 to 94 (view top 90). The test helper `settle` stops after 12 quiet frames, mid-glide, and under d5 a press arriving mid-glide still found the cell wholly out of view and was taken again: presses lost, scroll "part way". (1) is the same rule applied to a focus a closing menu gave back.
2. Why there was such a rule: Enter, Space, Shift+F10 and the Menu key are routed by the UI runtime to the focused stop (Activate / ContextMenu), and `shortcuts::keyboard_owned` leaves Enter and Space to any focused control, so the app's Enter (`view.detail` in `pressed_in`) and Space never ran while the photo had the focus. On main a photo scrolled out of view had no cell, so the focus dropped and the keys were the app's again.
3. The one decision: this pull request keeps the stop built wherever it is (the far stop, `show_inner`), so it keeps the focus, and with the focus it kept owning the keys. Focus (needed for Tab's place and the screen reader's list) and key ownership were the same thing. d3 let the keys act on an unseen photo, d4 added a pending menu for one key, d5 made the first press scroll: three rounds that each changed what a key does on an unseen photo instead of asking whether an unseen photo should own keys at all.
Fix: separate the two. One predicate, `grid::photo_focus_unseen` (focus on the grid's stop and no area of its cell in view as last drawn), read where key ownership is decided, both in shortcuts.rs: `return_photo_moves` gives every key the runtime routed to that photo back to the app (Moves as before, plus Activate and ContextMenu), and `keyboard_owned` then owns only Tab. Nothing is taken, scrolled or delayed; the rule reads state, not which key or what gave the focus (key, click, closing menu), so no such state exists.
Other symptoms of the same cause, all gone: Space toggled nothing out of view; a held Enter scrolled repeatedly; a screen reader's Show Menu out of view opened a menu that the framework closes at once; d4's pending menu; d3's "selected alone out of view".
Tab entry: one press starts the grid's own follow scroll (`show_inner`, `scroll_to` = the stop's cell when it gained the focus by key, the path Follow::Active uses), replacing the scroll from inside the cell.
Simpler design considered: drop the focus when the photo leaves the view (main). Not taken: Tab would lose its place and the stop its place in the screen reader's list, which the brief keeps. State added: one bool, `seen`, in the per-pass stop record that already existed.

## Decisions asked for
1. A screen reader's Show Menu on a photo out of view: what main does, nothing (no menu, grid does not move). The Click still selects the photo at once. Note: `a_screen_readers_click_..._show_menu_does_nothing` also passes without the fix, because the framework closes a menu whose opener is out of view; the drop is kept because it is the same line that gives Shift+F10 and the Menu key back, and it avoids a menu that opens and closes again.
2. Coming back into view (paging, wheel): the photo owns its keys again from the first pass it is drawn with some area in view. A held key: arrows, Home/End and page keys act the same in and out of view, so no surprise. A held Enter or Space out of view opens Detail (once; the grid is then gone). There is no key whose repeats change meaning while the photo glides in, because only Tab, the arrows and page keys move it and those mean the same either side. One-pass lag: ownership is judged by where the photo was last drawn, i.e. what the person saw when pressing; a key in the same input batch as the Page Down that moves it out still acts on it.

## Neighbour list
- Enter, Space, Shift+F10, Menu key, digit rating, ArrowRight, End, Page Up on an unseen focus: changed, tested one page away and beyond the prefetch, each against the same keys with nothing focused.
- Partly in view / wholly in view: unchanged (acts on the photo, grid does not move), tested, now also asserting the view stays the grid.
- Paged back into view: owns keys again, tested.
- Wheel instead of page keys: same rule (reads the drawn position), tested in the review's scenario.
- Focus from a closing menu (pointer) vs Tab: same rule, no source state; review scenario tested.
- Tab / Shift+Tab from an unseen stop: owned, go on to the next control (a date header of the rows in view, or what follows) and back; tested.
- Escape on an unseen focus: unchanged from before this step (still drops the focus; letters and Escape were the app's already).
- F2, Delete, flags, labels: app shortcuts, unchanged.
- Screen reader Click / Show Menu: tested (above).
- Same-batch Tab + key onto a far stop: the stop is judged unseen, so the key is the app's, and acts on the active photo, which is the photo the Tab landed on; Left/Right are split off by main anyway.
- Detail photo stop: always counts as seen; Detail tests pass. Filmstrip: not a stop of this PR, unchanged.
- Menu-returned focus by Escape on a partly visible photo: entered by key, so the follow scroll brings it wholly into view (as d5; keyboard only).
- Control channel `ui.key`, MCP: same egui events, same rule. Catalog, undo, presets, CLI, sidecars, web worker: not touched (UI input routing). wasm: UI crate, built by the wasm check.
- Other systems: grep of the whole repository for `enter_by_key`, `PhotoStop`, `press_brings_into_view`, `photo_focus_unseen`, `return_photo_moves`, `keyboard_owned`, `sync_photo_focus`, `register_detail_stop`, `mark_photo_focus`: all uses are in crates/ui-egui/src/panels/grid.rs, shortcuts.rs and detail.rs; none under cfg(windows), cfg(target_os = "macos") or cfg(target_arch = "wasm32").

## What changed (64b37aad1)
- crates/ui-egui/src/panels/grid.rs: `press_brings_into_view` and the cell's scroll removed; `PhotoStop.seen`; `photo_focus_unseen`; `entered_by_key` split out of `enter_by_key`; Tab entry scrolls through `show_inner`'s `scroll_to`. +37 / -49.
- crates/ui-egui/src/shortcuts.rs: `return_photo_moves` gives back Activate and ContextMenu as well when the photo is unseen (a screen reader's Click keeps acting); `keyboard_owned` owns only Tab then. +24 / -7.
- docs/whats-new.md, docs/parity-checklist.md: the rule as it is now.
- tests (all three commits): crates/ui-egui/src/tests/photo_focus.rs.

## Tests
New or rewritten (photo_focus.rs):
- a_key_on_the_focused_photo_out_of_view_does_what_it_does_with_nothing_focused (8 keys x one page / beyond the prefetch, each compared with a run with nothing focused at the same scroll: view, active, selection, ratings, menu, scroll).
- enter_opens_the_photo_after_its_menu_closed_and_the_wheel_took_it_far_away (review finding 1).
- tab_into_the_grid_brings_the_active_photo_far_away_wholly_into_view (one press, from beyond the prefetch, wholly in view).
- tab_goes_on_from_the_focused_photo_out_of_view.
- a_focused_photo_paged_back_into_view_owns_its_keys_again.
- a_screen_readers_click_on_the_focused_photo_out_of_view_acts_and_its_show_menu_does_nothing (one page and far).
- closing_a_photo_menu_with_the_mouse_leaves_the_grid_where_it_was (mouse only).
- Replaced: the two tests that pinned the old rule ("brings it into view and the next one acts", "Show Menu brings it into view").
- Changed: an_arrow_typed_with_the_tab_into_the_detail_photo_moves_to_the_next_photo (main's #7023, see Merge).
No fixed frame counts in the new tests: presses wait with `still` until nothing is pending and the grid's scroll has stopped.
Reverted and half-right versions, each built and run:
- Rule off (`photo_focus_unseen` false): out-of-view test and review scenario fail (Enter does not open the photo); the screen reader test passes (see Decisions 1).
- Activate not given back (only menu keys and moves): out-of-view test and review scenario fail.
- Unseen only for the far stop (one page away counts as seen): out-of-view test fails at one page.
- `keyboard_owned` unchanged (Enter still owned): out-of-view test and review scenario fail.
- Slack in the limit (seen only when wholly in view): in-view/partly test fails.
- Tab entry without the follow scroll: Tab-entry and Tab-goes-on tests fail (cell stays at -1390).

## Regression pass (whole diff against main 076d19650)
- keyboard_owned: arrows not owned on a photo focus (intended, #5713); Enter/Space not owned on an unseen photo focus (this step). Every other focused control: as main, including main's per-stop arrow ownership.
- handle: `sync_photo_focus` and `return_photo_moves` act only while a photo stop has the focus.
- Grid: one Tab stop on the active photo; the stop is built far out of view without painting or a thumbnail request; Tab into a grid that hides the active photo selects the first shown alone (documented).
- Detail: the photo is a stop, ring only after Tab, polite announcement, keeps the arrows.
- Mouse only: nothing visible differs. Checked by: the mouse test above (right-click a partly visible photo, close the menu by a click: the grid does not move); click leaves no focus (existing tests); a focus a menu gives back draws no ring (framework focus-visible rule; Detail test asserts no ring); the far stop paints nothing; a mouse user presses no keys, and the only keys that differ act only while a photo has the keyboard focus.
- Outside reader's pass: no file work, no background job, no delay, no message; per pass one focus check on the stop and one bool stored; tests assert relations (in view, same outcome as nothing focused), no timings.
- Size against main, non-test code: grid.rs +273/-10 (includes a small unit test module), detail.rs +60/-1, shortcuts.rs +64/-3, render.rs +6 (test-only accessor). This step's fix: +61/-56 in non-test code; d5's scroll-first rule (27 lines) is gone.

## Checks
Run (RUST_TEST_THREADS=2):
- cargo test -p lightcraft-ui-egui --lib -- photo_focus grid shortcuts scroll detail menu: 725 passed, 0 failed, 1 ignored (final code; the last commit only adds a test and a doc line, and that test is in the 725).
- The six variants above, each built and run on the relevant tests.
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft-ui-egui --lib -- -D warnings: clean.
- cargo clippy -p lightcraft-ui-egui --lib --tests -- -D warnings: only main's known drop_non_drop errors in untouched files (icon_button_tests, tests_text_button, point_color_controls_tests, history_sdk_action_tests, date_picker interaction_tests); none in changed files.
- cargo xtask wasm: passed (after installing the wasm32-unknown-unknown target; the first attempt failed only because the target was missing).
Not run: the full ui-egui suite (memory), cargo xtask ci, the tests/it integration binary, clippy of other crates, a native window, a real screen reader, macOS or Windows.

## Follow-ups
- Detail photo: Shift+F10 and the Menu key open no menu (crates/ui-egui/src/panels/detail.rs, the loupe menu is a plain egui widget).
- Enter on a focused grid photo in view selects it alone and does not open Detail, as for a focused cell on main; worth a decision of its own.

## Pull request
Title: Photos as keyboard focus stops in the grid and Detail

Fixes #5713
Part of #5837

The grid's photos are now one Tab stop, on the active photo (the first photo shown when none is active, or when the active one is not shown because a filter hides it or it is inside a collapsed stack; Tab then makes that photo the active one, selected alone, so the keys act on the photo you hear). On a focused grid photo the arrows, Home and End move between photos and Page Up and Page Down scroll the grid, as they do with nothing focused; on the focused photo in Detail the arrows move between photos. The rating, flag and label keys act on the focused photo, also when typed in the same moment as the Tab. In the grid the focus moves with the active photo, so a screen reader reads the photo you moved to; in Detail a polite live region announces the new photo.

The Detail photo shows a focus ring when Tab or Shift+Tab brings the focus to it, not after a click or when its menu closes. Shift+Tab from a focused photo moves to the control before it; with nothing focused, Shift+Tab still hides the panels.

The grid builds its Tab stop even when the active photo is scrolled far away, so Tab still reaches it and brings it wholly into view with that one press; there it keeps its place in the screen reader's list and requests no thumbnail. When the page keys or the wheel have scrolled the focused photo wholly out of view, it keeps the focus so that Tab and Shift+Tab go on from its place, but every other key does what it does with nothing focused: Enter opens the active photo, a rating rates the selection, Shift+F10 and the Menu key open no menu. Partly in view, Enter and Space select it as a click does and the menu keys open its menu. A screen reader's Click selects the photo; its request for a menu on a photo out of view does nothing, as before. Someone who uses only the mouse sees no change.

Tests: crates/ui-egui/src/tests/photo_focus.rs (each key on a photo out of view is compared with the same key with nothing focused, one page away and far away) and a unit test in crates/ui-egui/src/panels/grid.rs. Run: the photo focus, grid, shortcuts, scroll, Detail and menu tests of the UI crate, fmt, clippy for the library, the wasm check. Not run: the full UI test suite, a real screen reader.
