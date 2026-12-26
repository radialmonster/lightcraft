# 7033-d2 report

Branch: claude/7033-d2, head 07d442622, base 43bb6fc09 (fork fix/issue-5713 with main merged in).
Note: the brief asked for ONE commit on top of 43bb6fc09. The branch has three (fb1a858f0, 6d0e5ab04, 07d442622): I pushed the first while the fix was still incomplete and the rules forbid a force-push, so the later two finish it. Squash on merge, or squash them into one before pushing to the PR branch.

## Root cause
Thread PRRT_kwDOU1ac_M7JK9Tu (P2, shortcuts.rs:433). Three causes, found one after the other:
1. The photo focus was only recorded at the cell's (or the Detail photo's) draw, after the shortcuts. In the pass where Tab brings the focus to the grid's stop, photos_have_focus was still false, so return_photo_moves left the arrow with the cell, and the arrow was lost.
2. After that was fixed, the cell's draw-time enter_by_key ran again on the cell Tab entered on. The arrow had already made the next photo active, so the call selected the Tab-entry photo again and undid the move.
3. egui's focus state reads the pass's arrows as focus moves, using the event filter of the control the focus came from. The photo's arrow lock is only set at its draw and only counts from the next pass. So at the end of the pass egui moved the focus off the photo to the nearest widget in the arrow's direction. This happened in the grid and in Detail.

## What changed (crates/ui-egui)
- panels/grid.rs: select_tab_entry is now sync_photo_focus. It runs at the start of shortcuts::handle, before the photo keys are read. When the grid's registered stop, or the Detail view's photo (now registered through register_detail_stop), has the focus, it records it as the photo focus with the photo it shows. On the grid's stop, the photo the focus lands on also becomes active, as before. photos_have_focus then holds for the whole pass, so one rule covers every key the photo focus gives: the arrows, Home, End, the page keys, and the rating, flag and label keys.
- PhotoFocus now records the pass it was made in. A surface that gained the focus is recorded again only once per pass, so the record made at the start of the pass keeps the photo the focus came to, and follow_focus still moves the focus to the photo the arrow made active.
- In the pass where a photo surface gains the focus, egui's arrow focus move is cancelled (move_focus(None)). The Detail photo gets its arrow lock at once (request_focus_with_filter), so an arrow in the next pass doesn't move the focus off it either. The filter is the shared PHOTO_KEYS constant, which loupe_focus uses too.
- The cell's draw-time enter_by_key runs only on the grid's stop cell.
- panels/detail.rs: registers the photo as a stop. In the pass where it gains the focus it records the shown photo and announces no move: the screen reader reads the photo the focus lands on, including after an arrow typed with the Tab.

## Tests (crates/ui-egui/src/tests/photo_focus.rs)
- a_photo_key_typed_with_the_tab_into_the_grid_moves_from_the_active_photo: starts outside the grid with the third photo active. Tab+Right moves to the fourth photo, Shift+Tab (from behind the grid)+Right does the same, and Tab+End goes to the last photo. In each case the focus goes along.
- an_arrow_typed_with_the_tab_into_a_grid_that_hides_the_active_photo_moves_from_the_photo_tab_enters_on: the active photo is filtered out. Tab+Right enters on the first photo shown and moves to the second.
- an_arrow_typed_with_the_tab_into_the_detail_photo_moves_to_the_next_photo: Tab+Right moves to the next photo and the photo keeps the focus. No move is announced on arrival. A later arrow is announced.
- an_arrow_typed_after_tabbing_through_the_grid_in_one_pass_leaves_the_photos_alone: Tab, Tab, Right in one pass leaves the active photo alone.
Run with the fix reverted (panels/grid.rs, panels/detail.rs and shortcuts.rs back at 43bb6fc09): the first three FAIL and the fourth passes. The fourth is a guard for the "entered and left in one pass" case, which already worked: at the start of the pass the focus is no longer on the stop.

## Checks
Run (RUST_TEST_THREADS=2):
- lightcraft-ui-egui lib tests with the filters photo_focus (9 passed), shortcuts (138 passed), grid (165 passed, 1 ignored as on main) and scroll (78 passed).
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft-ui-egui --lib -D warnings: clean.
- clippy --lib --tests: only the known drop_non_drop errors in untouched test files, plus a cognitive_complexity error in panels/right/red_eye_controls_flow_tests.rs:621, which this branch doesn't touch. None in the changed files.
- cargo xtask wasm: passed (after installing the wasm32 target).
Not run: the full ui-egui suite (it runs out of memory here), cargo xtask ci --quick, the native-host Shift+Tab and screen-reader checks.

## Follow-ups
- Tab order in Detail is not symmetric. Shift+Tab from the Detail photo lands on a filmstrip cell (("film", 19) in the demo), but Tab from that cell goes to another filmstrip cell (("film", 12)), not back to the photo. Scenario: Detail view, Tab to the photo, then Shift+Tab and Tab. The focus does not return. Probably a mismatch between the photo, which is a plain egui focus widget (panels/detail.rs:236), and the filmstrip's framework stops. Outside this PR.

## Thread replies
PRRT_kwDOU1ac_M7JK9Tu: Fixed. The grid's stop and the Detail photo now count as the photo focus from the start of the pass in which they gain it (sync_photo_focus, before the photo keys are read), so one rule covers the arrows, Home, End, the page keys and the rating, flag and label keys. The arrow is also no longer undone by the Tab-entry cell's draw or turned into an egui focus move. New tests start outside the grid: Tab+Right, Shift+Tab+Right, Tab+End, the filtered-out active photo, Detail, and Tab entered and left in one pass. The first three fail without the change.
REVIEW: A photo key typed in the same pass as the Tab or Shift+Tab that brings the focus to the grid or the Detail photo now acts on the photo the focus lands on, for every photo key. The focus stays on the photo, and Detail does not announce the photo twice on arrival.

## PR body
No change needed. The What's New lines already promise that the arrows, Home, End, the page keys and the photo keys work on the focused photo; this change makes that true in the Tab's own pass too.
