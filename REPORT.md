# 7033-d1

Branch claude/7033-d1, head e77a83b7fe35b5ccd5caa2cb257ded4cbab1a917, on the PR head a18cb8c137.
Two commits instead of one: the first (ad3d4b2ab, the fix and the test) was already pushed when the test needed a
change, and a force-push is not allowed, so the test refinement is a second commit. Squash them if one is wanted.

## P2: a photo key in the Tab-entry pass can edit the hidden photo (valid, fixed)
Root cause: the focus runtime moves the focus at the start of the pass (from the last pass's stops), the app's
shortcuts run before the grid is drawn, and the selection that follows a Tab onto the fallback stop (active photo
filtered out) was only made at the cell's draw. A digit in the same pass as the Tab rated the hidden active photo.
Change (crates/ui-egui/src/panels/grid.rs, shortcuts.rs):
- The grid remembers its Tab stop each pass (cell widget id and photo, `GridStop`).
- `enter_by_key` holds the old draw-time logic (focus gained this pass, not by a pointer press, then
  `library.select` the stop's photo when it is not active); the cell's draw still calls it as a fallback.
- `select_tab_entry`, called at the top of `shortcuts::handle` before any key is read, runs it for the recorded
  stop, so the photo keys of that pass act on the photo the focus landed on.
Test: tests::photo_focus::tab_into_a_grid_that_hides_the_active_photo_makes_the_focused_photo_the_active_one now
filters (two stars and up) to hide the active photo, puts the focus on the control before the grid, makes the
hidden photo active again, then sends Tab and a rating digit in one pass. It checks both records: the hidden photo
keeps its rating, and exactly the focused (now active) shown photo got the new rating.
Reverted (the `select_tab_entry` call removed), the test fails: "the hidden photo keeps its rating", left 2, right 1.

## Checks
- cargo fmt --all --check: ok.
- cargo clippy -p lightcraft-ui-egui --lib -D warnings: ok. With --tests: only the 20 known drop_non_drop errors
  in test files, nothing else.
- RUST_TEST_THREADS=2 cargo test -p lightcraft-ui-egui --lib -- tests::photo_focus shortcuts:: panels::grid
  tests::scroll: 183 passed, 0 failed.
- Not run: wasm check (only ui-egui changed, no platform code), full ui-egui suite, cargo xtask ci.

REVIEW: Fixed: the grid now remembers its Tab stop and the shortcuts make that photo active before they read the pass's keys, so a rating typed in the same pass as the Tab rates the visible focused photo; the filtered-active test now sends both in one pass and checks both photos' ratings.

## Follow-ups
- crates/ui-egui/src/shortcuts.rs `keyboard_owned` / `return_photo_moves`: in the pass where Tab lands on a grid
  cell, `photos_have_focus` is still false (the photo focus record is written at the cell's draw), so an arrow
  typed in the same pass as the Tab is kept by the focused control and dropped, not moved. It never acts on a
  hidden photo; it is lost. Scenario: Tab and ArrowRight in one pass onto the grid; the active photo does not move.

PR title and body need no change.
