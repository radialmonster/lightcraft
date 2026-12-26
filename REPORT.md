# PR #7009 round c1

Branch claude/7009-c1, head 6c9ff8d5d: one commit on the PR head b950fd5035c2fdcc5405db32435475add21c9afc (not rebased, main not merged).

## Decisions
Thread PRRT_kwDOU1ac_M7JEiCV (crates/preview/src/tests.rs:401): real. stop() (crates/preview/src/pool.rs) bumped the test-only WAITS counter after the deadline check, so a test thread starved for the whole 1 s budget before that check counted no wait, and the test failed on correct code. The counter is now bumped on entering the loop with a live worker, before the check. Product code is unchanged (the counter is cfg(test)). The drop-after-shutdown check still holds: Drop returns at once when the pool is stopped.

Follow-up from claude/report-3064-r2-review (fixed here, small and the same kind of fault): endless_interim_responses_are_refused and signed_or_malformed_content_length_is_refused (crates/fetch/src/http.rs) used a 300 ms connect and 1 s stall budget. Under load the client gave up first; the interim test then joined a server thread still blocked in accept(), and the test binary never ended. Both now use `patient` limits (60 s connect and stall), which load can't reach and which these tests don't measure, and both connect once to the listener before the join, as the trickle test already does, so a client that never connected can't leave the server waiting.

Looked over the whole PR diff for the same mistake: no other counter bumped after a deadline check; the other server-thread tests in tests_connect either wake the listener (trickle) or have no server thread.

## Tests
- pool_shutdown_reports_workers_and_drop_does_not_wait_again: now also calls shutdown(Duration::ZERO) with a running job, the deterministic form of a thread starved past its budget, and requires a counted wait. With the counter moved back after the check it fails (tests.rs:401, checked).
- endless_interim_responses_are_refused with the client pointed at a closed port (forcing a connect failure, as load did): with the fix it ends at once with the expected assertion failure; with the wake removed it hangs until killed at 60 s (checked, then restored). That forced variant is not committed: it only shows the hang can no longer happen.

## Checks
Ran: cargo fmt --check (lightcraft-fetch, lightcraft-preview); cargo clippy -p lightcraft-fetch -p lightcraft-preview --all-targets -D warnings: clean; cargo test -p lightcraft-fetch --lib (42 passed) and -p lightcraft-preview --lib (42 passed) at RUST_TEST_THREADS=2; under load, 6 rounds with 8 busy loops on 4 cores, fetch tests_connect and the preview pool_ tests in parallel at nice 19: 6/6 passed.
Not run: cargo xtask ci --quick, the wasm check (only cfg(test) code and tests changed), engine, catalog and raw tests (untouched by this commit), Windows and macOS.

## Follow-ups
None new.

## Thread replies
- PRRT_kwDOU1ac_M7JEiCV: Fixed as suggested: the test-only counter is bumped on entering the wait loop with a live worker, before the deadline check, so a starved test thread still counts it. The test now also shuts down with a zero budget and requires a counted wait; that fails with the old order.

## PR title
Unchanged: Tests prove timeouts and non-blocking calls without tight wall-clock limits

## PR body
Add one bullet after the "preview job pool" bullet (no other change):

- fetch interim-response and Content-Length tests: they check what a server sends, not time, so they use limits load can't reach, and they wake the server's listener before joining it: a client that gave up before connecting left the test binary hanging.

And change the "preview job pool" bullet to:

- preview job pool: waits for workers are counted (a test-only counter, counted on entering the wait, so a starved test thread still counts it): a drop after shutdown adds none, and a job that drops its own pool waits for nothing.

