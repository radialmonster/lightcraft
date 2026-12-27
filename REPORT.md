# 6963-d9: a first window is only ever made smaller, decided once it has shown

Head: 89ea6a69fdd4eb200f6f58aa77cde3cc923f93df (branch claude/6963-d9)
Base: 8ac3460d67fb06a48b5379011aaf0b5be12ceb1e (claude/6963-d8), then a merge of upstream/main 076d19650 as its own commit (faad56a7b), then one fix commit.
Merge conflicts: docs/whats-new.md only (both entries kept, this PR's first). No version numbers involved.

## Root cause
Symptom (finding 1 of the d8 review): on a first launch, a window the system had already made smaller than the computed room (kept above a Dock, constrained to a work area, tiled) was grown back to the room, e.g. 1440 x 777 on a 1440 x 900 screen became 1424 x 820, and a 960 x 1040 tile on 1920 x 1080 became 1600 x 1000. Main never grew a first window.
Why 1: the first-launch fit was computed from DEFAULT_SIZE and the screen only (d8 window_place.rs:444), and any difference from the seen size was sent (`same(fit, size)`), growth included.
Why 2: the seen size was left out on purpose, because d8 took the seen size to be always the clamped default (d8 report: "the fit no longer depends on the seen size").
Why 3 (the decision): StartPlace::step decided at its first pass, and that pass always runs before the system has shown the window. Evidence: eframe builds the window hidden (eframe native/wgpu_integration.rs:1874 and glow_integration.rs:449, `.with_visible(false)`) and shows it in post_rendering after the first paint (epi_integration.rs:467-472). egui's ViewportInfo::visible() reads only minimized/occluded (egui data/input/viewport_info.rs:98), so PrefsWriter::tick (apps/lightcraft/src/prefs.rs:290-305) does not take that pass for hidden and calls step with the built size. So at the deciding pass the size carried no word from the system: it was always the clamped default, and the only measurement of the work area there is (the size the system gives the window when it shows it) arrived after the decision. Every round therefore tuned an estimate (a threshold, then an allowance) because the code never held a measurement.
Other symptoms of the same cause: a desktop that maximizes a new large window when it maps it was resized at the first pass while it still read not zoomed; a window manager's placement that arrives after the map was overridden; the d8 MinInnerSize sent with no resize on small screens and zoomed interfaces (1024 x 768 at zoom 1.5, 800 x 500) changed the window's minimum though nothing was resized. All three are gone.
Fix at the cause, one rule in one place (crates/ui-egui/src/window_place.rs):
- When: a first window is decided at the first pass at least PLACE_AFTER_SECONDS (0.1 s, the settle time the maximize path already used, renamed from MAXIMIZE_AFTER_SECONDS and now shared) after it was first seen; by then eframe has shown it and the system's resize has reached the content rect. Main's saved-size rule keeps deciding at the first pass: its fit never reads the seen size, and the remembered size already covers a window clamped before it shows.
- What: each side is min(default, screen - kept), then max(minimum), then min(screen), then min(the size the system gave). The minimum is applied before the seen size, so a side the system made smaller than the app's minimum (a tile) is not grown either.
- Send: only when a side really shrinks; the minimum is lowered (min_within) only then, and only on a side where it exceeds the asked size (the window system holds a window to the minimum it was given, so a smaller request would be raised to it).
No new state: one condition before the existing `done`, one `.min(size[i])`, and the d8 "lower the minimum without resizing" line removed. The simpler design (decide at the first pass, trust the clamped default) is what d8 had; it cannot see the system's size at all, which is the cause.

What the first steps see, per platform (code above; platform behaviour from public documentation, not verified on a desktop here):
- All: pass 1 sees the built inner size (eframe clamps it to the monitor) and the monitor size from winit; the window is not yet on screen. Passes after it (step asks a repaint every 100 ms while placing) see the content rect updated by the system's resize events.
- Windows: a normal window is shown at the size it was created with; the shell does not constrain it to the work area, so the later pass usually sees the same clamped default. Only the timing changes there.
- macOS: winit centres the window and orders it front when shown; AppKit constrains a window that is ordered on screen to the screen (documented for constrainFrameRect:toScreen:), which can make it shorter. That resize arrives after pass 1.
- Linux X11: the window manager places, constrains, tiles or maximizes the window when it handles the map request; the ConfigureNotify comes after pass 1.
- Linux Wayland: the compositor's configure (a tile size, maximized) can come with the first surface commit; some compositors report no monitor size, and then there is no placement at all (an early return, as on main).
A manager that answers later than 0.1 s can still resize the window after the decision; the fit then only ever asked for less than the window had, so the system's own later size wins as on main.
Cost: on a screen too small for the default the window now shows for about 0.1 s at the clamped default before it shrinks (d8 asked at pass 1, before the window showed).

## Neighbour list
- apps/lightcraft/src/main.rs:849, the only StartPlace caller; prefs.rs:290-315, the tick that steps it (hidden passes call idle, out_of_time still runs from the first pass, 5 s). Covered: unchanged API.
- The maximize-later path (Windows, remembered zoomed): uses the renamed constant only, same value 0.1. Not affected.
- Saved size (first_launch false): main's rule, decided at the first pass as before. Covered by a_saved_size_is_fitted_only_when_larger_than_its_screen and a_window_clamped_to_its_screen_before_it_shows_is_still_fitted, unchanged and passing.
- Zoomed at the deciding pass (a desktop that maximizes the new window): nothing, now also when it maximizes after pass 1. Covered (maximized case in the table test, now stepped past the wait).
- Full screen, minimized, hidden, no screen size: early returns before the wait, as before.
- WindowWatch::note: not called while placing (prefs.rs:315), so nothing is remembered during the 0.1 s; the fitted size is remembered after (launches_settle).
- Interface zoom: native_min(zoom); min_within only on a resize. Covered at zoom 1 and 1.5.
- The window's minimum (set at build, held by the window system): why it is lowered with a resize on a side below it, as main's larger-than-screen path did.
- cfg(windows), cfg(target_os = "macos"), cfg(target_arch = "wasm32"): searched the whole repository for StartPlace, MAXIMIZE_AFTER_SECONDS, PLACE_AFTER_SECONDS and window_place: only window_place.rs, its tests, main.rs and prefs.rs (no cfg-gated uses). ui-egui builds for wasm (window placement is desktop only).
- Undo/redo, photo switch, copy/paste, sync, presets, CLI, control channel, MCP, GPU, caches, catalog: not affected (start-up placement, no document state).

## Changed
- crates/ui-egui/src/window_place.rs: PLACE_AFTER_SECONDS (renamed, documented); the first-launch wait; `.min(size[i])` after the minimum; no command when nothing shrinks; doc comments.
- crates/ui-egui/src/window_place/tests.rs: new a_first_window_the_system_made_smaller_is_never_grown; helper first_window_given (pass 1 sees the clamped default and must not decide; the pass after sees what the system gave); first_window uses it; the 1920 x 1080 and maximized cases step past the wait.
- docs/whats-new.md: the review's two nits (the smallest size is gone below only on a screen smaller than it; reopening at the same size except where a zoomed interface's minimum is larger than the screen) and the new rule.

