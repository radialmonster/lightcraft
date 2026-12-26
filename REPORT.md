Review of claude/3064-clock at 5cd17716b (for #3064), against upstream main 47d9fef1b.
Reviewed: the diff, the code each test guards, and the PR text in claude/report-3064.

Verdict: NOT CLEAN. Three of the rewritten tests no longer catch regressions that the old time bounds caught. I reverted the code each time to show it.

Findings (most severe first)

1. crates/fetch/src/tests.rs:105-114 and :386-399 (a_stalled_server_times_out_and_the_next_mirror_finishes).
   The test no longer checks that the configured stall timeout is used. The /stall handler holds each
   connection for 60 s. Options::default().stall_timeout is 30 s, so a client that ignores quick()'s 600 ms
   still hangs up first and is counted as "let go by the client".
   Scenario (I ran it): change crates/fetch/src/lib.rs:379 to `stall: Options::default().stall_timeout`.
   The branch test passes after 60.5 s. Main's test fails at tests.rs:383 in 10 s.
   Fix: make the server's hold shorter than any default the client could fall back to, for example 10 s,
   which is still 16x the 600 ms under test. Then the count fails when the configured value is ignored.
   A hold that is still a minute leaves this regression uncaught.

2. crates/fetch/src/http.rs:686-697 (addresses_share_one_connect_deadline).
   The test no longer tells a shared deadline apart from a separate deadline per address, which is what its
   name promises. The bound is now limits.connect/4 = 30 s. A connect_any that works out `deadline - now` once
   and gives every address that budget takes 5 x 400 ms = 2 s, well under 30 s.
   Scenario (I ran it with 5 copies of a local listener whose accept queue is full, so each connect hangs):
   with that regression the branch test passes in 2.23 s. The old bound of 1.5 s fails at 2.00 s. Correct code
   takes 0.64 s.
   The new test also hangs for a long time when it fails. Where 10.255.255.x hangs (CI), a per-address
   limits.connect regression runs 5 x 120 s, about 10 minutes, before the assert. Here those addresses are
   refused at once, so the test proves nothing on this host, as before.
   Fix: use local addresses that are known to hang (a full-backlog listener) so the test runs everywhere.
   Bound the time against the sum of per-address budgets, for example deadline D with N addresses, assert
   elapsed < D*N/2, with D large enough to absorb load. Run connect_any on a helper thread with recv_timeout
   so a failure does not hang for minutes.

3. crates/preview/src/tests.rs:461-475 (pool_stops_after_a_job_panicked_and_when_dropped_by_its_own_job).
   The test counts the "still running" warning, but stop() leaves the calling worker out of that warning
   (pool.rs:404). A worker that waits for itself therefore logs nothing.
   Scenario (I ran it): change pool.rs:400 to `while !live.is_empty() {` (the wait loop forgets to skip
   `me`, while the running list still does). The worker then waits the full DROP_WAIT of 2 s for itself.
   The branch's pool tests all pass. Main's test fails ("2.000227725s").
   Fix: count the waits themselves, not the warning. A test-only thread_local counter of wait_timeout calls
   in stop() would work, like rules::EVALUATED in the catalog. Assert 0 waits for the self-drop case and no
   new wait for drop-after-shutdown.
   The drop-after-shutdown half is sound as written: shutdown's own warning shows the counter works.

Nits
- http.rs:676-678: the check "the resolver never ran" after Cancel is racy in the direction that hides bugs.
  If lookup spawned the resolver and then saw Cancel, it returns before the helper thread can send
  `started`. The check can never fail spuriously; it just proves little. Main proved nothing here either.
- http.rs:566-597 (trickle): the bound went from 3 s to 60 s. A deadline check with tens of seconds of slack
  would now pass. Low risk. With past_deadline() forced to false the test still fails, after 60.1 s
  (I checked).
- crates/preview/src/tests.rs:427: log::set_logger(..).unwrap() inside a Once claims the global logger for
  the preview lib test binary. If a test or dependency ever installs another logger, every pool test panics
  with a poisoned Once. No other logger exists today.
- How long each test runs before failing, when broken: trickle, lookup, availability and map track about
  60 s each; stall about 90 s; finding 2 up to about 10 minutes. The map-track guard leaks a thread that
  keeps spinning after the failure. All of these happen only on failure.

Checked and fine
- raw: RawError::Limit, catalog: EVALUATED (thread_local, no race at 2 threads), availability: the probe is
  released on every path, cancel: Cancelled from the callback.
- No socket or thread is left behind on the passing path: the resolver threads are released and joined
  through channels, and the trickle server returns once the client hangs up.
- No CRLF, no scratch files, no product code changed, no other vendors' names. The PR text matches the diff.
- On main, addresses_share_one_connect_deadline used a 300 ms per-address connect against a 1.5 s bound,
  which was itself marginal (5 x 300 = 1.5 s).

Out of scope follow-up
- addresses_share_one_connect_deadline (crates/fetch/src/http.rs:686 on main) depends on 10.255.255.x
  hanging. Where those addresses are refused at once it passes with any connect_any. A full-backlog local
  listener would make it test something on every host.

Checks run (RUST_TEST_THREADS=2, debug, Linux)
- cargo fmt --all --check: clean.
- cargo clippy -D warnings --all-targets for fetch, preview, catalog, raw, engine: clean.
- Tests on the branch: fetch lib 42/42; preview lib 42/42; catalog chains_of_smart_albums_stay_linear;
  raw it hostile_dimensions_are_rejected_quickly; engine lib filtered to availability and
  a_logger_lying_still (25 passed).
- Reverts I ran: the stall timeout ignored (finding 1), the per-address budget (finding 2), the self-wait
  (finding 3), past_deadline forced to false (the trickle test still fails).

Not run
- cargo xtask ci or ci --quick, the wasm check (only tests changed), the full engine lib and integration
  suites, ui-egui, the Windows and macOS legs.
- My own load reproduction.
- The reverts the author reports for lookup, availability, catalog, raw and map track: I checked those by
  reading only.
