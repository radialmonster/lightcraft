Reviewed: de4277f4ac0a1cc38a0692960e1656f6b8107650
Verdict: CLEAN

Review of pull request #6963, one commit since the d12 review (f904030ac -> de4277f4a): "First window: a slow first paint doesn't use up the placement's wait". It answers thread PRRT_kwDOU1ac_M7Jf9La (12-28): a first visible pass at 5.1 s hit the shared 5 s deadline before first_window ran, so a clamped 1366 x 768 first window was never fitted. FINISH NOW scope.

Neighbour list (mine, before the author's): the only callers are apps/lightcraft/src/prefs.rs PrefsWriter::tick (step when visible, idle when hidden, waits to end placement and start WindowWatch remembering) and main.rs:849 (StartPlace::new). Paths through step: first_window (built, then shown, then decide 0.1 s later), the remembered-larger fit, the maximize/retry path, and unusable passes (no size/screen, full screen, minimized, hidden via idle). The author's list matches.

Regression pass against f904030ac (window_place.rs:431-441, 534-541):
- Usable pass after more than 5 s from the first pass: before, nothing was done (placement ended); now it is placed. Intended by the thread (first launch fit, also maximize and remembered-larger fit).
- Unusable passes after a usable post-show pass: the 5 s limit now runs from shown instead of from first_step, so placement (and the pause of size remembering) can last up to 5 s past the show rather than past the first pass. Intended; bounded.
- Never usable: unchanged (5 s from the first pass).
- Every usable branch still ends: first_window in one pass after built plus 0.1 s from shown; the plain path at once; maximize within PLACE_AFTER + MAXIMIZE_CHECK + one retry. So waits() never asks for repaints forever (checked by reading each branch; the test also checks waits() is None after giving up).

Root cause
The fault was that one deadline, measured from eframe's first pass (before the show), was checked before knowing whether the pass was usable, so the short settle/maximize waits after a late usable pass were charged to the "never usable" budget. The commit checks the deadline only on unusable passes and times it from the first usable pass after the show, which removes the cause at the one decision point rather than lengthening the wait or special-casing first_window. I tried other orders (unusable pre-show pass then a usable pass at 5.1 s that becomes `built`; usable at 4 s then minimized; maximize first seen late) and each now either places the window or gives up within 5 s of its last usable pass.

Findings: none.

Reply text check: true of the code. Small imprecision only: for the maximize and remembered paths `shown` is the first usable pass, which can be before the show; this is unchanged behaviour and the wording is fine for the thread.

Notes
- step sets first_step at the top and out_of_time does get_or_insert again (window_place.rs:435, 537): redundant, harmless.
- PLACE_WITHIN_SECONDS doc says "after the show" for all paths; see the reply-text note above.

New issues: none.

Checks run (worktree at de4277f4a, RUST_TEST_THREADS=2)
- cargo test -p lightcraft-ui-egui --lib window_place: 29 passed.
- window_place.rs reverted to f904030ac, new tests kept: 2 failed (tests.rs:791 a_first_window_is_decided_a_while_after_it_shows, tests.rs:810 a_slow_first_paint_still_places_the_window), 27 passed.
- cargo fmt --all --check: clean.
- cargo +stable clippy -p lightcraft-ui-egui -p lightcraft --all-targets -D warnings with rustc 1.101.0 (after rustup update stable): exit 0, only Cargo's workspace-dependency warnings.
Not run: full ui-egui suite (memory), wasm check (desktop-only code changed), real desktop launch, the author's half-right variants (not re-run).
