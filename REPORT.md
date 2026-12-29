# 6963-w7: first window, read the place only inside an 80-point band on its own width

Branch claude/6963-w7, base a68f243aeae07595f3850203795f83ff19a238ff (claude/6963-w6), head c66355b04f85c23555ca1dc4335e9af3c2b234a5, one commit. No merge of main.

## What changed
- window_place.rs `first_window_room`: the place counts only when 0 <= outer x < screen width AND 0 <= outer top <= 80 pt (`FIRST_WINDOW_TOP_WITHIN` is now 80 points; the quarter rule is gone) AND the minimum height still fits. Otherwise the estimate as at de4277f4a. Doc comment states the accepted bound: a wider screen to the right whose top lies 0 to 80 pt lower still passes and opens shorter by at most that offset.
- tests.rs: the 1366 x 768 maintainer case is unchanged; a place at negative x, at x = screen width and at top 81 now give the estimate. New `a_first_window_on_an_offset_side_screen_keeps_the_estimate`: the review's three offset side screens (1920 x 1080 right of 2560 x 1440 at top offsets 180, 100, 50) keep 1600 x 1000; a 2560 x 1080 screen right of 1920 x 1080 and 50 pt lower opens shorter than its room by at most 50.
- docs/whats-new.md: the rule and, in half a sentence, the offset bound.

## Root cause
egui gives no monitor origin, so a desktop place can't be read as a screen place; w6's quarter gate still misread side screens offset downwards. Per the brief's decision the read is kept only where a wrong guess costs little: inside the screen's own width from the desktop origin (rejects every left screen and every right screen not wider than the first, which covers all three probes) and within 80 pt of the top (bounds what a passing misread can cost). The real cure, the monitor origin and work area from the egui fork, stays a new issue.

Inputs that differ from w6: places with x < 0 or x >= screen width, and tops in (80, screen height / 4], now give the estimate. From de4277f4a: only x in [0, width), top in [0, 80] with room for the minimum: height min(1000, screen height - top - frame - 48).

Neighbours: `first_window_room` has one caller (first_window); plain-text search of the whole repo for first_window_room, FIRST_WINDOW_TOP_WITHIN, TASKBAR_KEPT finds only window_place.rs; no cfg(windows/macos/wasm32) uses; signature unchanged.

## Tests and checks (RUST_TEST_THREADS=2)
- cargo test -p lightcraft-ui-egui --lib window_place (rustc 1.100.1 at run time): 32 passed.
- Same tests with w6's window_place.rs: 2 fail (a_first_window_is_fitted_from_where_it_is, the new offset test).
- Half-right versions, reasoned against the asserts, not run: the 80 band without the x check fails the offset-50 probe (top 76 passes the band); the x check with the quarter kept fails top 81/150 on 1366 x 768; x >= 0 only fails all three probes.
- cargo fmt --all --check: clean.
- cargo +stable clippy -p lightcraft-ui-egui --all-targets -- -D warnings, rustc 1.101.0 (after rustup update stable): clean (first run flagged a manual range check, fixed to contains(); test rerun after: 32 passed).
Not run: live Windows or multi-screen desktop, full ui-egui suite, wasm check (desktop-only code), clippy on the desktop app crate (unchanged).

## Reply for PRRT_kwDOU1ac_M7J8AzQ (all commits)
Fixed. A first window's height is now fitted from where the system put it: egui's outer_rect gives its top and title bar, and it ends 48 points above the screen's bottom for the taskbar. On 1366 x 768 with a 32 pt title bar, 40 pt down, it opens 1350 x 648, resized, never moved. egui gives no screen origin, so the place counts only when its left lies within the screen's width and its top 0 to 80 points down, leaving the minimum height; otherwise the 16 x 80 estimate stands. A wider screen to the right whose top is up to 80 points lower can open shorter by that offset. Not tried on a live Windows desktop.

## Pull request sentence (replaces the w6 one)
"Where the system reports the window's outer bounds, with its left within the screen's width and its top 0 to 80 points down leaving room for the smallest height, the first window's height is fitted from that place and its real frame, so it ends above a 48-point taskbar; otherwise (Wayland, other screens) the 16 x 80 estimate is used as before, and a wider screen to the right whose top is up to 80 points lower can open shorter by that offset." Keep "Bars are not measured."
