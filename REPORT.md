# Report: #260 startup stages, round 2 (Part of #260)

Branch: claude/260-r2
Head: c0b17c6c953f7891fefe81a35cd60d3ad75696e8 (one commit, a fast-forward of 00f64338d)
Base: 00f64338dec2fca49afdedf18407201396c38b76 (claude/260-startup-stages), on upstream/main 376b66176

Both review findings were real. Both are fixed, and so are the three nits.

## Finding 1: background work kept startup open (confirmed, fixed)
Root cause: the end condition used in_flight_without_prefetch(). That count includes Slot::Thumb renders queued at
BACKGROUND_THUMB_PRIORITY to replace camera previews that are already on screen. Only a press ended startup early.
Scrolling a grid of raws keeps queueing those renders, so a healthy start was logged as slow at 10/30/120 s, and
after a later crash it was reported as unfinished.
Fix:
- New Renderer::first_view_waiting() (crates/ui-egui/src/render.rs). It counts only the pictures the view on screen
  still needs: the Main/Preview/Region/RegionBefore/Before, Compare/CompareRegion and Second/SecondTile slots, plus
  Thumb/ThumbQuick requests at ON_SCREEN_THUMB_PRIORITY (10, now a named constant in grid.rs) or above. A thumbnail
  counts only if no look-ahead request owns it and the photo has no thumbnail picture yet.
- Left out: prefetch, look-ahead, a replacement for a picture already shown, off-screen cells (priority 5), the
  filmstrip (8), variants, scopes and histograms.
- main.rs: startup finishes when first_view_waiting() is 0, or on any user input that frame
  (is_user_input: a key or button press, text, wheel scrolling, zoom/rotate, touch, clipboard, an IME commit or a
  screen reader action).
- The pointer only moving over the window doesn't count, and neither do focus or theme events. This is deliberate:
  a pointer resting over the window would otherwise end startup in nearly every launch, and the diagnostic would
  stop meaning anything.

## Finding 2: a marker was visible or truncated before it was locked (confirmed, fixed)
Root cause: create_marker opened <pid>.marker with create+truncate and locked it only afterwards. That left two
problems:
- A scan launching at the same moment could take the unlocked file over and unlink it.
- A computer sharing the settings folder could truncate a live marker when its process id collided.
Fix:
- The marker is made with create_new as <pid>-<random 64-bit>.new. The scan ignores that name. It is locked, and
  only then renamed to .marker. A scan sees the marker locked or not at all.
- Creating a marker never opens or truncates an existing file. The random part keeps copies on two computers with
  the same process id apart. If the final name exists, the staging file is removed and the start goes on with the
  stages in the log only.
- A .new file older than 60 s that no process holds is a copy that died between create and rename. The scan removes
  it.

## Nits
- After a panic: the line after run_native now depends on the result. It reads "startup ended: the window stopped
  with an error (the panic above has the cause)" after a panic, "... the window could not start (the error is
  reported below)" after an error, and "... the window closed before startup finished" otherwise.
- No file I/O under the state lock: the marker has its own mutex. reach() and finish() update the state, release it,
  then log and write. The marker keeps the last stage it wrote, so a late write from another thread can't rewind it.
- File systems without locks: the module docs now say that there, a running copy's marker can't be told from a dead
  one. Another launch reports it and removes it, and that copy keeps its stages in the log only.
- README: the marker path text is updated, and the finish condition is stated.

## Tests
New:
- render::thumbnail_tests::the_first_view_waits_for_its_own_pictures_not_background_work (ui-egui): it leaves a
  background replacement thumbnail and a prefetch pending, and checks that the view isn't waiting on them, before
  and after the loupe's own frame.
- startup_end_tests::startup_ends_with_the_view_or_any_input (lightcraft bin): wheel scrolling ends startup; a
  pointer moving or a focus change doesn't.
- startup_stages::tests::a_marker_never_touches_another_copys_with_the_same_process_id: two journals in one process
  stand in for two machines with the same process id.
- startup_stages::tests::an_unlocked_marker_being_made_is_not_scanned: a fresh .new file is left alone and a stale
  one is cleared.
Fail without the change (each fix reverted and run):
- the first three fail.
- the fourth passes on the old code too, because the old scan also skipped .new files. It guards the new skip and
  cleanup.

