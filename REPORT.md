# 6963-d10: a first window is fitted only where the system has said nothing

Head: 9fbf13787ad36265aff6082db1bf1771538fba15 (branch claude/6963-d10)
Base: 89ea6a69fdd4eb200f6f58aa77cde3cc923f93df (claude/6963-d9), then a merge of upstream/main d646a0da8f672cd97b7deb21e74e4579ed895307 as its own commit (ac1819ab878cd5b29ac4bfdfef45bcf96f3f01c2), then one fix commit.
Merge conflicts: docs/whats-new.md only (both entries kept, this PR's first). No version numbers involved (no catalog, look or cache change).

## Root cause
Symptoms (review of d9): finding 1, a first launch with a slow first paint decided at the first pass after the show, before an asynchronous window manager answer (X11 ConfigureNotify), and could grow the window back under a panel; finding 2, a size the system gave between the room estimate and the default (a 960 x 1040 tile on 1920 x 1080, 1366 x 712 in a work area on 1366 x 768) was shrunk to the estimate.
Why 1: d9 decided "0.1 s after first seen" with `shown` set at the first step that had a size and a screen (d9 window_place.rs:433), and fitted each side to min(default, room, minimum, seen) (d9 :452).
Why 2: the first step is eframe's hidden pass: eframe builds the window with_visible(false) and calls set_visible(true) only after the first paint (eframe native/wgpu_integration.rs:1874 and :1373 in the pinned fork f911a07); egui's ViewportInfo::visible() reads only minimized/occluded, so PrefsWriter::tick (apps/lightcraft/src/prefs.rs) steps that pass. The clock therefore ran during the first paint, so with a paint of 0.1 s or more the decision was taken at the first pass after the show (finding 1; the review's probe at t = 0.3 decided).
Why 3 (the decision): the code never knew whether the system had answered. It kept no record of the size the window was built at, so at the deciding pass it could not tell a size the system gave from eframe's clamped default, and it mixed the two: the room estimate and the seen size went into one min(). Both findings come from that: when the answer is late it is not there to see (finding 1), and when it is there but larger than the estimate the estimate wins (finding 2). Every earlier round tuned that min() (a threshold, an allowance, the min with the seen size) because the code held no notion of "the system has spoken".
Other symptoms of the same cause: a person who drags the window in the wait was overruled on a side below the default; a compositor that gives a size before the first pass (a Wayland tile at the first configure) had it shrunk to the room. Both gone.
Fix at the cause (crates/ui-egui/src/window_place.rs, StartPlace::first_window): the first step of a first launch only records the built size; the clock starts at the next step (after the first paint and the show); at the first step at least PLACE_AFTER_SECONDS after that, a seen size that differs from the built size on either side (beyond SAME_WITHIN rounding) is the system's or the person's answer and nothing is sent. Only a window still at the built size is fitted to min(default, screen - kept), then max(minimum), then min(screen). The `.min(size[i])` and its ordering with the minimum for a tile are gone; the saved-size rule is unchanged and was only moved out of the shared `if`, its resize commands now built by the same small `fitted` helper.
One guard stays, and why: when the fit would be larger than the built size on a side, nothing is sent. In the brief's model that never happens (the built size is eframe's clamped default, never smaller than the fit), but the first pass does not always see that default: a compositor can configure the window before the first pass, and eframe clamps to the largest monitor, which we cannot compute from the window's own screen, so the "built = clamped default" check could not replace it. Without the guard a tile seen at the first pass would be grown to 1600 across (test fails, see below).
Simpler design considered: decide at a fixed time after the first pass (d9). It cannot tell an answer from the default and counts from a pass before the show, which is the cause.

Asked by the brief:
- The system answers with exactly the built size (Windows, a manager that does not constrain): nothing to tell apart; it is fitted, as intended.
- Maximized by then: nothing (zoomed). Full screen or minimized by then: every pass returns early until the 5 s limit, nothing sent.
- No second step comes: nothing is decided or sent; the window stays at its built size, as on main. In practice the step asks for a repaint every 100 ms while placing (waits()), so the passes come.
- The system answers after the decision: the app has sent one InnerSize (smaller than built) at most; the system's later configure applies after it, and its own size is then what the window has and what is remembered. A manager that re-imposes its constraint wins; one that honours client requests keeps our fit.
- A first pass without a screen size (some Wayland compositors): no record, and no placement while no screen is known, as on main. If a screen size appears only after the show, that pass is recorded as built and its size can be fitted only if it does not change; it is never grown (guard).

## Neighbour list
- apps/lightcraft/src/main.rs:849, the only StartPlace caller: maximize_after is true only with a remembered zoomed window, so a first launch always takes first_window. Covered, API unchanged.
- apps/lightcraft/src/prefs.rs tick: steps every visible pass, idle on hidden ones, repaint every 100 ms while placing, WindowWatch::note skipped while placing. Not affected.
- Maximize-later path (Windows, remembered zoomed): still counts PLACE_AFTER_SECONDS from the first step, so it can ask Maximized right after the show; it checks at 0.6 s and retries once, and Windows maximizes synchronously, so the same early clock does not lose an answer there. Not changed (outside the two findings); noted as a follow-up below.
- Saved size: main's rule, decided at the first pass; code only moved, same conditions and commands (tests a_saved_size_is_fitted_only_when_larger_than_its_screen, a_window_clamped_to_its_screen_before_it_shows_is_still_fitted, a_window_on_a_screen_smaller_than_its_minimum_fits_within_the_screen pass unchanged).
- Interface zoom and min_within: unchanged; a zoomed minimum larger than the default (zoom 2) now sends nothing on a first launch (guard), as main and d9.
- WindowWatch, remembering after placement (launches_settle): unchanged and passing.
- cfg(windows), cfg(target_os = "macos"), cfg(target_arch = "wasm32"): whole-repository text search for StartPlace, PLACE_AFTER_SECONDS, first_window, window_place: only window_place.rs, its tests, main.rs and prefs.rs; no cfg-gated uses. first_window is private and new; no signature of a public item changed. ui-egui checked for wasm.
- Undo/redo, photo switch, copy/paste, sync, presets, CLI, control channel, MCP, GPU, caches, catalog: not affected (start-up window placement only, no document state).

## Changed
- crates/ui-egui/src/window_place.rs: `built` field; StartPlace::first_window (record, wait from the show, answer stands, fit otherwise); `fitted` helper shared with the saved-size rule; d9's first-launch branch, `.min(size[i])` and their comments removed; PLACE_AFTER_SECONDS doc.
- crates/ui-egui/src/window_place/tests.rs: first_window_given now models pass 1 (built, hidden), a pass at 0.3 s (slow first paint, shown, decides nothing) and the deciding pass; new a_first_window_the_system_sized_is_left_as_it_is (13 sizes at zoom 1 and 1.5, including 960 x 1040 and 960 x 1000 on 1920 x 1080, 1366 x 712 on 1366 x 768, 1680 x 1010 on 1680 x 1050, a width-only 1700 x 1000 on 2048 x 1000, plus a tile already seen at the first pass); new a_first_window_is_decided_a_while_after_it_shows (pass 1 at 0, built at 0.3 and 0.38 decide nothing, pass at 0.4 decides by its size: 1366 x 712 nothing, built size 1350 x 688); the 1920 x 1080 and maximized cases step through the three passes, plus a desktop that maximizes after pass 1. The table of 48 screens x 2 zooms (system shows the built size) is unchanged in its relations; d9's never-grown test is replaced by the sized test.
- docs/whats-new.md: the entry describes this rule.

## Tests and failures without the change
Each run with the new tests, each FAILS:
- d9's window_place.rs (revert): 3 tests fail (tests.rs:707 decided at the show; tests.rs:772).
- A, clock from the first pass (d9's timing, new rule): 3 fail (tests.rs:707, :770).
- B, no built-size check, d9's `.min(size[i])` kept: 2 fail (tests.rs:745 tile shrunk; :773).
- C, no grow guard: 1 fails (tests.rs:753, the tile seen at the first pass grown).
- D, built size compared on height only: 1 fails (tests.rs:747, the 1700 x 1000 width-only case; it passed before that case was added, so it was added).
- E, slack in the wait (half of it): 1 fails (tests.rs:773, after the 0.35 step was moved to 0.38; at 0.35 float rounding hid it).

## Regression pass (this commit; inputs whose result differs)
Against d9: (1) every first launch decides at the first pass at least 0.1 s after the pass that follows eframe's hidden pass (about 0.1 s after the show, plus up to one 100 ms repaint), instead of 0.1 s after the hidden pass; (2) a size seen at the deciding pass that differs from the built size: nothing sent (d9 shrank to min(room, seen): 960 x 1040 -> 960 x 1000, 1366 x 712 -> 1350 x 688, 1680 x 1010 -> 1600 x 970); (3) a fit larger than the built size on a side: nothing (d9 shrank the other side); (4) the built size seen: the same fit as d9; (5) saved sizes and the maximize path: identical. Ordinary cases checked: 1920 x 1080, 2560 x 1440 and 1638 x 1080 at the default send nothing; the 16-screen table gives the same sizes; a size just inside SAME_WITHIN (1.5 points) of the built size counts as the built size and is fitted, just outside counts as an answer.
Against main: only first launches differ, and only when the window is still at its built size at the deciding pass and the fit is smaller on a side and larger on none.
Outside reader's pass: no disk, lock, message or background job; the wait is bounded by the existing 5 s limit and the 100 ms repaint already requested while placing; tests use synthetic clocks; no shared state between tests.

## Checks
Run (RUST_TEST_THREADS=2):
- cargo fmt --all --check: clean.
- cargo test -p lightcraft-ui-egui --lib window_place: 28 passed.
- cargo test -p lightcraft (the desktop app): 199 passed plus three single-test targets, no failures.
- cargo clippy -p lightcraft-ui-egui -p lightcraft --lib --bins --tests -- -D warnings -A clippy::drop_non_drop: clean (the allow is for drop_non_drop in untouched ui-egui test files, as on main and in d9).
- cargo check --target wasm32-unknown-unknown -p lightcraft-ui-egui: passes (warnings only in untouched files; none in window_place).
- The revert and five half-right runs above.
Not run: the full ui-egui suite (runs out of memory here), cargo xtask ci, layers and parity (no dependency or command change), any real desktop launch on Windows, macOS or Linux; the platform timing (X11 asynchronous configure, Wayland first configure) comes from the code order and protocol documentation, not observed.

## Follow-ups
- Maximize-later path (window_place.rs:464): also counts its 0.1 s from eframe's hidden pass; harmless on Windows (synchronous maximize, checked at 0.6 s and retried), but it could start from the show like the first launch.
- A saved size as large as its screen is never fitted (main's saved-size rule, window_place.rs:451); unchanged by this pull request.

## Thread and review replies
PRRT_kwDOU1ac_M7JQZA9: True, and fixed. A first launch on 2048 x 1000 now opens at 1600 x 920, and every first window is fitted when either side lacks the room for the frame and bars (80 points down, 16 across), not only when it is larger than or covers the screen; the remembered-size rule is kept separate and unchanged. The windowing layer gives no work-area bounds, so the app uses the one measurement it has: a moment after the window shows, a size the system gave it (kept clear of a dock or panels, a tile, maximized) is left as it is, and only a window still at the size it was built at is fitted to the estimate.
REVIEW: Both findings fixed at one cause, that the code could not tell the system's size from the built one: the first pass now only records the built size, the wait runs from the show, a size other than the built one stands, and only a window still at the built size is fitted; tests for the slow first paint (0.3 s) and for 960 x 1040 on 1920 x 1080 and 1366 x 712 on 1366 x 768 fail without it.

## PR title
Fit the first window within the room its screen leaves

## PR body
Fixes #2472

On a first launch the window is built at its default size, 1600 x 1000 points, before the app knows the screen. On a smaller screen it was clamped to the whole screen, taskbar included, and a window that covers its screen is never remembered, so every launch opened that way. A screen only a little taller than the default (1280 x 1024, 1680 x 1050) kept the full height, with the title bar and taskbar pushing the bottom of the window off the screen.

The app now works out the room a screen leaves: the screen less 80 points down for the title bar and the taskbar, top bar or menu bar (a taskbar is commonly 40 to 48 points and a title bar about 30), and 16 points across for the frame. That room is an estimate, and it is used only where the system has said nothing about the window's size. The first frame is drawn while the window is still hidden, so it only notes the size the window was built at. A moment after the window shows, if the system has given it another size (kept it clear of a dock or panels, put it in a tile, maximized it) or the person has resized it, that size stays and nothing is sent. A window still at the size it was built at has each side set to the default or the room, whichever is smaller, never below its minimum size unless the screen is smaller than that. Some results at the interface's normal size:
- 1366 x 768: 1350 x 688
- 1280 x 1024: 1264 x 944
- 1440 x 900: 1424 x 820
- 1680 x 1050: 1600 x 970
- 2048 x 1000: 1600 x 920
- 1600 x 2560 (portrait): 1584 x 1000
- 1920 x 1080: left at 1600 x 1000

The size it opens at is then remembered like any other, and later launches open at it without refitting.

A size the person saved keeps its rule from before: it is fitted to nine tenths of the screen only when it is larger than the screen it opens on.

Bars and frames are not measured beyond the size the system gives the window. A taller taskbar that the system does not keep the window clear of can still cover the bottom of the window, and on a very small screen or at a large display scale the minimum size can be taller than the room left. On a screen too small for the default, the window shows at its built size for a moment (about a tenth of a second) before it shrinks. A system that resizes the window later than that still has the last word, since the app sends at most one resize.

Tests: a first launch on 16 screens at display scales 1, 1.25 and 1.5 and interface zoom 1 and 1.5, with a title bar and taskbar modelled in the test: the window and its bars fit the screen wherever the minimum allows, it is never larger than the default, a larger screen never gives a smaller window, 1920 x 1080 is left alone, and three launches in a row settle on one size. A window the system or the person sized (work areas, tiles, a tile already given before the first frame, a wider drag) is left exactly as it is; the hidden first frame and a slow first paint decide nothing, and the decision is taken a moment after the window shows, by the size it has then. A saved size is checked on the same screens.
