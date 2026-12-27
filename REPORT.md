Reviewed: dce747f59ed55fb8405cbda62827c536d102ce96
Verdict: CLEAN

PR #6963 (first window fits a small screen, #2472), whole diff ed3b2c0ff..dce747f59 (7 commits): window_place.rs, window_place/tests.rs, docs/whats-new.md.

Neighbour list (made before reading the author's report)
- apps/lightcraft/src/main.rs:849-850, the only StartPlace caller: remembered(opens_as.map(size)), the same opens_as that prefs::as_remembered (prefs.rs:37) builds with, so "None" always means built at DEFAULT_SIZE (no prefs, LIGHTCRAFT_NO_PREFS / in-memory, ui.json without a window, a window rejected by checked()).
- PrefsWriter::tick (prefs.rs ~285-323): nothing is remembered while placing; WindowWatch::note afterwards uses covers() with the same SAME_WITHIN, so the fit and "never remember" boundaries agree: no screen is left both unfitted and unremembered except the one in nit 2.
- Windows maximize-later path (maximize=true): does not read remembered/first_launch, unchanged.
- Remembered sizes (any finite): first_launch false, built None, so the condition and side() reduce to main's exactly.
- StartPlace::new without remembered(): unchanged from main (only tests use it).
- Interface zoom / native_min / min_within: cap is applied before .max(min), so the minimum still wins; commands divided by zoom as before.
- Zoomed, full-screen, minimized, hidden windows, missing monitor size (Wayland): early returns unchanged.
- Multi-monitor where eframe clamps to the largest monitor only: seen larger than screen, fitted as on main, now capped at the default per side.
- Web/wasm: desktop-only path. CLI/MCP/headless snapshot: no StartPlace.
- Relaunch after a failed prefs save / two app instances on one library: next launch is a first launch again and refits to the same size; nothing is lost or overwritten.
Author's list matches; nothing missing with a real scenario.

Regression pass (inputs whose result differs from main)
- Nothing remembered, screen smaller than 1600 x 1000 by more than 1.5 pt on either side, window clamped by eframe: main sends nothing (window covers the screen, never remembered); now fitted to min(0.9 screen, default) per side, at least the minimum, at most the screen. Intended.
- Nothing remembered, window not clamped and larger than the screen (a larger second monitor): main fits each side to 0.9 screen (2048 x 864 -> 1843 x 778); now each side capped at the default (1600 x 778). Intended.
- Nothing remembered, screen within 1.5 pt of 1600 x 1000 (1600 x 1001, 1599.5 x 999.5): main nothing; now 0.9 screen. Intended (otherwise covers() never remembers it); reply to PRRT_kwDOU1ac_M7JKmNT explains why the exact comparison asked for was not taken, and that is true by the code.
- Remembered 1600 x 1000 on a 1600 x 1000 screen: unchanged (left alone), pinned by tests.rs equal-case assertion (answers PRRT_kwDOU1ac_M7JKmNW).
- Every other input (remembered sizes, larger screens, maximize path, zoomed/full screen/minimized): identical to main.

Findings
None.

Nits
1. docs/whats-new.md (new entry, line ~6): "or exactly that size" but the code fits any screen within 1.5 pt of it on both sides (1600 x 1001 too). The author's proposed PR body sentence says it right; use the same "within a point and a half" wording in What's New.
2. window_place.rs:439 (built_too_large): a screen equal to the default on one side and wider by more than 1.5 pt on the other (e.g. 2048 x 1000 points) is neither larger nor covered: the first window opens full height, covers() is false so it IS remembered at 1600 x 1000, and every launch opens with its bottom under the taskbar. Same as main and rare; a per-side "fills that side" test on first launch would cover it. Not a data-loss case.
3. What's New "no longer opens a window that covers the whole screen": with a zoomed interface from an existing ui.json without a window (zoom >= ~1.37 on 1366 x 768) the zoomed minimum equals the screen, so the window still covers it and is never remembered; the "never below the smallest size (900 x 560 points)" clause is in interface points. Wording only.
4. tests.rs:688: the removed "nothing remembered: as before" assertion still holds for new(false) without remembered(); its removal is fine (replaced by the new first-launch test), not a weakening.

Tests
- a_first_launch_on_a_small_screen_is_fitted_within_it asserts relations over a table of screens at zoom 1, 1.25, 2, and relaunch. Half-right variant tried here: exact comparison instead of covers() for the first-launch condition (the CodeRabbit suggestion) -> fails at tests.rs:733. Author reports d5 file fails at :740 (no cap). Capping remembered sizes too passes, but that path is main's and is out of scope (author's follow-up).
- No shared globals; runs at RUST_TEST_THREADS=2.

