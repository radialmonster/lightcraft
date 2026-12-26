# Report: storytold/lightcraft#4451

Branch: claude/4451-hardware (pushed to radialmonster/lightcraft), one commit.
Head: 9a205595f33732283b540a2f4428073d32adbe3e
Base: c652b3c1184ce43b6fe732079e085d4a545ceb46 (upstream/main at start)

Recheck: no commit on upstream/main mentions #4451 and the hardware code in xtask/src/ci.rs is unchanged; GitHub search finds no open PR for it. #4452 is closed. Open #3519 (gpu-software step on the software adapter) touches the same two files next to the gpu-backends block and the hardware summary lines; it handles a different case but will conflict textually. The issue and #4452 descriptions were read through the search API; their comments could not be read from here (API refused), so any constraint stated only in comments was not seen.

Root cause: the gpu-backends step picks backends by adapter type (any non-Cpu adapter, hardware_backends) and records status from the test run's exit code alone. Gpu::new can still refuse that adapter (too few storage buffers per shader stage, device creation failing), and then every test on the renderer's device calls skip! and passes, so the entry says ok. Nothing in the step asked the renderer whether it used the adapter. Deeper look: Gpu::new's policy is right (the renderer can't run with fewer than 10 storage buffers); copying that limit into xtask would duplicate the policy, so the fix asks the renderer itself through the existing gpu_probe.

What changed:
- xtask/src/ci.rs: before each backend's tests, run the existing gpu_probe in pipeline mode with LIGHTCRAFT_GPU_BACKEND=<backend> (probe_gpu gets an optional backend for that). The tests still run in every case, so tests that make their own devices with lower limits (denoise, faces) keep running, and a failing run (a kernel that doesn't build, which the equivalence tests and lib.rs already assert) stays fail. A line on stderr says when the renderer refused or the probe could not judge.
- xtask/src/ci_report.rs: Renderer {Uses, Refused(reason), Unknown(why)} parsed from the probe output; a failed probe, missing JSON, a non-boolean "available", or available=false without a reason is Unknown, never Uses. hardware_entry sets status ok only when tests passed and the renderer used the adapter; refused or unknown otherwise, fail when the tests failed; a "renderer" field holds the explanation (null when used). Both summaries print "status (note)" for the entry.
- docs/architecture.md: the --hardware paragraph and a revision-history row.

Separate status rather than a reason next to ok: the in-tree readers of hardware[].status are the text summary and the Markdown summary (both print it verbatim) and nothing else; ci.rs decides pass/fail from the run's bool, not from the status, so a new value changes no gate. report.json is meant to be kept and compared, and its natural reader checks status == "ok"; a note beside ok would still be counted as coverage by any such reader, which is exactly the misreading the issue is about. So refused and unknown are statuses of their own, and the reason sits next to them. SCHEMA stays 1 (only a new value in an existing field and one new optional field).

Tests: ci_report::tests::the_renderer_turning_the_adapter_down_is_no_gpu_coverage (probe parsing incl. unclear outputs, entry statuses relative to the covered case, kernel failure stays fail, both summaries carry the reason on a non-ok line). Checked by reverting: with hardware_entry restored to the old ok/fail logic it fails ("left != right ... status: ok" for the refused entry); with unclear probe output mapped to Uses it fails too.

Checks run (all passed): cargo fmt --all --check; cargo clippy -p xtask --all-targets -D warnings; cargo clippy -p lightcraft-gpu --all-targets -D warnings; cargo test -p xtask (117 + 9 passed, 1 ignored); cargo xtask layers, assets, roots, parity.
Hardware: this machine has only Mesa llvmpipe. gpu_probe printed pipeline available=false, reason "software adapter (llvmpipe (LLVM 20.1.2, 256 bits)) skipped: the CPU pipeline is faster", vulkan's only adapter of type Cpu, gl no adapters (not compiled in). hardware_backends is therefore empty and ci --hardware would only print "no hardware GPU adapter on any backend: nothing to run", so the new path cannot be exercised here; the full cargo xtask ci --hardware was not run (the workspace test step runs out of memory in this container). Not run: wasm check (xtask only), full ci.

