# PR #7009 round c2

Branch claude/7009-c2, head 6c2e71034: one commit on the PR head 6c9ff8d5d (not rebased, main not merged).

## Decisions
- Thread 2 (tests.rs:403, scheduler pause leaves no time to enter the wait): already settled by the head for the counter itself. Since 6c9ff8d5d the counter is bumped before the deadline check, so the 1 s shutdown counted a wait whatever the scheduler did. It did not settle what the reviewer asked for. The 1 s step now proved nothing about a real wait (thread 5), and the drop check depended on the job still running after 1 s. Done as asked: shutdown(ZERO) leaves the job running (checked: one live worker), and the counter is compared right before and after the drop.
- Thread 5 (CodeRabbit, pool.rs:407, the counter no longer proves a wait): real. A test-only hook (BEFORE_SLEEP, cfg(test) thread-local) runs in stop() just before wait_timeout, with the worker list locked. The test releases its job there, so the job can only end while shutdown sleeps. shutdown(60 s) must return true and the hook must have run. This does not depend on speed: the job's end has to take the lock that wait_timeout releases. WAITS stays the loop-entry counter.
- Thread 3 (WAITS native-only): real. The helper pool_waits and both callers now have cfg(not(target_arch = "wasm32")). Checked with cargo check --tests --target wasm32-unknown-unknown: the WAITS error is gone. An older, unrelated error remains (follow-up).
- Thread 1 (http.rs:596, trickle test passes when the client gives up before sending): real, reproduced. With the deadline already passed, the head's test passes; the new one fails ("the server never had the request"). Now the server reads the request up to its blank line and signals when it starts trickling. If the client gave up before its request arrived, the test tries again with a longer deadline (0.5, 2, 8, 30 s); this is correct client behaviour, not a bug. The server's end is awaited on a channel with its own watchdog (20 deadlines + 60 s) instead of a join. The server reads with a 60 s timeout, and the wake-up connection ends it at once.
- Thread 4 (http.rs:718, second probe accepts any error): real. The probe now requires a timeout (is_timeout). The test's result must also be a connect error saying "timed out", because a refusal comes at once even with a budget per address.
- Looked over the whole PR diff for the same faults: the interim and Content-Length tests use 60 s limits and wake their listener (c1), and an early wake-up only makes their server write to a closed socket. No other test accepts any error or joins without a bound on a fixture that depends on the client.

## Tests and what fails without the change
- pool_shutdown_reports_workers_and_drop_does_not_wait_again: with stop() skipping the sleep for budgets of 60 s or more, it fails at "shutdown slept waiting for the job". With Drop calling stop() on a stopped pool, it fails at "dropped after a shutdown: no second wait" (6 vs 4). Both mutations were run, then restored.
- a_trickling_server_is_stopped_at_the_deadline: with the deadline set to "now", the head's version passes (the false pass the thread describes) and the new version fails. Both were run.
- addresses_share_one_connect_deadline: a host that refuses later connects could not be produced here, so the stricter check was not shown failing. It runs here (not skipped) and passes.

## Checks
Ran: cargo fmt --check on both crates. cargo clippy -p lightcraft-fetch -p lightcraft-preview --all-targets -D warnings: clean. cargo test --lib for lightcraft-fetch (42 passed) and lightcraft-preview (42 passed) at RUST_TEST_THREADS=2. Under load, 5 rounds of fetch tests_connect and the preview pool_ tests side by side at nice 19 with 8 busy loops on 4 cores: 5/5 passed. cargo check -p lightcraft-preview --lib --tests --target wasm32-unknown-unknown: only the follow-up error below.
Not run: cargo xtask ci --quick, other crates' tests (not touched), Windows and macOS.

## Follow-ups
- crates/preview/src/tests.rs:926 (upstream/main tests.rs:900) uses MAX_QUEUED_BYTES, which is native-only (crates/preview/src/lib.rs:34). The preview lib tests therefore don't compile for wasm32 on main either. This dates from before this PR.