## Tests and failures without the change
New test cases, at zoom 1 and 1.5: 1440 x 777 on 1440 x 900, 1470 x 819 on 1470 x 956, 1600 x 913 and 1680 x 913 on 1680 x 1050, tiles 960 x 1040, 960 x 1000, 700 x 1040 (below the minimum across) and 700 x 500 (below it on both) on 1920 x 1080, 800 x 728 on 1366 x 768, 1600 x 400 on 1920 x 1080. Each: no side grows, stays within the room where it can, the minimum is lowered only on a side it exceeds and only to the asked size, a command only when a side shrinks. Plus: a window shown within the room is left alone though pass 1 saw the clamped default (the size after showing decides), and one shown at the clamped default is still fitted. The existing table of 48 screens x 2 zooms passes unchanged in its relations.
Without the change and half-right versions (each run, each FAILS):
- A, d8's formula (no min with the seen size): new test fails (tests.rs:744, grown).
- B, no wait (decide at pass 1): both first-launch tests fail (tests.rs:704, decided before it showed).
- C, min with the seen size taken before the minimum: new test fails (tests.rs:744, a tile below the minimum grown).
- D, d8's minimum lowered when nothing is resized: both first-launch tests fail (tests.rs:713, a command with no resize).

## Regression pass (this commit; inputs whose result differs)
Against d8: (1) first launch, seen smaller than the room on a side: that side is kept (d8 grew it); (2) first launch, nothing shrinks but the minimum exceeds the room (1024 x 768 and 1280 x 720 at zoom 1.5, 800 x 500 at zoom 1): nothing sent (d8 lowered the minimum), as main; (3) every first launch decides 0.1 s after first seen instead of at once; (4) saved sizes and the maximize path: identical. Ordinary cases checked: 1920 x 1080 at the default still sends nothing; the 13-screen table of the d8 report gives the same sizes when the system shows the clamped default.
Against main: only first launches differ, and only by shrinking a side by more than rounding; a first window is never made larger than main left it on either side.
Outside reader's pass: no disk, lock, message or background job; the wait is bounded by the existing 5 s limit and the repaint every 100 ms already requested while placing; tests use synthetic clocks.