Follow-ups (not in this change):
- xtask/src/ci_report.rs hardware_backends: the adapter named in the entry is the first non-Cpu adapter the backend lists, which may not be the one the renderer picks (LIGHTCRAFT_GPU_ADAPTER, high-performance choice); the probe's pipeline.adapter could name it. Scenario: a laptop with integrated + discrete GPUs on vulkan shows the integrated name while the renderer used the discrete one.
- xtask/src/ci.rs gpu-backends with LIGHTCRAFT_GPU_ALLOW_SOFTWARE=1 in the environment: the renderer accepts a software adapter, so a hardware backend's entry could be ok while the renderer ran on a software adapter of the same backend.

## Draft PR

Title: ci --hardware: report a backend whose adapter the renderer refused as refused, not ok

Body:

Fixes #4451

## Problem

`cargo xtask ci --hardware` runs the lightcraft-gpu tests on every backend with a non-CPU adapter and records the entry as `ok` when they pass. When the renderer turns that adapter down (for example a Vulkan adapter with 8 storage buffers per shader stage, below the 10 it needs), every test on the renderer's device skips, the run passes, and the report claims GPU coverage that never happened.

## Change

- Before a backend's tests, the existing `gpu_probe` runs in pipeline mode with `LIGHTCRAFT_GPU_BACKEND=<backend>`, so the renderer itself says whether it can use the adapter; xtask does not copy its limits.
- The entry is `ok` only when the tests passed and the renderer used the adapter. Otherwise it is `refused` with the renderer's reason, or `unknown` when the probe fails or its output is unclear (never treated as covered). A new `renderer` field holds the explanation; the text and Markdown summaries print it next to the status.
- The tests still run in every case: tests that make their own devices with lower limits (denoise, faces) keep running, and a failing run, such as kernels that don't build, stays `fail`. The step's pass/fail is unchanged.
- `docs/architecture.md` describes the two statuses.

Why a status and not a note next to `ok`: in the tree, `hardware[].status` is read only by the two summaries, which print it as is, and pass/fail comes from the run itself, so a new value breaks nothing. But `report.json` is kept and compared, and anyone reading it checks `status == "ok"`; a note beside `ok` would still count as coverage there.

## How it was checked

- New test `ci_report::tests::the_renderer_turning_the_adapter_down_is_no_gpu_coverage`; it fails with the old status logic and when unclear probe output is taken as usable.
- `cargo fmt --all --check`, `cargo clippy -p xtask --all-targets -- -D warnings`, `cargo clippy -p lightcraft-gpu --all-targets -- -D warnings`, `cargo test -p xtask`, `cargo xtask layers`, `assets`, `roots`, `parity`: pass.
- Not run: a full `cargo xtask ci --hardware`. The machine used has only a software adapter (llvmpipe), so the hardware step has no backend to run; the probe output there has the shape the parser reads (`"available": false` with a reason).

## Merging

- Overlaps #3519 (open) in `xtask/src/ci.rs` and `xtask/src/ci_report.rs` near the gpu-backends block and the hardware summary lines; a textual conflict is likely.
- One more `gpu_probe` process per hardware backend, reusing the build the first probe made.

## Exact diff

