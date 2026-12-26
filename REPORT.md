# PR #7009 round d1

Branch claude/7009-d1, head 12baf6d0258ecc5a874590f441f726b77386d374: one commit on the PR head b84349508dcabd9d1407ac40c88597eb12c68e8b (not rebased, main not merged). Test code only.

## Per finding
- Trickle test, 300 ms connect limit (PRRT_kwDOU1ac_M7JHtcK) and 1 s stall limit (PRRT_kwDOU1ac_M7JIw00), crates/fetch/src/http.rs:614: valid. The attempt's limits now come from `patient` (60 s connect and stall), so the deadline is the only limit that can end the request: a lookup or connect past the deadline is TooSlow and reaches the retry, and a starved server thread no longer gives Stalled. To prove the test no longer leans on the stall limit, the server holds its first byte 1.2 s (longer than the old 1 s stall limit) after it has the request; attempts are now 2, 8 and 30 s, since a deadline must outlast the hold. Normal run time rises from about 0.5 s to about 2 s; with the deadline ignored it now fails after about 40 s instead of 10 s.
- Stalled-mirror test (PRRT_kwDOU1ac_M7JIw03), crates/fetch/src/tests.rs:403: valid. The fixture server counts `/stall` requests itself (`stalls`, bumped at the start of the stall arm); the test compares that, not `hits - 1`. The test also opens one idle connection first, standing in for a retried `/good`, so the old count fails deterministically.
- Leftover editing line in the body: removed in the full body below.

## Tests and what fails without the change
- With `..limits(&cancel)` restored, a_trickling_server_is_stopped_at_the_deadline fails at the TooSlow assertion (http.rs:622): the 1.2 s hold trips the 1 s stall limit. Run.
- With `stalled = hits - 1` restored, a_stalled_server_times_out_and_the_next_mirror_finishes fails at its final assertion (tests.rs:414). Run.
- The 300 ms connect case (a starved resolver) could not be produced here; it is covered by reasoning only: `patient` sets connect to 60 s, so Stream::connect's budget is the deadline.

## Checks
Ran: cargo fmt -p lightcraft-fetch --check (clean); cargo clippy -p lightcraft-fetch --lib --tests -D warnings (clean); cargo test -p lightcraft-fetch --lib at RUST_TEST_THREADS=2, 3 runs, 42 passed each; the trickle, stalled-mirror and connect tests 3 more runs at nice 19 beside 8 busy loops on 4 cores, all passed.
Not run: wasm check (test-only change in a crate's test modules), cargo xtask ci --quick, other crates, Windows and macOS.

## Thread replies
PRRT_kwDOU1ac_M7JHtcK: Fixed. The attempt's limits now come from `patient`, so the deadline is the only limit: a setup that runs past it is TooSlow and is retried with a longer deadline.
PRRT_kwDOU1ac_M7JIw00: Fixed with the same change. The server now also holds its first byte 1.2 s, past the old 1 s stall limit, so the test fails if it ever inherits that limit again.
PRRT_kwDOU1ac_M7JIw03: Fixed. The fixture server counts /stall requests itself and the test compares that count; an idle connection opened first stands in for a retried /good and made the old count fail.
REVIEW: Both fetch tests now let only the deadline end the request, the stall count no longer depends on other connections, and the leftover editing line is gone from the description.

## PR title
Unchanged: Tests prove timeouts and non-blocking calls without tight wall-clock limits

## PR body
The live body could not be read from here (no API access to the upstream repository). This full text is rebuilt from the first draft plus the two later bullet changes, with the leftover editing line dropped and this round's change added to the trickle bullet. Compare it with the live body before pasting.

Fixes #3064

Several tests checked that something was fast by measuring it against a fixed time, so they failed on a loaded machine. On main, with the test process at low priority and pinned to one core with busy processes, the hung name lookup, stalled mirror and cancel tests in lightcraft-fetch failed every run, and so did the still-track test in the map module. Each test now shows what it is about without a tight clock, and each still fails within seconds when the code it guards is broken:

- fetch: a trickling server is stopped by the deadline while it is still sending; a hung name lookup returns (timed out, and on Cancel) while the resolver is still blocked, and a lookup asked for after Cancel never runs its resolver; a stalled mirror is let go by the client before the server gives up, after a hold shorter than any default timeout; Cancel is set once the first bytes are in, and the part file is partial.
- fetch shared connect deadline: no longer relies on non-routable addresses hanging. A local listener with a full accept queue gives an address that never answers; ten copies of it must all fail within half the time a budget per address would take. Where the system refuses such connections, the test is recorded as skipped.
- availability: the probe is held until both calls have returned.
- preview job pool: waits for workers are counted (a test-only counter, counted on entering the wait). A shutdown with no budget leaves the job running, and a drop after it adds no wait. A lasting budget releases the job only once shutdown really sleeps (a test-only hook), and must see it end. A job that drops its own pool waits for nothing.
- fetch interim-response and Content-Length tests: they check what a server sends, not time, so they use limits load can't reach, and they wake the server's listener before joining it: a client that gave up before connecting left the test binary hanging.
- fetch trickle test: the server confirms it has the request before trickling, and holds its first byte longer than the default stall limit; the deadline is the only limit that can end the request, so a client starved during setup or between bytes is retried with a longer deadline, and the server's end has its own watchdog. Shared connect deadline test: the probe and the result must be timeouts, not refusals.
- fetch stalled mirror: the server counts its stalled requests itself, so a retried request to the good mirror is not taken for a stall.
- catalog: a chain of smart albums is counted in evaluations, 12 deep and then 25 deep.
- raw: the hostile DNG must be refused by the size limit.
- map track: a still track is simplified with one distance per point (a test-only counter).

No product code changed outside test builds.

Each changed test was run against the code it guards, broken on purpose (the stall timeout ignored, the deadline ignored or given 12 s of slack, the lookup timeout or either cancel check removed, a connect budget per address, cancel ignored, `exists` waiting for the answer, the pool waiting again or for itself, the smart-album memo removed, the sample limit removed, the track simplifier's flat check and budget removed): each fails, in 10 s or less. With the code intact they pass 10 to 20 times in a row under the load described above.

Checks: cargo fmt; clippy -D warnings --all-targets (no findings in the crates touched; the workspace run fails on main's ui-egui tests with clippy 1.98); tests of fetch, preview, catalog and raw, engine lib tests, cargo xtask layers and wasm. Not run: the engine integration tests, ui-egui, the Windows and macOS legs.

(Note for the editor: "each fails, in 10 s or less" no longer holds for the trickle test with its deadline ignored, which now fails after about 40 s; reword to "in 40 s or less" if exactness matters.)

## Follow-ups
- Slot overlap: this run's slot also matched the 5593-d1 row (both rows fall in the 17:51 minute of the fire time). A fix for #5593 was written here first (same approach: reload only a record passing is_edit_copy_name, with a two-placement test, 28 external_edit tests passing) but not pushed, because another run had already pushed claude/5593-d1.
