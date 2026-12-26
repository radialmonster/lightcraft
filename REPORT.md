# #3064: tests that assert on wall-clock time

Branch: claude/3064-clock (one commit)
Head: 5cd17716b4d9d11bb3cfe99dce1a1bd3a0a9d771
Base: 47d9fef1ba0863ad34ed246e7f08b36e9cc82767 (upstream/main when committed)

## What I could and could not read

This session had no API access to storytold/lightcraft (only to the fork), so I could not read the
issue text, its comments, the PRs linked from it or the list of open PRs. I worked from the task's
list and from git history: #4323, #4705 and #5555 only touched crates/ui-egui (coverage-aware
deadlines for UI waits, `headless::test_wait`). Open PR #3120 (fetched by ref) touches only
crates/ui-egui, so it does not overlap. I could not check other open PRs for the same tests.

## Still on main before this change (the task's list, all still present)

- crates/engine/src/availability.rs:575, probe callers asserted < 150 ms
- crates/fetch/src/http.rs:592 (< 3 s), :640 (< 2 s), :651 (>= 100 ms and < 1 s), :669 (< 1.5 s)
- crates/fetch/src/tests.rs:383 (< 4 s), :401 (< 3 s)
- crates/preview/src/tests.rs:401 and :445 (< 1 s)
- crates/catalog/src/tests.rs:1095 (< 2 s)
- crates/raw/tests/it/robust.rs:114 (< 2 s)

Search of all crates' tests for more upper limits (ui-egui left to #3120) found, beyond hang
guards of 20 s and more: engine face_download.rs:382 (< 500 ms), :549 and model_download.rs:520
(< 900 ms), devices.rs:292/302 (< SLOW/2), tests/segment.rs:235/247/276/301 (< 1 s, < 500 ms),
import/files.rs:619/634 (< 2 s, < 500 ms), import/tests_pool.rs:157 (< 3 s),
segment/paste/tests.rs:837 (< 1 s), denoise/gpu_tests.rs:313 (< 500 ms),
map/tests_service.rs:610 (< 5 s), map/tests_track.rs:181 (< 5 s), preset_import.rs:964 (< 5 s),
apple_photos/tests.rs:377/386/393 (macOS only), gpu/src/vram.rs:295 (< 5 s),
catalog/src/keywords/tests.rs:825 (< 10 s), meta/src/xmp/tests.rs:603 (< 10 s).

## Reproduction (main, debug test binaries, 4 cores)

Busy loops pinned to CPU 0 with the test binary pinned there too (`taskset -c 0`,
RUST_TEST_THREADS=2): 8 and then 32 spinners at equal priority, and 4 parallel copies of the whole
fetch suite: nothing failed (fetch 10/10 and 12/12, preview, catalog, raw 12/12 each). The
scheduler favours threads waking from sleep, so plain spinners do not starve these tests. With the
test process at `nice -n 19` against 8 spinners on the same core (a heavily oversubscribed
runner), on main:
- fetch a_hung_name_lookup_times_out_and_can_be_cancelled: failed 5/5 (cancel part took 1.34 s)
- fetch a_stalled_server_times_out_and_the_next_mirror_finishes: failed 5/5 (5.26 s)
- fetch cancel_stops_quickly_and_keeps_the_part_for_later: failed 5/5 (the 400 ms timer fired
  before any byte arrived, part file empty)
- engine map::tests_track::a_logger_lying_still_costs_nothing_and_draws_little: failed 3/3
- passed under that load: the other two fetch tests, availability (3/3, and 10/10 with 32
  spinners), preview pool tests, catalog chain, raw hostile dimensions (5/5 and 10/10 each), and
  the other 11 engine tests of the list above that run on Linux (3/3).

After the change, same load (nice 19, 8 spinners, CPU 0): the five fetch tests 20/20, availability
plus map track 10/10, preview pool_* 10/10, catalog chain 10/10, raw hostile dimensions 10/10.

## What changed (tests only, no product code, no new environment variable)