```diff
diff --git a/docs/architecture.md b/docs/architecture.md
index 7bcdf3f24..c4cffa3bc 100644
--- a/docs/architecture.md
+++ b/docs/architecture.md
@@ -89,12 +89,15 @@ the file `LIGHTCRAFT_SKIP_LOG` names. The run ends with the machine and the skip
 and writes `target/ci/report.json` (commit, dirty flag, machine, capabilities, each step's result and
 time, skips) and `target/ci/summary.md` (Markdown for a PR; `--summary-md` prints it). The report holds
 no host name, user name or absolute path, and nothing is uploaded. `--hardware` adds a step that runs
-the `lightcraft-gpu` tests once per backend with a hardware adapter (`LIGHTCRAFT_GPU_BACKEND`).
+the `lightcraft-gpu` tests once per backend with a hardware adapter (`LIGHTCRAFT_GPU_BACKEND`). A backend
+whose adapter the renderer turns down is reported `refused` with the renderer's reason, and one the probe
+can't judge `unknown`: only the tests that make their own devices ran there, so neither counts as GPU coverage.
 
 ## Revision history
 
 | Date | Change | Summary |
 |---|---|---|
+| 2026-12-25 | minor | Quality gates: `ci --hardware` reports a backend whose adapter the renderer refused as `refused`, one the probe can't judge as `unknown` |
 | 2026-10-26 | minor | Quality gates: `cargo xtask test` runs the tests with `ci`'s caps and slot, and can keep going past a failing binary |
 | 2026-10-23 | minor | Quality gates: one integration-test binary per crate, doctests apart, nextest on request, one WASM check |
 | 2026-10-11 | minor | Quality gates: the CI machine probe, visible skips (`testkit`) and `target/ci/report.json` |
diff --git a/xtask/src/ci.rs b/xtask/src/ci.rs
index c3fe11a3c..48b296dbe 100644
--- a/xtask/src/ci.rs
+++ b/xtask/src/ci.rs
@@ -284,7 +284,7 @@ pub(crate) fn cmd_ci(args: &[&str]) -> Result<(), String> {
         if gpu.borrow().is_null() {
             eprintln!("\n=== ci: GPU probe ===");
             let t = std::time::Instant::now();
-            let mut found = ci_report::gpu(probe_gpu, hardware);
+            let mut found = ci_report::gpu(|b| probe_gpu(b, None), hardware);
             found["seconds"] = serde_json::json!(t.elapsed().as_secs_f64());
             *gpu.borrow_mut() = found;
         }
@@ -367,17 +367,19 @@ pub(crate) fn cmd_ci(args: &[&str]) -> Result<(), String> {
                 }
                 let mut failed = Vec::new();
                 for (backend, adapter) in backends {
+                    // the renderer may turn the adapter down; its tests then skip, and passing is no coverage (#4451)
+                    let renderer = ci_report::renderer(probe_gpu(None, Some(&backend)).map_err(|e| ci_report::sanitize(&e, &root)));
+                    match &renderer {
+                        ci_report::Renderer::Uses => {}
+                        ci_report::Renderer::Refused(why) => eprintln!("the renderer can't use the adapter on {backend}, its tests will skip: {why}"),
+                        ci_report::Renderer::Unknown(why) => eprintln!("not known whether the renderer can use the adapter on {backend}: {why}"),
+                    }
                     let step = format!("gpu-{backend}");
                     let (mut c, what) = tests(&with_test_targets(&["-p", "lightcraft-gpu", "--features", "denoise,sam"]));
                     c.env("LIGHTCRAFT_GPU_BACKEND", &backend).env(ci_report::SKIP_LOG_ENV, ci_report::skip_log(&root, &step));
                     let t = std::time::Instant::now();
                     let ok = run(c, &format!("LIGHTCRAFT_GPU_BACKEND={backend} {what}")).is_ok();
-                    hardware_runs.borrow_mut().push(serde_json::json!({
-                        "backend": backend,
-                        "adapter": adapter,
-                        "status": if ok { "ok" } else { "fail" },
-                        "seconds": t.elapsed().as_secs_f64(),
-                    }));
+                    hardware_runs.borrow_mut().push(ci_report::hardware_entry(&backend, &adapter, ok, &renderer, t.elapsed().as_secs_f64()));
                     if !ok {
                         failed.push(backend);
                     }
@@ -481,20 +483,25 @@ pub(crate) fn cmd_ci(args: &[&str]) -> Result<(), String> {
 }
 
 /// Run the ignored `gpu_probe` test of lightcraft-gpu: the pipeline's device (`None`) or one
-/// backend's adapters. `--workspace`, like the test step, so its build is reused (every crate's `it`
-/// binary starts; only lightcraft-gpu's has the test). Its stdout, or why
-/// it failed (a driver that crashes while it is enumerated, issue #136, ends up here, not in xtask).
-fn probe_gpu(backend: Option<&str>) -> Result<String, String> {
+/// backend's adapters; with `pipeline_on`, the pipeline's device on that backend alone
+/// (`LIGHTCRAFT_GPU_BACKEND`, as `--hardware` tests it). `--workspace`, like the test step, so its
+/// build is reused (every crate's `it` binary starts; only lightcraft-gpu's has the test). Its
+/// stdout, or why it failed (a driver that crashes while it is enumerated, issue #136, ends up
+/// here, not in xtask).
+fn probe_gpu(backend: Option<&str>, pipeline_on: Option<&str>) -> Result<String, String> {
     let mut c = cargo();
     c.args(["test", "-q", "--workspace", "--test", "it", "--", "--ignored", "--exact", "gpu_probe::gpu_probe", "--nocapture"]);
     c.env("LIGHTCRAFT_GPU_PROBE", backend.unwrap_or(""));
+    if let Some(b) = pipeline_on {
+        c.env("LIGHTCRAFT_GPU_BACKEND", b);
+    }
     let out = c.output().map_err(|e| format!("gpu_probe: {e}"))?;
     if !out.status.success() {
         let err = String::from_utf8_lossy(&out.stderr);
         let tail: Vec<&str> = err.lines().rev().filter(|l| !l.trim().is_empty()).take(3).collect();
         return Err(format!(
             "gpu_probe {}exited with {}: {}",
-            backend.map(|b| format!("{b} ")).unwrap_or_default(),
+            backend.or(pipeline_on).map(|b| format!("{b} ")).unwrap_or_default(),
             out.status,
             tail.into_iter().rev().collect::<Vec<_>>().join(" / ")
         ));
diff --git a/xtask/src/ci_report.rs b/xtask/src/ci_report.rs
index 5010d168a..c99a19af3 100644
--- a/xtask/src/ci_report.rs
+++ b/xtask/src/ci_report.rs
@@ -170,6 +170,59 @@ pub fn hardware_backends(gpu: &Value) -> Vec<(String, String)> {
     out
 }
 
+/// Whether the renderer can use the adapter of a backend `--hardware` tests: when it can't, the
+/// tests on its device skip and pass, and only those that make their own devices (denoise, faces)
+/// run there (issue #4451).
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub enum Renderer {
+    Uses,
+    /// Why it turned the adapter down, as the pipeline says (`unavailable_reason()`).
+    Refused(String),
+    /// The probe failed or gave no clear answer.
+    Unknown(String),
+}
+
+/// What `gpu_probe` printed for the pipeline with `LIGHTCRAFT_GPU_BACKEND` set to the backend.
+pub fn renderer(probe: Result<String, String>) -> Renderer {
+    let pipeline = match probe.and_then(|s| first_json(&s)) {
+        Ok(v) => v["pipeline"].clone(),
+        Err(e) => return Renderer::Unknown(e),
+    };
+    match (pipeline["available"].as_bool(), pipeline["reason"].as_str().filter(|r| !r.trim().is_empty())) {
+        (Some(true), _) => Renderer::Uses,
+        (Some(false), Some(why)) => Renderer::Refused(why.to_owned()),
+        _ => Renderer::Unknown(format!("gpu_probe gave no verdict: {pipeline}")),
+    }
+}
+
+/// The report entry of one backend's `--hardware` run. Passing tests are `ok` only on an adapter
+/// the renderer used: `refused` and `unknown` are not GPU coverage, and say why in `renderer`.
+pub fn hardware_entry(backend: &str, adapter: &str, passed: bool, renderer: &Renderer, seconds: f64) -> Value {
+    let note = match renderer {
+        Renderer::Uses => None,
+        Renderer::Refused(why) => Some(format!("the renderer can't use this adapter, so only the tests that make their own devices ran: {why}")),
+        Renderer::Unknown(why) => Some(format!("not known whether the renderer can use this adapter: {why}")),
+    };
+    let status = match renderer {
+        _ if !passed => "fail",
+        Renderer::Uses => "ok",
+        Renderer::Refused(_) => "refused",
+        Renderer::Unknown(_) => "unknown",
+    };
+    json!({"backend": backend, "adapter": adapter, "status": status, "renderer": note, "seconds": seconds})
+}
+
+/// `GPU tests on <backend> (<adapter>)` and its result, with the renderer's note when it has one.
+fn hardware_line(h: &Value) -> (String, String) {
+    let name = format!("GPU tests on {} ({})", h["backend"].as_str().unwrap_or("?"), h["adapter"].as_str().unwrap_or("?"));
+    let status = h["status"].as_str().unwrap_or("?");
+    let result = match h["renderer"].as_str() {
+        Some(note) => format!("{status} ({note})"),
+        None => status.to_owned(),
+    };
+    (name, result)
+}
+
 /// One test that skipped, possibly in several steps.
 #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
 pub struct Skip {
@@ -415,13 +468,8 @@ pub fn summary_text(report: &Value) -> String {
     }
     let _ = writeln!(s, "Data: {}", data_line(report));
     for h in report["hardware"].as_array().into_iter().flatten() {
-        let _ = writeln!(
-            s,
-            "GPU tests on {} ({}): {}",
-            h["backend"].as_str().unwrap_or("?"),
-            h["adapter"].as_str().unwrap_or("?"),
-            h["status"].as_str().unwrap_or("?")
-        );
+        let (name, result) = hardware_line(h);
+        let _ = writeln!(s, "{name}: {result}");
     }
     let skips = skips_from(report);
     if skips.is_empty() {
@@ -476,8 +524,8 @@ pub fn summary_md(report: &Value) -> String {
     }
     for h in report["hardware"].as_array().into_iter().flatten() {
         let time = h["seconds"].as_f64().map(seconds).unwrap_or_default();
-        let name = format!("GPU tests on {} ({})", h["backend"].as_str().unwrap_or("?"), h["adapter"].as_str().unwrap_or("?"));
-        let _ = writeln!(s, "| {} | {} | {time} |", cell(&name), h["status"].as_str().unwrap_or("?"));
+        let (name, result) = hardware_line(h);
+        let _ = writeln!(s, "| {} | {} | {time} |", cell(&name), cell(&result));
     }
     let skips = skips_from(report);
     if skips.is_empty() {
@@ -621,6 +669,48 @@ mod tests {
         assert!(md.contains("1 tests skipped (gpu 1)"), "{md}");
     }
 
+    #[test]
+    fn the_renderer_turning_the_adapter_down_is_no_gpu_coverage() {
+        let probe = |available: &str, reason: &str| {
+            Ok(format!("test gpu_probe ... \ngpu_probe: {{\"pipeline\":{{\"available\":{available},\"reason\":{reason}}}}}\nok\n"))
+        };
+        assert_eq!(renderer(probe("true", "null")), Renderer::Uses);
+        let why = "Intel(R) UHD Graphics 620 has too few storage buffers per shader stage (8 < 10)";
+        let refused = renderer(probe("false", &format!("\"{why}\"")));
+        assert_eq!(refused, Renderer::Refused(why.to_owned()));
+        // an adapter the probe can't judge is not known, never covered
+        for unclear in [
+            renderer(Err("gpu_probe exited with 101".into())),
+            renderer(Ok("no result".into())),
+            renderer(probe("false", "null")),
+            renderer(probe("null", "null")),
+        ] {
+            assert!(matches!(unclear, Renderer::Unknown(_)), "{unclear:?}");
+        }
+        let unknown = renderer(Err("gpu_probe exited with 101".into()));
+
+        let used = hardware_entry("vulkan", "GPU A", true, &Renderer::Uses, 1.0);
+        let turned_down = hardware_entry("gl", "GPU B", true, &refused, 1.0);
+        let unjudged = hardware_entry("dx12", "GPU C", true, &unknown, 1.0);
+        let failed = hardware_entry("gl", "GPU B", false, &refused, 1.0);
+        assert_eq!(used["status"], "ok");
+        for e in [&turned_down, &unjudged, &failed] {
+            assert_ne!(e["status"], used["status"], "{e}");
+        }
+        assert_ne!(turned_down["status"], unjudged["status"]);
+        // a failing run (a kernel that doesn't build) stays a failure
+        assert_eq!(failed["status"], "fail");
+
+        let report = json!({"steps": [], "skips": [], "hardware": [used, turned_down, unjudged]});
+        for out in [summary_text(&report), summary_md(&report)] {
+            let line = |backend: &str| out.lines().find(|l| l.contains(&format!("GPU tests on {backend} "))).unwrap_or_default();
+            // the summaries say the renderer couldn't use the adapter and why, next to a result that isn't `ok`
+            assert!(line("gl").contains(why) && !line("gl").contains(" ok"), "{out}");
+            assert!(line("dx12").contains("gpu_probe exited with 101") && !line("dx12").contains(" ok"), "{out}");
+            assert!(line("vulkan").contains(" ok") && line("vulkan").len() < line("gl").len(), "{out}");
+        }
+    }
+
     #[test]
     fn no_skips_is_not_claimed_when_the_tests_never_ran() {
         let stopped = json!({"steps": [{"name": "clippy", "status": "fail"}, {"name": "test", "status": "not run"}], "skips": []});
```
