Reviewed: 07d4426225e2bb5219339412b983677fc50dab7a
Verdict: CLEAN

Review of PR #7033 (photos as keyboard focus stops, #5713) at claude/7033-d2, whole diff against its merge base 3d58ba653 (upstream main merged in at 43bb6fc09). Newest commits fb1a858f0, 6d0e5ab04, 07d442622 read with the most care.

Neighbour list (mine, made before reading the author's report)
- Grid cells: the stop cell, the pointer-only cells (still list items in the access tree), the stop built off screen, the fallback stop (first photo) when the active photo is filtered out, an empty grid.
- Detail photo (Id "loupe"): Tab to it, arrows, the live region, focus ring, the filmstrip's own stops beside it, the Develop tools' canvas handles and point-pick cursor (separate focus ids).
- shortcuts::handle ordering: sync_photo_focus and return_photo_moves before the dialog / prompt / text-field / name-edit early returns; keyboard_owned; hold_alt_digits; finish_deferred.
- egui focus: begin_pass arrow filter, end_pass cardinal move, request_focus vs request_focus_with_filter, dead-man's switch when the focused cell is not drawn.
- Keys: arrows, Shift+arrows (extend), Home, End, Page Up/Down, ratings/flags/labels, Enter, Space, Escape, Tab/Shift+Tab, key repeat (moves in consecutive passes, several in one pass).
- Selection: multi-selection kept on Tab entry, a rating that filters the focused photo out, library.select from the control channel.
- Screen reader: focus node name after a move, the Detail live region on arrival and after a move.
- Cost with 100,000 photos: stop_at lookup each pass, one extra cell.
The author's list covers the grid, Detail and the in-one-pass forms; it does not name Shift+arrows, key repeat or the filtered-out-after-rating case. I probed those (below); none breaks.

Findings
None that block. The mrev P2 (a photo key in the Tab-entry pass) is settled at its root: sync_photo_focus records the photo focus at the start of shortcuts::handle, before any key is read, for the grid stop and the Detail photo, so every photo key of that pass sees photos_have_focus and the fallback selection. The reply lines in the author's report are true as far as tests and probes show.

Half-right checks (each part of the d2 change removed alone, photo_focus tests run):
- record_photo_focus without the once-per-pass guard (grid.rs:1293): 2 tests fail (a_photo_key_typed_with_the_tab..., an_arrow_typed_with_the_tab_into_a_grid_that_hides...). Good.
- cell draw calling enter_by_key on every cell, not only the stop (grid.rs:1140): the same 2 tests fail. Good.
- sync_photo_focus without move_focus(FocusDirection::None) (grid.rs:1241): all 9 tests pass. See nit 1.

Probes (temporary tests, not committed), all on the head:
- Shift+Right on the focused stop extends the selection exactly as with nothing focused (2 selected, same active), focus on the new active photo.
- Two arrows in one pass move one photo, focused or not (same as main's unfocused behaviour); arrows in consecutive passes move one each and the focus follows.
- A rating that makes the focused photo leave the filter: the focus lands on the photo that becomes active; no crash, no focus on a hidden photo.
- Tab+Right with the last photo active, Tab+Up on the first row, Detail Tab+Up/Down/Left: the photo keeps the focus.

Nits
1. crates/ui-egui/src/panels/grid.rs:1241: the move_focus(FocusDirection::None) cancel in the gained pass is proved by no test: with it removed all photo_focus tests pass, and my probes where the arrow moves nothing (Tab+Right on the last photo, Tab+Up on the first row, Detail Tab+Up/Left) also keep the focus without it. The author's report gives it as root cause 3. Either add a test that fails without it (the scenario the author saw) or drop it as redundant; as is, a later edit could remove it unnoticed or it is dead code.
2. crates/ui-egui/src/panels/grid.rs:497 with crates/engine/src/lib.rs:3725-3731: with the active photo filtered out, visible_position misses and does not cache the miss, so stop_at scans all ids every pass (100,000 photos: one linear scan of 100,000 ids per repaint, tens of microseconds). Cheap, but caching the miss for the generation (or computing stop_at only when active or generation changed) would make it free.
3. crates/ui-egui/src/panels/grid.rs:524: the comment says the row beyond each edge is built because it "is where Tab and Shift+Tab go next"; in the grid Tab no longer goes to neighbouring cells (they are pointer-only). Reword (the filmstrip comment elsewhere still holds).
4. Three commits for one review answer (fb1a858f0, 6d0e5ab04, 07d442622), as the author says; squash on merge.

Out-of-scope follow-ups
- Detail Tab order is not symmetric (author's follow-up, panels/detail.rs:236): Shift+Tab from the photo goes to a filmstrip cell, Tab from there does not come back. Not checked further.

Hygiene
No CRLF, no scratch files, no other vendors' names in new prose or commit messages. English only; "Photo: {name}" goes through tr_format. What's New and parity rows match the behaviour.

Checks run (RUST_TEST_THREADS=2)
- cargo test -p lightcraft-ui-egui --lib: filters tests::photo_focus shortcuts tests::scroll panels::grid: 199 passed. Filters dialog_tab canvas_keys point_pick_keys focus filmstrip keyboard tab: 477 passed.
- The three half-right variants above, photo_focus filter each.
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft-ui-egui --lib -D warnings: clean. With --tests: only the known 20 drop_non_drop errors in widgets test files and a cognitive_complexity error in panels/right/red_eye_controls_flow_tests.rs:621, neither touched by this PR.
Not run: wasm check (author reports it passed; only ui-egui changed), ui-egui integration tests (tests/it: accessibility, thumb_cells), the full ui-egui suite, cargo xtask ci, native Shift+Tab and a real screen reader.
