# 6963-w1: slow first paint and the placement deadline

Branch claude/6963-w1, head de4277f4ac0a1cc38a0692960e1656f6b8107650, base (PR head) f904030ac54afc5ad6012ec93f1e04fe67ada898, one commit. No merge of main.

## Finding confirmed
Thread PRRT_kwDOU1ac_M7Jf9La holds. At f904030 a first launch whose pre-show pass is at 0.0 s and whose first visible pass is at 5.1 s is marked done by `out_of_time` (window_place.rs:434 at f904030) before `first_window` runs, so a 1366 x 768 window stays at the clamped 1366 x 768. The new tests below fail at f904030 exactly there.

## Root cause
- Symptom: a slow first paint leaves a clamped first window unfitted.
- Why: `step` called `out_of_time` first on every pass, and its clock ran from the first pass of all (window_place.rs:534-538 at f904030).
- Why: one deadline served two different waits: "how long to wait for a window that can't be placed by" and "the short settle/maximize waits after a usable pass". The second was charged to the first's budget, measured from a pass before the show.
- The decision in code: the deadline was checked before knowing whether the pass is usable, and timed from `first_step` instead of from the show.
- Other symptoms of the same cause (fixed too, covered by the new test): a window remembered maximized (Windows) whose first usable pass comes after 5 s was never maximized; a window remembered larger than its screen first seen after 5 s was never fitted.

## What changed
- crates/ui-egui/src/window_place.rs: `step` checks the deadline only on a pass that can't be placed by (no size or screen, full screen, minimized); `idle` (hidden) as before. `out_of_time` times from `shown` (the first usable pass after the show) when there is one, else from the first pass, and no longer returns a value. A usable pass is never out of time: every branch after one ends within the 0.1 s settle or 0.6 s maximize checks, which now run from it. The "never usable" bound is unchanged (5 s from the first pass). One rule in one place, no new state.
- tests.rs: `a_first_window_is_decided_a_while_after_it_shows` now runs with a 0.3 s and a 5.1 s first paint (the thread's request). New `a_slow_first_paint_still_places_the_window`: maximize and remembered-larger fit after a 5.1 s first paint; a first window usable at 4 s then minimized is not given up at 8.9 s and is given up at 9.1 s; one usable only before the show then minimized is given up 5 s after its first pass.
- No doc change: What's New says "a moment after the window shows", which is now true for slow paints too.

## Neighbour list
- apps/lightcraft/src/prefs.rs:304/309 (the only caller of step/idle): not affected, calls unchanged.
- apps/lightcraft/src/main.rs:849 (`StartPlace::new`): not affected.
- `StartPlace::waits`: covered, still `None` once done; a usable window always reaches done through its own branches.
- `WindowWatch` (remembering sizes): not affected, separate clock.
- cfg(windows)/macos/wasm: grep for StartPlace/out_of_time/PLACE_WITHIN_SECONDS finds no other uses; the maximize path is cfg-independent code tested above.

## Inputs whose result differs from f904030
Only windows whose first usable pass after the show comes more than 5 s after the first pass (now placed, before left alone), and windows that are usable after the show and then unusable (now given up 5 s after the show instead of 5 s after the first pass). Windows never usable: same.

## Tests
- `cargo test -p lightcraft-ui-egui --lib window_place` (RUST_TEST_THREADS=2): 29 passed.
- Fix reverted (window_place.rs from f904030, new tests kept): both new/extended tests fail (tests.rs:791, 810).
- Half-right A (clock from the show, but still checked before the pass is known usable): both fail (791, 810).
- Half-right B (usable passes exempt, clock still from the first pass): the minimized-after-show check fails (826).
- fmt: clean.
- clippy -D warnings --all-targets for lightcraft-ui-egui and the desktop app (lightcraft) with rustc 1.101.0 stable (after rustup update): clean, exit 0.

## Not run
Full ui-egui suite (out of memory here), wasm check (only ui-egui desktop code changed), real-desktop launch.

## Reply
PRRT_kwDOU1ac_M7Jf9La: Fixed. The time limit now bounds only passes the window can't be placed by, and runs from the first usable pass after the show (from the first pass while there is none), so the settle wait starts at that pass; the slow-paint test now also covers a first visible pass at 5.1 s, and a new test covers the maximize and remembered-size paths and a window minimized after it shows.

## Pull request text
Add one sentence to the body: "The placement's time limit only bounds a window that can't be placed by (hidden, minimized, full screen or without a known screen) and runs from its first usable pass after it shows, so a slow first paint no longer uses up the wait." No What's New change.

## New issues
None found.
