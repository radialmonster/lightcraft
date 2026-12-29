# 6963-w5: fit the first window from where it is

Branch claude/6963-w5, base (PR head) de4277f4ac0a1cc38a0692960e1656f6b8107650, head 0353557a7f85be9af97390056de009d546453ef4, one commit. No merge of main.

## Finding confirmed
Thread PRRT_kwDOU1ac_M7J8AzQ holds. At de4277f the fit (window_place.rs:517) is `DEFAULT.min(screen - FIRST_WINDOW_KEPT)`, from the screen's size alone. With the reviewer's numbers (1366 x 768, 48 pt taskbar, 32 pt title bar, outer top 40 pt down) it asks for 688 pt of client height, so the outer bottom is at 40 + 32 + 688 = 760, 40 pt into the taskbar. The new test fails at de4277f's logic (tests.rs:839, the outer-bottom check).

## Root cause
- Symptom: a first window the system places below the screen's top still overlaps the taskbar after the fit.
- Why: the fit's room is screen minus a fixed 16 x 80 estimate, which assumes the window's outer top is at the screen's top and its frame is the estimated one (window_place.rs:517).
- Why: the placement never sees where the window is. egui reports `ViewportInfo::outer_rect` (egui-winit lib.rs update_viewport_info: outer position and outer size), but `Seen::of` (window_place.rs:120-130) dropped it, so `Seen` held only the inner size and the screen size.
- The decision in code: `Seen` carried no outer bounds, so `first_window` had to guess the window's place and frame.
- Other symptoms of the same cause, fixed here too: a window placed right of the screen's left edge could run past the right edge by its x offset; a title bar taller than the 32 pt the estimate assumes (e.g. 37) overlapped by the difference even at the origin. Both covered by the test (frames 16 x 32 and 2 x 37).
- Earlier rounds of this PR were all about guessing what the system already decided (sizes it gave, compositor sizes, timing). This round follows the same line: measure what the system reports and estimate only where it reports nothing.
- What stays an estimate, and why it can't be removed here: egui reports neither the screen's origin on the desktop nor the work area (ViewportInfo has monitor_size only). So the taskbar is still 48 pt (DESKTOP_BARS_KEPT), and the outer position is read as relative to the screen only while it lies inside [0, screen size) on both axes, the screen at the desktop origin, where Windows and macOS put a first window. A negative position or one past the screen's size (second screen) keeps today's estimate.

## What changed
- window_place.rs: `Seen` gains `outer: Option<egui::Rect>` (outer top-left and size in system points; `None` on Wayland), filled by `Seen::of` from `outer_rect`. New `first_window_room(outer, size, screen)`: with a usable outer rect, room = screen - outer position - measured frame (outer - inner) - DESKTOP_BARS_KEPT (0 across, 48 down); otherwise the old screen - FIRST_WINDOW_KEPT. `first_window` takes `&Seen` and uses that room; everything else (compositor-size check, never larger, min, within screen) unchanged. The window is only resized, never moved, as before, so its title bar stays where the system put it; a room below the minimum keeps the minimum.
- tests.rs: new `a_first_window_is_fitted_from_where_it_is` (1366 x 768, 48 pt taskbar, frames 16 x 32 and 2 x 37, outer at origin, 40/40 and 8/120: outer bottom at the taskbar within 1.5 pt, right edge on screen, never above the built size or below min; no position = old estimate; at origin = old estimate for 16 x 32; negative x, negative y, past width, past height = old estimate; placed at 400 keeps the minimum height; 1920 x 1080 keeps 1600 x 1000 at origin and gives 1080-48-32-26 at y 26). `the_window_is_seen_in_the_systems_points` now also checks `outer` is read and scaled by the interface zoom, negative x kept.
- docs/whats-new.md: the first-window entry now says the fit uses the window's place and frame where the system reports them; "Bars and frames are not measured" became "Bars are not measured".

