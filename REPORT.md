Reviewed: a68f243aeae07595f3850203795f83ff19a238ff
Verdict: NOT CLEAN

Review of #6963, one commit since the w5 review (0353557 -> a68f243), "First window: read the system's place downwards only". Judged against finding 1 of claude/report-6963-w5-review and the maintainer's thread PRRT_kwDOU1ac_M7J8AzQ. FINISH NOW scope.

Neighbour list (mine): first_window_room has one caller, StartPlace::first_window (window_place.rs:550); min_height is native_min(zoom).y, the same minimum the fit clamps to. outer comes from egui's outer_rect (desktop position in points; None on Wayland and headless). No cfg(windows/macos/wasm32) uses; no other users of TASKBAR_KEPT / FIRST_WINDOW_TOP_WITHIN. Remembered sizes are untouched. The egui fork gives monitor_size only, no monitor origin (no other monitor API in apps/ or crates/). Same as the author's.

Regression pass vs de4277f: width now identical everywhere (w5 finding 1 across: settled). Height differs only when outer top is in [0, screen.y/4] and leaves >= the minimum: min(1000, screen.y - top - frame - 48) instead of min(1000, screen.y - 80). On the screen at the desktop origin this is the maintainer's fix (1366 x 768 at top 40 ends at the taskbar; 1920 x 1080 cascaded at 26 with a 39 frame opens 1600 x 967, which is intended: 1000 would reach into a 48 pt taskbar). Above (negative) and below (a whole upper screen down) now keep the estimate: settled.

Finding 1 (NOT CLEAN): a first start on a side screen that is offset vertically (not top-aligned, top lower than the first screen's) opens much shorter than at de4277f and on main.
window_place.rs:390-392. The rule assumes a screen beside the first shares its top; screens arranged with an offset do not. Probe at a68f243 (frame 16 x 39, window cascaded 26 pt below its screen's top, desktop x 2577):
- 1920 x 1080 beside a 2560 x 1440 primary, centred vertically (top at desktop y 180, window y 206): opens 1600 x 787. de4277f and main: 1600 x 1000. Right for that screen: 967.
- same with the second screen 100 pt lower: 867; 50 pt lower: 917 (right: 967).
- 2560 x 1440 offset 300 and 1366 x 768 offset 156: no harm (1000 kept; 768 falls to the min-height gate).
How a person gets there: two monitors in the display settings with the smaller one dragged to the middle or slightly lower than the larger (centred, or roughly aligned by hand), app started for the first time from the taskbar/Start menu on that screen (Windows puts the window on the launch monitor). The shorter first window is then remembered if kept. This is the "first start that opens smaller for no reason" the brief names, in a smaller set of layouts than at w5.
Fix: the cause is that egui gives no monitor origin, so a desktop y cannot be read as a screen y. Root fix: add the monitor's position (and work area where winit has one) to ViewportInfo in the storytold egui fork (winit's MonitorHandle::position) and count the place from the monitor's own top; until then, either keep reading only places that an offset screen can't produce wrongly by much (for example also require 0 <= outer.min.x < screen.x, which rejects every right-hand screen narrower than the primary, including all three cases above, plus a tight band such as top <= 80 pt instead of a quarter), or say plainly in the reply and What's New that an offset side screen can open shorter. Which of these is the maintainer's call; the reply text must match whichever stands.

Reply text check: not true as written. "A first start on a second screen therefore never opens smaller than before, except by what a top-aligned neighbour's place really leaves down" fails for the offset side screens above (787 < 967 < 1000). The doc comment at window_place.rs:381-383 ("A screen beside the first and aligned with its top ... one above or below is not") and the commit message have the same gap: a beside-but-offset screen is neither and is misread. The rest of the reply (1366 x 768 at 40 down opens 1350 x 648; only resized, never moved; Wayland, above, below and too low keep the estimate; across is the estimate) is true of the code.

Root cause
The maintainer's fault (the fit ignores where the window is) is addressed at its cause by reading outer_rect, and w6 correctly drops the across read that w5 misread. But the down read still rests on an assumption, that any screen whose top is not above the desktop origin and within a quarter of its height is top-aligned with the first, which egui's data cannot confirm, so the quarter and min-height gates narrow the misread rather than remove it. The cause is the missing monitor origin; the fix at that place is the fork field above, and anything short of it is a heuristic whose limits the reply and docs must state.

Notes
- a_first_window_on_a_second_screen_is_not_misread only tries top-aligned side screens (y 26), so it cannot see finding 1.
- whats-new "So a 1920 x 1080 screen keeps 1600 x 1000" holds only for a window placed high; "a little less tall for a window the system put lower" covers it, but Windows' usual cascade (967) makes the first clause the exception there.

New issues
- First window fit needs the monitor origin and work area (window_place.rs first_window_room; egui fork ViewportInfo). Main has no misread (no place read at all).
- (author's) Remembered-larger fit ignores the window's place, window_place.rs ~487; main has it too.

Checks run (detached worktree at a68f243, RUST_TEST_THREADS=2, rustc 1.98.1)
- cargo test -p lightcraft-ui-egui --lib window_place: 32 passed (the PR's 31 plus my probe, which printed the numbers above; probe not kept).
- cargo fmt --all --check: clean. No CRLF in the commit.
Not run: clippy (another cold build; the author reports cargo +stable clippy 1.101 -D warnings clean), reverted-fix test run (the author's report covers it), wasm check (desktop-only code), a live multi-screen desktop.