## Checks
These ran and passed:
- cargo fmt --all --check
- cargo clippy -p lightcraft --all-targets -D warnings
- cargo clippy -p lightcraft-ui-egui --lib -D warnings
- cargo test -p lightcraft --bin lightcraft (202 passed, RUST_TEST_THREADS=2)
- cargo test -p lightcraft-ui-egui --lib thumbnail_tests (106 passed, RUST_TEST_THREADS=2)
- cargo xtask layers, assets and roots
This failed:
- cargo clippy -p lightcraft-ui-egui --all-targets: 20 drop_non_drop errors, all in five test files this branch
  doesn't touch (tests_text_button.rs, icon_button_tests.rs, date_picker/interaction_tests.rs,
  history_sdk_action_tests.rs, point_color_controls_tests.rs). These are already on main.
These did not run:
- cargo xtask ci --quick and the full ci
- parity and wasm. The wasm build doesn't include apps/lightcraft, and render.rs only gains a method.
- the full ui-egui suite (it runs out of memory here)
- the Windows and macOS builds. On Windows, the rename of an open, locked file relies on std opening files with
  delete sharing. That was checked by reading only.
- the app itself. There is no display here.

## Merge state
upstream/main has moved to e4fd96f3c (61 commits). The branch does not merge cleanly: docs/whats-new.md conflicts
because both sides add an entry at the top of "Unreleased". The round-1 head conflicts in the same way. No other
file conflicts. Not rebased, as asked.

## Follow-ups
- The drop_non_drop clippy errors in the five ui-egui test files above break `cargo xtask ci` on main.
- In print_view.rs:1376, print-page cells ask at the literal 10. They could use ON_SCREEN_THUMB_PRIORITY. Behaviour
  is unchanged either way.

## Draft PR
Title: Desktop app: log startup stages and report a start that never finished

Body:
Part of #260.

When the desktop app dies or hangs after its window renderer is up, nothing recorded how far it got. This change
adds that record:

- Each start logs the stage it reaches: reading the settings, starting the window's renderer, opening the library,
  setting up the window, drawing the first frame, restoring the last view. The current stage is also kept in a small
  marker in `startup/` in the settings folder, which holds no paths.
- Startup counts as finished when the first view's own pictures are on screen: the loupe's or compare frame, or the
  thumbnails of cells on screen. It also finishes as soon as the user does anything, scrolling included. Background
  work doesn't count, such as rendered thumbnails replacing camera previews or neighbours' prefetch. The marker is
  also removed when the user quits, the window closes or the app relaunches during startup.
- The next launch logs any marker that no running copy holds: "an earlier start ... did not finish: it stopped while
  opening the library, 12.3 s after it was launched".
- A watchdog thread logs the current stage if startup is still going after 10, 30 and 120 s. It counts only time
  the process ran, so sleep and debugger pauses don't count. It never stops anything.

Each running copy holds its marker under an OS lock. A marker is created under a temporary name, locked and only
then renamed, so another copy's launch never sees it unlocked. Its name has a random part, so computers that share a
settings folder never open or empty each other's markers. On a file system without locks, a running copy's marker
can't be told from a dead one; this is documented. With `--memory`, `LIGHTCRAFT_NO_PREFS` or a settings folder that
can't be written, the stages go to the log only. `window-init.marker` is unchanged, because a leftover there makes
the next start try another renderer.

Not in this PR: a safe start mode or a new dialog.

Tests:
- `startup_stages`: 11 unit tests, with an injected clock and no sleeps. They cover a dead start reported once,
  another copy's start in flight, two copies with the same process id, and a marker that is still being made.
- One test for the end condition: scrolling ends startup, and the pointer only moving doesn't.
- One renderer test: with a background thumbnail and a prefetch pending, the view isn't waiting.

Checks:
- Passed: fmt; clippy on lightcraft (all targets) and on the ui-egui library; the lightcraft bin tests (202); the
  ui-egui thumbnail tests (106); xtask layers, assets and roots.
- Failed: clippy on ui-egui's test targets, with existing drop_non_drop errors in test files this PR doesn't touch.
- Not run: `xtask ci`, parity, wasm, the full ui-egui suite, and the Windows and macOS builds.