## Thread replies
- PRRT_kwDOU1ac_M7JE1ts: Fixed. The server reads the real request and says when it starts trickling. A client that gave up before its request arrived is retried with a longer deadline instead of passing. The server's end is awaited on a channel with its own watchdog. With the deadline already passed, the old test passed and the new one fails.
- PRRT_kwDOU1ac_M7JE1tw: Since the last round the counter is bumped before the deadline check, so a pause could no longer fail it. As asked, though: shutdown(ZERO) leaves the job running (checked), and the counter is compared right before and after dropping the pool.
- PRRT_kwDOU1ac_M7JE1tz: Fixed. pool_waits and both of its callers are now native-only. A wasm32 test build no longer reports WAITS.
- PRRT_kwDOU1ac_M7JE1t2: Fixed. The second probe must time out, and the test's result must be a connect timeout, so refusals can't make it pass.
- PRRT_kwDOU1ac_M7JFAgQ: Fixed. WAITS stays the loop-entry count. A test-only hook runs just before wait_timeout, and the test releases its job there. A 60 s shutdown must then see the job end, which proves a real sleep without timing.

## PR title
Unchanged: Tests prove timeouts and non-blocking calls without tight wall-clock limits

## PR body
Change the "preview job pool" bullet to:

- preview job pool: waits for workers are counted (a test-only counter, counted on entering the wait). A shutdown with no budget leaves the job running, and a drop after it adds no wait. A lasting budget releases the job only once shutdown really sleeps (a test-only hook), and must see it end. A job that drops its own pool waits for nothing.

Add after the fetch interim-response bullet:

- fetch trickle test: the server confirms it has the request before trickling, a client that gave up before sending is retried with a longer deadline, and the server's end has its own watchdog. Shared connect deadline test: the probe and the result must be timeouts, not refusals.

