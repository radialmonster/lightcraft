# 6963-w6: first window, read the place downwards only

Branch claude/6963-w6, base 0353557a7f85be9af97390056de009d546453ef4 (claude/6963-w5), head a68f243aeae07595f3850203795f83ff19a238ff, one commit. No merge of main.

## What changed
- window_place.rs `first_window_room`: across always uses the screen-only estimate (as at de4277f4a); the w5 right-edge part is removed (`DESKTOP_BARS_KEPT` became `TASKBAR_KEPT = 48`). Down, the outer top and measured frame count only when the place is at or below 0, within the top quarter of the screen (`FIRST_WINDOW_TOP_WITHIN = 0.25`), and leaves at least the minimum height (`native_min(zoom).y`, now passed in). In every other case the estimate is used. Doc comments say exactly this.
- One deviation from the brief, needed for the brief's own "never smaller" rule: the min-height gate alone still misreads a tall screen below. 3840 x 2160 at 150 % (2560 x 1440 pt) under 1920 x 1080 puts the window at y 746, leaving 607 (>= 560), so it would open 607 tall instead of 1000. At 100 % (y 1106) it would leave 967 instead of 1000. A screen below starts a whole upper screen down. So a place lower than a quarter of the screen is treated as another screen's. A false accept would need an upper screen shorter than a quarter of the lower one (for example under 540 pt above a 4K panel at 100 %).
- tests.rs: `a_first_window_is_fitted_from_where_it_is` now asserts that across is the estimate. It keeps the maintainer's 1366 x 768 case: a 48 pt taskbar, frames 16 x 32 and 2 x 37, outer tops 0, 26 and 40 all end at the taskbar. Negative x still counts down. Negative y, a place too low for the minimum (150), a place below the top quarter (400) and a place past the screen all give the estimate. The 1920 x 1080 cases are kept. New `a_first_window_on_a_second_screen_is_not_misread` checks 2560 x 1440, 3840 x 2160 and 1366 x 768 at 100, 150 and 200 % to the right of, left of, above and below a 1920 x 1080 screen with a 16 x 39 frame. Beside: the width equals the estimate, and the height is never below min(estimate, what the top-aligned place leaves) and never above the estimate. Above and below: exactly the estimate.
- docs/whats-new.md: the entry now says across keeps 16 pt. Down, the system's place counts only near the top of the screen with room for the smallest height. A screen above or below the first keeps the estimate.

## Root cause
w5 found the right cause for the maintainer's thread: the fit ignored where the window is. But it read a desktop position as if it were screen-relative, gated only by "smaller than this screen's size". On a wider screen to the right (x 1946 < 2560) or a taller one below (y 1106 < 1440), that gate is true for a place on the second screen. The decision in code was trusting `outer.min` on both axes with no way to tell screens apart (egui gives no monitor origin). Across, the maintainer never asked for it, and a right-hand screen always starts at x >= the first one's width, so it is dropped. Down, a top-aligned neighbour shares the first screen's top, so the place is right there. Only above (negative) and below (y at least one upper screen down) can be misread, and the quarter and min-height gates reject both. The real cure (monitor origin and work area from the egui fork) is a new issue, as the review says.

## Inputs whose result differs
- From de4277f4a: only first launches at the built size with an outer rect whose top is in [0, screen.y/4] and leaves >= min height. There the height is min(1000, screen.y - top - frame - 48) instead of min(1000, screen.y - 80). Across is identical everywhere. The height can be up to 32 pt taller than at de4277f only when top + frame < 32 (a frameless window at the origin), and it still ends 48 pt above the bottom.
- From w5: across is back to the estimate, and a place below a quarter of the screen or leaving < min now gives the estimate (w5 gave min height or a misread).

## Neighbour list
- `first_window_room` has one caller (window_place.rs first_window); `Seen`/`Seen::of` unchanged. A plain-text search of apps/ and crates/ for `first_window_room`, `DESKTOP_BARS_KEPT`, `TASKBAR_KEPT` and `FIRST_WINDOW_TOP_WITHIN` finds only window_place.rs. No cfg(windows)/macos/wasm32 uses. Wayland: outer None, estimate. Remembered-larger fit: not affected (follow-up below). Headless (headless.rs outer_rect): never runs StartPlace.

## Tests (RUST_TEST_THREADS=2, rustc 1.98.1)
- cargo test -p lightcraft-ui-egui --lib window_place: 31 passed.
- w5's window_place.rs with the new tests: both tests fail ("across is the estimate" at [0,0] 2x37; "narrower than estimated" for 2560 x 1440 at [1937, 26]).
- Half-right, without the top-quarter gate (the brief's rule alone): fails for 3840 x 2160 at [17, 1106].
- Half-right, without the min-height gate: fails at [0, 150] on 1366 x 768.
- fmt --all --check: clean.
- cargo +stable clippy -p lightcraft-ui-egui --all-targets -- -D warnings, rustc 1.101.0 (after rustup update stable): exit 0, only Cargo's workspace-manifest warnings.
Not run: a live Windows or multi-screen desktop, the full ui-egui suite (memory), the wasm check (desktop-only code, egui types only), clippy on the desktop app crate (its code is unchanged in this commit).

## Reply for PRRT_kwDOU1ac_M7J8AzQ (both commits)
Fixed. The first window's height is now fitted from where the system put it: egui's outer_rect gives the outer top and the real title bar, and the window ends 48 points above the screen's bottom for the taskbar. On 1366 x 768 with a 32 pt title bar and an outer top 40 pt down, it opens 1350 x 648 instead of running 40 pt into the taskbar. The window is only resized, never moved. egui reports neither the screen's origin on the desktop nor the work area. So the place counts only downwards, only when it is in the top quarter of the screen, and only when it leaves at least the window's minimum height. That holds on the screen at the desktop's origin and on a screen beside it aligned with its top. In every other case the previous estimate stands: no place reported (Wayland), a screen above (negative) or below the first, or a place too low. Across, the estimate (16 pt for the frame) is kept, so a second screen to the right is never misread. A first start on a second screen therefore never opens smaller than before, except by what a top-aligned neighbour's place really leaves down. Tests cover the 1366 x 768 case and 2560 x 1440, 3840 x 2160 and 1366 x 768 screens at 100/150/200 % beside, above and below 1920 x 1080. Not tried on a live Windows desktop.

## Pull request sentence (replaces the w5 one)
"Where the system reports the window's outer bounds and its top lies in the top quarter of the screen, leaving room for the smallest height, the first window's height is fitted from that place and its real frame, so it ends above a 48-point taskbar. Across, and otherwise (Wayland, a second screen above or below), the 16 x 80 estimate is used as before." Keep "Bars are not measured."

## New issues
- First window fit doesn't know the screen's origin or work area (window_place.rs first_window_room). The quarter and min-height gates are heuristics. Fit against the monitor's rectangle and work area once the storytold egui fork's ViewportInfo reports the monitor position. Main has no misread (screen-only estimate).
- Remembered-larger fit ignores the window's place (window_place.rs ~487, `side = screen * FIT_TO_SCREEN`; main window_place.rs:422). Main has it too.
- A screen beside the first, aligned at the bottom and shorter (for example 1366 x 768 right of 1920 x 1080, y 338): the place lies past the top quarter and the estimate is used, so it can still overlap the taskbar there by the cascade offset, as at de4277f.