- fetch trickling server: the server trickles for up to a minute and reports whether the client
  hung up first; the test asserts TooSlow and that the client hung up while the server was still
  sending. (A deadline that passes before the client connects is handled: the test wakes the
  server's accept, which I hit under load in a first version.)
- fetch hung name lookup: the resolver blocks on a channel; the lookup must return (timed out, and
  Cancelled) while the resolver is still blocked. Cancel is set once the resolver has started, in
  place of the 100 ms sleep and its lower bound, which proves "while waiting, not before it starts"
  directly. A lookup after Cancel is shown never to start the resolver.
- fetch shared connect deadline: only a time can show this, so the per-address connect timeout is
  120 s and the bound is 30 s: only a per-address timeout (or a hang) reaches it.
- fetch stalled mirror: the /stall handler holds the connection until the client hangs up (60 s
  guard) and counts the hang-ups; the test asserts every stalled connection was let go by the client.
- fetch cancel: Cancel is set from the progress callback once bytes are in, with 60 s
  connect/stall timeouts so a starved server is not taken for a stall; asserts Cancelled and a
  partial part file, then the resume.
- engine availability: the probe blocks until the test releases it; asserts no probe had answered
  when both calls returned.
- preview pool: a test logger counts, per thread, the warning the pool logs each time a wait ends
  with jobs still running. "No second wait" is: drop after shutdown adds no warning (and the
  shutdown itself adds one, so the probe is shown to work); "never waits for itself": the job that
  drops its pool logs none.
- catalog chain of 25 smart albums: counts evaluations with the existing test counter
  rules::EVALUATED, at most one per album and photo.
- raw hostile DNG: asserts RawError::Limit (refused by the size limit) instead of < 2 s.
- engine map track: runs on a thread with a 60 s hang guard (unloaded it takes 0.02 s; the work is
  already capped by a per-point budget, so only a quadratic pass, hours, would reach it).

## Each changed test still fails with the code it guards broken

- trickle: Limits::past_deadline always false -> fails (Io reset after the server's minute).
- lookup: no timeout in lookup's loop -> fails (Ok([]) instead of timed out); separately, no cancel
  check in the loop -> fails at the Cancelled assertion.
- shared deadline: connect_timeout(a, limits.connect) per address, run against a local listener
  with a full backlog (the 10.255.255.x addresses are refused at once here) -> fails at 120.1 s;
  the fixed code passes against the same listener in 0.4 s.
- stall: retry never reports Stalled -> fails ("2 stalled", none let go by the client).
- cancel: retry ignores the cancel flag -> fails (Ok(()) instead of Cancelled).
- availability: exists() waits for the worker's answer -> fails (Some(true) instead of None).
- preview: Drop without the `stopped` check -> fails (3 warnings, not 2); stop() also waiting for
  the calling worker -> fails (1 warning, not 0).
- catalog: smart_album_holds without its per-question memo -> exponential: at 25 deep it ran for
  minutes (as the old test would); on a 12-deep copy (demo only) it fails with 81 900 evaluations.
- raw: craft-libs tiffraw::check_image without the sample limit (local patched copy) -> fails
  (Corrupt "4 bytes of image data cannot hold 3600000000 samples"; the old timed test passed
  that, since a later check refuses it quickly too).
- map track: ranks() without the flat short-circuit and work budget -> fails at the 60 s guard.

## Checks

Ran: cargo fmt --all --check (clean); cargo clippy -D warnings --all-targets for lightcraft-fetch,
-preview, -catalog, -raw, -engine (clean; fetch re-run after its last edit, clean);
cargo xtask layers (OK); RUST_TEST_THREADS=2 cargo test for fetch, preview, catalog, raw (all
targets, 956 passed, 0 failed); RUST_TEST_THREADS=2 cargo test -p lightcraft-engine --lib (4130
passed, 0 failed, 12 ignored as on main). Engine integration tests were not run.
Not run: cargo xtask ci / ci --quick, the wasm check (no shared product code changed), ui-egui.

## Not changed here (named for follow-up)

The engine, gpu, catalog keywords and meta limits listed above passed under the load here and are
not in the issue's list; apple_photos is macOS-only. Follow-up: addresses_share_one_connect_deadline
proves nothing where 10.255.255.x is refused at once (as here); only CI hosts where those addresses
hang exercise it. Other fetch tests still use the 600 ms stall timeout of `quick()`; none failed
under the load here.

## Draft PR

Title: Tests prove timeouts and non-blocking calls without tight wall-clock limits

Body:

Part of #3064

Several tests checked that something was fast by measuring it against a fixed time, so they failed
on a loaded machine. Reproduced on main with the test process at low priority and pinned to one
core with busy processes: the hung name lookup, stalled mirror and cancel tests in lightcraft-fetch
failed every run, and so did the still-track test in the map module. Each test now shows what it is
about without the clock:

- fetch: a trickling server is stopped by the deadline while it is still sending; a hung name
  lookup returns (timed out, and on Cancel) while the resolver is still blocked, and Cancel is set
  once the resolver has started; a stalled mirror is let go by the client, not by the server;
  Cancel is set once the first bytes are in, and the part file is partial. The shared connect
  deadline can only be shown by time: the per-address timeout is now 120 s and the bound 30 s, so
  only a per-address timeout or a hang reaches it.
- availability: the probe is held until both calls have returned.
- preview job pool: "no second wait" and "never waits for itself" are counted through the warning
  the pool logs each time a wait ends with jobs still running.
- catalog: the 25-deep chain of smart albums is counted in evaluations (at most one per album and
  photo) with the existing test counter.
- raw: the hostile DNG must be refused by the size limit.
- map track: a still track is simplified under a 60 s hang guard.

Tests only; no product code or environment variable changed.

Each changed test was checked against the code it guards, broken on purpose (deadline ignored,
lookup timeout or cancel removed, a per-address connect timeout, stall detection removed, cancel
ignored, `exists` waiting for the answer, the pool waiting again or for itself, the smart-album
memo removed, the sample limit removed, the track simplifier's budget removed): each fails.
After the change the tests pass 10 to 20 times in a row under the same load.

Checks: cargo fmt; clippy -D warnings --all-targets for the five crates touched; their tests at
RUST_TEST_THREADS=2; cargo xtask layers. Not run: the wasm check (no shared code changed).

Still open for #3064: tighter upper limits elsewhere in engine (downloads, devices, segment, import,
paste, GPU denoise set-up, map tiles, preset import), gpu VRAM query, catalog keywords and meta
XMP, which passed under the same load.

## Exact diff

```diff
diff --git a/crates/catalog/src/tests.rs b/crates/catalog/src/tests.rs
index cc2b5f490..288732584 100644
--- a/crates/catalog/src/tests.rs
+++ b/crates/catalog/src/tests.rs
@@ -1075,7 +1075,7 @@ fn summaries_name_merged_album_and_recently_added() {
 
 /// A chain of smart albums each testing the one before twice ("all of: album is X(k-1), album is
 /// X(k-1)") costs a pass per album, not 2^depth: each album's answer for a photo is worked out once
-/// per question. 25 albums deep stays instant.
+/// per question, at most once per album and photo however deep the chain goes.
 #[test]
 fn chains_of_smart_albums_stay_linear() {
     let mut c = Catalog::new();
@@ -1090,9 +1090,10 @@ fn chains_of_smart_albums_stay_linear() {
     for i in 0..20 {
         photo(&mut c, &format!("p{i}.jpg"), "2026-09-01T10:00:00");
     }
-    let start = std::time::Instant::now();
+    crate::rules::EVALUATED.with(|n| n.set(0));
     assert_eq!(c.album_count(AlbumId(26)), 20);
-    assert!(start.elapsed() < std::time::Duration::from_secs(2), "took {:?}", start.elapsed());
+    let worked = crate::rules::EVALUATED.with(std::cell::Cell::get);
+    assert!(worked <= 26 * 20, "{worked} evaluations for 26 albums of 20 photos");
 }
 
 /// A smart album's own album filter (not only its rules) counts in loops: A filtered to "in A" is
diff --git a/crates/engine/src/availability.rs b/crates/engine/src/availability.rs
index 93112f9d8..df75dc4e8 100644
--- a/crates/engine/src/availability.rs
+++ b/crates/engine/src/availability.rs
@@ -557,11 +557,17 @@ mod tests {
         let caller = std::thread::current().id();
         let on_caller = Arc::new(AtomicUsize::new(0));
         let c = on_caller.clone();
+        // a sleeping NAS: every probe waits until the test lets it answer
+        let answered = Arc::new(AtomicUsize::new(0));
+        let done = answered.clone();
+        let (release, released) = std::sync::mpsc::channel::<()>();
+        let released = Mutex::new(released);
         a.set_probe(Arc::new(move |p| {
             if std::thread::current().id() == caller {
                 c.fetch_add(1, Ordering::SeqCst);
             }
-            std::thread::sleep(Duration::from_millis(200)); // a sleeping NAS
+            let _ = released.lock().unwrap().recv_timeout(Duration::from_secs(60));
+            done.fetch_add(1, Ordering::SeqCst);
             p == "here"
         }));
         let woke = Arc::new(AtomicUsize::new(0));
@@ -569,10 +575,10 @@ mod tests {
         a.run_in_background(Arc::new(move || {
             w.fetch_add(1, Ordering::SeqCst);
         }));
-        let t0 = std::time::Instant::now();
         assert_eq!(a.exists("here"), None, "unknown at first");
         assert_eq!(a.exists("gone"), None);
-        assert!(t0.elapsed() < Duration::from_millis(150), "the caller never waits for the probe");
+        assert_eq!(answered.load(Ordering::SeqCst), 0, "the caller never waits for the probe");
+        drop(release);
         let deadline = std::time::Instant::now() + Duration::from_secs(20);
         while (a.exists("here").is_none() || a.exists("gone").is_none()) && std::time::Instant::now() < deadline {
             std::thread::sleep(Duration::from_millis(10));
diff --git a/crates/engine/src/map/tests_track.rs b/crates/engine/src/map/tests_track.rs
index ee966d2f6..6d476e8d4 100644
--- a/crates/engine/src/map/tests_track.rs
+++ b/crates/engine/src/map/tests_track.rs
@@ -174,11 +174,13 @@ fn poles_nan_and_degenerate_tracks_never_crash() {
 fn a_logger_lying_still_costs_nothing_and_draws_little() {
     let mut pts = vec![(46.0, 7.0); 200_000];
     pts.push((46.001, 7.001));
-    let t0 = std::time::Instant::now();
-    let shape = TrackShape::new([pts]);
-    let level = shape.level(18);
-    assert!(level.points <= 3, "{}", level.points);
-    assert!(t0.elapsed().as_secs_f64() < 5.0, "{:?}", t0.elapsed());
+    // linear work takes a blink; only a pass per point over 200 000 points (hours) reaches the guard
+    let (done, has_done) = std::sync::mpsc::channel();
+    std::thread::spawn(move || {
+        let _ = done.send(TrackShape::new([pts]).level(18).points);
+    });
+    let points = has_done.recv_timeout(std::time::Duration::from_secs(60)).expect("simplifying a still track never hangs");
+    assert!(points <= 3, "{points}");
 }
 
 #[test]
diff --git a/crates/fetch/src/http.rs b/crates/fetch/src/http.rs
index 634f161d3..ad40eda1a 100644
--- a/crates/fetch/src/http.rs
+++ b/crates/fetch/src/http.rs
@@ -564,33 +564,36 @@ mod tests_connect {
     }
 
     /// A server that trickles bytes (one per 100 ms, never stalling a full second) is stopped at the
-    /// request's deadline instead of holding it for as long as it likes.
+    /// request's deadline instead of holding it for as long as it likes: the request ends while the
+    /// server is still sending.
     #[test]
     fn a_trickling_server_is_stopped_at_the_deadline() {
         use std::io::Write;
         let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
         let port = listener.local_addr().unwrap().port();
+        // trickles for a minute unless the client hangs up first; returns whether it did
         let server = std::thread::spawn(move || {
             let (mut s, _) = listener.accept().unwrap();
             let _ = s.write_all(
                 b"HTTP/1.1 200 OK
 ",
             );
-            for _ in 0..100 {
+            for _ in 0..600 {
                 if s.write_all(b"X").is_err() {
-                    break;
+                    return true;
                 }
                 std::thread::sleep(Duration::from_millis(100));
             }
+            false
         });
         let cancel = AtomicBool::new(false);
         let limits = Limits { deadline: Some(Instant::now() + Duration::from_millis(500)), ..limits(&cancel) };
         let url = Url::parse(&format!("http://127.0.0.1:{port}/t")).unwrap();
-        let t = Instant::now();
         let r = get(&url, &[], &limits);
         assert!(matches!(r, Err(HttpError::TooSlow)), "{:?}", r.err());
-        assert!(t.elapsed() < Duration::from_secs(3), "stopped near the deadline: {:?}", t.elapsed());
-        drop(server);
+        // (a deadline that passed before the client even connected leaves the server waiting to accept)
+        drop(std::net::TcpStream::connect(("127.0.0.1", port)));
+        assert!(server.join().unwrap(), "the client hung up while the server was still trickling");
     }
 
     /// A server that answers with interim (1xx) heads one after another is refused after a few, rather than kept
@@ -626,31 +629,53 @@ mod tests_connect {
         assert!(matches!(&r, Err(HttpError::Protocol(m)) if m.contains("interim")), "{r:?}");
     }
 
-    /// A name lookup that hangs is given up on at the connect timeout, and Cancel stops it at once (issue #1532).
+    /// A name lookup that hangs is given up on at the connect timeout, and Cancel stops it at once (issue #1532):
+    /// both return while the resolver is still blocked.
     #[test]
     fn a_hung_name_lookup_times_out_and_can_be_cancelled() {
+        use std::sync::mpsc::{Receiver, Sender, channel};
+        /// A resolver that says when it starts, then blocks until released (or a minute passes), then says it ended.
+        fn hung(started: Sender<()>, release: Receiver<()>, ended: Sender<()>) -> impl FnOnce() -> std::io::Result<Vec<SocketAddr>> + Send + 'static {
+            move || {
+                let _ = started.send(());
+                let _ = release.recv_timeout(Duration::from_secs(60));
+                let _ = ended.send(());
+                Ok(Vec::new())
+            }
+        }
         let cancel = AtomicBool::new(false);
-        let slow = || {
-            std::thread::sleep(Duration::from_secs(10));
-            Ok(Vec::new())
-        };
-        let t = Instant::now();
-        let r = lookup("slow.example", slow, Instant::now() + Duration::from_millis(300), &limits(&cancel));
+        let (started, has_started) = channel();
+        let (release, released) = channel();
+        let (ended, has_ended) = channel();
+        let r = lookup("slow.example", hung(started.clone(), released, ended.clone()), Instant::now() + Duration::from_millis(300), &limits(&cancel));
         assert!(matches!(&r, Err(HttpError::Connect(m)) if m.contains("timed out")), "{r:?}");
-        assert!(t.elapsed() < Duration::from_secs(2), "{:?}", t.elapsed());
+        assert!(has_ended.try_recv().is_err(), "returned while the resolver was still blocked");
+        drop(release);
+        has_ended.recv_timeout(Duration::from_secs(60)).unwrap();
+        has_started.recv_timeout(Duration::from_secs(60)).unwrap();
         // Cancel while the lookup is waiting on the resolver, not before it starts
-        let t = Instant::now();
-        let r = std::thread::scope(|scope| {
-            scope.spawn(|| {
-                std::thread::sleep(Duration::from_millis(100));
+        let (release, released) = channel();
+        let (r, has_started) = std::thread::scope(|scope| {
+            let canceller = scope.spawn(|| {
+                has_started.recv_timeout(Duration::from_secs(60)).unwrap();
                 cancel.store(true, Ordering::Relaxed);
+                has_started
             });
-            lookup("slow.example", slow, Instant::now() + Duration::from_secs(30), &limits(&cancel))
+            let r =
+                lookup("slow.example", hung(started.clone(), released, ended.clone()), Instant::now() + Duration::from_secs(600), &limits(&cancel));
+            (r, canceller.join().unwrap())
         });
         assert!(matches!(r, Err(HttpError::Cancelled)), "{r:?}");
-        assert!(t.elapsed() >= Duration::from_millis(100) && t.elapsed() < Duration::from_secs(1), "{:?}", t.elapsed());
+        assert!(has_ended.try_recv().is_err(), "returned while the resolver was still blocked");
+        drop(release);
+        has_ended.recv_timeout(Duration::from_secs(60)).unwrap();
         // and a lookup asked for after Cancel doesn't start
-        assert!(matches!(lookup("slow.example", slow, Instant::now() + Duration::from_secs(30), &limits(&cancel)), Err(HttpError::Cancelled)));
+        let (_release, released) = channel();
+        assert!(matches!(
+            lookup("slow.example", hung(started, released, ended), Instant::now() + Duration::from_secs(30), &limits(&cancel)),
+            Err(HttpError::Cancelled)
+        ));
+        assert!(has_started.try_recv().is_err(), "the resolver never ran");
         // a lookup that answers is used
         let cancel = AtomicBool::new(false);
         let local: SocketAddr = "127.0.0.1:9".parse().unwrap();
@@ -661,12 +686,14 @@ mod tests_connect {
     #[test]
     fn addresses_share_one_connect_deadline() {
         let cancel = AtomicBool::new(false);
+        // a connect timeout no address may take on its own: only a hang comes near it
+        let limits = Limits { connect: Duration::from_secs(120), ..limits(&cancel) };
         // non-routable addresses: each either hangs until the deadline or fails at once, never longer
         let addrs: Vec<SocketAddr> = (1..=5).map(|i| format!("10.255.255.{i}:81").parse().unwrap()).collect();
         let t = Instant::now();
-        let r = connect_any("blackhole", &addrs, Instant::now() + Duration::from_millis(400), &limits(&cancel));
+        let r = connect_any("blackhole", &addrs, Instant::now() + Duration::from_millis(400), &limits);
         assert!(r.is_err());
-        assert!(t.elapsed() < Duration::from_millis(1500), "{:?}", t.elapsed());
+        assert!(t.elapsed() < limits.connect / 4, "{:?}", t.elapsed());
     }
 
     /// A `Url` built by hand cannot put a line break or space into the request line or the Host header.
diff --git a/crates/fetch/src/tests.rs b/crates/fetch/src/tests.rs
index f78506547..896b7ffb2 100644
--- a/crates/fetch/src/tests.rs
+++ b/crates/fetch/src/tests.rs
@@ -30,6 +30,8 @@ fn pinned() -> FileSpec<'static> {
 struct Server {
     base: String,
     hits: Arc<AtomicUsize>,
+    /// `/stall` connections the client gave up on while the server still held them open.
+    dropped_stalls: Arc<AtomicUsize>,
 }
 
 /// Serve on 127.0.0.1; the first path segment picks the behaviour.
@@ -37,17 +39,18 @@ fn server() -> Server {
     let l = TcpListener::bind("127.0.0.1:0").unwrap();
     let base = format!("http://{}", l.local_addr().unwrap());
     let hits = Arc::new(AtomicUsize::new(0));
-    let h = hits.clone();
+    let dropped_stalls = Arc::new(AtomicUsize::new(0));
+    let (h, d) = (hits.clone(), dropped_stalls.clone());
     std::thread::spawn(move || {
         for s in l.incoming().flatten() {
-            let h = h.clone();
-            std::thread::spawn(move || handle(s, &h));
+            let (h, d) = (h.clone(), d.clone());
+            std::thread::spawn(move || handle(s, &h, &d));
         }
     });
-    Server { base, hits }
+    Server { base, hits, dropped_stalls }
 }
 
-fn handle(mut s: TcpStream, hits: &AtomicUsize) {
+fn handle(mut s: TcpStream, hits: &AtomicUsize, dropped_stalls: &AtomicUsize) {
     let n = hits.fetch_add(1, Ordering::SeqCst);
     let mut r = BufReader::new(s.try_clone().unwrap());
     let mut first = String::new();
@@ -99,10 +102,16 @@ fn handle(mut s: TcpStream, hits: &AtomicUsize) {
             let _ = s.write_all(b"0\r\nX-Trailer: 1\r\n\r\n");
         }
         "stall" => {
-            // half the file, then nothing
+            // half the file, then nothing until the client hangs up (or a minute passes)
             let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", body.len()).as_bytes());
             let _ = s.write_all(&body[..body.len() / 2]);
-            std::thread::sleep(Duration::from_secs(5));
+            let _ = s.set_read_timeout(Some(Duration::from_secs(60)));
+            match std::io::Read::read(&mut s, &mut [0u8; 1]) {
+                Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
+                _ => {
+                    dropped_stalls.fetch_add(1, Ordering::SeqCst);
+                }
+            }
         }
         "slow" => {
             let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", body.len()).as_bytes());
@@ -377,11 +386,16 @@ fn a_server_sending_too_much_is_cut_off() {
 fn a_stalled_server_times_out_and_the_next_mirror_finishes() {
     let srv = server();
     let dir = tmp("stall");
-    let t = Instant::now();
     let (r, _) = run(&[pinned()], &[format!("{}/stall", srv.base), format!("{}/good", srv.base)], &dir, &AtomicBool::new(false));
     r.unwrap();
-    assert!(t.elapsed() < Duration::from_secs(4), "{:?}", t.elapsed());
     assert_eq!(std::fs::read(dir.join("model.bin")).unwrap(), payload());
+    // the client let go of every stalled connection itself: the server never ended one
+    let stalled = srv.hits.load(Ordering::SeqCst) - 1;
+    let t = Instant::now();
+    while srv.dropped_stalls.load(Ordering::SeqCst) < stalled && t.elapsed() < Duration::from_secs(30) {
+        std::thread::sleep(Duration::from_millis(10));
+    }
+    assert!(stalled > 0 && srv.dropped_stalls.load(Ordering::SeqCst) == stalled, "{stalled} stalled");
     let _ = std::fs::remove_dir_all(&dir);
 }
 
@@ -389,21 +403,21 @@ fn a_stalled_server_times_out_and_the_next_mirror_finishes() {
 fn cancel_stops_quickly_and_keeps_the_part_for_later() {
     let srv = server();
     let dir = tmp("cancel");
-    let cancel = Arc::new(AtomicBool::new(false));
-    let c = cancel.clone();
-    std::thread::spawn(move || {
-        std::thread::sleep(Duration::from_millis(400));
-        c.store(true, Ordering::SeqCst);
+    // timeouts only a hang reaches: this is about Cancel, not a server that seems to stall
+    let patient = Options { connect_timeout: Duration::from_secs(60), stall_timeout: Duration::from_secs(60), ..quick() };
+    // Cancel once the first bytes are in, while the server is still sending
+    let cancel = AtomicBool::new(false);
+    let r = download(&[pinned()], &[format!("{}/slow", srv.base)], &dir, &patient, &cancel, &mut |p| {
+        if p.done > 0 {
+            cancel.store(true, Ordering::SeqCst);
+        }
     });
-    let t = Instant::now();
-    let (r, _) = run(&[pinned()], &[format!("{}/slow", srv.base)], &dir, &cancel);
     assert_eq!(r, Err(DownloadError::Cancelled));
-    assert!(t.elapsed() < Duration::from_secs(3), "{:?}", t.elapsed());
     assert!(!dir.join("model.bin").exists());
     let kept = std::fs::metadata(part_path(&dir, "model.bin")).map(|m| m.len()).unwrap_or(0);
     assert!(kept > 0 && kept < 300_000, "{kept}");
     // and the next run resumes it
-    run(&[pinned()], &[format!("{}/good", srv.base)], &dir, &AtomicBool::new(false)).0.unwrap();
+    download(&[pinned()], &[format!("{}/good", srv.base)], &dir, &patient, &AtomicBool::new(false), &mut |_| ()).unwrap();
     assert_eq!(std::fs::read(dir.join("model.bin")).unwrap(), payload());
     let _ = std::fs::remove_dir_all(&dir);
 }
diff --git a/crates/preview/src/tests.rs b/crates/preview/src/tests.rs
index 0fe19e9cf..4f12b9d68 100644
--- a/crates/preview/src/tests.rs
+++ b/crates/preview/src/tests.rs
@@ -395,10 +395,40 @@ fn pool_shutdown_reports_workers_and_drop_does_not_wait_again() {
     assert_eq!(p.live_workers(), 0);
 
     let (mut p, _release) = pool_with_a_running_job();
+    let warned = pool_gave_up_waiting();
     assert!(!p.shutdown(std::time::Duration::ZERO));
-    let t0 = std::time::Instant::now();
+    assert_eq!(pool_gave_up_waiting(), warned + 1, "a wait that leaves a job running says so");
     drop(p);
-    assert!(t0.elapsed() < std::time::Duration::from_secs(1), "dropped after a shutdown: no second wait");
+    assert_eq!(pool_gave_up_waiting(), warned + 1, "dropped after a shutdown: no second wait");
+}
+
+/// The job pool's warnings, by the thread that logged them.
+struct PoolWarnings(std::sync::Mutex<Vec<std::thread::ThreadId>>);
+
+impl log::Log for PoolWarnings {
+    fn enabled(&self, m: &log::Metadata<'_>) -> bool {
+        m.level() == log::Level::Warn && m.target() == "lightcraft_preview::pool"
+    }
+    fn log(&self, r: &log::Record<'_>) {
+        if self.enabled(r.metadata()) {
+            self.0.lock().unwrap().push(std::thread::current().id());
+        }
+    }
+    fn flush(&self) {}
+}
+
+static POOL_WARNINGS: PoolWarnings = PoolWarnings(std::sync::Mutex::new(Vec::new()));
+
+/// How many times the job pool gave up waiting for running jobs on this thread: it warns each
+/// time a wait ends with jobs still running, so a call that never waited leaves this unchanged.
+fn pool_gave_up_waiting() -> usize {
+    static INSTALL: std::sync::Once = std::sync::Once::new();
+    INSTALL.call_once(|| {
+        log::set_logger(&POOL_WARNINGS).unwrap();
+        log::set_max_level(log::LevelFilter::Warn);
+    });
+    let me = std::thread::current().id();
+    POOL_WARNINGS.0.lock().unwrap().iter().filter(|id| **id == me).count()
 }
 
 #[test]
@@ -435,14 +465,14 @@ fn pool_stops_after_a_job_panicked_and_when_dropped_by_its_own_job() {
                 }
                 std::thread::yield_now();
             };
-            let t0 = std::time::Instant::now();
+            let warned = pool_gave_up_waiting();
             drop(own);
-            let _ = dropped.send(t0.elapsed());
+            let _ = dropped.send(pool_gave_up_waiting() - warned);
         }),
     );
     *slot.lock().unwrap() = Some(p);
-    let waited = has_dropped.recv_timeout(std::time::Duration::from_secs(30)).unwrap();
-    assert!(waited < std::time::Duration::from_secs(1), "{waited:?}");
+    let gave_up = has_dropped.recv_timeout(std::time::Duration::from_secs(30)).unwrap();
+    assert_eq!(gave_up, 0, "the worker never waited for itself");
 }
 
 #[test]
diff --git a/crates/raw/tests/it/robust.rs b/crates/raw/tests/it/robust.rs
index 41a4ef302..76ab24b94 100644
--- a/crates/raw/tests/it/robust.rs
+++ b/crates/raw/tests/it/robust.rs
@@ -109,9 +109,9 @@ fn hostile_dimensions_are_rejected_quickly() {
     ifd.set(t::COMPRESSION, Value::Short(vec![7]));
     ifd.set_image(ImageData::Tiles { tile_width: 60000, tile_height: 60000, tiles: vec![vec![0xff, 0xd8, 0xff, 0xd9]] });
     let bytes = TiffWriter::default().write(&[ifd]).unwrap();
-    let t0 = std::time::Instant::now();
-    assert!(lightcraft_raw::decode(&bytes).is_err());
-    assert!(t0.elapsed().as_secs_f64() < 2.0);
+    // refused by the size limit up front, not after trying to decode (or allocate) 3.6 G samples
+    let r = lightcraft_raw::decode(&bytes);
+    assert!(matches!(r, Err(lightcraft_raw::RawError::Limit(_))), "{:?}", r.err());
 }
 
 /// A Bayer DNG whose `BlackLevel` is a FLOAT holding NaN (or infinity), and a float CFA DNG with
```
