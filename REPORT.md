# Report: #260 startup stages, r4 (Part of #260)

Branch: claude/260-r4
Head: 84aa43e4e (one commit)
Base: upstream/main ee3ec8a06
Source: claude/260-r3 bf5d7d3d5, squashed and applied onto ee3ec8a06 (no conflicts; docs/whats-new.md merged
automatically, this entry first). The commit subject is a normal line, so r3's lost-subject defect is gone.

## What changed against bf5d7d3d5, apart from the rebase
1. Hidden window (review finding 1). apps/lightcraft/src/main.rs: new note_startup_tick(), called in App::logic right
   after self.0.logic(ctx). It ends startup when first_view_waiting() is Some(0) (through startup_end(waiting, false)).
   The input check stays in note_startup_frame (ui). Root cause: eframe runs no ui pass for a hidden or minimized
   window, only logic, where renders still arrive; startup could only end in ui.
   New test main.rs startup_end_tests::a_hidden_window_finishes_startup_when_its_pictures_arrive: a demo library's
   grid is drawn in a few headless frames (waiting > 0, not finished), then only logic runs, as for a hidden window,
   until startup ends. Reverted (note_startup_tick a no-op) it fails after 60 s with "Some(0) still waiting": every
   picture had arrived and startup did not end.
2. Headless test models a real frame. crates/ui-egui/src/headless/tests.rs
   the_first_view_has_not_said_what_it_needs_until_it_is_drawn: the zero-size minimized frames are gone; it now
   checks that a start's real first frame (fonts not ready, so ui returns before drawing the view) reads None, then
   that the grid waits for its thumbnails (Some(n > 0)) and settles at Some(0). Without the view_drawn check in
   first_view_waiting it fails on the first frame with Some(0). Wording: the minimized / not-yet-sized-window claims
   are replaced in render.rs (note_view_drawn, view_drawn), startup_stages.rs (module doc, Stage::DrawingView, the
   watchdog's DrawingView line), main.rs (note_startup_frame doc) and README. The frames that draw no view are named
   as the first frame (fonts) and a modal's shield pass; the size guard in note_view_drawn is kept and described as
   covering panels laid out past the edges of an empty screen.
3. No line and no marker write on every healthy start. startup_stages.rs: reach() is split into enter() and
   write_marker(); new Journal::reach_quietly() moves the stage forward with only a debug line. note_startup_frame
   uses reach_quietly(DrawingView) and no longer logs "waiting for the photo view (...)". When the watchdog reports
   (10/30/120 s) it writes the current stage to the marker, so a start that hangs or dies there still names it.
   Journal::current() is now #[cfg(test)] (its one production caller went). New test
   a_quiet_stage_reaches_the_marker_only_when_it_lasts. note_view_drawn returns early once view_drawn is set.
4. README: the startup paragraph rewrapped at 120 (and "drawn at a usable size" reworded as in 2).

## Checks
Passed (RUST_TEST_THREADS=2):
- cargo fmt --all --check
- cargo clippy -p lightcraft --all-targets -D warnings
- cargo clippy -p lightcraft-ui-egui --lib -D warnings
- cargo test -p lightcraft --bin lightcraft: 204 passed
- cargo test -p lightcraft-ui-egui --lib, filters thumbnail 167, docking 33, fullscreen 3, startup 23, first_view 2:
  all passed
- cargo xtask layers, assets, roots, parity, wasm
- Revert runs for both changed tests, as above
Not run: clippy on ui-egui test targets, the full ui-egui suite, cargo xtask ci, Windows and macOS builds, a real
display (a hidden window was modelled by logic-only passes, not by minimizing a real one).

## Follow-ups (unchanged from r3)
- drop_non_drop clippy errors in ui-egui test files on main.
- print_view.rs:1376 asks at the literal 10 instead of ON_SCREEN_THUMB_PRIORITY.

## Draft PR
Title: Desktop app: log startup stages and report a start that never finished

Body:
Part of #260.

When the desktop app dies or hangs while starting, nothing recorded how far it got. Now:

- What is recorded: each start logs the stages it reaches (reading the settings, starting the window's renderer,
  opening the library, setting up the window, the first frame, drawing the photo view, restoring the last view) and
  keeps the current one in a small marker in `startup/` in the settings folder, held under an OS lock while the app
  runs. The marker holds no paths. The short wait for the photo view that every start has is neither logged nor
  written unless it lasts.
- When startup ends: once the photo view has been drawn with part of it on screen and its own pictures are in (the
  loupe's or compare frame, or the thumbnails of cells on screen; background work such as prefetch doesn't count),
  or once the user presses a key or button, types, scrolls, zooms or touches (moving the pointer doesn't). A frame
  that draws no view, such as the first one, which waits for its fonts, never counts as "nothing needed". The
  pictures are also checked when the app runs without drawing, so a window hidden or minimized after its view was
  drawn still finishes. Quitting, closing the window or relaunching during startup removes the marker.
- What the next launch says: any marker no running copy holds is logged as "an earlier start ... did not finish: it
  stopped while opening the library, 12.3 s after it was launched". A watchdog also logs the stage if startup is
  still going after 10, 30 and 120 s of running time; it never stops anything.

Limits: on a file system without locks, another copy's launch can't tell a running copy's marker from a dead one,
reports it and removes it; that copy keeps its stages in the log only. With `--memory`, `LIGHTCRAFT_NO_PREFS` or a
settings folder that can't be written, the stages go to the log only. A window never shown keeps startup open until
it is shown or quit. `window-init.marker` is unchanged. No safe start mode or dialog in this PR.

Tests: `startup_stages` unit tests with an injected clock (a dead start reported once, another copy in flight, same
process ids, a marker still being made, a quiet stage written only when it lasts); the end condition (input,
pointer moves, a view not drawn yet); the renderer leaving background work out; a headless start whose first frame
draws no view; a window hidden after its view was drawn finishing when the pictures arrive.

Checks: passed fmt; clippy on lightcraft (all targets) and the ui-egui library; the lightcraft bin tests; the ui-egui
thumbnail, docking, full-screen, startup and first-view tests; xtask layers, assets, roots, parity and wasm. Not
run: clippy on ui-egui's test targets, the full ui-egui suite, `xtask ci`, the Windows and macOS builds.