Follow-ups (out of scope)
- Remembered size wider than its fitted side can grow (author's): window_place.rs side closure, remembered path on main: a remembered 1700 x 1000 on 2048 x 864 reopens 1843 wide.
- First launch on a screen equal to the default on one side only (nit 2).

Checks run
- cargo fmt --all --check: clean.
- cargo test -p lightcraft-ui-egui --lib window_place (RUST_TEST_THREADS=2): 25 passed.
- cargo clippy -p lightcraft-ui-egui --lib --tests -- -D warnings -A clippy::drop_non_drop: clean.
- Variant above (exact comparison): 1 failed as expected; reverted.
- Diff hygiene: no CRLF, no scratch files, no other vendors' names in new lines.
Not run: wasm check (no shared lower-layer code changed; author ran the single-crate wasm check), apps/lightcraft tests, full ui-egui suite (OOM here), cargo xtask ci, any real desktop launch (taskbar/title bar and macOS zoomed-state behaviour unverified).

Root cause
My own cause, found before reading the author's report: with nothing remembered, prefs.rs:37 builds the window at DEFAULT_SIZE (1600 x 1000) without knowing the screen. On a screen no larger than that, eframe clamps it to the whole monitor (taskbar included), and WindowWatch::note (window_place.rs:225, covers()) never remembers a window that covers its screen, so nothing ever corrects it and every launch repeats it. The app first learns its screen when the window is first seen, so StartPlace::step is the earliest place the app itself can choose a size; it already fits remembered sizes larger than the screen there. The PR makes the first launch go through that same rule as a window built at DEFAULT_SIZE (remembered(None) now means built at the default, window_place.rs:402-404, from the same opens_as that prefs.rs:37 builds with), and adds the covering case (covers() with the same SAME_WITHIN the watch uses, so fit and never-remember agree). That removes the cause for the path the issue reports; it is not a retry, wait or caller-side check. Building the window at the right size before it shows would need eframe (our egui fork) to offer a screen-relative size; it clamps to the largest monitor, not the one the window opens on, so the post-show fit would still be needed for multi-monitor setups. Not required here.

The first_launch flag is the one sign of a special case. It has a reason: it marks a size nobody chose (the default) apart from a saved one, and a review thread (PRRT_kwDOU1ac_M7JKmNW) asked that a saved 1600 x 1000 window stay as it is on a 1600 x 1000 screen; tests.rs pins that.

Other routes to the same fault (window covers its screen, is never remembered, reopens that way), probed with a throwaway test at dce747f59 (RUST_TEST_THREADS=2, removed afterwards):
- A saved size within 1.5 pt of this screen on both sides (saved on another monitor or at another scale, or a hand edit; e.g. 1366 x 768, 1920 x 1080, 1600 x 1000 on a screen of that size): step sends nothing, and the watch keeps the saved size while the window covers. The same fault, reached by a saved size; a saved size 2 pt larger is fitted (1229.4 x 691.2). This is what main does, the PR keeps it deliberately at a reviewer's request, and fitting would overwrite the saved size for the other screen, so it is a trade-off, not a symptom fix. Follow-up below.
- A first window the window manager maximizes before the first step (seen.zoomed): no fit, and the watch stores DEFAULT_SIZE as the size it goes back to (window_place.rs:216, unchanged). After un-maximize on a small screen it covers, so the record stays zoomed and the next launch opens maximized (fills the work area, not the reported fault). On a screen exactly the default size a later un-zoomed launch then hits the route above. Same as main.
- Monitor size never reported (screen None): step waits and gives up after PLACE_WITHIN_SECONDS, unchanged from main for every path. Not reached in tests on a real Wayland session (not run).
- A first launch on a screen equal to the default on one side and wider on the other (nit 2 above): the PR's condition misses it, but the window is remembered there, so it doesn't repeat for the covers() reason. Rare scales only.
Conclusion: the fix removes the cause for what the issue reports; the leftover routes are main's behaviour in a deliberate trade-off or rare. Verdict unchanged.

Follow-up (out of scope): A saved size as large as the screen it opens on is never fitted or replaced. window_place.rs:438 (built_too_large, saved-size branch; main's larger-only rule). Scenario: a window saved at 1920 x 1080 on a large monitor, opened on a 1920 x 1080 laptop, opens covering it at every launch until resized by hand. A fix needs a choice between keeping the saved size and a size per screen.

Checks for this section: throwaway probe test with cargo test -p lightcraft-ui-egui --lib window_place (26 passed incl. the probe), then reverted. Not run: any real desktop or Wayland launch.
