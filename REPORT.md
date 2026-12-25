# Report: PR #6933 review findings (Part of #260)

Branch: claude/6933-r1
Head: d7d399eb4 (one commit on ecc1cda51, the PR head; not rebased)

## What changed
- apps/lightcraft/src/startup_stages.rs: the tests read the marker through the journal's own locked handle
  (new test helper read_marker), as take_leftovers does. The watchdog's report moved into Journal::report(), which
  checks `finished` and logs under the state lock; finish() now logs its end line under that lock too, so a
  "still ..." line can't follow the end. New test the_watchdog_says_nothing_after_the_end; the quiet-stage test now
  goes through report().
- apps/lightcraft/src/main.rs: new note_startup_input(), called from App::raw_input_hook. It looks for user input in
  the host's raw events before the app's hook (which takes Shift+Tab and the mouse's back and forward buttons for its
  own shortcuts, and filters input behind a prompt) and after it (the control channel's injected input), and ends
  startup there. note_startup_frame no longer reads input. New test input_the_app_takes_for_itself_still_ends_startup.
- crates/ui-egui/src/render.rs first_view_waiting: a thumbnail with no picture yet counts whatever its priority (still
  not look-ahead, still not a render replacing a picture already shown), and Slot::Variant counts. The
  ON_SCREEN_THUMB_PRIORITY constant is gone and grid.rs is back to main. New test
  the_first_view_waits_for_any_missing_thumbnail_and_its_faces.
- README.md and docs/whats-new.md: the short wait for the photo view is not written unless it lasts; with --memory,
  LIGHTCRAFT_NO_PREFS or an unwritable settings folder there is no marker.

## Revert checks
- report() without the finished check: the_watchdog_says_nothing_after_the_end fails ("a finished one is not").
- Input checked only after the app's hook (the old behaviour): input_the_app_takes_for_itself_still_ends_startup
  fails for Shift+Tab, and in a second run with the order swapped, for the Extra1 button.
- The old priority filter (>= 10): the new thumbnail test fails at "a thumbnail asked for below the grid's priority".
  Variant dropped from the list: it fails at "a face the view shows".
- The finding 1 change is test-only and its failure needs Windows' mandatory locks; it can't be shown failing on
  Linux, where locks are advisory.

## Replies to the findings
1. Agreed. The three tests now read through the locked handle. No production path reads a marker through a second
   handle: take_leftovers reads through the handle it locked, remove_stale_new only locks and removes, finish empties
   through its own handle before closing it, and create_marker only checks the name exists and renames.
2. Agreed. The check and the watchdog's line are under the state lock, and finish logs its end under it too.
3. Agreed. Input is now looked at before the app's raw-input hook takes those events, and after it for injected input.
4. Not changed. A render that failed leaves nothing to wait for: the view shows the failure and the app is up and
   usable, which is what "startup finished" records. A hang or a crash is what the marker is for, and the render
   error is already reported by the render path.
5. Agreed, fixed with the simpler rule: any thumbnail without a picture yet counts, whoever asked and at whatever
   priority. Cells near the view but off it now count too; they are a bounded set, already queued, and a scroll ends
   startup anyway.
6. Agreed: Slot::Variant counts, which covers the People view's faces (and a preset browser's pictures on screen;
   both are bounded, and variants not asked for leave the queue).
7. Done, in both files.

## Checks (RUST_TEST_THREADS=2)
Passed: cargo fmt --all --check; cargo clippy -p lightcraft --all-targets -D warnings; cargo clippy -p
lightcraft-ui-egui --lib -D warnings; cargo test -p lightcraft --bin lightcraft (211 passed); cargo test -p
lightcraft-ui-egui --lib with filters first_view (3), startup (23), thumbnail (168), people (9), all passed; cargo
xtask layers; cargo xtask wasm (its warnings are all in files this change doesn't touch).
Not run: clippy on ui-egui test targets (known drop_non_drop failures on main), the full ui-egui suite, cargo xtask
ci, the Windows and macOS builds, a real display.

## PR text (report-260-r4) lines that must change
- "When startup ends: once the photo view has been drawn with part of it on screen and its own pictures are in (the
  loupe's or compare frame, or the thumbnails of cells on screen; background work such as prefetch doesn't count)"
  becomes: "... its own pictures are in (the loupe's or compare frame, any thumbnail or face it shows that has no
  picture yet; background work such as prefetch, look-ahead or a render replacing a picture already shown doesn't
  count)".
- In the same item, after "or once the user presses a key or button, types, scrolls, zooms or touches (moving the
  pointer doesn't)", add: "including keys and buttons the app takes for its own shortcuts".
- Tests paragraph: add "the watchdog silent after the end; input the app takes for its own shortcuts; thumbnails at
  any priority and the People view's faces".
- Checks paragraph: replace with the checks listed above.
- Follow-up about print_view.rs:1376 asking at the literal 10 no longer applies (the constant is gone).
