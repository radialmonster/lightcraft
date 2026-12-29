Reviewed: 0353557a7f85be9af97390056de009d546453ef4
Verdict: NOT CLEAN

Review of #6963, one commit since the w1 review (de4277f -> 0353557), "First window: fit it from where the system put it". It answers thread PRRT_kwDOU1ac_M7J8AzQ (first window overlaps the taskbar when placed below the screen's top). FINISH NOW scope.

Neighbour list (mine): Seen::of has one caller (apps/lightcraft/src/prefs.rs:292); Seen literal in apps/lightcraft/src/tests.rs:1552 uses ..Default (compiles); first_window has one caller (window_place.rs:471). outer_rect comes from the storytold egui fork (egui-winit lib.rs:3853): desktop outer position / pixels_per_point, None on Wayland; monitor_size is the current monitor's size only, no origin. Platforms where the desktop position is reported: Windows, macOS, X11. No cfg-gated uses. Same as the author's list.

Regression pass vs de4277f: only first launches still at the built size with an outer rect whose top-left is in [0, screen) change. On the screen at the desktop origin this is the intended fix. On any other screen whose size exceeds the window's desktop position, the desktop position is read as a screen position (finding 1).

Finding 1 (NOT CLEAN): a first start on a second, wider screen opens much smaller than at the PR's head or on main.
window_place.rs:385-391 (first_window_room) treats `outer.min` (desktop coordinates) as screen-relative whenever 0 <= at < screen size. Numbers (frame 16 x 39, results from a probe test run at 0353557):
- 1920 x 1080 primary, 2560 x 1440 at 100 % to its right, window cascaded at desktop (1946, 26): room across 2560-1946-16 = 598, raised to the 900 minimum. It opens 900 x 1000. At de4277f and on main: 1600 x 1000.
- Same second screen centred (macOS centres a new window): x = 2400, so 900 x 1000.
- 3840 x 2160 at 150 % (2560 x 1440 pt) right of 1920: x = 1920/1.5+17 = 1297, so it opens 1247 wide. At 200 % (1920 x 1080 pt): x = 973, so 931 x 980. At 100 %: x 1946 < 3840, room 1878, still 1600 (unchanged).
- Second screen below the first (2560 x 1440 under 1920 x 1080): y = 1106, so it opens 1600 x 560 (the minimum height).
Does a first start land there? Yes in ordinary use: Windows puts a CW_USEDEFAULT window on the monitor the app was started from (Start menu or taskbar on that screen), macOS on the main (focused) screen, and an X11 window manager places it on the pointer's screen. It is one launch only, but that first window is clearly worse than main, and its size is then remembered if the person keeps it.
Smallest rule: count only the vertical position (across, keep the screen-only estimate; side-by-side screens are top-aligned (y right) or the y is negative (estimate)), and use it only when the room it leaves is at least the minimum height (screen.y - at.y - frame.y - 48 >= native_min.y), otherwise use the estimate. That keeps the maintainer's 1366 x 768 case (688 >= 560) and rejects the stacked-below misread (247 < 560). The x-offset right-edge part the author added is not in the maintainer's note and can go. The real fix (monitor origin and work area from the fork's egui-winit `current_monitor()`) is a new issue.

Root cause
The maintainer's fault is that the fit ignores where the window is, and reading outer_rect does address that cause, not just the symptom. But the commit then assumes the screen starts at the desktop origin and gates this only on the position being smaller than the screen's own size, which does not tell a first-screen position from a second-screen one. So the fix brings in a new wrong result on multi-screen desktops, where main and de4277f were correct.

Reply text check: not true as written. "a position outside the screen at the desktop origin (negative, or a second screen) ... keeps the previous estimate" holds only for a second screen narrower (or shorter) than the window's desktop offset; a wider one to the right or a taller one below is misread (above). The commit message and the window_place.rs:376-378 doc comment have the same overstatement.

Notes
- The test's "past width/height" cases (tests.rs ~847) only try positions beyond the first screen's own size, so they never exercise the misread case.
- whats-new wording follows the code, so it needs the same correction if the rule changes.

New issues
- First window fit doesn't know the screen's origin or work area: crates/ui-egui/src/window_place.rs first_window_room. Someone starts the app for the first time on a second screen; the fit can't tell where that screen starts, so it guesses. It should fit against the monitor's own rectangle and work area: add monitor position (and work area where winit has one) to ViewportInfo in the storytold egui fork and use it. Main estimates from the size alone (no misread, no taskbar fit).
- (author's) Remembered-larger fit ignores the window's place: window_place.rs ~483 (main window_place.rs:422). Main has it too.

Checks run (detached worktree at 0353557, RUST_TEST_THREADS=2)
- cargo test -p lightcraft-ui-egui --lib window_place: 31 passed (the PR's 30 plus my probe, which printed the numbers above; probe not kept).
- cargo fmt --all --check: clean.
Not run: clippy (a cold build of the crate took ~40 min here; the author reports clippy 1.101 clean), reverted-fix test run (the author's), wasm check (desktop-only code), live multi-screen desktop.
