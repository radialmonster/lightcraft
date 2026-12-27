Reviewed: 8ac3460d67fb06a48b5379011aaf0b5be12ceb1e
Verdict: NOT CLEAN

Review of pull request #6963 (claude/6963-d8) as a whole, against merge base 51efa7e9b7cbe2e69a5a95d62014c6578d3c7dce.

Neighbour list (mine, made before reading the author's report)
- apps/lightcraft/src/main.rs:849-850: the only StartPlace caller. It always calls remembered(opens_as.map(size)), so first_launch is exactly "built at DEFAULT_SIZE" (prefs.rs:37 builds with the same opens_as). That includes a settings file whose window was rejected by WindowPlace::checked, and LIGHTCRAFT_NO_PREFS (every launch is a first launch).
- The window as the system hands it over before the first step: eframe clamps the inner size to the largest monitor's full size; on macOS winit centres the window and AppKit orders it front (and constrains a too-tall frame to the screen); a window manager may constrain a new window to the work area, maximize it (GNOME auto-maximize) or tile it (i3/sway). The seen size is therefore not always DEFAULT clamped to the screen.
- macOS: integrated title bar (main.rs sets integrated_titlebar), so the content rect includes the title bar; the Dock is at the bottom by default.
- WindowWatch::note and covers(): the fitted size is remembered once placement ends; PrefsWriter::tick does not note while placing.
- Maximize-after path (Windows, remembered zoomed), zoomed/full-screen/minimized/hidden, no screen size: early returns.
- Interface zoom: native_min(zoom), min_within lowering the minimum; the next launch where the lowered minimum is gone again.
- Saved-size rule (first_launch false) and StartPlace::new without remembered().
- Web/wasm: not built there (desktop only).
Compared with the author's list: theirs treats the seen size on a first launch as always the clamped default ("the fit no longer depends on the seen size"). The missing row is the window the system has already made smaller than the computed room; finding 1.

Regression pass (whole diff vs main; inputs whose result differs)
- Saved size, any screen, any zoom: same condition and same command as main (window_place.rs:451-458 vs main's larger(size) || remembered.is_some_and(larger)). StartPlace::new without remembered(): first_launch false, main's rule. No difference. The saved-size rule does not differ from main.
- First launch, zoomed: nothing, as main.
- First launch, screen at least 1616 x 1080 points and seen size equal to the default: nothing, as main.
- First launch, seen size clamped to a smaller screen (Windows, X11 without a constraining manager): main nothing unless larger than the screen; now each short side becomes screen - [16, 80]. Intended by #2472.
- First launch, seen larger than the screen: main 9/10 on both sides; now the same formula. Intended.
- First launch, minimum above the room: main nothing (unless larger); now MinInnerSize lowered. Intended, like main's own larger-than-screen path.
- First launch, seen size SMALLER than the computed fit on a side (system constrained it to the work area, a tiling manager, a user drag in the first frames): main nothing; now InnerSize grows that side. Not intended by the issue: finding 1.
- What's New: "never goes below its smallest size" differs from the code on screens below the minimum (nit).

Findings

1. Medium. On a first launch the placement grows a window that the system has already made smaller, undoing the only real measurement of the work area there is. On macOS with the Dock at the bottom (the default) this is worse than main.
   Where: crates/ui-egui/src/window_place.rs:439-447. fit is computed from DEFAULT_SIZE and the screen only; `same(fit, size)` decides whether to send, so any seen side below the fit is enlarged. Main never enlarged a first window.
   Scenario (probe run on the head, StartPlace::new(false).remembered(None), zoom 1; main sends nothing for each):
   - seen 1440 x 777 on 1440 x 900 -> InnerSize 1424 x 820 (+43 down)
   - seen 1470 x 819 on 1470 x 956 -> InnerSize 1454 x 876 (+57 down)
   - seen 1680 x 913 on 1680 x 1050 -> InnerSize 1600 x 970
   - seen 960 x 1040 (a tile) on 1920 x 1080 -> InnerSize 1600 x 1000
   On a MacBook Air (1470 x 956, menu bar 37 with the camera housing, Dock along the bottom about 60-70): AppKit constrains a too-tall window to the screen when it is ordered front (winit window_delegate.rs:1038 centres it, then orders it front), so main opens it above the Dock. The branch then sets the content (title bar included, integrated title bar) to 876: 37 + 876 = 913 against a visible bottom near 890, so the bottom row of the app is under the Dock, and it is remembered (covers() is false), so every launch opens that way. The AppKit constraint is documented behaviour, not verified on a Mac here; the code fact (the window is grown past what the system gave) is verified by the probe. The test model leaves this out on purpose (tests.rs desktops: "a menu bar with the Dock hidden or at the side"), and first_window() always feeds DEFAULT clamped to the screen, so the tests cannot see it; What's New lists the Dock as uncovered, but on main it was not uncovered in this case.
   Root-cause fix at that place: the computed room is an estimate, and the size the system gave the window is a measurement; take the smaller. On a first launch, fit[i] = min(DEFAULT_SIZE[i], screen[i] - FIRST_WINDOW_KEPT[i], size[i]) before .max(min[i]).min(screen[i]), i.e. the placement only ever shrinks a first window, as main did. Test: a first launch seen below the room (1440 x 777 on 1440 x 900, and a tile 960 x 1040 on 1920 x 1080) sends no InnerSize that is larger on either side than the seen size; the existing table keeps passing because there seen = clamped default.

Root cause
- Cause of #2472, found before reading the author's: the first window is built at a fixed 1600 x 1000 inner size before the screen is known, and nothing compared that with the room the screen leaves; eframe only clamps to the monitor's full size.
- The newest commit removes the threshold that earlier rounds kept moving: each side is now min(default, screen - kept), a continuous function of the screen with no yes/no step. For the clamped-default form (Windows, plain X11), that settles the thread at its root: I tried 1280 x 1024, 1680 x 1050, 2048 x 1000, 1002-point-tall screens and portrait screens by reading the formula and the author's table, and no boundary is left. The frame is still estimated, not read from ViewportInfo::outer_rect as the previous review suggested; the bars can't be measured from what winit reports, so an allowance is needed anyway, and the maintainer chose this rule. I accept that.
- But the new rule treats its estimate as the truth and ignores the one measurement it has: the size the system gave the window. Reached by another path (a system that constrains the window to its work area, or tiles it), the fault #2472 describes comes back, now caused by the app (finding 1). The fix is to bound the fit by the seen size, not another special case.
- Saved-size rule: identical to main.

Is any screen or zoom worse than main? Yes, any first launch where the system made the window smaller than screen - [16, 80] on a side (macOS with the Dock at the bottom on screens below 1080 points, a window manager that constrains to the work area with bars taller than 80 points, tiling). Where the seen size is the clamped default, no screen or zoom I tried is worse than main. At zoom 1.5 on 1280 x 1024 the first launch gives 1280 x 944 with a lowered minimum, and the next launch, with the minimum back at 1350, refits that saved size to 9/10, as main does from its first launch; not worse than main.

Nits
- docs/whats-new.md: "The window never goes below its smallest size" is not true on a screen below the minimum (800 x 500 gives 800 x 500; min_within lowers it), which the code does on purpose. Say "only on a screen smaller than that".
- docs/whats-new.md: "it reopens at the size it opened at next time" is not so where the minimum wins at a zoomed interface (see above: refitted to nine tenths on the second launch).

Out-of-scope follow-ups
- A saved size as large as its screen is never fitted (saved-size rule, main's, window_place.rs:451). A saved 1920 x 1080 window on a 1920 x 1080 screen covers it. Main's behaviour in a rule this PR keeps unchanged.

Checks run (RUST_TEST_THREADS=2)
- cargo fmt --all --check: clean.
- cargo test -p lightcraft-ui-egui --lib window_place on the head: 26 passed.
- Revert: main's window_place.rs with the head's tests: a_first_window_and_its_frame_fit_beside_the_desktop_bars FAILS (tests.rs:751); the other 25 pass (the saved-size test pins unchanged behaviour, as intended).
- A temporary probe test (not committed) printing the commands above.
- cargo clippy -p lightcraft-ui-egui --lib --tests -- -D warnings -A clippy::drop_non_drop: clean.
- Hygiene: no CRLF, no scratch files; commits only touch window_place.rs, its tests and What's New; no other vendors' names in new prose.
Not run: cargo test -p lightcraft (the desktop app), the wasm check (only desktop code changed; window_place is in ui-egui but unchanged API), cargo xtask ci, any real desktop launch (no Mac, Windows or Linux desktop here).
