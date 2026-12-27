# 7033-d3 report

Branch: claude/7033-d3, head 47939d199ee3edc9d717e680d249d1afeafd6613, base 07d4426225e2bb5219339412b983677fc50dab7a (claude/7033-d2), one commit, no merge of main. Merge base with upstream main: 3d58ba653.

## Root causes
1. Detail ring (d2r-review finding 1): loupe_focus drew the ring whenever the photo had egui focus. A right-click then Escape gives the focus back to the photo, so a ring appeared for someone who never pressed Tab. Looked one level deeper: the framework's own focus-visible state is also true then, because it counts the Escape that closes the menu as keyboard use. So following the framework rule alone is not enough (I tried it: the new test still fails). The ring now shows when the framework shows it (read with focus_in_run around the photo's interact) AND a Tab or Shift+F6 came after the last pointer press (scroll_focus::focus_by_keys, the app's existing rule for "the keyboard put the focus here").
   Shift+F10: it opens no menu on the Detail photo at all (the photo is a plain egui widget, not a framework target; checked with Tab to the photo, then Shift+F10 and the Menu key: no menu). So the "Shift+F10 then Escape" form cannot happen there. Not checked on main.
2. Dead move_focus(FocusDirection::None) in sync_photo_focus: removed. The framework's focus service already clears egui's arrow focus move in the pass it moves the focus (craft-libs ef61dfc, runtime/egui/focus.rs). All photo_focus tests pass without it (as both reviews found).
3. Far stop: it was built after the loop, so when the active photo (or photo 0 with none active) was scrolled far above the view, its list item came after the visible cells in the AccessKit list, and it painted and asked for a thumbnail every pass. It is now built before the rows when it lies above them and after them when below, with a new CellView.far flag that skips the background, the thumbnail request and the overlay; its target, name, focus handling and cell_interaction (keys and menu) still run. A stop that lies in a built row but outside the prefetch (not reachable with the current layout) is now built in place instead of by the fallback.
4. Nit: with the active photo filtered out, visible_position misses and does not cache the miss, so stop_at scanned all ids every pass: with n photos, n comparisons per repaint (100,000 photos: 100,000 per pass). stop_position now remembers the miss for (generation, active photo): one scan of n ids when either changes, then 0 per pass. A hit still uses visible_position's own cache (O(1)). The grid.rs comment on the row beyond the edge no longer says Tab goes there. The commit-count nit is not code (squash on merge).

## Neighbour list
- Grid stop cell in view, in a built row, in the prefetch, far above, far below, photo 0 with none active, active filtered out (stop falls back to 0): changed/covered by the far-stop test (three cases) and existing tests.
- Pointer-only grid cells: not affected (unchanged path, far=false).
- Grid widget registry thumb:<id> for the far stop: same as d2 (still listed); docs/control-protocol.md now says so.
- Thumbnail cache and eviction (thumbs_asked, prefetched_ids): far stop no longer asks; it never was in prefetched_ids. Covered by the test.
- AccessKit list order: changed, covered.
- Detail photo ring: Tab, Shift+Tab, right-click+Escape, arrows after a menu restore, AccessKit Focus action (now no ring unless a Tab came after the last press; main had no ring at all): changed, covered for the first four.
- Detail live region, filmstrip, Compare, Survey, Develop canvas handles and point pick: not affected (no code touched there).
- Shortcuts (sync_photo_focus, return_photo_moves, keyboard_owned): only the dead line removed; covered by photo_focus and shortcuts filters.
- Library switch, filter change, sort (generation changes): the miss cache is keyed by generation, so a new view looks again; covered by the unit test.
- Undo/redo, copy/paste, presets, CLI, MCP, web worker: not affected (UI focus and painting only; wasm check passes).
- Failure or stop part way: nothing is saved; no file or catalog writes.

## Tests (crates/ui-egui)
- tests::photo_focus::the_detail_photo_shows_no_ring_after_its_menu_closes_and_the_arrows_still_move_the_photo: right-click, Escape: focus back on the photo, no ring; ArrowRight moves the photo, keeps the focus, no ring; Shift+Tab away and Tab back: ring. FAILS without the fix (no ring assertion).
- tests::photo_focus::an_arrow_after_the_grid_photo_menu_closes_moves_the_photo_and_the_focus: right-click the active cell, Escape, ArrowRight moves to the next photo and the focus follows. Passes at 07d442622 too (it guards the PR's own change; the d2r review probed that main's arrow did nothing here). Not run on main.
- tests::photo_focus::the_stop_far_out_of_view_keeps_its_place_in_the_list_and_asks_for_no_thumbnail: first photo active, none active, last photo active; stop scrolled far away: still built, no thumbnail asked, list item before (above) or after (below) the photos shown, Tab still reaches it. FAILS without the fix (thumbnail asked).
- panels::grid::tests::the_stop_lookup_scans_once_for_a_hidden_active_photo: counts lookups. FAILS without the cache (5 scans instead of 1).
Half-right versions tried: ring by the framework rule alone (test fails: the ring shows); far stop always built after the loop but without a thumbnail request (fails: order); far stop built only before the rows (fails: the "last" case finds no stop); lookup without the cache (fails). Ring by focus_by_keys alone passes too: the framework part only matters when a pointer press hid the ring without the app seeing the press, which I could not produce.

## Regression pass (whole diff vs d2 and vs main where main has the code)
- Detail ring: d2 showed it on any egui focus; now only framework-visible and Tab after the last press. Inputs that differ from d2: right-click+Escape (no ring now), arrows after that (no ring), AccessKit Focus with no Tab since the last press (no ring). Main never drew one. Intended by the brief.
- stop_at: same result as d2 for every input (hit, miss, empty grid, no active); only the scan count differs.
- Far stop: d2 built it after the loop with a full paint; now order and painting differ, focus, name, keys and menu handling the same. The grid's prefetch "continue" now keeps the stop index: same result unless the stop's cell is in a built row but outside the prefetch (not reachable with the current layout).
- sync_photo_focus: the dropped move_focus changes nothing observable (tests and the review's AccessKit probes).
- Main-owned code touched: cell() (two far guards, false for every non-stop cell), show_inner loop condition (stop index only). Every other cell gives the same result as main.

## Outside reader's pass (my final diff)
Checked: work on the UI thread (less now: no per-pass scan, no far paint); no folder probes, success messages, saved values, background jobs or delayed cleanups added; the miss cache is keyed by generation and photo, so a reused generation cannot give a wrong stop (ids change only with the generation). Tests: my new tests use settle() after keys; the file's existing key() helper steps a fixed 3 frames (d2 code, used by all photo_focus tests): noted, not changed.

## Checks
Run (RUST_TEST_THREADS=2):
- cargo test -p lightcraft-ui-egui --lib, filters tests::photo_focus shortcuts tests::scroll panels::grid: 203 passed (photo_focus 12 tests).
- cargo test -p lightcraft-ui-egui --test it, filters thumb_cells accessibility photo_name grid_names landmarks filmstrip_names: 22 passed (run before the last small change, the far stop's cell_interaction call; the lib filters above ran after it).
- The four new tests reverted (fix removed, tests kept): three fail as listed, the grid menu one passes.
- cargo fmt --all --check: clean. cargo clippy -p lightcraft-ui-egui --lib -D warnings: clean. With --tests: only the known errors in untouched test files (icon_button_tests, tests_text_button, red_eye_controls_flow_tests, point_color_controls_tests, history_sdk_action_tests, date_picker interaction_tests); none in changed files.
- cargo xtask wasm: passed (its warnings are in untouched lines).
Not run: the full ui-egui suite (runs out of memory here), cargo xtask ci, any test on main, native window, a real screen reader.

## Open item (code the PR adds, for the next round)
- Shift+F10 on a focused grid photo whose row scrolled off screen (Tab to the active photo, Page Down once with large thumbnails) opens no menu; in view it does. Same with the full cell (one page) and the far stop, so it is not this commit's change; probably the framework refuses a context menu anchored outside the clip. Page Down keeping the focus on a photo out of view is this PR's behaviour, so a reviewer may count it as a finding. Possible fix: scroll the focused photo into view before its menu opens, or let Page Down move the focus as it moves the view.
- Detail photo: Shift+F10 and the Menu key open no menu (plain egui widget). Not checked on main.

## Reply lines for open threads
No threads/7033.md on the orchestration branch; no open thread known.

REVIEW: The Detail photo's ring now shows only when Tab brought the focus there (no ring after a right-click and Escape); the grid's far stop keeps its place in the screen reader's list and asks for no thumbnail; a filtered-out active photo is searched for once per view, not on every repaint; the dead focus-move line is gone.

## PR body
body7033.md is not on the branch, so I can't compare sentence by sentence. The What's New line about the Detail ring changed; if the body repeats "shows a focus ring while it has the keyboard focus", use this draft:

Title: Photos as keyboard focus stops in the grid and Detail

Fixes #5713

The grid's photos are now one Tab stop, on the active photo (the first photo when none is active or the active one is filtered out). With it focused, or with the photo in Detail focused, the arrows, Home, End, Page Up and Page Down move between photos as they do with nothing focused, and the rating, flag and label keys act on the focused photo. In the grid the focus moves with the active photo, so a screen reader reads the photo you moved to; in Detail a polite live region announces the new photo.

The Detail photo shows a focus ring when Tab or Shift+Tab brings the focus to it, not after a click or when its menu closes. Shift+Tab from a focused photo moves to the control before it; with nothing focused, Shift+Tab still hides the panels.

The grid builds its Tab stop even when the active photo is scrolled far away, so Tab still reaches it; there it keeps its place in the screen reader's list and requests no thumbnail.

Tests: crates/ui-egui/src/tests/photo_focus.rs and a unit test in panels/grid.rs.
