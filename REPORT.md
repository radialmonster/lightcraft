Reviewed: c66355b04f85c23555ca1dc4335e9af3c2b234a5
Verdict: CLEAN

Review of #6963, one commit since the w6 review (a68f243 -> c66355b), judged only against finding 1 of claude/report-6963-w6-review and the decided bound (80-point band, width check, a wider screen to the right up to 80 points lower may open shorter by that offset). FINISH NOW scope.

Neighbour list (mine): first_window_room has one caller, StartPlace::first_window (window_place.rs:553); Seen.outer is filled only in Seen::from (window_place.rs:129). Plain search for first_window_room, FIRST_WINDOW_TOP_WITHIN, TASKBAR_KEPT: window_place.rs and its tests only; no cfg(windows/macos/wasm32) uses; signature unchanged. Same as the author's.

Code against the decision (window_place.rs:385-396): the place is read only when 0 <= outer.min.x < screen width, 0 <= outer top <= 80, frame in [-SAME_WITHIN, screen height) and down >= min height; every other case returns the estimate [w - 16, h - 80], which is what de4277f used for every case (DEFAULT.min(screen - KEPT)). Width is always the estimate. That is exactly the accepted rule.

Finding 1 of w6 settled: the three offset side screens (1920 x 1080 right of 2560 x 1440 at top offsets 180, 100, 50; window x 2577) now fail the width check and keep 1600 x 1000, as at de4277f (test a_first_window_on_an_offset_side_screen_keeps_the_estimate). The bound holds: a wider right screen offset d in [0, 80 - cascade] down opens exactly d shorter than its room. A wider right screen offset upwards by less than the cascade passes with at = cascade - d and opens up to d taller than its room, but never taller than de4277f's estimate (frame + taskbar 87 > 80), so not worse than before.

Regression pass vs w6 / de4277f: differs from w6 only for x < 0, x >= screen width, or top in (80, h/4]: all now the de4277f estimate. Differs from de4277f only for x in [0, w), top in [0, 80], room for the minimum: height min(1000, h - top - frame - 48), the maintainer's fix (1366 x 768, 32 pt bar, 40 down: 1350 x 648, ends at the taskbar).

Reply, doc comment, What's New: true of the code for Windows and macOS, where the desktop origin is the main screen's top left. The PR sentence and reply match.

Root cause
The maintainer's fault (the fit ignores where the window is) is removed at its cause where the place can be trusted, by reading egui's outer_rect. The remaining cause, no monitor origin in egui, can't be removed in this repository; the 80-point band plus width check is the decided containment, and the code, comment and notes now state its exact cost. The proper cure (monitor position and work area in the egui fork) stays a separate issue.

Notes
- On X11 the desktop origin is the top left of all screens' bounding box, not a screen's. A left screen whose top is 0 to ~54 points below a taller right screen's passes and opens shorter by that offset, the same bounded cost as the stated case; the doc comment's "every screen left of, above or below the first ... fails" assumes a screen at the origin. Worth half a sentence (window_place.rs:381-384), not blocking.
- The test's half-right reasoning (band without width check, etc.) was not run, only reasoned by the author; the asserts do separate them by my reading.

New issues
- First window fit needs the monitor origin and work area (window_place.rs first_window_room; egui fork ViewportInfo). Main has no misread (no place read at all).

Checks run (detached worktree at c66355b, RUST_TEST_THREADS=2, stable rustc 1.101.0 installed)
- cargo test -p lightcraft-ui-egui --lib window_place: 32 passed.
- cargo fmt --all --check: clean. No CRLF in the commit; no other vendor names in new prose.
Not run: clippy (author reports cargo +stable clippy 1.101 -D warnings clean on ui-egui; I did not rerun it), reverted-fix run, wasm check (desktop-only code), live multi-screen desktop.
