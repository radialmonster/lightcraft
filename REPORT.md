Reviewed: 89ea6a69fdd4eb200f6f58aa77cde3cc923f93df
Verdict: NOT CLEAN

Review of pull request #6963 (claude/6963-d9) as a whole against merge base 076d19650933996359858a773f952f6a782fac80; newest commit 89ea6a69f read with care.

Neighbour list (mine, before the author's report)
- apps/lightcraft/src/main.rs:849, the only StartPlace caller; first_launch = opens_as is None (no settings, a rejected window, LIGHTCRAFT_NO_PREFS).
- apps/lightcraft/src/prefs.rs:285-320, PrefsWriter::tick: "hidden" is ViewportInfo::visible() == Some(false), which reads only minimized/occluded (egui viewport_info.rs:98), so eframe's hidden first pass IS stepped; repaint every 100 ms while placing; WindowWatch::note skipped while placing.
- eframe order: window built hidden (wgpu_integration.rs:1874), first pass, first paint, then set_visible(true) (wgpu_integration.rs:1373). The system's answer (AppKit constraint on order-front: synchronous; X11 window manager ConfigureNotify: asynchronous; Wayland initial configure: before the first pass) comes after the show.
- The first paint's length on a cold first launch (font atlas, pipelines, first layout of the library).
- A person acting in the wait: resize, move to another screen, maximize; a desktop that maximizes the new window; tiling managers.
- Saved-size rule; maximize-later path (Windows, shared constant); out_of_time 5 s; interface zoom and min_within; What's New text; the reply lines.
Compared with the author's: the same places, but the author takes the 0.1 s to run from the show ("by then eframe has shown it"); it runs from the hidden pass before the first paint (finding 1).

Regression pass (whole diff vs main)
- Saved size (remembered Some): same condition and commands as main (window_place.rs:463-470 vs main 417-427), still decided at the first pass. No difference.
- Maximize-later path: constant renamed only, value 0.1. No difference.
- First launch, zoomed at the deciding pass: nothing, as main (now also when the desktop maximizes after pass 1).
- First launch on a screen with room for 1600 x 1000 + [16, 80]: nothing, as main.
- First launch, seen = clamped default on a smaller screen: main nothing unless larger than the screen; now each side min(default, screen - kept) bounded by the minimum. Intended by #2472.
- First launch, seen smaller than the room (system kept it above a dock, a work area): now kept; never grown. Intended (d8 finding).
- First launch, seen between the room and the default (a tile 960 x 1040 on 1920 x 1080, a work area with bars under 80 points): main nothing; now shrunk to the room estimate (finding 2).
- First launch, minimum above the room: MinInnerSize lowered only when a side shrinks. Intended.
- Every first launch decides at the first pass >= 0.1 s after the hidden first pass, not at once.

Findings

1. Medium-low. The wait is counted from the hidden first pass, not from the show, so with a first paint of 0.1 s or more the decision is taken at the very first pass after the window appears, before an asynchronous system answer, the case the commit set out to wait for.
   Where: crates/ui-egui/src/window_place.rs:431 (`shown` set at the first step that has a size and a screen) with 436 (`now - shown < PLACE_AFTER_SECONDS`). The comment at 321-323 itself says eframe shows the window only after its first pass.
   Scenario (probe run on the head, removed): first launch on 1366 x 768, pass 1 at t=0 sees 1366 x 768 (hidden), eframe paints for 0.3 s and shows the window, the next pass at t=0.3 already returns done=true, [InnerSize(1350 x 688)], decided on the built size. On X11 the window manager's constraint (ConfigureNotify after the map) is asynchronous, so on a desktop whose bars plus title exceed 80 points (two panels, a dock) it can have set the content to, say, 1366 x 664 a moment before our request for 688 arrives: the window is grown back under the panel by the app, and remembered (covers() false), on every launch. That is the d8 finding by another order. A slow first paint is ordinary on a cold first launch, which is the only launch this rule runs on. macOS is not affected (the AppKit constraint is synchronous with the order-front, so the first pass after the show sees it); Windows does not constrain.
   The reply lines are not true in that case: "The app waits until the system has shown it" and "it is now taken 0.1 s after the window is first seen" (the author's report: "by then eframe has shown it").
   Root-cause fix at that place: start the clock at the show, not at the pass eframe runs hidden: the first step of a first launch only records that pass (it is always the built size), and `shown` is taken at the next step, which comes after eframe's first paint and set_visible(true); decide at the first pass >= PLACE_AFTER_SECONDS after that. Test: pass 1 at 0, pass 2 at 0.3 with the built size sends nothing; pass 3 at 0.4 with the given size decides by it.

2. Low. The room estimate overrules a size the system gave that lies between the estimate and the default; the author lists it as a follow-up, but it is behaviour this pull request adds.
   Where: window_place.rs:449 (`DEFAULT_SIZE[i].min(screen[i] - FIRST_WINDOW_KEPT[i])...min(size[i])`).
   Scenario: an X11 tiling manager that honours client size requests, or a floating manager that constrained the window to a work area with bars below 80 points: tile 960 x 1040 on 1920 x 1080 is asked to be 960 x 1000 (author's own report); a 1366 x 768 desktop whose work area gives 1366 x 712 is asked for 1350 x 688. Main sends nothing in both. The commit's own principle ("the room is an estimate, the size the system gave a measurement") is applied only when the measurement is the smaller.
   Root-cause fix: use the estimate only where there is no measurement. After the show, a seen size that differs from the built size (eframe's clamped default) is the system's answer: send nothing. Only a window still at the built size is fitted to min(default, screen - kept). This also covers finding 1's late answer from the other side, and removes the tile follow-up.

Root cause
- Cause of #2472 (mine, before reading the author's): the first window is built at a fixed 1600 x 1000 inner size before the screen is known; eframe clamps it only to the monitor's full size, and nothing compares it with the room the screen leaves.
- d8's remaining point (a window the system made smaller could be grown): the author's cause is right and is the one I found: the decision ran at eframe's hidden first pass, so the seen size was always the built size; I verified it in the eframe/egui sources pinned in Cargo.lock (visible() reads only minimized/occluded; set_visible(true) after the first paint). Taking the seen size and bounding by it, with the minimum applied first, removes that cause for every answer that has arrived by the deciding pass. Tests fail on half-right fixes (I ran: d8's window_place.rs with the head's tests fails both first-launch tests at tests.rs:704; removing only `.min(size[i])` fails tests.rs:744).
- Not settled at its root: the wait. "0.1 s after the first pass" is a fixed wait measured from the wrong event (finding 1); the deeper fix is to count from the show, and better still to stop estimating when the system has already answered (finding 2). Neither needs a new flag beyond knowing the first pass is the hidden one.
- Asked by the brief: a person who resizes, moves or maximizes the window in the wait is not overruled in practice: the rule never grows a side, maximized is left alone, a move to another screen is read at the deciding pass; only a drag larger than the room within 0.1 s would be undone. A system that never answers (Windows) gets the estimate, as intended. A system that answers after the decision gets the last word only if it re-imposes its constraint (finding 1).
- Saved size: handled exactly as on main.

Nits
- tests.rs first_window_given models the deciding pass at exactly PLACE_AFTER_SECONDS with the given size; it cannot see finding 1 (no pass between show and the system's answer).
- docs/whats-new.md: "only ever made smaller" is true; "a window the system has already kept clear of a dock ... stays as the system made it, or smaller" holds only when the system answered before the deciding pass.

Out-of-scope follow-ups
- A saved size as large as its screen is never fitted (main's saved-size rule, window_place.rs:466 on the head; main window_place.rs:418): a saved 1920 x 1080 window on a 1920 x 1080 screen covers the taskbar. Unchanged by this pull request.

Checks run (RUST_TEST_THREADS=2, on the head in a worktree)
- cargo test -p lightcraft-ui-egui --lib window_place: 27 passed (+1 temporary probe, removed).
- Reverted window_place.rs to d8 with the head's tests: 2 tests fail (tests.rs:704). Only `.min(size[i])` removed: 1 fails (tests.rs:744).
- cargo fmt --all --check: clean. cargo clippy -p lightcraft-ui-egui --lib --tests -- -D warnings -A clippy::drop_non_drop: clean.
- Hygiene: no CRLF in the diff; only window_place.rs, its tests and What's New changed; no other vendors' names in new prose or the commit message. Whole-repo search for StartPlace / PLACE_AFTER_SECONDS / MAXIMIZE_AFTER_SECONDS: no cfg-gated uses.
Not run: cargo test -p lightcraft, the wasm check, cargo xtask ci, any real desktop launch (no X11 window manager, Mac or Windows here); the X11 timing in finding 1 is from the code order and the protocol, not observed.
