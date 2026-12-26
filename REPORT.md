Reviewed: 98b56099c7bdd18cf9562a5debcfa5cde8ec6b71
Verdict: CLEAN

Review of pull request #6963 (first window on a small screen, #2472) as a whole at claude/6963-d5, against merge base ed3b2c0ff. Newest commit 98b56099c answers PRRT_kwDOU1ac_M7JKmNT and PRRT_kwDOU1ac_M7JKmNW.

Neighbour list (made before reading the author's report)
- Desktop start: main.rs:704 (opens_as from the checked settings), prefs.rs:37 as_remembered (builds DEFAULT_SIZE when nothing is remembered), main.rs:848-850 StartPlace::new(..).remembered(opens_as size). The built size and the size StartPlace assumes come from the same opens_as, so they cannot disagree.
- Settings present but with no window entry (older file, or a window that always covered its screen and so was never saved): treated as a first launch and fitted once. This is the case the issue is about.
- Saved window: plain, zoomed with maximize later (Windows: maximize path, untouched), zoomed built maximized (macOS/Linux: seen.zoomed, skipped). first_launch is false for all of them, so the `larger` rule is as before.
- A saved size rejected by WindowPlace::checked: opens_as is None, built at the default, treated as a first launch: consistent.
- WindowWatch::note: covers() refuses a window as large as its screen; the fitted size (90 %) does not cover, so it is remembered and the next launch is not refitted (relaunched_at_the_same_size).
- PrefsWriter::tick does not remember while placing.
- Units: builder inner size, remembered sizes and Seen are all system points; interface zoom only applies to the commands. Consistent.
- Other windows (panels/second.rs) and the web build do not use StartPlace.
- Boundaries of the new rule: 1600 x 1000 exactly (fitted), 1600 x 1001 and 1601 x 1000 (left, as on main), 1599 x 999 (fitted via the exact rule), screens smaller on one side by more than 1.5 points (fitted via larger), remembered 1600 x 1000 on a 1600 x 1000 screen (kept, as on main).
The author's report covers the two threads; nothing from my list is missing a real scenario.

Findings
None that block. Both threads are settled at their root: the exact comparison (window_place.rs:438) only widens the old rule on a first launch, and first_launch (window_place.rs:402) is false for every saved size, so a saved size and a screen a point larger than the default keep what main does.

Tests
- Thread 1 half-fix (keeping covers() slack): fails at the 1600 x 1001 case (tests.rs:715-718).
- Thread 2 half-fix (exact rule without the first-launch gate): fails at the remembered 1600 x 1000 case.
- Dropping the exact rule entirely: fails at the DEFAULT_SIZE screen in the loop.
- Mutants run at this head: no first-launch gate fails at tests.rs:722; covers() slack fails at tests.rs:718; slack on width only passes (nit 2).
- The removed assertion (StartPlace::new without remembered()) described a state the app no longer reaches; it still holds in the code.

Nits
1. window_place.rs:443: the fit sets each side to 90 % of the screen, not min(built, 90 % of the screen). This PR newly sends first launches through it, so on a short wide screen (3440 x 1440 at 150 % = 2293 x 960 points) the first window opens 2064 x 864, wider than the 1600 default it was built at. It stays within the screen and matches What's New ("nine tenths of the screen's full size"); the same holds for remembered sizes on main. Fix if wanted: side(i) = (screen[i] * FIT_TO_SCREEN).min(built[i]).max(min[i]).min(screen[i]).
2. The tests check a screen one point taller but not one point wider; a fix that kept the slack on width only would pass. Adding [DEFAULT_SIZE[0] + 1.0, DEFAULT_SIZE[1]] to the "left as it opened" cases would cover it.
3. A screen that is 1 point narrower and 1 point taller than the default (1599 x 1001) is neither fitted nor ever remembered (covers() is true). This sits inside the "slightly taller screen keeps what it has today" band the thread asked for, and no real panel gives it.

Reply lines: both are true as written. The proposed body sentence in the author's report matches the code.

Hygiene: no CRLF, no scratch files, no unrelated changes, no other vendors' names, English only, commit message matches the diff. No UI controls changed (accessibility n/a).

Follow-ups
- Fit at most the built size on one side (window_place.rs:422 on main, the remembered-window path): a remembered 1600 x 1000 window opened on a 2293 x 960 point screen is widened to 2064 x 864.

Checks
Run (RUST_TEST_THREADS=2, head 98b56099c, no changes kept):
- cargo fmt --all --check: clean.
- cargo test -p lightcraft-ui-egui --lib window_place: 25 passed.
- The three mutants above, each restored afterwards.
- cargo clippy -p lightcraft-ui-egui --lib --tests -- -D warnings: only the known drop_non_drop errors in other test files (none in window_place); clean with that lint allowed.
Not run: full ui-egui suite (out of memory here), the lightcraft app crate tests, wasm check (no shared code changed; window placement is desktop-only), cargo xtask ci, a real desktop launch (taskbar and title bar are not measured, as What's New says).
