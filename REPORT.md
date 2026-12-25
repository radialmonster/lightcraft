# Report: storytold/lightcraft#2472 (first window larger than a small screen)

Branch: claude/2472-window, one commit
Head: 763f7e41d4cf2a47fa68db932274ec631b452108
Base: cc863a3bbc2bb9f8e79f25f10393299d09614f2d (upstream/main)

Recheck: still open on main. The fix in #2174 (maximize at start) is not on main: there is no `too_large_for_screen` or similar there.

## Root cause
On a first launch nothing is remembered, so the window is built at DEFAULT_SIZE (1600 x 1000, apps/lightcraft/src/prefs.rs:37). eframe clamps that to the largest monitor's full size, not its work area (eframe native/epi_integration.rs, `clamp_size_to_monitor_size`, on by default). main.rs:850 passes `.remembered(opens_as.map(|w| w.size))`, which is None on a first launch. `StartPlace::step` (crates/ui-egui/src/window_place.rs, the `!self.maximize` branch) fits only a window larger than its screen, or one whose remembered size is larger, so a window exactly the screen's size was left alone and ran under the taskbar. `WindowWatch::note` never remembers a window that covers its screen (it reads it as full screen), so the same thing happened at every launch. I looked for a deeper cause: winit has no work-area API, so fitting to a share of the monitor is the tool the code already uses for a remembered oversize window.

## Change
`StartPlace::remembered(None)` now means "built at DEFAULT_SIZE", so a first launch is fitted exactly as a remembered oversize window already was: 90 % of its screen, never below the (lowered if needed) minimum. The fitted size does not cover the screen, so WindowWatch remembers it and the next launch opens at it without clamping. There is no change to main.rs; it already passes None. I added a What's New entry.

## Behaviour checked from the code (no real screen)
- Windows: the window opens at the clamped screen size, then gets InnerSize at 90 % of it. A window that should open maximized takes the separate `maximize` path, which is unchanged. A first launch is never maximized.
- macOS: AppKit keeps the frame within the visible area. A default larger than the screen is now fitted to 90 %, and the `seen.zoomed` guard leaves a zoomed window alone.
- X11: same as Windows. The window manager places the window.
- Wayland: `monitor_size` comes from winit's current_monitor. If the screen is never known, step waits up to 5 s and does nothing, as before. A tiling compositor may ignore the resize.
- Scaled displays: Seen and monitor_size are in logical points. The test covers 1366x768 at 100 %, 1280x720 points (1920x1080 at 150 %) and 1093x614 points (1366x768 at 125 %).
- Several monitors: eframe clamps to the largest monitor, and StartPlace fits to the window's current monitor. On a monitor that fits 1600x1000 the window is left alone (tested).
- Full screen or minimized: step returns nothing, unchanged.
- A size the person chose: `remembered(Some(size))` behaves as before, and the existing tests still pass.

## Dialog Cancel/OK row
Every dialog is already sized to the window's content area (crates/ui-egui/src/dialogs.rs:519 `ctx.content_rect()`, :528-537 `body_max`, from #781). On main, the row is off the screen only when the window itself runs past the screen. That is the same cause, so this change covers it and there is no separate fix.

## Tests
New: `window_place::tests::a_first_launch_on_a_small_screen_is_fitted_within_it`. It uses made-up screens: three small screens get fitted within the screen, a large screen is left as is, and a maximized window is left alone. With the window_place.rs change reverted, it fails with "not fitted on [1366.0, 768.0]: []". With the change it passes. I removed one line of the existing `a_window_clamped_to_its_screen_before_it_shows_is_still_fitted`. It asserted the old behaviour, that nothing is fitted when nothing is remembered, and the new test asserts the opposite.

## Checks run (RUST_TEST_THREADS=2)
- cargo fmt --all --check: ok
- clippy -D warnings, lightcraft-ui-egui --lib: ok
- clippy -D warnings, lightcraft --all-targets: ok
- cargo test -p lightcraft-ui-egui --lib window: 209 passed
- cargo test -p lightcraft --bins: 195 passed
- cargo xtask layers, parity, wasm: ok

Not run: the full ui-egui suite (it runs out of memory here), clippy on ui-egui test targets (known drop_non_drop failure on main), and `cargo xtask ci`. Nothing was tried on a real screen or OS: no Windows taskbar, macOS Dock, X11 or Wayland session, no scaled display and no multi-monitor setup.

## Follow-ups (not fixed)
- crates/ui-egui/src/window_place.rs, the `side` closure in StartPlace::step: the fitted height is never below the window's minimum (560 pt). On 1366x768 at 125 % (614 pt tall), 560 pt plus a title bar is about 590 pt. That is taller than the roughly 582 pt work area above a 40 px taskbar, so the bottom can still sit slightly under the taskbar. Maximizing at start (the #2174 idea) would avoid this.
- Windows places a new window at its default position (top-left offset). Resizing keeps that corner, so with 90 % height and the system's offset, the bottom edge could still meet the taskbar on some setups. Needs a real screen to confirm.

## Draft PR
Title: Fit the first window to a small screen

Body:
On a first launch nothing is remembered, so the window is built at 1600 x 1000. The window framework clamps that to the monitor's full size, so on a 1366 x 768 screen the window covered the whole screen and ran under the taskbar. Nothing fitted it afterwards: the start placement only fitted a window whose remembered size was larger than its screen. A window that covers its screen is also never remembered, so this happened at every launch. Dialogs are sized to the window, so their Cancel/OK row could end up under the taskbar too.

The start placement now treats the default size as the size the window was built with. A first launch on a smaller screen is fitted to 90 % of it, the same way a remembered oversize window already was, and that size is remembered for the next launch. Sizes a person chose, maximized windows and full-screen windows are unchanged.

Tests: a new unit test with made-up screens (1366x768 at 100 %, 1920x1080 at 150 %, 1366x768 at 125 %, a large screen, a maximized window). It fails without the change. I ran fmt, clippy (lightcraft all targets, ui-egui lib), the ui-egui window tests, the lightcraft bin tests, and xtask layers, parity and wasm. I did not run the full ui-egui suite or cargo xtask ci.

Not tried on a real screen: no Windows, macOS, X11 or Wayland desktop, scaled display or multi-monitor setup was available. On 1366x768 at 125 % the window's minimum height may still leave the bottom edge a few points under the taskbar.

Fixes #2472
