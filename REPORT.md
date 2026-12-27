# PR #6933, round d5 (merge only)

Branch claude/6933-d5. Head fc2348f3dd1ee502a04411d8a46d877b4e7f2a3f = one merge commit: first parent the PR head d30a11426697f4a6f5913ae7adcd737ba533961a, second parent upstream main d646a0da8f672cd97b7deb21e74e4579ed895307. Merge base 189649f6b. No other commit.

## Conflicts
- crates/ui-egui/src/app/frame.rs, full-screen preview (the only conflict). PR side: binds the CentralPanel result to `view` and calls `renderer.note_view_drawn` after it (not when drawing offscreen). Main side: fills with the Loupe Background colour (not during a slideshow), else the theme's photo shade, with a new comment. Settled: main's fill and comment, the PR's `let view =` binding and the note_view_drawn call unchanged after it.
- Auto-merged without conflict: docking.rs (main's new Loupe Background `bg` match sits before the PR's `let view = CentralPanel` + note_view_drawn; both intact), render.rs, render/thumbnail_tests.rs, docs/whats-new.md (main's three new entries and the PR's entry all kept, no duplicate headings).

## Checked against main's new code (every caller, not only the marks)
- Stage order: note_view_drawn is still called in exactly two places (docking.rs after the workspace's photo view, frame.rs after the full-screen view), each after the view's own code ran; frame_drawn() still once per drawn frame (frame.rs:602). The app's hooks are unchanged: note_startup_input before/after raw_input_hook, note_startup_tick after logic(), note_startup_frame after the frame, the macOS menu path; all read first_view_waiting.
- Main's new per-frame step before the view: `renderer.want_preview_states(...)` before `renderer.poll` (frame.rs:167-169). It asks for no render, so it needs no stage. Its new path settle_preview can drop a Main/Region result and clear its pending entry (first_view_waiting could then read Some(0) for one tick), but only when the Blending preview answer changed, which needs a live drag of the grading.blending slider (detail.rs preview_blending): a pointer press, which ends startup first as user input. So it cannot end startup early.
- Main's input.rs Tab batch split holds events back for a later pass: note_startup_input reads the host's events before raw_input_hook, so held-back input still counts as work.
- No new Slot variant on main, so first_view_waiting's match covers what it did.
- Renderer reset: forget_all still clears pending and sets view_drawn = false (render.rs:1995-1998). Main's new preview_asks map is not cleared there; it holds no pending work and does not affect first_view_waiting.
- Main's Loupe Background and empty_library show_in changes only change colours; no early return before note_view_drawn.

## Tests
- cargo test -p lightcraft --bins (RUST_TEST_THREADS=2): 226 passed, 0 failed (includes all startup_stages tests).
- cargo test -p lightcraft-ui-egui --lib with filters first_view, renderer_reset, people_view_has_not_said, queued_face, thumbnail_tests, frame, loupe_background, alt_preview (RUST_TEST_THREADS=2): 266 passed, 0 failed, 2 ignored (pre-existing). Covers the six tests this PR adds in ui-egui plus main's new loupe_background and alt_preview tests.
- cargo +stable fmt --all --check: ok.
- cargo +stable clippy -p lightcraft-ui-egui -p lightcraft --all-targets -- -D warnings: ok, rustc 1.101.0 stable (updated this run).
- Not run: the full ui-egui suite (runs out of memory here), other crates' tests, wasm check, cargo xtask ci. No code was written, so no revert runs apply.

## PR text
- Could not read the pull request's body from this session (no API access to storytold/lightcraft here). The only behaviour main changed near the PR is the full-screen background colour; if the body says the full-screen view is drawn "on black", that is no longer true (main's Loupe Background). Nothing else the merge brings contradicts the PR's design as described in the earlier reports.

## Follow-ups
- None new from this merge.