## Diff against 6c9ff8d5d
```diff
diff --git a/crates/fetch/src/http.rs b/crates/fetch/src/http.rs
index 7847482a2..c464ff71c 100644
--- a/crates/fetch/src/http.rs
+++ b/crates/fetch/src/http.rs
@@ -574,32 +574,58 @@ mod tests_connect {
     /// server is still sending.
     #[test]
     fn a_trickling_server_is_stopped_at_the_deadline() {
-        use std::io::Write;
-        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
-        let port = listener.local_addr().unwrap().port();
-        // trickles for 10 s (20 times the deadline) unless the client hangs up first; returns whether it did
-        let server = std::thread::spawn(move || {
-            let (mut s, _) = listener.accept().unwrap();
-            let _ = s.write_all(
-                b"HTTP/1.1 200 OK
-",
-            );
-            for _ in 0..100 {
-                if s.write_all(b"X").is_err() {
-                    return true;
+        use std::io::{BufRead, Write};
+        use std::sync::mpsc::channel;
+        // a client that gave up before its request reached the server (a machine so loaded the
+        // deadline passed while connecting) is not this case: try again with a longer deadline
+        for deadline in [500, 2_000, 8_000, 30_000].map(Duration::from_millis) {
+            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
+            let port = listener.local_addr().unwrap().port();
+            // once it has the request, trickles for 20 times the deadline unless the client hangs up
+            // first; says when it begins, and at the end whether it saw the hang-up
+            let (began, has_begun) = channel();
+            let (ended, has_ended) = channel();
+            std::thread::spawn(move || {
+                let Ok((mut s, _)) = listener.accept() else { return };
+                let _ = s.set_read_timeout(Some(Duration::from_secs(60)));
+                let mut request = std::io::BufReader::new(s.try_clone().unwrap());
+                let mut line = String::new();
+                loop {
+                    line.clear();
+                    match request.read_line(&mut line) {
+                        Ok(n) if n > 0 && !line.trim().is_empty() => continue,
+                        // the blank line ending the head: the real request, not the wake-up below
+                        Ok(n) if n > 0 => break,
+                        _ => return,
+                    }
                 }
-                std::thread::sleep(Duration::from_millis(100));
+                let _ = s.write_all(b"HTTP/1.1 200 OK\r\n");
+                let _ = began.send(());
+                for _ in 0..deadline.as_millis() / 5 {
+                    if s.write_all(b"X").is_err() {
+                        let _ = ended.send(true);
+                        return;
+                    }
+                    std::thread::sleep(Duration::from_millis(100));
+                }
+                let _ = ended.send(false);
+            });
+            let cancel = AtomicBool::new(false);
+            let limits = Limits { deadline: Some(Instant::now() + deadline), ..limits(&cancel) };
+            let url = Url::parse(&format!("http://127.0.0.1:{port}/t")).unwrap();
+            let r = get(&url, &[], &limits);
+            assert!(matches!(r, Err(HttpError::TooSlow)), "{:?}", r.err());
+            // (a deadline that passed before the client even connected leaves the server waiting to accept)
+            drop(std::net::TcpStream::connect(("127.0.0.1", port)));
+            if has_begun.recv_timeout(Duration::from_secs(60)).is_err() {
+                continue;
             }
-            false
-        });
-        let cancel = AtomicBool::new(false);
-        let limits = Limits { deadline: Some(Instant::now() + Duration::from_millis(500)), ..limits(&cancel) };
-        let url = Url::parse(&format!("http://127.0.0.1:{port}/t")).unwrap();
-        let r = get(&url, &[], &limits);
-        assert!(matches!(r, Err(HttpError::TooSlow)), "{:?}", r.err());
-        // (a deadline that passed before the client even connected leaves the server waiting to accept)
-        drop(std::net::TcpStream::connect(("127.0.0.1", port)));
-        assert!(server.join().unwrap(), "the client hung up while the server was still trickling");
+            // the server ends by itself (20 deadlines at most); a watchdog past that
+            let hung_up = has_ended.recv_timeout(deadline * 20 + Duration::from_secs(60)).expect("the server ends");
+            assert!(hung_up, "the client hung up while the server was still trickling");
+            return;
+        }
+        panic!("the server never had the request, even with a 30 s deadline");
     }
 
     /// A server that answers with interim (1xx) heads one after another is refused after a few, rather than kept
@@ -715,7 +741,8 @@ mod tests_connect {
                 Ok(s) => queued.push(s),
                 // the queue is full: a second try must hang too (not a slow but working connect)
                 Err(e) if is_timeout(&e) => {
-                    return TcpStream::connect_timeout(&addr, Duration::from_secs(1)).is_err().then_some((listener, queued, addr));
+                    let again = TcpStream::connect_timeout(&addr, Duration::from_secs(1));
+                    return again.err().is_some_and(|e| is_timeout(&e)).then_some((listener, queued, addr));
                 }
                 Err(_) => return None,
             }
@@ -741,12 +768,13 @@ mod tests_connect {
             let limits = Limits { connect: deadline * ADDRS, ..limits(&cancel) };
             let t = Instant::now();
             let r = connect_any("unanswered", &vec![addr; ADDRS as usize], Instant::now() + deadline, &limits);
-            let _ = done.send((r.is_err(), t.elapsed()));
+            let _ = done.send((r.err(), t.elapsed()));
         });
         // fail at half of that, without waiting for it
         let half = deadline * ADDRS / 2;
-        let (failed, took) = has_done.recv_timeout(half).expect("the addresses shared one deadline");
-        assert!(failed && took < half, "{took:?}");
+        let (r, took) = has_done.recv_timeout(half).expect("the addresses shared one deadline");
+        // timed out, not refused: refusals come at once even with a budget per address
+        assert!(matches!(&r, Some(HttpError::Connect(m)) if m.contains("timed out")) && took < half, "{r:?} {took:?}");
     }
 
     /// A `Url` built by hand cannot put a line break or space into the request line or the Host header.
diff --git a/crates/preview/src/pool.rs b/crates/preview/src/pool.rs
index 215871d12..15de15546 100644
--- a/crates/preview/src/pool.rs
+++ b/crates/preview/src/pool.rs
@@ -393,6 +393,9 @@ fn close<S, R>(shared: &Shared<S, R>) {
 thread_local! {
     /// How many times [`stop`] waited for a worker to end on this thread (tests count them).
     pub(crate) static WAITS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
+    /// Run by [`stop`] on this thread just before it sleeps waiting for a worker, with the worker
+    /// list locked: a test ends its job here to know the sleep really began (and ended on the job).
+    pub(crate) static BEFORE_SLEEP: std::cell::RefCell<Option<Box<dyn FnOnce()>>> = const { std::cell::RefCell::new(None) };
 }
 
 /// [`JobPool::shutdown`]: wait up to `timeout` for the workers to end, without holding the queue
@@ -408,6 +411,10 @@ fn stop<S, R>(shared: &Shared<S, R>, workers: &mut Vec<std::thread::JoinHandle<(
         #[cfg(test)]
         WAITS.with(|n| n.set(n.get() + 1));
         let Some(left) = timeout.checked_sub(t0.elapsed()).filter(|d| !d.is_zero()) else { break };
+        #[cfg(test)]
+        if let Some(f) = BEFORE_SLEEP.with(|h| h.borrow_mut().take()) {
+            f();
+        }
         live = shared.ended.wait_timeout(live, left).unwrap_or_else(|e| e.into_inner()).0;
     }
     let running: Vec<std::thread::ThreadId> = live.iter().copied().filter(|id| *id != me).collect();
diff --git a/crates/preview/src/tests.rs b/crates/preview/src/tests.rs
index 51f781614..0516bdb3e 100644
--- a/crates/preview/src/tests.rs
+++ b/crates/preview/src/tests.rs
@@ -378,6 +378,7 @@ fn pool_drop_waits_for_running_job() {
     assert!(!queued_ran.load(Ordering::SeqCst), "a job that had not started is discarded");
 }
 
+#[cfg(not(target_arch = "wasm32"))]
 #[test]
 fn pool_shutdown_reports_workers_and_drop_does_not_wait_again() {
     let (mut p, release) = pool_with_a_running_job();
@@ -394,20 +395,33 @@ fn pool_shutdown_reports_workers_and_drop_does_not_wait_again() {
     assert!(p.shutdown(std::time::Duration::from_secs(30)));
     assert_eq!(p.live_workers(), 0);
 
+    // a budget spent before the first look (a thread starved that long) still counts the wait, and
+    // leaves the job running: a drop that waited again would count another
     let (mut p, _release) = pool_with_a_running_job();
-    // a budget spent before the first look (a thread starved that long) still counts the wait
     let before = pool_waits();
     assert!(!p.shutdown(std::time::Duration::ZERO));
     assert!(pool_waits() > before, "shutdown came to wait for the running job");
+    assert_eq!(p.live_workers(), 1, "the job is still running");
     let before = pool_waits();
-    assert!(!p.shutdown(std::time::Duration::from_secs(1)));
-    let waited = pool_waits();
-    assert!(waited > before, "shutdown waited for the running job");
     drop(p);
-    assert_eq!(pool_waits(), waited, "dropped after a shutdown: no second wait");
+    assert_eq!(pool_waits(), before, "dropped after a shutdown: no second wait");
+
+    // a budget that lasts sleeps until the job ends: the job is released only once that sleep began
+    let (mut p, release) = pool_with_a_running_job();
+    let slept = std::rc::Rc::new(std::cell::Cell::new(false));
+    let s = slept.clone();
+    crate::pool::BEFORE_SLEEP.with(|h| {
+        *h.borrow_mut() = Some(Box::new(move || {
+            s.set(true);
+            drop(release);
+        }))
+    });
+    assert!(p.shutdown(std::time::Duration::from_secs(60)), "the job ended while shutdown waited");
+    assert!(slept.get(), "shutdown slept waiting for the job");
 }
 
 /// How many times the job pool has waited for a worker to end, on this thread.
+#[cfg(not(target_arch = "wasm32"))]
 fn pool_waits() -> usize {
     crate::pool::WAITS.with(std::cell::Cell::get)
 }
@@ -422,6 +436,7 @@ fn pool_drop_is_bounded_when_a_job_never_ends() {
     assert!(waited >= std::time::Duration::from_secs(1) && waited < std::time::Duration::from_secs(30), "{waited:?}");
 }
 
+#[cfg(not(target_arch = "wasm32"))]
 #[test]
 fn pool_stops_after_a_job_panicked_and_when_dropped_by_its_own_job() {
     // a worker that unwound is not waited for
```
