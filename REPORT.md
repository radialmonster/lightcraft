Reviewed: f904030ac54afc5ad6012ec93f1e04fe67ada898
Verdict: CLEAN

Review of pull request #6963, the two commits since the d11 review (cd8259406 -> f904030ac): 9d93eabe9 (window_place.rs first_window: a side above DEFAULT_SIZE is the system's; tests.rs: two more Wayland sizes and the decision pass at 0.4 + 2 * PLACE_AFTER_SECONDS) and f904030ac (formatting of the test only). FINISH NOW scope.

Neighbour list: the only caller is StartPlace::step (first launch only, via apps/lightcraft PrefsWriter::tick); saved sizes and the maximize path are untouched. Regression pass of the new rule against cd8259406: it differs only where a side is above DEFAULT_SIZE + SAME_WITHIN and the size equals the recorded built size. On Windows and X11 eframe builds at DEFAULT_SIZE or lower, so a side above it already differed from built and sent nothing before; a zoomed minimum above the default also sent nothing before (fit > size guard) and still does. Only Wayland's pre-screen configure changes: now nothing is sent, as on main. 1366 x 768 -> 1350 x 688 and the other fit tables still pass.

d11 findings
1. Test timing (0.5 - 0.4 < 0.1 in f64): settled, the deciding pass is now 0.4 + 2 * PLACE_AFTER_SECONDS; the test passes on the head.
2. Side above the default compared with the observed built size: settled, exactly the proposed line (window_place.rs:510).

Findings: none.

Root cause
The fault was that the system's answer was compared with an observation (the first size seen with a screen), which on Wayland is already the compositor's answer. With 9d93eabe9 the reference is what the app asked for in both directions (below min(DEFAULT_SIZE, screen) and above DEFAULT_SIZE), so the observed size only matters where it can be the app's own request. That removes the cause at the decision point itself; it is not a special case for one caller or platform.

New issues: none beyond the d10 follow-ups.
Notes: window_place.rs:510 is 138 columns; within rustfmt's max_width 150, fmt is clean.

Checks run (worktree at f904030ac, RUST_TEST_THREADS=2)
- cargo test -p lightcraft-ui-egui --lib window_place: 28 passed, 0 failed (zoomed ones included).
- Revert check: window_place.rs restored to cd8259406, tests unchanged: a_first_window_the_system_sized_is_left_as_it_is fails (tests.rs:772). A temporary probe running each Wayland size separately: [1920, 1050] and [1700, 1000] on [1920, 1080] each send one command without the change and none with it; the two older sizes send none either way. Probe discarded.
- rustfmt --check on window_place.rs and tests.rs: clean.
- cargo +stable clippy -p lightcraft-ui-egui --all-targets -- -D warnings, rustc 1.101.0: clean.
Not run: clippy of the desktop app (not touched), wasm check, cargo xtask ci, full ui-egui suite, a real Wayland session.
