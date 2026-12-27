Reviewed: 997e4c795043b2c310a04b7d5d2b0b7408d12b2b
Verdict: NOT CLEAN

Review of pull request #6963 (claude/6963-d7) as a whole, against merge base ed3b2c0ff95b4599bfe36e74b00b2ce11476bda2.

Neighbour list (mine, made before reading the author's report)
- apps/lightcraft/src/main.rs:849-850: the only StartPlace caller. It always calls remembered(opens_as.map(size)), so first_launch is exactly "built at DEFAULT_SIZE".
- apps/lightcraft/src/prefs.rs:37 (as_remembered): builds with DEFAULT_SIZE when opens_as is None. That includes settings whose window fails WindowPlace::checked (a hand edit, another version), so treating those as a first launch matches the window that was built.
- WindowWatch::note / covers (window_place.rs:83, :222): the fitted size is remembered. It never covers the screen once a reaching side has been cut to 9/10.
- PrefsWriter::tick: the size is not remembered while placing.
- The maximize-after path (Windows, remembered zoomed): unchanged.
- A first launch built maximized, or reported zoomed: no command, as on main.
- Interface zoom: the commands are divided by zoom, and the minimum is native_min(zoom).
- A screen smaller than the minimum: min_within lowers the minimum first.
- No screen size (some Wayland hosts): waits, then times out, as on main.
- A hidden window: idle and out_of_time, unchanged.
- The window frame and desktop bars (Windows native title bar outside the inner size, taskbar): not reported by Seen. ViewportInfo has outer_rect, which Seen does not carry.
- Web/wasm: not built there (desktop only).
The author's list matches mine except for the frame/taskbar row, which is the finding below.

Regression pass (whole diff vs main, inputs whose result differs)
- First launch, screen at least 1601.5 x 1001.5 points: no command, same as main.
- First launch, one side of the screen within 1.5 points of the default or smaller (eframe has clamped the window): main sent nothing. Now that side is set to 9/10 of the screen and the other side stays at the default (or the minimum). Intended by #2472.
- First launch where the seen size is larger than the screen (not clamped): main fitted both sides to 9/10. Now only the sides that reach are fitted. Intended (the d6 review of "wider than the default").
- First launch on a screen below the minimum: main lowered the minimum only when the window was larger than the screen. Now it does so whenever a side reaches. Intended.
- First launch with zoomed or maximized: no change.
- Remembered size (any): the condition is the same as main (larger(size) || remembered larger). No difference.
- Invalid remembered size in the settings: now first launch (fit per side). Main: no fit unless the window was larger than the screen. This matches the window that was built, so it is fine.
- Maximize-after path: no change.

Findings

1. Medium. A first window on a screen just taller (or wider) than the default still reaches under the taskbar. On 1280 x 1024 the change now resizes the window and keeps that height. This is the root of thread PRRT_kwDOU1ac_M7JQZA9, settled only for "exactly 1000".
   Where: crates/ui-egui/src/window_place.rs:443 (`reaches`: built[i] >= screen[i] - SAME_WITHIN) and :447 (a side that doesn't reach keeps built[i]).
   Scenario (probe run on the head, StartPlace::new(false).remembered(None), seen clamped as eframe does):
   - 1280 x 1024 (a common 5:4 monitor at 100 %): the command is InnerSize 1152 x 1000. The height is kept at 1000 because 1000 < 1022.5. On Windows the native title bar (about 31 points) sits outside the inner size, so the outer window is about 1031 points tall on a 1024 screen whose work area is about 976 above the taskbar. The bottom 50 or so points (the filmstrip/status row) are behind the taskbar. It is remembered (covers() is false), so this repeats at every launch.
   - 1680 x 1050 and 2560 x 1600 at 150 % (1706.7 x 1066.7) give no command at all. Same overlap, same as main.
   The thread said "a full-height client area can still overlap the work area after the taskbar and frame are accounted for". The fix moved the threshold from "covers" to "within 1.5 points", which is pixel rounding, not frame or taskbar room. One point past the tested boundary (a 1002-point-tall screen) the reported fault is back. The 1280 x 1024 case is new behaviour: main left that window alone. The PR now acts on it, fits the width, and keeps a height that doesn't fit, while its title says the window is fitted within a small screen. The reply line "the nine-tenths margin stays" is true only for a side within 1.5 points. A side 2 to 80 points short of the screen gets no margin at all.
   Root-cause fix at that place: decide "reaches" by the room the window needs along that side, not by pixel slack. The frame is measurable: egui's ViewportInfo reports outer_rect next to inner_rect, so carry the outer size (or the frame thickness) in Seen. A side reaches when built[i] + frame[i] > screen[i] - kept[i], where kept[i] is a named allowance for the desktop's bars along that side (as SCREEN_KEPT_DOWN already does for the zoom check, line 43). Across, it can stay small, so the d7 concern that a 1638-point-wide screen shrinks a 1600 window does not come back.
   Test: add 1280 x 1024, 1680 x 1050 and 1706.7 x 1066.7 to the first-launch table with a frame in Seen, and assert that outer height plus allowance fits the screen. The current test computes `reaches` with the same 1.5 formula as the code (tests.rs:718). It mirrors the implementation, so it cannot catch this.

Root cause
- Cause of #2472, found before reading the author's: the first window is built at a fixed 1600 x 1000 inner size. Nothing compares the window's outer extent (inner size plus frame) with the room the screen leaves beside the desktop's bars. eframe only clamps the inner size to the monitor's full size.
- d7 removes one layer of that: the shared condition is split into a first-launch rule per side and the saved-size rule (main's own). That split is right, and it does fix 2048 x 1000 and portrait screens.
- It does not remove the cause. The per-side test still uses SAME_WITHIN (1.5 points, a rounding tolerance) as its notion of "reaching", so the frame and bars are still left out. Probe by another input: 1280 x 1024 gives 1152 x 1000 (fitted across, kept down, under the taskbar). This resembles the earlier rounds: each moved the boundary to the case the last review named (larger, then covers, then within 1.5 per side).
- So this is a symptom fix for the thread: NOT CLEAN. The fix is at window_place.rs:443, as in finding 1.
- Saved-size branch: identical to main, nothing new.

Nits
- window_place.rs:443: the `size[i] > screen[i] + SAME_WITHIN` disjunct is never exercised. The test always feeds a clamped size, so dropping it passes every test.
- whats-new.md: "no larger than 1600 x 1000 points on one side or both (to within a point and a half)" is accurate for the code. Once finding 1 is fixed it has to change.

Out-of-scope follow-ups
- A saved size as large as its screen is never fitted (saved-size branch = main's rule, window_place.rs on main ~:419). A saved 1920 x 1080 window on a 1920 x 1080 screen covers it at each launch. The author lists this too. It is main's behaviour in code whose rule the PR keeps.

Checks run
- cargo test -p lightcraft-ui-egui --lib window_place (head): 26 passed, plus my temporary probe test, which printed the sizes above. The probe was not committed.
- Revert check: main's window_place.rs with the PR's tests: a_first_launch_leaves_room_on_each_side_the_default_reaches FAILS (tests.rs:728). The other new test passes on main, as intended (it pins the unchanged rule).
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft-ui-egui --lib --tests -D warnings (with -A clippy::drop_non_drop, the known failure on main): clean.
- Hygiene: no CRLF in the diff, no scratch files, no vendor names in the new prose or commits.
Not run: wasm check (desktop-only module), the lightcraft app bin tests, the full ui-egui suite (it runs out of memory here), cargo xtask ci, any real desktop launch (frame and taskbar heights are inferred, not measured).
