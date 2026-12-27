# Report 6963-d7 (fix lane, slot D)

Head: 997e4c795043b2c310a04b7d5d2b0b7408d12b2b on claude/6963-d7 (= claude/6963-d6 dce747f59 plus one commit; no merge of main)
Base: dce747f59 (PR base on upstream main: ed3b2c0ff95b4599bfe36e74b00b2ce11476bda2)

## Thread
PRRT_kwDOU1ac_M7JQZA9: Fixed in 997e4c795. A first launch now has its own rule, asked per side: each side of the default size that reaches its screen (within 1.5 points) is fitted to nine tenths of the screen, the other side stays at the default. 2048 x 1000 points opens 1600 x 900; a 1600 x 2560 portrait screen opens 1440 x 1000. The saved-size rule is separate and unchanged (fitted only when larger than the screen), so a saved 1600 x 1000 on such a screen stays. Work-area bounds are not used: the host doesn't report them on every platform, so the nine-tenths margin stays.

## REVIEW
REVIEW: one commit on dce747f59; window_place.rs step() splits the fit into a first-launch rule (per side) and the saved-size rule (main's larger-only), drops covers() and the `built` filter from step; tests replace the first-launch table and add a saved-size table; What's New reworded (also fixes review nit 1 and nit 3 wording).

## Root cause
Symptom (thread): first launch on 2048 x 1000 points, the window is full height and its bottom lies under the taskbar at every launch.
Why 1: step() sends nothing there. At dce747f59 the first-launch condition was `larger(s) || (first_launch && covers(s, screen))` (window_place.rs:439 at d6). 1600 x 1000 on 2048 x 1000 is neither larger (1000 <= 1001.5) nor covering (1600 < 2046.5).
Why 2: covers() is the watch's question, "does the window cover the whole screen, so don't remember it" (window_place.rs:83, used at :222). It is an AND over both sides. The first-launch question is different: does the default leave room for the desktop's bars along each side? That is one test per side. Reusing covers() for it misses every screen the default reaches on one side only.
Why 3: the window is then remembered (covers() is false), so every later launch reopens it full height through the saved-size path, which by design keeps a size no larger than the screen. That's where the chain leaves the first-launch code.
Evidence: probe and test at d6 fail with "not fitted on [2048.0, 1000.0]" (tests.rs:728 when run against the d6 window_place.rs, see Tests).
Other symptoms of the same cause, all fixed by the same change: a portrait 1600 x 2560 (or 1280 x 2048 at 125 %, 800 x 1280 at 200 %): full width, so a left or right dock or bar covers the window's side; 1601 x 2000 points; 3000 x 1001 points; any screen whose width or height is the default within 1.5 points. I can't name one this change leaves for a first launch.
Earlier rounds (d1-d6) all extended one shared condition for both kinds of size: first "larger", then "or covers" for a first launch, then a per-side cap at the default, each time adding a special case for the first launch inside the saved-size rule. What they had in common was that one expression answered two questions. This round gives each question its own branch (an if/else on first_launch). The saved-size branch is exactly main's rule again, and the first-launch branch is one per-side rule. It adds no new state: first_launch already existed (it marks a size nobody chose apart from a saved one, which a maintainer thread asked to keep). It removes covers() and the `built` filter from step().
Simpler design considered: one per-side rule for both kinds of size. It would fit a saved 1600 x 1000 on 2048 x 1000, which a maintainer thread asked to keep, and would overwrite a size the person chose for another screen. Not taken.

## What the first window becomes (pixels at system scale -> screen in points -> window, interface zoom 1)
- 1366 x 768: @1 1366 x 768 -> 1229.4 x 691.2; @1.25 1092.8 x 614.4 -> 983.5 x 560; @2 683 x 384 -> 683 x 384 (screen smaller than the minimum: the minimum is lowered to the screen)
- 1600 x 1000: @1 -> 1440 x 900; @1.25 1280 x 800 -> 1152 x 720; @2 800 x 500 -> 800 x 500 (smaller than the minimum)
- 2048 x 1000: @1 -> 1600 x 900; @1.25 1638.4 x 800 -> 1600 x 720; @2 1024 x 500 -> 921.6 x 500 (height below the minimum)
- 1600 x 2560: @1 -> 1440 x 1000; @1.25 1280 x 2048 -> 1152 x 1000; @2 800 x 1280 -> 800 x 1000
- 1920 x 1080: @1 -> 1600 x 1000 (left as built: room on both sides); @1.25 1536 x 864 -> 1382.4 x 777.6; @2 960 x 540 -> 900 x 540
The window is never smaller than the minimum (900 x 560 points times the interface zoom) except where the screen itself is smaller than that minimum, where it equals the screen on that side. The test checks this for interface zoom 1, 1.25 and 2 too.

## Neighbour list
- apps/lightcraft/src/main.rs:849-850, the only StartPlace caller: remembered(opens_as.map(size)); None means it was built at DEFAULT_SIZE by prefs as_remembered (main.rs:707, same opens_as). Not affected: same inputs.
- WindowWatch::note (window_place.rs:222, covers()): unchanged. A first-launch fit is below the screen on each side it reaches and below on the others unless the default already was, so the fitted window is remembered (test launches_settle, 3 launches, live and not live).
- Saved-size path (first_launch false): changed back to exactly main's rule (larger seen or larger remembered -> both sides 0.9 screen). Covered by a_saved_size_is_fitted_only_when_larger_than_its_screen and the existing clamped test.
- Maximize-later path (Windows, maximize=true): not affected; it returns before this branch.
- Zoomed (seen.zoomed), full screen, minimized, unknown screen (Wayland): early returns, same results as before.
- Interface zoom / min_within / native_min: same order (max(min) then min(screen), min lowered first). Covered at zoom 1, 1.25, 2.
- Multi-monitor where eframe clamps to the largest monitor (window seen larger than the screen on first launch): a side seen larger than the screen also counts as reaching it (size[i] > screen + 1.5), so it is fitted as before.
- Prefs files from older versions, LIGHTCRAFT_NO_PREFS, a rejected saved window: all arrive as None -> first launch. Covered.
- Undo/redo, photo switch, copy/paste, sync, presets, CLI, control channel, MCP, web/wasm, GPU: not affected, because window placement is desktop-only startup code with no command or document state.
- Failure part way (app quits before the window rests): nothing is remembered, next launch is a first launch again and makes the same fit (deterministic).

## Changed
- crates/ui-egui/src/window_place.rs: step() non-maximize branch split into a first-launch per-side rule and the saved-size rule; doc comment of remembered().
- crates/ui-egui/src/window_place/tests.rs: a_first_launch_leaves_room_on_each_side_the_default_reaches (table: 1366 x 768, 1600 x 1000, 2048 x 1000, 1600 x 2560, 1920 x 1080 at system scales 1, 1.25, 2, plus edge screens, at interface zoom 1, 1.25, 2); a_saved_size_is_fitted_only_when_larger_than_its_screen; launches_settle (3 launches settle on one size).
- docs/whats-new.md: entry reworded for one side or both, "within a point and a half", and minimum "at the interface's normal size".

## Tests and failures without the change
- Against the d6 window_place.rs with the new tests: a_first_launch_leaves_room_on_each_side_the_default_reaches fails (tests.rs:728, not fitted on a one-side screen). 25 others pass.
- Half-right versions tried, each fails the new test:
  1. per-side rule on the height only (the reported form): fails at tests.rs:739 ([1366, 691.2] on 1366 x 768, width left covering).
  2. no 1.5-point tolerance (built >= screen): fails at tests.rs:728 (not fitted on 1600.5 x 1000.5).
  3. fit both sides when one reaches (min of 0.9 screen and default on each side, as d6 did): fails at tests.rs:745 ([1474.6, 720] on 1638.4 x 800, a side with room shrunk).
- Saved-size test passes on d6 too (it pins behaviour that must not change), as intended.

## Checks
Run: cargo fmt --all --check (clean); cargo test -p lightcraft-ui-egui --lib window_place, RUST_TEST_THREADS=2 (26 passed); cargo test -p lightcraft --bins, RUST_TEST_THREADS=2 (195 passed, includes prefs and startup tests); cargo clippy -p lightcraft-ui-egui --lib --tests -- -D warnings -A clippy::drop_non_drop (clean; without the allow it fails only on three pre-existing drop(draw) lines in unrelated test files, same as the d6 review).
Not run: wasm check (desktop-only code, no shared lower-layer change); full ui-egui suite (runs out of memory here); cargo xtask ci; a real desktop launch (taskbar and title-bar heights not measured, Wayland unverified); clippy on apps/lightcraft (unchanged).

## Follow-ups (out of scope)
- A saved size as large as its screen is never fitted (window_place.rs saved-size branch, main's rule): saved 1920 x 1080 opened on a 1920 x 1080 laptop covers it every launch. Needs a choice between keeping the saved size and a size per screen.
- A saved size wider than its fitted side can grow (from d6): remembered 1700 x 1000 on 2048 x 864 reopens 1843 wide.

## PR title
Fit the first window within a small screen on each side it reaches

## PR body
Fixes #2472

On a first launch the window is built at its default size, 1600 x 1000 points, before the app knows the screen. On a smaller screen it was clamped to the whole screen, taskbar included, and because a window that covers its screen is never remembered, every launch opened that way.

The first launch now gets its own rule once the window shows, asked per side: each side of the default that reaches its screen (to within a point and a half) is fitted to nine tenths of that side, and a side the screen has room for stays at the default. The window is never smaller than its minimum unless the screen itself is smaller than that. Some results at an interface zoom of 1:
- 1366 x 768: 1229 x 691
- 1600 x 1000: 1440 x 900
- 2048 x 1000: 1600 x 900
- 1600 x 2560 (portrait): 1440 x 1000
- 1920 x 1080: left at 1600 x 1000
- 1920 x 1080 at 125 % (1536 x 864 points): 1382 x 778

The fitted size is then remembered like any other, and later launches open at it without refitting.

A size the person saved keeps its own rule, as before: it is fitted only when it is larger than the screen it opens on, so a saved 1600 x 1000 on a 1600 x 1000 or 2048 x 1000 screen stays as it is.

The taskbar and the title bar are not measured, because not every platform reports the work area, so on a very small screen or at a large display scale they can still cover part of the window when its minimum size doesn't allow it to be smaller.

Tests: a table of screens (1366 x 768, 1600 x 1000, 2048 x 1000, 1600 x 2560, 1920 x 1080 at display scales 1, 1.25 and 2, plus screens within a point and a half of the default) at interface zoom 1, 1.25 and 2, checked per side; a saved size on the same screens; and three launches in a row settling on one size.
