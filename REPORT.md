4451 round 3: branch claude/4451-r3
Head a923f7323 (one commit), base upstream/main 47d9fef1b. Replaces claude/4451-r2 (a301454d3), settling the review on claude/report-4451-r2-review.
(This report branch's first commit took in a copy of the source tree by mistake; this commit removes it, leaving REPORT.md only. Nothing was force-pushed.)

What changed against round 2
- Finding 1 (expected skips that also meant "no device"): crates/gpu/src/ctx.rs run_child now returns Result<String, String>. The child prints "CHILD: no GPU" when it has no device (skip reason "no GPU device", never accepted) and "CHILD: skip: <reason>" when its device lacks the capability: "not a Metal device" (really_lost_child, now split from the no-device case), "its memory never ran out" and "the renders found room anyway" (out_of_memory_child). The five callers skip with the reason run_child gives. HARDWARE_SKIPS is now these three plus the 12 MiB one; none mentions a missing device.
- Finding 2 (unreadable log read as empty): new ci_report::read_skip_log reads bytes and decodes lossily, so a line cut inside a character stays a non-record line (a GPU skip); NotFound is "no skips"; any other error is an Err. hardware_entry takes Result<&str, &str>; an Err makes a passing run "skipped" with the sanitized error, cut to 120 characters, as the note.
- Finding 3 (stale or missing log): ci.rs creates/truncates each backend's log with File::create before its run; if that fails the entry is "skipped" with that note. A skip testkit could not append remains invisible; the PR text now says so and leaves it to #3519.
- Nits: the note says "N GPU skip(s)" (right plural; it counts skip records and non-record lines; no longer repeats "skipped"). Comments at the 12 MiB skip! and the CHILD: skip prints point at HARDWARE_SKIPS, and the test checks that each HARDWARE_SKIPS string occurs as a quoted reason in ctx.rs and none contains "no GPU". docs/architecture.md says the gpu-backends step fails only when a run fails, and what an unreadable or unwritable log means.
Diff against a301454d3: 4 files, +81/-38 (whole change on main: 4 files, +176/-36).

Tests
- ci_report::tests::a_hardware_run_whose_tests_skipped_on_the_gpu_is_not_ok, extended: a log cut inside "≤" read through read_skip_log is not ok; a missing log reads as empty; an unreadable log is not ok with the reason; HARDWARE_SKIPS in step with ctx.rs.
- Revert checks (each run, then restored): read_skip_log back to read_to_string + unwrap_or_default fails at ci_report.rs:715 (torn UTF-8); "skipped" mapped back to "ok" fails at :706; ctx.rs reverted to round 2 fails at :698 (HARDWARE_SKIPS not in step).
- The File::create of a fresh log (finding 3) sits inside cmd_ci's gpu-backends closure and has no unit test.
- The ctx.rs child paths need a GPU: here every child reported "no GPU device" (10 skips with that reason under --nocapture), so the capability branches were not exercised.

Checks run
- cargo fmt --all --check: pass.
- cargo clippy -p xtask --all-targets -- -D warnings: pass.
- cargo clippy -p lightcraft-gpu --all-targets --features denoise,sam -- -D warnings: pass.
- RUST_TEST_THREADS=2 cargo test -p xtask: 117 + 9 passed, 1 ignored.
- RUST_TEST_THREADS=2 cargo test -p lightcraft-gpu --lib --features denoise,sam ctx::tests: 20 passed, 5 ignored (no GPU here).
- cargo xtask assets, cargo xtask layers: pass.
Not run
- cargo xtask ci --hardware and the GPU child tests on a real device: no hardware adapter here.
- wasm check: crates/gpu changed only in #[cfg(test)] code; xtask is not built for wasm.
- full cargo xtask ci; the full lightcraft-gpu test suite.
- open PRs' report schema numbers.

Follow-ups (unchanged)
- A skip testkit can't append (crates/testkit/src/lib.rs append only warns) is invisible, so such a run can still read ok: #3519 (required-log mode) closes it and touches the same blocks.
- xtask/src/ci_report.rs hardware_backends names the first non-Cpu adapter of a backend, maybe not the one the tests use; xtask/src/ci.rs gpu() probe errors are not sanitized.

Draft PR
Title: ci --hardware: report a backend whose tests skipped on the GPU as skipped, not ok

Body:
Fixes #4451

`cargo xtask ci --hardware` reported a backend as `ok` whenever its test run passed. Tests that can't get a GPU device on that backend skip and pass, so `ok` could claim coverage that never happened.

The entry is now decided by the run's own skip log, which the step already writes. It is `ok` only when the run passed and recorded no GPU skip beyond the few that some adapters cause on a device the tests did get (`HARDWARE_SKIPS`: buffers already at most 12 MiB, not a Metal device, device memory that never runs out, renders that find room anyway). Otherwise it is `skipped`, and the report and both summaries give the number of GPU skips and up to three reasons, kept short. A failing run stays `fail`.

The GPU tests that run a child process used to give one skip reason both for a child with no device and for a device without the capability under test. They now say "no GPU device" for the first, which never counts as covered, and a reason of their own for the second.

Each backend's run starts from a freshly created skip log, so a file left by an earlier run can't decide it. A line of the log that isn't a skip record, such as one cut short, counts as a GPU skip; this catches the cut lines the reader sees, and is no guarantee about every torn write. A log that can't be created or read makes the entry `skipped`, with that as the reason. What this can't see: a skip the tests could not write to the log at all (the test helper only warns), which leaves the run looking `ok`. #3519 adds a mode that makes such a failure visible.

Since `ok` now means more than "the tests passed", the report schema goes from 1 to 2, and docs/architecture.md says what a schema-1 hardware `ok` meant. No extra process runs; the cost is creating and reading one small file per backend.

Tests: an xtask test covers ok, skipped, a line cut inside a character, a missing and an unreadable log, a failure, the note's length, the summaries, and that the accepted reasons are ones the GPU tests give and none is a missing device. It fails when `skipped` is mapped back to `ok`, when the log is read as before, and when the GPU tests' reasons are the old ones. fmt, clippy -D warnings (xtask, lightcraft-gpu) and the xtask tests pass. Not run: `ci --hardware` itself and the GPU child tests on a device (no hardware adapter available).

Exact diff against a301454d3 (main did not touch these files between a301454d3's base c652b3c11 and 47d9fef1b)
diff --git a/crates/gpu/src/ctx.rs b/crates/gpu/src/ctx.rs
index 625a358de..0fec2688c 100644
--- a/crates/gpu/src/ctx.rs
+++ b/crates/gpu/src/ctx.rs
@@ -1523,6 +1523,7 @@ mod tests {
         };
         let full = device.limits().max_storage_buffer_binding_size.min(device.limits().max_buffer_size);
         if full <= 12 << 20 {
+            // a reason xtask's HARDWARE_SKIPS accepts in a `--hardware` run: keep the two in step
             lightcraft_testkit::skip!(Gpu, "the adapter's buffers are already ≤ 12 MiB");
             return;
         }
@@ -1583,8 +1584,9 @@ mod tests {
     }
 
     /// Run `child` (an ignored test in this module) in its own process: it loses the device, which
-    /// no other test running beside it may see. Returns its stdout, or `None` without a GPU.
-    fn run_child(child: &str) -> Option<String> {
+    /// no other test running beside it may see. Returns its stdout, or why it couldn't run: "no GPU
+    /// device", or what the child printed after `CHILD: skip: ` when its device can't do it.
+    fn run_child(child: &str) -> Result<String, String> {
         let exe = std::env::current_exe().unwrap();
         // output goes to files: a pipe nobody reads while we wait could fill and stall the child
         let log = |stream: &str| std::env::temp_dir().join(format!("lc-gpu-{child}-{}.{stream}", std::process::id()));
@@ -1611,13 +1613,16 @@ mod tests {
         let stdout = std::fs::read_to_string(&out_path).unwrap_or_default();
         let stderr = std::fs::read_to_string(&err_path).unwrap_or_default();
         let _ = (std::fs::remove_file(&out_path), std::fs::remove_file(&err_path));
+        if let Some(why) = stdout.lines().find_map(|l| l.strip_prefix("CHILD: skip: ")) {
+            return Err(why.to_owned());
+        }
         if stdout.contains("CHILD: no GPU") {
-            return None;
+            return Err("no GPU device".to_owned());
         }
         // an abort (SIGABRT, "panic in a destructor during cleanup") has no exit code
         assert!(status.success(), "{child}: {status:?}\n{stdout}\n{stderr}");
         assert!(stdout.contains("CHILD: survived"), "{child}: {stdout}");
-        Some(stdout)
+        Ok(stdout)
     }
 
     /// A small copy is one task and a large one a few, never more, and the task count never falls as the size grows.
@@ -1711,8 +1716,8 @@ mod tests {
     /// the pool polls again from a destructor, and that second panic aborted the app.
     #[test]
     fn a_poll_on_a_lost_device_neither_panics_nor_aborts() {
-        if run_child("lost_poll_child").is_none() {
-            lightcraft_testkit::skip!(Gpu, "no GPU device");
+        if let Err(why) = run_child("lost_poll_child") {
+            lightcraft_testkit::skip!(Gpu, "{why}");
         }
     }
 
@@ -1720,8 +1725,8 @@ mod tests {
     /// returns an error instead of panicking, stops the GPU, and doesn't poll the device again.
     #[test]
     fn a_view_readback_on_a_lost_device_fails_without_a_panic() {
-        if run_child("lost_readback_child").is_none() {
-            lightcraft_testkit::skip!(Gpu, "no GPU device");
+        if let Err(why) = run_child("lost_readback_child") {
+            lightcraft_testkit::skip!(Gpu, "{why}");
         }
     }
 
@@ -1755,8 +1760,8 @@ mod tests {
     /// A Metal device really lost (its command buffers exhausted) is never polled again.
     #[test]
     fn a_really_lost_device_is_not_polled_again() {
-        if run_child("really_lost_child").is_none() {
-            lightcraft_testkit::skip!(Gpu, "no GPU device, or one that can't be lost on purpose here");
+        if let Err(why) = run_child("really_lost_child") {
+            lightcraft_testkit::skip!(Gpu, "{why}");
         }
     }
 
@@ -1793,8 +1798,8 @@ mod tests {
     /// still released, which takes a poll.
     #[test]
     fn a_retired_but_live_device_is_still_polled() {
-        if run_child("retired_child").is_none() {
-            lightcraft_testkit::skip!(Gpu, "no GPU device");
+        if let Err(why) = run_child("retired_child") {
+            lightcraft_testkit::skip!(Gpu, "{why}");
         }
     }
 
@@ -1817,8 +1822,8 @@ mod tests {
     /// mapping the second failed buffer, and the panic stopped GPU use for the session (issue #1764).
     #[test]
     fn running_out_of_device_memory_falls_back_without_stopping_the_gpu() {
-        if run_child("out_of_memory_child").is_none() {
-            lightcraft_testkit::skip!(Gpu, "no GPU device, or its memory never ran out");
+        if let Err(why) = run_child("out_of_memory_child") {
+            lightcraft_testkit::skip!(Gpu, "{why}");
         }
     }
 
@@ -1854,7 +1859,8 @@ mod tests {
             }
         }
         if !full {
-            println!("CHILD: no GPU (its memory never ran out)");
+            // the `CHILD: skip: ` reasons are ones xtask's HARDWARE_SKIPS accepts: keep the two in step
+            println!("CHILD: skip: its memory never ran out");
             return;
         }
         // a render that needs more than is left: a larger one when the driver still finds room for the first
@@ -1874,7 +1880,7 @@ mod tests {
         assert_eq!(crate::unavailable_reason(), None, "the GPU stays in use");
         drop(held);
         if !ran_out {
-            println!("CHILD: no GPU (the renders found room anyway)");
+            println!("CHILD: skip: the renders found room anyway");
             return;
         }
         println!("CHILD: survived");
@@ -1922,10 +1928,14 @@ mod tests {
     #[test]
     #[ignore = "run in its own process by a_really_lost_device_is_not_polled_again"]
     fn really_lost_child() {
-        let Some(g) = crate::device().filter(|g| g.info.backend == wgpu::Backend::Metal) else {
+        let Some(g) = crate::device() else {
             println!("CHILD: no GPU");
             return;
         };
+        if g.info.backend != wgpu::Backend::Metal {
+            println!("CHILD: skip: not a Metal device"); // one of xtask's HARDWARE_SKIPS
+            return;
+        }
         // wgpu-hal's Metal backend treats a command buffer past its 4096 unsubmitted as a lost device
         let b = g.upload(&[1u32; 16]);
         let held: Vec<wgpu::CommandBuffer> = (0..4200)
diff --git a/docs/architecture.md b/docs/architecture.md
index df8f47a70..50f554a9d 100644
--- a/docs/architecture.md
+++ b/docs/architecture.md
@@ -92,8 +92,10 @@ no host name, user name or absolute path, and nothing is uploaded. `--hardware`
 the `lightcraft-gpu` tests once per backend with a hardware adapter (`LIGHTCRAFT_GPU_BACKEND`). A
 backend's entry is `ok` only when its run passed and recorded no GPU skip beyond those some adapters
 always cause (`HARDWARE_SKIPS` in `xtask/src/ci_report.rs`); a run that passed with other GPU skips is
-`skipped`, with their count and reasons: tests that skip on the GPU and pass are no GPU coverage. This
-is report schema 2: in schema 1, a hardware `ok` only meant that the tests passed.
+`skipped`, with their count and reasons: tests that skip on the GPU and pass are no GPU coverage. A
+skip log that can't be created or read also makes it `skipped`; a skip the tests couldn't write to the
+log is not seen. The `gpu-backends` step itself fails only when a run fails, as skips don't fail other
+steps. This is report schema 2: in schema 1, a hardware `ok` only meant that the tests passed.
 
 ## Revision history
 
diff --git a/xtask/src/ci.rs b/xtask/src/ci.rs
index 89458e0f5..0b29aa93a 100644
--- a/xtask/src/ci.rs
+++ b/xtask/src/ci.rs
@@ -369,12 +369,17 @@ pub(crate) fn cmd_ci(args: &[&str]) -> Result<(), String> {
                 for (backend, adapter) in backends {
                     let step = format!("gpu-{backend}");
                     let (mut c, what) = tests(&with_test_targets(&["-p", "lightcraft-gpu", "--features", "denoise,sam"]));
-                    c.env("LIGHTCRAFT_GPU_BACKEND", &backend).env(ci_report::SKIP_LOG_ENV, ci_report::skip_log(&root, &step));
+                    let log = ci_report::skip_log(&root, &step);
+                    // a fresh log, at a path that can be written: no earlier run's skips decide this one
+                    let fresh = std::fs::File::create(&log).map_err(|e| format!("the skip log can't be created: {e}"));
+                    c.env("LIGHTCRAFT_GPU_BACKEND", &backend).env(ci_report::SKIP_LOG_ENV, &log);
                     let t = std::time::Instant::now();
                     let ok = run(c, &format!("LIGHTCRAFT_GPU_BACKEND={backend} {what}")).is_ok();
                     // tests that didn't get the device skip and pass: the run's own skips decide `ok` (#4451)
-                    let skips = std::fs::read_to_string(ci_report::skip_log(&root, &step)).unwrap_or_default();
-                    hardware_runs.borrow_mut().push(ci_report::hardware_entry(&backend, &adapter, ok, &skips, &root, t.elapsed().as_secs_f64()));
+                    let skips = fresh.and_then(|_| ci_report::read_skip_log(&log));
+                    let entry =
+                        ci_report::hardware_entry(&backend, &adapter, ok, skips.as_deref().map_err(String::as_str), &root, t.elapsed().as_secs_f64());
+                    hardware_runs.borrow_mut().push(entry);
                     if !ok {
                         failed.push(backend);
                     }
diff --git a/xtask/src/ci_report.rs b/xtask/src/ci_report.rs
index b767de169..1076ae49d 100644
--- a/xtask/src/ci_report.rs
+++ b/xtask/src/ci_report.rs
@@ -172,21 +172,30 @@ pub fn hardware_backends(gpu: &Value) -> Vec<(String, String)> {
 }
 
 /// GPU skips that a `--hardware` run may record on a device the tests did get, by reason: what
-/// these tests need is not there on every adapter. Any other GPU skip means a test ran without
-/// the device, so the run is no coverage of that backend (issue #4451).
-pub const HARDWARE_SKIPS: &[&str] = &[
-    "the adapter's buffers are already ≤ 12 MiB",
-    "no GPU device, or one that can't be lost on purpose here",
-    "no GPU device, or its memory never ran out",
-];
+/// these tests need is not there on every adapter (all in `crates/gpu/src/ctx.rs`, which points
+/// back here). Any other GPU skip, "no GPU device" among them, means a test ran without the
+/// device, so the run is no coverage of that backend (issue #4451).
+pub const HARDWARE_SKIPS: &[&str] =
+    &["the adapter's buffers are already ≤ 12 MiB", "not a Metal device", "its memory never ran out", "the renders found room anyway"];
+
+/// A skip log's lines: a missing log is an empty one (nothing was skipped), and
+/// a line cut inside a character stays a line that isn't a skip record. `Err` when it can't be read.
+pub fn read_skip_log(log: &Path) -> Result<String, String> {
+    match std::fs::read(log) {
+        Ok(bytes) => Ok(String::from_utf8_lossy(&bytes).into_owned()),
+        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
+        Err(e) => Err(format!("the skip log can't be read: {e}")),
+    }
+}
 
 /// The report entry of one backend's `--hardware` run, from whether it passed and its own skip
-/// log (`skips`, one JSON object per line). A run that passed is `ok` only when it recorded no GPU
-/// skip outside [`HARDWARE_SKIPS`]; otherwise it is `skipped`, and `note` gives the count and up to
-/// three reasons. A line that isn't a skip record counts as a GPU skip: it may be a torn one.
-pub fn hardware_entry(backend: &str, adapter: &str, passed: bool, skips: &str, root: &Path, seconds: f64) -> Value {
+/// log (`skips`, one JSON object per line, or why it couldn't be had). A run that passed is `ok`
+/// only when its log was read and recorded no GPU skip outside [`HARDWARE_SKIPS`]; otherwise it is
+/// `skipped`, and `note` gives the count and up to three reasons. A line that isn't a skip record
+/// counts as a GPU skip: it may be a torn one.
+pub fn hardware_entry(backend: &str, adapter: &str, passed: bool, skips: Result<&str, &str>, root: &Path, seconds: f64) -> Value {
     let mut reasons: BTreeMap<String, usize> = BTreeMap::new();
-    for line in skips.lines().filter(|l| !l.trim().is_empty()) {
+    for line in skips.unwrap_or_default().lines().filter(|l| !l.trim().is_empty()) {
         let record = serde_json::from_str::<Value>(line).ok();
         let reason = match record.as_ref().map(|v| (v["need"].as_str(), v["reason"].as_str().unwrap_or(""))) {
             Some((Some("gpu"), r)) if HARDWARE_SKIPS.contains(&r) => continue,
@@ -201,10 +210,13 @@ pub fn hardware_entry(backend: &str, adapter: &str, passed: bool, skips: &str, r
     by_count.sort_by_key(|a| std::cmp::Reverse(a.1));
     let shown: Vec<String> = by_count.iter().take(3).map(|(r, n)| format!("{r} ({n})")).collect();
     let more = if by_count.len() > 3 { format!("; {} more reasons", by_count.len() - 3) } else { String::new() };
-    let note = (count > 0).then(|| format!("{count} GPU tests skipped: {}{more}", shown.join("; ")));
+    let note = match skips {
+        Err(e) => Some(shorten(&sanitize(e, root), 120)),
+        Ok(_) => (count > 0).then(|| format!("{count} GPU skip{}: {}{more}", if count == 1 { "" } else { "s" }, shown.join("; "))),
+    };
     let status = match () {
         _ if !passed => "fail",
-        _ if count > 0 => "skipped",
+        _ if note.is_some() => "skipped",
         _ => "ok",
     };
     json!({"backend": backend, "adapter": adapter, "status": status, "note": note, "seconds": seconds})
@@ -681,7 +693,10 @@ mod tests {
         let skip = |need: &str, reason: &str| json!({"need": need, "reason": reason, "test": "t", "binary": "it", "location": "f.rs:1"}).to_string();
         let expected = HARDWARE_SKIPS.iter().map(|r| skip("gpu", r)).collect::<Vec<_>>().join("\n");
         let other_need = skip("corpus", "no raw samples");
-        let entry = |passed: bool, log: &str| hardware_entry("vulkan", "GPU A", passed, log, root, 1.0);
+        // each is a reason the GPU tests give, and none is one for a missing device
+        let ctx = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../crates/gpu/src/ctx.rs")).unwrap();
+        assert!(HARDWARE_SKIPS.iter().all(|r| ctx.contains(&format!("{r}\"")) && !r.contains("no GPU")), "{HARDWARE_SKIPS:?}");
+        let entry = |passed: bool, log: &str| hardware_entry("vulkan", "GPU A", passed, Ok(log), root, 1.0);
 
         let covered = entry(true, &format!("{expected}\n{other_need}\n"));
         assert_eq!(covered["status"], "ok", "{covered}");
@@ -695,6 +710,17 @@ mod tests {
         assert!(skipped["note"].as_str().is_some_and(|n| n.contains("no GPU adapter") && n.contains('2')), "{skipped}");
         // a torn line may hide a GPU skip
         assert_ne!(entry(true, &format!("{expected}\n{{\"need\":\"gp"))["status"], covered["status"]);
+        // so may one cut inside a character, and a log that can't be read hides them all
+        let dir = tmp("torn-skip-log");
+        std::fs::create_dir_all(&dir).unwrap();
+        let log = dir.join("skips.jsonl");
+        std::fs::write(&log, [format!("{expected}\n{{\"need\":\"gpu\",\"reason\":\"").as_bytes(), &"≤".as_bytes()[..1]].concat()).unwrap();
+        assert_ne!(entry(true, &read_skip_log(&log).unwrap())["status"], covered["status"]);
+        assert_eq!(read_skip_log(&dir.join("none.jsonl")).unwrap(), "");
+        std::fs::remove_dir_all(&dir).unwrap();
+        let unread = hardware_entry("vulkan", "GPU A", true, Err("the skip log can't be read: denied"), root, 1.0);
+        assert_ne!(unread["status"], covered["status"]);
+        assert!(unread["note"].as_str().is_some_and(|n| n.contains("can't be read")), "{unread}");
         // a failing run stays a failure, skips or not
         let failed = entry(false, &no_device);
         assert_ne!(failed["status"], skipped["status"]);
@@ -706,7 +732,7 @@ mod tests {
         let note = long["note"].as_str().unwrap_or_default();
         assert!(note.contains("50") && note.len() < 1_000, "{note}");
 
-        let elsewhere = hardware_entry("gl", "GPU B", true, &no_device, root, 1.0);
+        let elsewhere = hardware_entry("gl", "GPU B", true, Ok(&no_device), root, 1.0);
         let report = json!({"steps": [], "skips": [], "hardware": [covered, elsewhere]});
         for out in [summary_text(&report), summary_md(&report)] {
             let line = |backend: &str| out.lines().find(|l| l.contains(&format!("GPU tests on {backend} "))).unwrap_or_default().to_owned();
