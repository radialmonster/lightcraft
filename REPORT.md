Reviewed: 98b56099c7bdd18cf9562a5debcfa5cde8ec6b71
Verdict: NOT CLEAN

Regression pass over the whole diff of #6963 (claude/6963-d5, 6 commits) against its merge base ed3b2c0ff with upstream main. Only code that main already has: StartPlace::remembered and the non-maximize branch of StartPlace::step (crates/ui-egui/src/window_place.rs). Earlier review of the newest commits (report-6963-d5-review) not repeated.

Neighbour list (own, before reading the author's notes): the only caller, apps/lightcraft/src/main.rs:849-850 (StartPlace::new(..).remembered(opens_as.map(|w| w.size))); prefs::as_remembered (prefs.rs:37) builds at DEFAULT_SIZE whenever opens_as is None; opens_as is None on a real first launch, with LIGHTCRAFT_NO_PREFS (tests, scripts, showcase), with a ui.json that has no window, and when WindowPlace::checked rejects the stored size; WindowWatch::note / at_exit (what is remembered after the fit); covers() (a window covering its screen is never remembered); the Windows maximize-later path; interface zoom and native_min; Wayland / no monitor size (screen None: returns early, unchanged).

Inputs whose result differs from main:
1. Nothing remembered (first launch, no-prefs runs, no or rejected window in ui.json) on a screen smaller than 1600 x 1000 points on either side (1366x768, 1280x720, 1536x864 = 1920x1080 at 125 %, 1440x900): main left the eframe-clamped window covering the screen; now fitted to 0.9 of the screen, not below the minimum. Intended (#2472).
2. Nothing remembered on a screen of exactly 1600 x 1000 points: now fitted to 1440 x 900. Intended (doc comment and test).
3. Nothing remembered on a screen larger than the default on both sides (1920x1080, 2560x1440, 1600x1001): unchanged.
4. Something remembered (any finite size, zoomed or not, Windows maximize-later): unchanged; first_launch is false and remembered holds the same Some(size) as main. Non-finite remembered size: unchanged (None, first_launch false).
5. Nothing remembered on a screen wider than the default but shorter (2048x864 = 2560x1080 at 125 %, 1920x900): main kept 1600 wide, clamped to the screen's height; now fitted to 0.9 of the screen on both sides, 1843 x 778: the first window opens wider than the default size. Not intended: finding 1.
6. No-prefs scripted runs of the windowed app on a small virtual screen now get a fitted window instead of the default: follows from 1, no test or script found that depends on the old size.

Findings
1. Low. crates/ui-egui/src/window_place.rs:443 (let side = (screen[i] * FIT_TO_SCREEN).max(min[i]).min(screen[i])). Scenario: first launch on a 2560 x 1080 ultrawide at 125 % (2048 x 864 points). main opened 1600 wide; the branch opens 1843.2 x 777.6 (confirmed with a throwaway test, not committed). The fit only bounds each side by the screen, so a side of the built size that already fit grows to 0.9 of the screen. What's New (docs/whats-new.md:6) says "On a screen no larger than 1600 x 1000 points", which this case contradicts. Root-cause fix: bound each fitted side by the size the window was built at as well (min(built[i], screen[i] * FIT_TO_SCREEN), then the minimum and the screen), at least for a first launch, and add the wide-short screen to a_first_launch_on_a_small_screen_is_fitted_within_it asserting fit <= DEFAULT_SIZE per side. The same formula already applies to remembered windows on main (pre-existing there), so limiting the change to the first-launch path keeps main's behaviour for remembered sizes.

Nits
- window_place.rs:438: the first-launch test uses strict s >= screen while covers() (window_place.rs:83) treats a window within SAME_WITHIN (1.5 points) of its screen as covering it and never remembers it. A screen 0.5 points larger than 1600 x 1000 (fractional scale) would get neither the fit nor a remembered size, so every launch would open covering it. Using screen - SAME_WITHIN would match covers(). Rare.
- docs/whats-new.md:6: "no larger than 1600 x 1000" should read "smaller than 1600 x 1000 on either side, or exactly that size".

Out-of-scope follow-ups
- Remembered window fitted wider than it was remembered: window_place.rs:443 on main; a remembered 1700 x 1000 window on a 2048 x 864 screen reopens 1843 wide.

Checks run: cargo test -p lightcraft-ui-egui --lib window_place at 98b56099c (25 passed, RUST_TEST_THREADS=2); cargo fmt --all --check (clean); git diff --check (clean); commit messages and new prose checked for other vendors' names (none); throwaway probe test for finding 1 (failed as described, then removed).
Not run: clippy, wasm check, the full ui-egui suite, apps/lightcraft tests, a windowed launch on a small screen.
