#3064 round 2: settling the review of claude/3064-clock

Branch: claude/3064-r2, one commit
Head: 8c72d011cb4d6bfe912147327673a1965168d573
Base: 47d9fef1ba0863ad34ed246e7f08b36e9cc82767 (upstream/main, unchanged since round 1)
Replaces: claude/3064-clock (5cd17716b); review in claude/report-3064-review

Root cause (unchanged from round 1)
Tests checked that something was fast by comparing it with a fixed wall-clock time, so they failed on
a loaded machine. Round 1 replaced the times with relations; the review found three tests that no
longer caught the regression they guard, plus tests whose failure took a minute or more.

What changed against round 1
Finding 1, fetch stalled mirror (crates/fetch/src/tests.rs): /stall now holds a connection for
STALL_HOLD = 5 s (8x quick()'s 600 ms stall, shorter than every timeout of Options::default()), so a
client that ignores the configured stall timeout is let go by the server and the count fails. The
wait after the download waits for every stalled connection to end (new ended_stalls counter), not
for a fixed 30 s, so a failure ends right after the holds.

Finding 2, fetch shared connect deadline (crates/fetch/src/http.rs): the test no longer depends on
10.255.255.x. unanswered_address() fills the accept queue of a local listener until a connect hangs
(and a second one hangs too), giving an address that never answers on Linux and macOS. connect_any
gets 10 copies of it, a 1.5 s deadline and a 15 s connect timeout, on a helper thread; the test
waits at most half of what a budget per address would take (7.5 s) and asserts it failed sooner.
Where the system refuses connections to a full queue (Windows, likely), the test records a skip
through lightcraft_testkit::skip!(System, ...) instead of passing silently; fetch gets testkit as a
dev-dependency for that.

Finding 3, preview pool (crates/preview/src/pool.rs, tests.rs): stop() counts its waits in a
test-only thread_local WAITS (cfg(test), like catalog's rules::EVALUATED). The tests assert that
shutdown with a job running waits (shows the counter works), that drop after shutdown adds no wait,
and that a job dropping its own pool waits for nothing. The test logger is gone, which also settles
the nit about log::set_logger(..).unwrap().

Nits
- Lookup "the resolver never ran": now deterministic. The resolver after Cancel carries a drop guard
  and a ran flag; the test waits until the resolver is dropped (by lookup, or by its thread after it
  ran) and then asserts it never ran.
- Trickle: the server trickles for 10 s instead of 60 s, so a deadline check with 10 s or more of
  slack fails (checked with 12 s of slack).
- Failure durations (all now seconds): trickle 10 s, lookup 10 s (resolver holds 10 s, not 60),
  stall about 10 s, shared deadline 9.5 s including 2 s set-up, cancel 6 s, availability 5 s (probe
  holds 5 s, not 60, and answered is checked after each call), preview 2 to 3 s, catalog 0.04 s,
  map track 1.1 s, raw at once.
- Catalog: the 25-deep chain was minutes of exponential work when the memo breaks. The test now asks
  the 13th album first (12 deep, at most 13 x 20 evaluations), so a broken memo fails there in
  milliseconds, then the 26th as before.
- Map track: the 60 s guard thread (which kept spinning after a failure) is gone. ranks() counts the
  distances it works out in a test-only thread_local MEASURED; a still track of 20 000 points must
  take between 1 and 2n distances and draw at most 3 points. 20 000 instead of 200 000 so that a
  quadratic pass ends in a second.

Product code: none changed outside cfg(test). The two counters (pool.rs WAITS, track.rs MEASURED)
compile only in test builds.

Each test fails with the code it guards broken (all run, RUST_TEST_THREADS=2, debug)
- stall: Limits built with Options::default().stall_timeout (reviewer's revert): fails at
  tests.rs:408 in 10.4 s.
- trickle: past_deadline() always false: fails in 10.0 s; deadline plus 12 s of slack: fails in 10.0 s.
- lookup: no timeout in the wait loop: fails in 10.0 s; no cancel check in the loop: fails in 10.3 s;
  no cancel check before spawning the resolver: fails in 0.55 s (round 1's check could not see this).
- shared deadline: connect_timeout(a, limits.connect) per address (reviewer's and round 1's revert):
  fails in 9.5 s; deadline - now worked out once and given to every address (reviewer's revert):
  fails in 9.5 s.
- cancel: the HTTP limits given a cancel flag that is never set: fails in 6.0 s.
- preview: Drop without the `stopped` check: fails in 3.1 s; wait loop `while !live.is_empty()`
  (reviewer's revert): fails in 2.0 s.
- catalog: ANSWERS memo ignored: fails in 0.04 s at the 13-album step; also with pass_answer ignored:
  same. (Ignoring pass_answer alone does not change the count: ANSWERS still covers it.)
- availability: exists() waiting for the cached answer: fails in 5.0 s.
- map track: flat short-circuit removed: fails at once (64n distances); flat check and work budget
  both removed: fails in 1.1 s.
- raw: craft-libs check_image without the sample limit (local patched copy through a temporary
  [patch]): fails with Corrupt("4 bytes of image data cannot hold 3600000000 samples").
All restored afterwards; the tree was clean before committing.

Load (test process at nice 19, pinned with 8 busy loops to CPU 0, RUST_TEST_THREADS=2, 4 cores)
- fetch trickle, lookup, shared deadline, stall, cancel: 20/20 (about 15 s per run).
- preview pool_*: 10/10. catalog chain: 10/10. engine availability and map track: 10/10.
  raw hostile dimensions: 10/10.

Checks
- cargo fmt --all --check: clean.
- cargo xtask ci --quick --base upstream/main: stopped at clippy. cargo clippy --workspace --all-targets
  --keep-going -D warnings reports only clippy::drop_non_drop in ui-egui test files this branch does not
  touch (point_color_controls_tests.rs, history_sdk_action_tests.rs, date_picker/interaction_tests.rs,
  icon_button_tests.rs, tests_text_button.rs), new with rustc/clippy 1.98.1 here, so it fails on main
  too. No clippy finding in fetch, preview, catalog, raw or engine. The ci test step did not run.
- Tests run directly instead (RUST_TEST_THREADS=2, debug): fetch, preview, catalog, raw all targets
  (all passed, 0 failed); engine lib 4130 passed, 0 failed, 12 ignored (as on main).
- cargo xtask layers: OK. cargo xtask wasm: OK (after installing the wasm32 target).

Not run: the engine integration tests, the Windows and macOS legs (the shared-deadline set-up is only exercised on Linux here; on a
system that refuses full-queue connections it skips), ui-egui.

Fixes or Part of
I could not read the issue text in this session (no API access to storytold/lightcraft). The
issue's list as recorded in round 1 (claude/report-3064) is: engine availability.rs:575, fetch
http.rs:592, :640, :651, :669, fetch tests.rs:383, :401, preview tests.rs:401, :445, catalog
tests.rs:1095, raw robust.rs:114. Every item is settled here, so the draft says "Fixes #3064". If
the issue lists more than that, change it to "Part of #3064".

Follow-ups (not in the issue's list, unchanged here; they passed under the same load in round 1)
Upper limits of a second or less remain in engine face_download.rs:382, :549, model_download.rs:520,
devices.rs:292/302, tests/segment.rs:235/247/276/301, import/files.rs:619/634,
import/tests_pool.rs:157, segment/paste/tests.rs:837, denoise/gpu_tests.rs:313; 5 to 10 s limits in
map/tests_service.rs:610, preset_import.rs:964, gpu/src/vram.rs:295, catalog keywords/tests.rs:825,
meta xmp/tests.rs:603. preview pool_drop_is_bounded_when_a_job_never_ends still asserts a time
window (at least 1 s and under 30 s) but with wide slack.

Draft PR

Title: Tests prove timeouts and non-blocking calls without tight wall-clock limits

Body:

Fixes #3064

Several tests checked that something was fast by measuring it against a fixed time, so they failed
on a loaded machine. On main, with the test process at low priority and pinned to one core with
busy processes, the hung name lookup, stalled mirror and cancel tests in lightcraft-fetch failed
every run, and so did the still-track test in the map module. Each test now shows what it is about
without a tight clock, and each still fails within seconds when the code it guards is broken:

- fetch: a trickling server is stopped by the deadline while it is still sending; a hung name
  lookup returns (timed out, and on Cancel) while the resolver is still blocked, and a lookup asked
  for after Cancel never runs its resolver; a stalled mirror is let go by the client before the
  server gives up, after a hold shorter than any default timeout; Cancel is set once the first
  bytes are in, and the part file is partial.
- fetch shared connect deadline: no longer relies on non-routable addresses hanging. A local
  listener with a full accept queue gives an address that never answers; ten copies of it must all
  fail within half the time a budget per address would take. Where the system refuses such
  connections, the test is recorded as skipped.
- availability: the probe is held until both calls have returned.
- preview job pool: waits for workers are counted (a test-only counter): a drop after shutdown adds
  none, and a job that drops its own pool waits for nothing.
- catalog: a chain of smart albums is counted in evaluations, 12 deep and then 25 deep.
- raw: the hostile DNG must be refused by the size limit.
- map track: a still track is simplified with one distance per point (a test-only counter).

No product code changed outside test builds.

Each changed test was run against the code it guards, broken on purpose (the stall timeout
ignored, the deadline ignored or given 12 s of slack, the lookup timeout or either cancel check
removed, a connect budget per address, cancel ignored, `exists` waiting for the answer, the pool
waiting again or for itself, the smart-album memo removed, the sample limit removed, the track
simplifier's flat check and budget removed): each fails, in 10 s or less. With the code intact
they pass 10 to 20 times in a row under the load described above.

Checks: cargo fmt; clippy -D warnings --all-targets (no findings in the crates touched; the
workspace run fails on main's ui-egui tests with clippy 1.98); tests of fetch, preview, catalog and raw,
engine lib tests, cargo xtask layers and wasm. Not run: the engine integration tests, ui-egui, the
Windows and macOS legs.
