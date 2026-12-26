Review of claude/3064-r2 at 8c72d011c (one commit, for #3064), against upstream main 47d9fef1b.
Previous review: claude/report-3064-review. PR text: claude/report-3064-r2.

Verdict: CLEAN.

The three findings and four nits of the previous review are settled as the PR text says. I read each
change against the code it guards and found nothing new. Under heavy load, with several copies running
at the same time, every changed test passed.

Findings
None.

Nits
- crates/engine/src/availability.rs:569 and :579-582: the probe waits at most 5 s for release. If the
  test thread is starved for more than 5 s between the call to exists() and the check of answered, the
  test fails without a bug. This only happens under extreme starvation and I never saw it happen.
- crates/preview/src/tests.rs:399: the same applies to shutdown(1 s). If the thread is starved for more
  than 1 s between t0 and the first loop check in stop(), there is no wait to count. Never seen.

Out-of-scope follow-up (unchanged tests, also on main)
- Hung test under load: endless_interim_responses_are_refused (crates/fetch/src/http.rs:599, join at
  :621 on main). It uses limits() with a 300 ms connect (:562). Under heavy load the client can give up
  before it connects. get() then returns an error, and the test calls server.join() on a server thread
  that waits in accept() forever. The test binary never ends. I saw this once: one of three full fetch
  lib runs at nice 19, with 6 busy loops and a rustc build on 4 cores, was still hanging after 14
  minutes. gdb showed the test thread in join (http.rs:624 on the branch) and the server thread in
  accept.
  In the same run, signed_or_malformed_content_length_is_refused (http.rs:684 on main) failed in the same
  way, with an "unexpected error" panic before its join, and left its server thread waiting in accept.
  Fix: in both tests, give the client a connect timeout that load cannot reach, and wake or drop the
  listener before the join, as the branch's trickle test does with an extra connect. These tests are not
  in #3064's list, so "Fixes #3064" still matches what the issue lists. A separate issue would cover
  them.

Checks run (Linux, 4 cores, debug, RUST_TEST_THREADS=2)
- Changed tests under load, run in parallel. 6 rounds, each with 8 busy loops at nice 0. In every round
  two fetch runs (trickle, hung name lookup, shared connect deadline, stalled mirror, cancel), the
  preview pool_* tests and the engine availability::tests plus a_logger_lying_still ran at the same time
  at nice 19. Result: 6/6 rounds passed, 0 failures. No "skipped" line, so the shared-deadline test ran
  for real.
- Earlier: 5 rounds of the fetch, preview, catalog chain and raw hostile-dimension tests in parallel at
  nice 19 while the engine test build ran: all passed. Then a round with 3 full fetch lib runs, the
  preview lib, catalog and raw in parallel, with 6 busy loops and the build running: the changed tests
  all passed, and the unchanged follow-up above hung. Then 6 more rounds without busy loops: all passed.
- Previous finding 3 put back (pool.rs wait loop `while !live.is_empty()`): the self-drop pool test
  fails. Restored afterwards.
- cargo fmt --all --check: clean.
- cargo clippy -D warnings --all-targets for fetch, preview, catalog, raw, engine: clean.
- cargo xtask layers: OK. The new dev-dependency of fetch on testkit is a test-only edge.
- Hygiene: no CRLF, no scratch files. The diff touches only test code and cfg(test) counters, plus
  Cargo.lock and fetch's dev-dependency. No other vendors' names. The commit message and PR text match
  the diff.

Not run
- Reverts of the other settled findings (stall default, per-address budget): I checked them by reading
  the new tests only.
- cargo xtask ci, the wasm check (only cfg(test) code changed), the engine integration tests, ui-egui,
  and the Windows and macOS legs. The macOS and Windows behaviour of the full-backlog set-up is unchecked.
