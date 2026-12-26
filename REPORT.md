# 7009-d5: PR #7009 (fix/issue-3064), trickle test deadline slack

Branch: claude/7009-d5
Head: 9054976e7dfdfd4d96d12731d35f7e07d7a74c2d
Base: 12baf6d0258ecc5a874590f441f726b77386d374 (the PR head; one commit on top, no merge of main)

## Finding (PRRT_kwDOU1ac_M7JK9Ph, crates/fetch/src/http.rs:630): valid
Root cause: the trickle test let the real clock run to a 2 s deadline while the server sent for 20 deadlines (40 s), so
it only proved the client stopped somewhere before the server did. Confirmed by running: with `past_deadline` changed to
`now >= d + 12 s`, the old test passed (finished in 14.2 s).

What changed (crates/fetch/src/http.rs only):
- `Limits::past_deadline` reads `deadline_clock()`: `Instant::now()` in builds that aren't test builds; in test builds,
  a clock a test may set for its own thread (`test_clock::set`, a thread-local `Arc<Mutex<Instant>>` that stands still
  until another thread moves it). Nothing changes outside test builds.
- `a_trickling_server_is_stopped_at_the_deadline` rewritten: the deadline is an hour of real time away, and the client
  thread's clock is held one second short of it. The server reads the request head, then trickles one byte per 100 ms
  and never stops by itself. After it has sent a few bytes, the test checks that the client is still reading, sets the
  clock exactly at the deadline, and expects `TooSlow` within a 60 s watchdog; only after that watchdog is the server
  told to stop. Then the server must have seen the hang-up. Slack of any size, or a strict `>` check, fails it, and so
  does a client that stops before its deadline. The only real-time limit is a 60 s watchdog for a check that happens
  every 100 ms. The retry over three deadlines and the 1.2 s hold are gone, since neither is needed now. A drop guard
  stops the server when the test fails, so no thread keeps trickling.

Same mistake elsewhere in this PR (each mutated with 12 s of slack and run):
- a_hung_name_lookup_times_out_and_can_be_cancelled: 12 s slack in `lookup` fails it (Ok([]) when the resolver lets go at 10 s).
- addresses_share_one_connect_deadline: 12 s slack in `connect_any` fails it (watchdog at 7.5 s).
- a_stalled_server_times_out_and_the_next_mirror_finishes: 12 s slack on the stall check (both places) fails it (the server's 5 s hold ends first).
- cancel and job pool tests: counters and hooks, no time limits to slacken.
These three still rely on real time with margins of 5x to 30x. They catch 12 s of slack but not, for example, 4 s. I left
them alone (see the follow-ups).

## Tests
- New/changed: http::tests_connect::a_trickling_server_is_stopped_at_the_deadline.
- Run with the enforcement slackened by 12 s: fails ("the client stopped at its deadline while the server was still
  sending: Timeout", after the 60 s watchdog). The old test passed with the same mutation (14.2 s).
- Without the mutation: passed 5 times, once under 8 busy loops on 4 cores; the test itself takes under a second.

## Checks
Ran: cargo fmt -p lightcraft-fetch --check (ok); cargo clippy -p lightcraft-fetch --lib --tests -D warnings (ok) and
--lib alone (ok); cargo test -p lightcraft-fetch --lib with RUST_TEST_THREADS=2 (42 passed, several runs).
Not run: wasm check (needed only for changes to engine, develop, pipeline, raw or ui-egui; this touches only lightcraft-fetch),
cargo xtask ci, the other crates of the PR (unchanged here), Windows/macOS.

## Replies
PRRT_kwDOU1ac_M7JK9Ph: Agreed, and confirmed: with 12 s of slack in the deadline check, the old test passed. The deadline check now reads a clock a test can hold (test builds only). The test holds it short of the deadline while the server trickles, sets it exactly at the deadline, and expects TooSlow within a watchdog. The server never stops by itself, so any slack fails, however fast the machine is.
REVIEW: The PR's other timeout tests (lookup, shared connect deadline, stalled mirror) each fail when their limit gets 12 s of slack (checked by mutation). The job pool and cancel tests have no time limit to slacken.

## PR body
Replace the trickle-test bullet (whatever it says now about the 2/8/30 s deadlines and the server trickling for 20
deadlines) with:
"The trickle test checks the deadline against a clock the test holds (a test-only hook in `Limits::past_deadline`). The
clock stays short of the deadline while the server trickles, then is set exactly at it. The server never stops by
itself, so a client that lets any time pass its deadline fails, however fast the machine is."
And to the list of test-only additions, add: "a per-thread test clock for the request deadline (crates/fetch/src/http.rs)".
Also remove the leftover editing line "And change the "preview job pool" bullet to:" if it is still in the body.

## Follow-ups
- crates/fetch/src/http.rs `lookup` and `connect_any` compare their deadline with `Instant::now()`, not with
  `deadline_clock()`. The lookup and shared-connect tests could hold a clock in the same way instead of relying on
  real time. Today 12 s of slack fails them, but about 5 s would pass. Not done here so this stays one small change.
- crates/fetch/src/tests.rs a_stalled_server_times_out_and_the_next_mirror_finishes: the 5 s STALL_HOLD is both what
  catches slack (anything above about 4.4 s) and a load margin for a correct client (0.6 s stall).
