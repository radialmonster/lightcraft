# Report 6963-d6 (PR #6963)

Branch claude/6963-d6, head dce747f59ed55fb8405cbda62827c536d102ce96 = claude/6963-d5 (98b56099c) plus one commit. No merge of main. Base of the PR diff: ed3b2c0ff.

## Root cause (finding 1 of report-6963-d5r-review)
StartPlace::step fitted each side to 0.9 of the screen, bounded only by the minimum and the screen. On a first launch that meant a side that already fit grew: on a 2048 x 864 point screen (2560 x 1080 at 125 %) the first window opened 1843 x 778, wider than the 1600 x 1000 default. Deeper look: the fit is the same formula main uses for remembered windows, which is where it came from; only the first-launch path is this PR's, so only that path is bounded (by the size the window was built at, DEFAULT_SIZE).

## What changed
- crates/ui-egui/src/window_place.rs: on a first launch each fitted side is min(0.9 x screen, built size), then at least the minimum, then at most the screen. Remembered sizes keep main's formula exactly.
- Nit 1: the first-launch "covers its screen" test now uses covers() (1.5 point slack), the same rule that never remembers a window covering its screen. A screen half a point off the default (fractional scale) is fitted instead of opening covered at every launch.
- Nit 2: docs/whats-new.md says "smaller than 1600 x 1000 points on either side, or exactly that size" and that each side opens at nine tenths of the screen or its default size, whichever is smaller.
- Doc comments updated.

## Neighbour list
- apps/lightcraft/src/main.rs:849-850, the only caller of StartPlace (remembered(opens_as.map(size))): covered, unchanged.
- prefs::as_remembered (apps/lightcraft/src/prefs.rs:37) builds at DEFAULT_SIZE when nothing is remembered: covered, the cap uses the same size.
- opens_as None also for LIGHTCRAFT_NO_PREFS runs, a ui.json without a window, a rejected window: same path, same result.
- Remembered windows (any finite size, Windows maximize-later): not affected, because the cap applies only when first_launch is set.
- WindowWatch::note / covers() (what is remembered after the fit): covered, relaunch test checks the fitted size is remembered and kept.
- Interface zoom / native_min: covered, test runs at 1, 1.25, 2; where the zoomed minimum is larger than the default the minimum wins, as before.
- Windows maximize path (StartPlace with maximize): not affected, separate branch.
- Wayland / no monitor size: not affected, step returns early.
- Web: not affected, window placement is desktop only.

## Inputs whose result differs from d5 / main
- First launch, screen wider than the default but shorter (2048 x 864): now 1600 x 778 (d5: 1843 x 778; main: 1600 wide, clamped). Intended.
- First launch, taller but narrower (1280 x 1200): now 1152 x 1000 (d5: 1152 x 1080). Intended.
- First launch, screen up to 1.5 points larger than 1600 x 1000 on both sides (1600.5 x 1000.5, also 1600 x 1001): now fitted (d5: left at the default, which covers() then never remembers). Intended by nit 1; this reverses the d5 answer to thread PRRT_kwDOU1ac_M7JKmNT for the 1600 x 1001 case, see Replies.
- Screens more than 1.5 points larger on both sides, and all remembered sizes: unchanged.

## Tests
a_first_launch_on_a_small_screen_is_fitted_within_it (crates/ui-egui/src/window_place/tests.rs) now runs a table of screens at zoom 1, 1.25 and 2: smaller on both sides (1366 x 768, 1280 x 720, 1093 x 614), on one side (1536 x 1100, 1440 x 900), wider but shorter (2048 x 864), taller but narrower (1280 x 1200), exactly the default, half a point larger and smaller, smaller than the minimum (800 x 500), and larger on both (2560 x 1440, 1920 x 1080, default + 2). Relations: within the screen, no larger than the default (or the zoomed minimum), no larger than 0.9 of the screen or the minimum, not below the minimum unless the screen is smaller, a side with room keeps the default, a side the minimum leaves room on no longer covers the screen; larger screens get no command; at zoom 1 the fit is remembered and kept at the next launch.
- cargo test -p lightcraft-ui-egui --lib window_place, RUST_TEST_THREADS=2: 25 passed.
- Reverted to d5's window_place.rs: fails at tests.rs:740 (no larger than the default).
- Half-right variants tried: no cap (fails at :740); cap but strict comparison kept (fails at :733, half-point screen not fitted); cap applied to remembered sizes too (passes: no test pins main's remembered behaviour, on purpose, since capping remembered sizes is the follow-up below, not a regression).

## Checks
- Run: cargo fmt --all --check, clean.
- Run: cargo clippy -p lightcraft-ui-egui --lib -- -D warnings, clean.
- Run: cargo clippy -p lightcraft-ui-egui --lib --tests -- -D warnings -A clippy::drop_non_drop (the known main failure), clean.
- Run: cargo check --target wasm32-unknown-unknown -p lightcraft-ui-egui, passed (only an existing dead-code warning outside window_place). cargo xtask wasm first failed only because the wasm32 target was not installed; after installing it, the single-crate check above ran, not the full xtask wasm.
- Not run: full ui-egui suite (out of memory here), apps/lightcraft tests, cargo xtask ci, a windowed launch on a small screen.

## Replies
REVIEW: On a first launch each side of the fitted window is now no larger than the default it was built at, so a wide but short screen keeps the default width; remembered sizes are fitted as before. The first-launch check now allows the same point and a half as the rule that never remembers a window covering its screen, and What's New states the screens it applies to exactly.
PRRT_kwDOU1ac_M7JKmNT (update, if it is reopened): A screen within a point and a half of the default size (1600 x 1001 included) is now fitted on a first launch, because a default window on it counts as covering the screen and would never be remembered, so it would open that way at every launch; a screen more than that larger keeps the default.

## PR body sentences (final state)
"On a first launch, a screen smaller than 1600 x 1000 points on either side, or within a point and a half of that size, fits the window: each side opens at nine tenths of the screen or at its default size, whichever is smaller, never below the window's minimum. A size the person saved is fitted only when it is larger than the screen, as before."

## Follow-ups
- crates/ui-egui/src/window_place.rs (side closure, remembered path, main's code): a remembered 1700 x 1000 window on a 2048 x 864 screen reopens 1843 wide, wider than it was remembered.
