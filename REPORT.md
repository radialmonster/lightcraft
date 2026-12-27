# 6963-d8: first window = default or the room the screen leaves

Head: 8ac3460d67fb06a48b5379011aaf0b5be12ceb1e (branch claude/6963-d8)
Base: 997e4c795043b2c310a04b7d5d2b0b7408d12b2b (claude/6963-d7), then a merge of upstream/main 51efa7e9b as its own commit (ece8a7206), then one fix commit.
Merge conflicts: docs/whats-new.md only (both entries kept; this PR's entry rewritten in the fix commit). No version numbers involved.

## Root cause
Symptom (thread PRRT_kwDOU1ac_M7JQZA9, finding 1 of the d7 review): on a first launch, a screen just taller than the default (1280 x 1024, 1680 x 1050, 2560 x 1600 at 150 %) or exactly as tall (2048 x 1000) gets a window whose title bar and the taskbar push it past the screen's bottom.
Why 1: the window is built at a fixed 1600 x 1000 inner size before the screen is known (apps/lightcraft/src/prefs.rs:37), and eframe only clamps that inner size to the monitor's full size.
Why 2: StartPlace::step then decided whether to act by comparing the built size with the screen (d7 window_place.rs:443: `built[i] >= screen[i] - SAME_WITHIN`). SAME_WITHIN is a rounding tolerance, so the question asked was "does the window reach the screen edge", not "does the window plus its frame plus the desktop's bars fit".
Why 3 (the decision): the target size itself was derived from the screen only after that yes/no (nine tenths of a side that "reaches", the default otherwise). Every round moved the yes/no threshold (larger, covers, within 1.5 points per side), and every screen just past the threshold kept the default, unfitted. Evidence: probe on d7, 1280 x 1024 -> InnerSize 1152 x 1000 (height kept at 1000, outer ~1031 on a 1024 screen); 1680 x 1050 -> no command.
Other symptoms of the same cause: 2048 x 1000 got 1600 x 900 (nine tenths, more than needed); a 1638-wide screen and a 1600 x 2560 portrait screen had sides decided by the threshold rather than room; on a screen exactly 1000 + 2 points tall the fault came back. All are gone with the threshold.
Fix (the maintainer's decision, no threshold): on a first launch each side is min(default, screen - kept) where kept is one named allowance per side, FIRST_WINDOW_KEPT = [16, 80] (window_place.rs:356), then max(minimum), then min(screen). A command is sent only when that differs from the seen window by more than rounding (`same`). There is no yes/no step left, so there is no boundary to move: the size is a continuous, monotonic function of the screen. The saved-size branch is main's rule, unchanged. The frame from ViewportInfo::outer_rect was not used: Seen does not carry it today, whether every platform reports it at the first frame was not verified here, and the allowance is needed for the bars anyway, so it would add a second mechanism without removing the first.
Code removed: the `reaches` closure, the `built` lookup, the nine-tenths fit on a first launch, and the d7 change that stored DEFAULT_SIZE in `remembered` (back to main's line).
Allowance sizes (from the four desktop platforms' public documentation the brief names): a taskbar of 48 px at 100 % (40 on the older release) with a caption of about 31-32; a top bar of about 32 plus a title bar of about 37 (no bottom panel by default); a bottom panel of 44 plus a title bar of about 30; a menu bar of 24 (37 beside a camera housing) plus a title bar of 28. Sums 52-80, so 80 down, and 1080 - 80 = 1000 keeps the default on 1920 x 1080. Across: borders of 1-8 points per side; 16 keeps 1600 on a 1638-wide screen (1622 room). Not covered: a dock along the bottom of the screen (about 70 more), a taller or doubled taskbar; What's New says so.

## What the first window becomes (screen in system points -> window inner size, from a probe run of the head)
Interface zoom 1:
- 1024 x 768 -> 1008 x 688
- 1280 x 720 -> 1264 x 640
- 1280 x 1024 -> 1264 x 944
- 1366 x 768 -> 1350 x 688
- 1440 x 900 -> 1424 x 820
- 1600 x 1000 -> 1584 x 920
- 1680 x 1050 -> 1600 x 970
- 1707 x 1067 -> 1600 x 987
- 1638 x 1024 -> 1600 x 944
- 1920 x 1080 -> 1600 x 1000 (no command)
- 2048 x 1000 -> 1600 x 920
- 1600 x 2560 -> 1584 x 1000
- 1000 x 1600 -> 984 x 1000
Interface zoom 1.5 (minimum 1350 x 840 system points, which wins where the room is smaller):
- 1024 x 768 -> 1024 x 768 (minimum lowered to the screen; no resize)
- 1280 x 720 -> 1280 x 720 (minimum lowered; no resize)
- 1280 x 1024 -> 1280 x 944 (minimum lowered across)
- 1366 x 768 -> 1350 x 768 (minimum lowered down)
- 1440 x 900 -> 1424 x 840
- 1600 x 1000 -> 1584 x 920
- 1680 x 1050 -> 1600 x 970
- 1707 x 1067 -> 1600 x 987
- 1638 x 1024 -> 1600 x 944
- 1920 x 1080 -> 1600 x 1000 (no command)
- 2048 x 1000 -> 1600 x 920
- 1600 x 2560 -> 1584 x 1000
- 1000 x 1600 -> 1000 x 1000 (minimum lowered across)

## Neighbour list
- apps/lightcraft/src/main.rs:849, the only StartPlace caller: remembered(opens_as.map(size)); None = built at DEFAULT_SIZE by prefs::as_remembered (prefs.rs:37, same opens_as). Not affected: same inputs.
- Saved size (first_launch false): main's rule, byte-for-byte same decision. Covered by a_saved_size_is_fitted_only_when_larger_than_its_screen and a_window_clamped_to_its_screen_before_it_shows_is_still_fitted.
- StartPlace::new without remembered() (tests on main): first_launch false, main's behaviour. Not affected.
- WindowWatch::note / covers: the first-launch size is below the screen on both sides wherever the minimum allows, so it is remembered; launches_settle runs three launches, live and not live, and nothing is refitted.
- Maximize-later path (remembered maximized): returns before this branch. Not affected.
- Zoomed, full screen, minimized, no screen size (some Wayland hosts), hidden window: early returns as on main.
- Interface zoom: min via native_min(zoom); min_within lowers the minimum whenever it exceeds the fit, also when no resize is needed (fit equals the clamped window). Covered at zoom 1 and 1.5.
- eframe clamping to the largest monitor (window seen larger than its screen): the fit no longer depends on the seen size, only the "send or not" does, so it is fitted. Covered by construction (the rule reads only screen and zoom).
- Settings written by older versions, a rejected saved window: None -> first launch, as in d7.
- Undo/redo, photo switch, copy/paste, sync, presets, CLI, control channel, MCP, web/wasm, GPU, caches: not affected; this is desktop start-up placement with no document state.
- Quit before the window rests: nothing remembered, the next launch computes the same fit (pure function).

## Changed
- crates/ui-egui/src/window_place.rs: FIRST_WINDOW_KEPT; first-launch branch of StartPlace::step is one formula plus a `same` check; remembered() back to main's line; doc comments.
- crates/ui-egui/src/window_place/tests.rs: a_first_launch_leaves_room_on_each_side_the_default_reaches replaced by a_first_window_and_its_frame_fit_beside_the_desktop_bars and helper first_window. Relations, with the frame and bars modelled in the test (title bar 28-37, taskbar/top bar 25-48, borders 0-2): outer height plus bars fits the screen and outer width fits it wherever the minimum allows; never larger than the default; never below the minimum unless the screen is; a larger screen never gives a smaller window (all pairs); 1920 x 1080, 2560 x 1440 and 1638 x 1080 send nothing; 1280 x 1024, 1680 x 1050 and 1706.7 x 1066.7 leave 80 points down; the fit settles over three launches. Screens: the 13 above plus 2560 x 1600, 2560 x 1440, 800 x 500, each also at display scale 1.25 and 1.5; interface zoom 1 and 1.5.
- docs/whats-new.md: the entry describes the new rule with examples.

## Tests and failures without the change
- d7's window_place.rs with the new tests: the new test FAILS (tests.rs:754, outer height plus bars past the screen). 25 others pass.
- Half-right versions, each FAILS the new test: allowance down 50 instead of 80 (tests.rs:754); always sending InnerSize, no `same` check (tests.rs:772, 1920 x 1080 gets a command); no allowance across (tests.rs:751, outer width past the screen).
- The saved-size test passes on main's rule too, as intended (it pins what must not change).

## Regression pass (whole diff against main)
Only the non-maximize branch of StartPlace::step changes, and only when nothing was remembered (first_launch).
- First launch, screen at least 1616 x 1080 points: no command, as on main.
- First launch, screen narrower than 1616 or shorter than 1080 points: main sent nothing unless the seen window was larger than the screen (then nine tenths on both sides). Now each short side becomes screen - allowance, never below the minimum. Intended by #2472.
- First launch, seen window larger than the screen: main nine tenths on both sides; now the same formula (1366 x 768 gives 1350 x 688, not 1229 x 691). Intended.
- First launch where the minimum exceeds the room (small screen, zoomed interface): main nothing; now the minimum is lowered to the fit (MinInnerSize), and the window resized only if it differs. Same as main's own larger-than-screen path.
- First launch zoomed/maximized: nothing, as main.
- Saved size, any: same condition and same result as main.
Outside reader's pass: no file-system or lock work (step is arithmetic per frame, until done); no messages; the remembered size is still read through WindowPlace::checked; no delayed cleanup or background job; the tests use synthetic clocks, not real waits.
Non-test code against main: window_place.rs +53 / -19 lines including comments (+35 / -11 code lines); d7 was +53 / -17 in a branch twice as long. Tests +140 / -3. What's New +10.

## Checks
Run (RUST_TEST_THREADS=2, on the head):
- cargo fmt --all --check: clean.
- cargo test -p lightcraft-ui-egui --lib window_place: 26 passed.
- cargo test -p lightcraft (the desktop app's bins and tests): 199 passed in the main binary plus three single-test targets passed; no failures.
- cargo clippy -p lightcraft-ui-egui -p lightcraft --lib --bins --tests -- -D warnings -A clippy::drop_non_drop (the known main failure): clean. cargo clippy -p lightcraft-ui-egui --lib -- -D warnings without the allow: clean.
- cargo check --target wasm32-unknown-unknown -p lightcraft-ui-egui: passes; one dead-code warning in crates/ui-egui/src/tasks.rs:61, not touched here.
- The revert and half-right runs listed above.
Not run: the full ui-egui suite (runs out of memory here), cargo xtask ci, the full wasm set of every crate (only ui-egui changed), any real desktop launch (the frame and bar sizes come from documentation, not measurement).

## Follow-ups
- A saved size as large as its screen is never fitted (saved-size branch, main's rule): a saved 1920 x 1080 window on a 1920 x 1080 screen covers it. Unchanged here by the maintainer's decision.
- Where the minimum wins at a zoomed interface (1280 x 1024 at zoom 1.5 gives 1280 x 944), the window is as wide as the screen and taller than its height less 240, so where the zoomed state is not reported it can be taken for zoomed when remembered (window_place.rs fills()). Main does the same there (the clamped 1280 x 1000).

## Thread and review replies
PRRT_kwDOU1ac_M7JQZA9: There is no "reaches the screen" threshold any more: on a first launch each side is the default or the screen less a fixed allowance for the frame (16 points) and the title bar and taskbar (80 points), whichever is smaller, so 2048 x 1000 opens 1600 x 920, 1280 x 1024 opens 1264 x 944 and 1920 x 1080 keeps 1600 x 1000; a saved size keeps main's rule.
REVIEW: The first launch no longer asks whether the window reaches its screen; it computes the size from the room the screen leaves beside the frame and bars, and a test checks with a modelled title bar and taskbar that the window fits on 16 screens at three display scales and two interface zooms, never grows past the default and never shrinks on a larger screen.

## PR title
Fit the first window within the room its screen leaves

## PR body
Fixes #2472

On a first launch the window is built at its default size, 1600 x 1000 points, before the app knows the screen. On a smaller screen it was clamped to the whole screen, taskbar included, and a window that covers its screen is never remembered, so every launch opened that way. A screen only a little taller than the default (1280 x 1024, 1680 x 1050) kept the full height, with the title bar and taskbar pushing the bottom of the window off the screen.

Once the first window shows, each side becomes the default or the room the screen leaves, whichever is smaller. The room is the screen less a fixed allowance: 80 points down for the title bar and the taskbar, top bar or menu bar (a taskbar is commonly 40 to 48 points and a title bar about 30; a top bar or menu bar with a title bar takes less), and 16 points across for the frame. The window is never made smaller than its minimum size, unless the screen itself is smaller. The app only resizes the window when that differs from its size. Some results at the interface's normal size:
- 1366 x 768: 1350 x 688
- 1280 x 1024: 1264 x 944
- 1440 x 900: 1424 x 820
- 1680 x 1050: 1600 x 970
- 2048 x 1000: 1600 x 920
- 1600 x 2560 (portrait): 1584 x 1000
- 1920 x 1080: left at 1600 x 1000

The size it opens at is then remembered like any other, and later launches open at it without refitting.

A size the person saved keeps its rule from before: it is fitted to nine tenths of the screen only when it is larger than the screen it opens on.

Bars and frames are not measured, because not every platform reports the work area when the window first shows. A dock along the bottom of the screen, or a taller taskbar, can still cover the bottom of the window, and on a very small screen or at a large display scale the minimum size can be taller than the room left.

Tests: a first launch on 16 screens at display scales 1, 1.25 and 1.5 and interface zoom 1 and 1.5, with a title bar and taskbar modelled in the test: the window and its bars fit the screen wherever the minimum allows, it is never larger than the default, a larger screen never gives a smaller window, 1920 x 1080 is left alone, and three launches in a row settle on one size. A saved size is checked on the same screens.