## Neighbour list
- apps/lightcraft/src/prefs.rs:292 (only `Seen::of` caller) and :304 (`step`): covered, unchanged calls; `outer` comes with `Seen::of`.
- `WindowWatch::note` (remembering sizes): not affected, does not read `outer`.
- StartPlace maximize path and remembered-larger fit (window_place.rs ~483): not affected by this change; the latter has the same screen-only fit, see New issues.
- apps/lightcraft/src/tests.rs:1556 `Seen { .., ..Default }`: compiles, not affected.
- crates/ui-egui/src/headless.rs:157 sets outer_rect: headless never runs StartPlace; not affected.
- cfg(windows)/cfg(target_os = "macos")/wasm32: plain-text search for `Seen`, `first_window`, `outer` in apps/ and crates/ui-egui finds no platform-gated use. Wayland: outer None, estimate as before. X11/Windows/macOS: outer reported.
- Undo, sync, presets, CLI, MCP, control channel: not involved (window placement only at launch).

## Inputs whose result differs from de4277f
Only first launches still at the built size where the system reports an outer rect inside [0, screen): the fit now uses the real place and frame instead of 16 x 80. At the origin with a 16 x 32 frame the result is identical. A window placed lower or further right gets smaller (that's the finding); a window with a thinner frame than estimated (e.g. 2 pt across) gets up to 14 pt wider than before, still within the screen. A 1920 x 1080 screen with the window placed 26 pt down now opens 974 tall instead of 1000, which before overlapped the taskbar by 26 pt.

## Tests
- `cargo test -p lightcraft-ui-egui --lib window_place` (RUST_TEST_THREADS=2, rustc 1.98): 30 passed.
- Fix reverted (room always the old estimate, test kept): new test fails at tests.rs:839 (outer bottom past the taskbar).
- Half-right H1 (subtract the position but keep the estimated frame: screen - pos - 16 x 80): fails at tests.rs:839 (frame 2 x 37).
- Half-right H3 (no fallback for negative / past-the-screen positions): fails at tests.rs:847 ([-1300, 40]).
- Half-right "down only" (across stays the estimate): not run; the right-edge assert (tests.rs:840) at [40, 40] with frame 16 checks it (40 + 16 + 1350 > 1366).
- fmt --all --check: clean.
- cargo +stable clippy -p lightcraft-ui-egui -p lightcraft --all-targets -- -D warnings with rustc 1.101.0 (after rustup update stable): exit 0, only Cargo's workspace-manifest warnings. What's New edited after the test runs (Markdown only).

## Not run
Real Windows desktop (none available; the fix is unverified on a live Windows desktop, as the thread says of the finding), full ui-egui suite (memory), wasm check (wasm target not installed here; the change uses only egui::Rect, no platform API).

## Reply
PRRT_kwDOU1ac_M7J8AzQ: Fixed. The placement now reads the window's outer bounds (egui's outer_rect) and fits the first window from its outer top-left corner with its measured frame, ending at the 48-point taskbar and the screen's right edge; the window is only resized, never moved, so its title bar stays where the system put it. egui reports no work area or screen origin, so the taskbar stays an estimate and a position outside the screen at the desktop origin (negative, or a second screen), or no position (Wayland), keeps the previous estimate; the compositor-size check is unchanged. A new test covers 1366 x 768 with a 48 pt taskbar and 32 pt frame at an outer top of 40, at the origin, with no position, and on other screens. Not tried on a live Windows desktop.

## Pull request text
Add to the body: "Where the system reports the window's outer bounds, the first window is fitted from where it is (its outer top-left corner and real frame) so that it ends above a 48-point taskbar and within the screen's right edge; without them (Wayland, a screen not at the desktop origin) the 16 x 80 estimate is used as before." Replace any sentence saying bars and frames are not measured with "Bars are not measured." What's New: changed in the commit (see above).

## New issues
- Remembered-larger fit ignores the window's place too: window_place.rs (`side = screen * FIT_TO_SCREEN`, ~line 483; main has it at window_place.rs:422). Steps: remember 2400 x 1400, relaunch on 1366 x 768 with the system placing the window 300 pt down. Result: 1229 x 691 inner, bottom past the screen. Expected: fits from where it is. Main has it too.
- egui exposes no monitor origin or work area (ViewportInfo has monitor_size only), so on a second screen whose origin is right of the first and whose width exceeds the window's x, the position is misread as relative to that screen and the first window is made narrower than needed. Expected: fit against the monitor's own rectangle; needs egui to report the monitor position / work area. Not on main (new with this rule).