## Diff
```diff
diff --git a/crates/fetch/src/http.rs b/crates/fetch/src/http.rs
index 6d8f30fdd..7847482a2 100644
--- a/crates/fetch/src/http.rs
+++ b/crates/fetch/src/http.rs
@@ -563,6 +563,12 @@ mod tests_connect {
         Limits { connect: Duration::from_millis(300), stall: Duration::from_secs(1), cancel, deadline: None }
     }
 
+    /// Limits a loaded machine can't reach, for tests of what a server sends rather than of time: a
+    /// client starved past [`limits`] gives up, which such a test would take for a bug.
+    fn patient(cancel: &AtomicBool) -> Limits<'_> {
+        Limits { connect: Duration::from_secs(60), stall: Duration::from_secs(60), ..limits(cancel) }
+    }
+
     /// A server that trickles bytes (one per 100 ms, never stalling a full second) is stopped at the
     /// request's deadline instead of holding it for as long as it likes: the request ends while the
     /// server is still sending.
@@ -620,7 +626,9 @@ mod tests_connect {
             });
             let cancel = AtomicBool::new(false);
             let url = Url::parse(&format!("http://127.0.0.1:{port}/t")).unwrap();
-            let r = get(&url, &[], &limits(&cancel)).map(|r| r.status);
+            let r = get(&url, &[], &patient(&cancel)).map(|r| r.status);
+            // a client that never connected leaves the server waiting to accept: wake it, or the join hangs
+            drop(std::net::TcpStream::connect(("127.0.0.1", port)));
             let _ = server.join();
             r
         };
@@ -765,7 +773,9 @@ mod tests_connect {
             });
             let cancel = AtomicBool::new(false);
             let url = Url::parse(&format!("http://127.0.0.1:{port}/f")).unwrap();
-            match get(&url, &[], &limits(&cancel)) {
+            let r = get(&url, &[], &patient(&cancel));
+            drop(std::net::TcpStream::connect(("127.0.0.1", port)));
+            match r {
                 Err(HttpError::Protocol(m)) => assert!(m.contains("bad Content-Length"), "{value:?}: {m}"),
                 Err(e) => panic!("{value:?}: unexpected error {e:?}"),
                 Ok(r) => panic!("{value:?}: malformed Content-Length accepted (status {})", r.status),
diff --git a/crates/preview/src/pool.rs b/crates/preview/src/pool.rs
index 8d1627233..215871d12 100644
--- a/crates/preview/src/pool.rs
+++ b/crates/preview/src/pool.rs
@@ -404,9 +404,10 @@ fn stop<S, R>(shared: &Shared<S, R>, workers: &mut Vec<std::thread::JoinHandle<(
     let t0 = std::time::Instant::now();
     let mut live = shared.live.lock().unwrap_or_else(|e| e.into_inner());
     while live.iter().any(|id| *id != me) {
-        let Some(left) = timeout.checked_sub(t0.elapsed()).filter(|d| !d.is_zero()) else { break };
+        // counted before the deadline check: a caller starved past its budget still came to wait
         #[cfg(test)]
         WAITS.with(|n| n.set(n.get() + 1));
+        let Some(left) = timeout.checked_sub(t0.elapsed()).filter(|d| !d.is_zero()) else { break };
         live = shared.ended.wait_timeout(live, left).unwrap_or_else(|e| e.into_inner()).0;
     }
     let running: Vec<std::thread::ThreadId> = live.iter().copied().filter(|id| *id != me).collect();
diff --git a/crates/preview/src/tests.rs b/crates/preview/src/tests.rs
index 396d419a7..51f781614 100644
--- a/crates/preview/src/tests.rs
+++ b/crates/preview/src/tests.rs
@@ -395,6 +395,10 @@ fn pool_shutdown_reports_workers_and_drop_does_not_wait_again() {
     assert_eq!(p.live_workers(), 0);
 
     let (mut p, _release) = pool_with_a_running_job();
+    // a budget spent before the first look (a thread starved that long) still counts the wait
+    let before = pool_waits();
+    assert!(!p.shutdown(std::time::Duration::ZERO));
+    assert!(pool_waits() > before, "shutdown came to wait for the running job");
     let before = pool_waits();
     assert!(!p.shutdown(std::time::Duration::from_secs(1)));
     let waited = pool_waits();
```
