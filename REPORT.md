Review: claude/2472-window (763f7e41d, one commit on cc863a3bb), Fixes #2472

Verdict: CLEAN

The change: StartPlace::remembered(None) now records DEFAULT_SIZE, so a window built at 1600 x 1000 and clamped by
eframe to a smaller screen is fitted to 90 % of it, as a remembered oversize window already was.

Findings: none.

Which starts change (main.rs:849-850 is the only caller; prefs.rs:37 builds at DEFAULT_SIZE from the same opens_as, so the
two agree):
- First launch, a deleted or unreadable settings file, an invalid remembered size (WindowPlace::checked fails), --memory
  (nothing read): on a screen under 1600 x 1000 points the window is now fitted. A screen that holds the default is left
  as it opened (test covers 2560 x 1440).
- A remembered size: unchanged (Some(size) passes through).
- Maximized: unchanged. On Windows the maximize-later branch returns before the fit; elsewhere seen.zoomed skips it.
- Full screen and minimized: skipped as before. Second windows: StartPlace is used only for the main window.
- Scaled displays: DEFAULT_SIZE and seen.screen are both in system points. The test covers 100 %, 125 % and 150 %.
- Several monitors: a window opening on a monitor smaller than the default was already fitted through larger(size).
  Nothing changes there.
- Jump: the window shows at full-screen size and is resized once at its first placed frame. That is the same one-step
  resize the remembered-oversize path already did, with no move.
- Removed test line (window_place/tests.rs, "nothing remembered: as before"): re-added on the branch, it still passes,
  because StartPlace::new without .remembered() keeps None. It describes a state the app no longer reaches, so it is
  right to go, and the new test covers the first-launch case.

Nits:
1. crates/ui-egui/src/window_place.rs:382/391: new() leaves remembered at None ("not fitted"), but remembered(None) means
   DEFAULT_SIZE, so the two ways of saying "nothing remembered" disagree. Passing the size the window was built with
   from the caller (main.rs:850, opens_as.map_or(DEFAULT_SIZE, |w| w.size), as prefs.rs:37 does) would keep
   remembered(None) meaning "unknown". Either way works today.
2. The PR body doesn't mention the removed assertion. One line saying why it went would help the reviewer.

Draft PR text: matches the diff. Its stated limit (125 % with the 560-point minimum height may sit a few points under
the taskbar) is accurate.

Out of scope:
- Screens just taller than the default still run under the taskbar. larger() compares with the full monitor, not the
  work area (window_place.rs:419). On 1680 x 1050 at 100 % with a 40 px taskbar, a 1000-point window plus its title
  bar is taller than the work area, and it is not fitted.

Checks run (RUST_TEST_THREADS=2):
- cargo fmt --all --check: ok
- clippy -D warnings: lightcraft --all-targets ok; lightcraft-ui-egui --lib ok
- lightcraft bin tests: all pass (195 + 3 x 1)
- ui-egui lib tests filtered to window_place: 25 pass
- Revert check: with main's remembered() line restored, a_first_launch_on_a_small_screen_is_fitted_within_it fails
  ("not fitted").
- The removed assertion, re-added on the branch: passes.
Not run: full ui-egui suite, xtask layers/assets/parity/wasm, a real desktop (Windows, macOS, X11, Wayland, scaled,
multi-monitor).