## Checks
Run (RUST_TEST_THREADS=2):
- cargo fmt --all --check: clean.
- cargo test -p lightcraft-ui-egui --lib window_place: 27 passed.
- cargo test -p lightcraft (the desktop app): 199 passed plus three single-test targets, no failures.
- cargo clippy -p lightcraft-ui-egui -p lightcraft --lib --bins --tests -- -D warnings -A clippy::drop_non_drop: clean. Without the allow, --lib --bins: clean; with --tests it fails only on drop_non_drop in six untouched ui-egui test files (point_color_controls_tests, history_sdk_action_tests, date_picker interaction_tests, icon_button_tests), as on main.
- cargo check --target wasm32-unknown-unknown -p lightcraft-ui-egui: passes (warnings only in untouched crates: preview pool.rs, engine face_download.rs, immich.rs, devices.rs).
- The four half-right runs above.
Not run: the full ui-egui suite (runs out of memory here), cargo xtask ci, layers and parity (no dependency or command change), any real desktop launch on Windows, macOS or Linux (the platform rows above come from code and documentation).

## Follow-ups
- A saved size as large as its screen is never fitted (saved-size rule, main's, window_place.rs:461); unchanged by the maintainer's decision.
- A tiling manager's tile may be shrunk down to the room (960 x 1040 becomes 960 x 1000); a tiler re-imposes its tile, so the window ends as the tiler wants, but the command is sent. Skipping placement for tiled windows would need a tiled state winit does not report.

## Thread and review replies
PRRT_kwDOU1ac_M7JQZA9: A first window is now only ever made smaller. The app waits until the system has shown it (the first frame is drawn before the window appears, so its size is not yet the system's), then takes each side as the smallest of the default, the screen less the allowance for frame and bars, and the size the system gave it; a window kept above a dock or put in a tile is not grown, and nothing is sent unless a side shrinks.
REVIEW: Finding 1 fixed at its cause: the decision was taken before the window was shown, so the system's size could never count; it is now taken 0.1 s after the window is first seen and bounded by that size, with the minimum applied before it, and the two What's New nits are corrected.

## PR title
Fit the first window within the room its screen leaves

## PR body
Fixes #2472

On a first launch the window is built at its default size, 1600 x 1000 points, before the app knows the screen. On a smaller screen it was clamped to the whole screen, taskbar included, and a window that covers its screen is never remembered, so every launch opened that way. A screen only a little taller than the default (1280 x 1024, 1680 x 1050) kept the full height, with the title bar and taskbar pushing the bottom of the window off the screen.

Once the first window has shown, each side becomes the smallest of the default, the room the screen leaves, and the size the system gave the window. The room is the screen less a fixed allowance: 80 points down for the title bar and the taskbar, top bar or menu bar (a taskbar is commonly 40 to 48 points and a title bar about 30; a top bar or menu bar with a title bar takes less), and 16 points across for the frame. A first window is therefore only ever made smaller: one the system has already kept clear of a dock, fitted to its work area or put in a tile stays as the system made it. The window goes below its minimum size only where the screen or the system made it smaller than that. The app resizes the window only when a side shrinks, and decides a moment after the window shows, because the first frame is drawn while the window is still hidden, before the system has placed it. Some results at the interface's normal size, where the system shows the window at the default clamped to the screen:
- 1366 x 768: 1350 x 688
- 1280 x 1024: 1264 x 944
- 1440 x 900: 1424 x 820
- 1680 x 1050: 1600 x 970
- 2048 x 1000: 1600 x 920
- 1600 x 2560 (portrait): 1584 x 1000
- 1920 x 1080: left at 1600 x 1000

The size it opens at is then remembered like any other, and later launches open at it without refitting.

A size the person saved keeps its rule from before: it is fitted to nine tenths of the screen only when it is larger than the screen it opens on.

Bars and frames are not measured beyond the size the system gives the window. A taller taskbar that the system does not keep the window clear of can still cover the bottom of the window, and on a very small screen or at a large display scale the minimum size can be taller than the room left. On a screen too small for the default, the window shows at the clamped default for about a tenth of a second before it shrinks.

Tests: a first launch on 16 screens at display scales 1, 1.25 and 1.5 and interface zoom 1 and 1.5, with a title bar and taskbar modelled in the test: the window and its bars fit the screen wherever the minimum allows, it is never larger than the default, a larger screen never gives a smaller window, 1920 x 1080 is left alone, and three launches in a row settle on one size. Windows the system showed smaller than the room (above a dock, constrained to a work area, tiles, tiles below the minimum) are never grown on either side, nothing is sent unless a side shrinks, and the first frame, before the window shows, decides nothing. A saved size is checked on the same screens.
