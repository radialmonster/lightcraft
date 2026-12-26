4451 round 2: branch claude/4451-r2
Head a301454d3 (one commit), base upstream/main c652b3c11. Replaces claude/4451-hardware (9a205595f).

Root cause
The --hardware step (xtask/src/ci.rs, gpu-backends) wrote status "ok" for any backend whose test run passed. Tests that cannot get a device skip through lightcraft_testkit::skip!(Gpu, ...) and pass, so a backend where the tests never got the device was reported as covered. The run already wrote those skips to its own log (skips-gpu-<backend>.jsonl), and nothing read them for the entry.

What changed
- The probe from round 1 is gone. The entry is decided by the run's own skip log: ci_report::hardware_entry(backend, adapter, passed, skips, root, seconds). "fail" if the run failed; "skipped" if it passed but recorded a GPU skip outside HARDWARE_SKIPS; "ok" otherwise. This settles finding 2 (the status now comes from what the tests did, and a device lost mid-run shows up as skips).
- HARDWARE_SKIPS lists, by reason, the three GPU skips that some real adapters always cause (buffers already <= 12 MiB, a device that can't be lost on purpose, memory that never runs out; all in crates/gpu/src/ctx.rs). Matched by reason, not test name, because test names depend on nextest vs libtest threads.
- A log line that is not a skip record counts as a GPU skip (a torn line may hide one). Skips of other needs (corpus, model) are ignored.
- The note is bounded: count, at most three reasons by frequency, each cut to 120 characters and sanitized, plus "N more reasons". It is neutral ("N GPU tests skipped: <reason> (n)").
- SCHEMA 1 -> 2 (finding 1), with a doc comment and a docs/architecture.md paragraph saying schema-1 hardware "ok" only meant the tests passed. Revision-history row added.
- Text and Markdown summaries show the note next to the status (Markdown via cell()).
- Fixture uses "GPU A"/"GPU B", no product names. Cost: one read of a file the run already wrote; no extra process.
Less code than round 1: 3 files, +115/-17 (round 1: +122/-22 plus a probe run per backend).

Tests
- New: ci_report::tests::a_hardware_run_whose_tests_skipped_on_the_gpu_is_not_ok (expected skips and other needs stay ok; "no GPU adapter" skips make it not ok with the reason and count; a torn line makes it not ok; failure stays fail; 50 reasons of 10 000 chars give a note under 1 000 bytes; both summaries show the reason on a non-ok line).
- Revert check: with "skipped" mapped back to "ok", the test fails at ci_report.rs:694. Restored.

Checks run
- cargo fmt --all --check: pass.
- cargo clippy -p xtask --all-targets -- -D warnings: pass.
- RUST_TEST_THREADS=2 cargo test -p xtask: 117 + 9 passed, 1 ignored.
- cargo xtask assets, cargo xtask layers: pass.
- The three HARDWARE_SKIPS strings checked to occur verbatim in crates/gpu/src/ctx.rs.
Not run
- cargo xtask ci --hardware: no hardware adapter here.
- wasm check, lightcraft-gpu tests/clippy: only xtask and docs changed.
- full cargo xtask ci.

Follow-ups
- A skip that cannot be written to the log (testkit only warns, crates/testkit/src/lib.rs record/append) is invisible here, so a run could still say ok. Open #3519 adds a required-log mode that would close this; it touches the same blocks (ci.rs gpu-backends, ci_report.rs) and will conflict textually.
- HARDWARE_SKIPS matches reason strings; rewording one of those three skips in ctx.rs turns every hardware entry into "skipped" (fails safe, not silently ok).
- From the review, unchanged: xtask/src/ci_report.rs hardware_backends names the first non-Cpu adapter, which may not be the one the tests use on a machine with two GPUs on one backend; xtask/src/ci.rs:287 gpu() probe errors are not sanitized.

Draft PR
Title: ci --hardware: report a backend whose tests skipped on the GPU as skipped, not ok

Body:
Fixes #4451

`cargo xtask ci --hardware` reported a backend as `ok` whenever its test run passed. Tests that can't get a GPU device on that backend skip and pass, so `ok` could claim coverage that never happened.

The entry is now decided by the run's own skip log, which the step already writes. It is `ok` only when the run passed and recorded no GPU skip beyond the three that some adapters always cause (`HARDWARE_SKIPS`). Otherwise it is `skipped`, and the report and both summaries give the number of GPU skips and up to three reasons, kept short. A failing run stays `fail`. No extra process runs; the cost is reading one file.

Since `ok` now means more than "the tests passed", the report schema goes from 1 to 2, and docs/architecture.md says what a schema-1 hardware `ok` meant.

Tests: a new xtask test covers ok, skipped, a torn log line, a failure, the note's length and the summaries; it fails when `skipped` is mapped back to `ok`. fmt, clippy -D warnings and the xtask tests pass. Not run: `ci --hardware` itself (needs a hardware adapter).

Exact diff
diff --git a/docs/architecture.md b/docs/architecture.md
index 7bcdf3f24..df8f47a70 100644
--- a/docs/architecture.md
+++ b/docs/architecture.md
@@ -89,12 +89,17 @@ the file `LIGHTCRAFT_SKIP_LOG` names. The run ends with the machine and the skip
 and writes `target/ci/report.json` (commit, dirty flag, machine, capabilities, each step's result and
 time, skips) and `target/ci/summary.md` (Markdown for a PR; `--summary-md` prints it). The report holds
 no host name, user name or absolute path, and nothing is uploaded. `--hardware` adds a step that runs
-the `lightcraft-gpu` tests once per backend with a hardware adapter (`LIGHTCRAFT_GPU_BACKEND`).
+the `lightcraft-gpu` tests once per backend with a hardware adapter (`LIGHTCRAFT_GPU_BACKEND`). A
+backend's entry is `ok` only when its run passed and recorded no GPU skip beyond those some adapters
+always cause (`HARDWARE_SKIPS` in `xtask/src/ci_report.rs`); a run that passed with other GPU skips is
+`skipped`, with their count and reasons: tests that skip on the GPU and pass are no GPU coverage. This
+is report schema 2: in schema 1, a hardware `ok` only meant that the tests passed.
 
 ## Revision history
 
 | Date | Change | Summary |
 |---|---|---|
+| 2026-12-26 | minor | Quality gates: a `ci --hardware` run whose tests skipped on the GPU is `skipped`, not `ok` (report schema 2) |
 | 2026-10-26 | minor | Quality gates: `cargo xtask test` runs the tests with `ci`'s caps and slot, and can keep going past a failing binary |
 | 2026-10-23 | minor | Quality gates: one integration-test binary per crate, doctests apart, nextest on request, one WASM check |
 | 2026-10-11 | minor | Quality gates: the CI machine probe, visible skips (`testkit`) and `target/ci/report.json` |
diff --git a/xtask/src/ci.rs b/xtask/src/ci.rs
index c3fe11a3c..89458e0f5 100644
--- a/xtask/src/ci.rs
+++ b/xtask/src/ci.rs
@@ -372,12 +372,9 @@ pub(crate) fn cmd_ci(args: &[&str]) -> Result<(), String> {
                     c.env("LIGHTCRAFT_GPU_BACKEND", &backend).env(ci_report::SKIP_LOG_ENV, ci_report::skip_log(&root, &step));
                     let t = std::time::Instant::now();
                     let ok = run(c, &format!("LIGHTCRAFT_GPU_BACKEND={backend} {what}")).is_ok();
-                    hardware_runs.borrow_mut().push(serde_json::json!({
-                        "backend": backend,
-                        "adapter": adapter,
-                        "status": if ok { "ok" } else { "fail" },
-                        "seconds": t.elapsed().as_secs_f64(),
-                    }));
+                    // tests that didn't get the device skip and pass: the run's own skips decide `ok` (#4451)
+                    let skips = std::fs::read_to_string(ci_report::skip_log(&root, &step)).unwrap_or_default();
+                    hardware_runs.borrow_mut().push(ci_report::hardware_entry(&backend, &adapter, ok, &skips, &root, t.elapsed().as_secs_f64()));
                     if !ok {
                         failed.push(backend);
                     }
diff --git a/xtask/src/ci_report.rs b/xtask/src/ci_report.rs
index 5010d168a..b767de169 100644
--- a/xtask/src/ci_report.rs
+++ b/xtask/src/ci_report.rs
@@ -17,8 +17,9 @@ use std::process::Command;
 
 use serde_json::{Value, json};
 
-/// Bumped when a field changes meaning.
-pub const SCHEMA: u64 = 1;
+/// Bumped when a field changes meaning. 2: a `hardware` entry is `ok` only when its run recorded
+/// no GPU skip outside [`HARDWARE_SKIPS`]; in schema 1, `ok` meant that the tests passed.
+pub const SCHEMA: u64 = 2;
 
 /// The environment variable `lightcraft-testkit` appends skips to.
 pub const SKIP_LOG_ENV: &str = "LIGHTCRAFT_SKIP_LOG";
@@ -170,6 +171,64 @@ pub fn hardware_backends(gpu: &Value) -> Vec<(String, String)> {
     out
 }
 
+/// GPU skips that a `--hardware` run may record on a device the tests did get, by reason: what
+/// these tests need is not there on every adapter. Any other GPU skip means a test ran without
+/// the device, so the run is no coverage of that backend (issue #4451).
+pub const HARDWARE_SKIPS: &[&str] = &[
+    "the adapter's buffers are already ≤ 12 MiB",
+    "no GPU device, or one that can't be lost on purpose here",
+    "no GPU device, or its memory never ran out",
+];
+
+/// The report entry of one backend's `--hardware` run, from whether it passed and its own skip
+/// log (`skips`, one JSON object per line). A run that passed is `ok` only when it recorded no GPU
+/// skip outside [`HARDWARE_SKIPS`]; otherwise it is `skipped`, and `note` gives the count and up to
+/// three reasons. A line that isn't a skip record counts as a GPU skip: it may be a torn one.
+pub fn hardware_entry(backend: &str, adapter: &str, passed: bool, skips: &str, root: &Path, seconds: f64) -> Value {
+    let mut reasons: BTreeMap<String, usize> = BTreeMap::new();
+    for line in skips.lines().filter(|l| !l.trim().is_empty()) {
+        let record = serde_json::from_str::<Value>(line).ok();
+        let reason = match record.as_ref().map(|v| (v["need"].as_str(), v["reason"].as_str().unwrap_or(""))) {
+            Some((Some("gpu"), r)) if HARDWARE_SKIPS.contains(&r) => continue,
+            Some((Some("gpu"), r)) => shorten(&sanitize(r, root), 120),
+            Some((Some(_), _)) => continue,
+            _ => "a skip-log line that isn't a skip record".to_owned(),
+        };
+        *reasons.entry(reason).or_default() += 1;
+    }
+    let count: usize = reasons.values().sum();
+    let mut by_count: Vec<(String, usize)> = reasons.into_iter().collect();
+    by_count.sort_by_key(|a| std::cmp::Reverse(a.1));
+    let shown: Vec<String> = by_count.iter().take(3).map(|(r, n)| format!("{r} ({n})")).collect();
+    let more = if by_count.len() > 3 { format!("; {} more reasons", by_count.len() - 3) } else { String::new() };
+    let note = (count > 0).then(|| format!("{count} GPU tests skipped: {}{more}", shown.join("; ")));
+    let status = match () {
+        _ if !passed => "fail",
+        _ if count > 0 => "skipped",
+        _ => "ok",
+    };
+    json!({"backend": backend, "adapter": adapter, "status": status, "note": note, "seconds": seconds})
+}
+
+/// `s` cut to `max` characters (at a char boundary), with `…` when cut.
+fn shorten(s: &str, max: usize) -> String {
+    match s.char_indices().nth(max) {
+        Some((at, _)) => format!("{}…", s.get(..at).unwrap_or(s)),
+        None => s.to_owned(),
+    }
+}
+
+/// `GPU tests on <backend> (<adapter>)` and its result, with the entry's note when it has one.
+fn hardware_line(h: &Value) -> (String, String) {
+    let name = format!("GPU tests on {} ({})", h["backend"].as_str().unwrap_or("?"), h["adapter"].as_str().unwrap_or("?"));
+    let status = h["status"].as_str().unwrap_or("?");
+    let result = match h["note"].as_str() {
+        Some(note) => format!("{status} ({note})"),
+        None => status.to_owned(),
+    };
+    (name, result)
+}
+
 /// One test that skipped, possibly in several steps.
 #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
 pub struct Skip {
@@ -415,13 +474,8 @@ pub fn summary_text(report: &Value) -> String {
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
@@ -476,8 +530,8 @@ pub fn summary_md(report: &Value) -> String {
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
@@ -621,6 +675,47 @@ mod tests {
         assert!(md.contains("1 tests skipped (gpu 1)"), "{md}");
     }
 
+    #[test]
+    fn a_hardware_run_whose_tests_skipped_on_the_gpu_is_not_ok() {
+        let root = Path::new("/w");
+        let skip = |need: &str, reason: &str| json!({"need": need, "reason": reason, "test": "t", "binary": "it", "location": "f.rs:1"}).to_string();
+        let expected = HARDWARE_SKIPS.iter().map(|r| skip("gpu", r)).collect::<Vec<_>>().join("\n");
+        let other_need = skip("corpus", "no raw samples");
+        let entry = |passed: bool, log: &str| hardware_entry("vulkan", "GPU A", passed, log, root, 1.0);
+
+        let covered = entry(true, &format!("{expected}\n{other_need}\n"));
+        assert_eq!(covered["status"], "ok", "{covered}");
+        assert!(covered["note"].is_null(), "{covered}");
+        assert_eq!(entry(true, "")["status"], covered["status"]);
+
+        // the renderer's device was never made, so its tests skipped and passed
+        let no_device = format!("{expected}\n{}\n{}\n", skip("gpu", "no GPU adapter"), skip("gpu", "no GPU adapter"));
+        let skipped = entry(true, &no_device);
+        assert_ne!(skipped["status"], covered["status"], "{skipped}");
+        assert!(skipped["note"].as_str().is_some_and(|n| n.contains("no GPU adapter") && n.contains('2')), "{skipped}");
+        // a torn line may hide a GPU skip
+        assert_ne!(entry(true, &format!("{expected}\n{{\"need\":\"gp"))["status"], covered["status"]);
+        // a failing run stays a failure, skips or not
+        let failed = entry(false, &no_device);
+        assert_ne!(failed["status"], skipped["status"]);
+        assert_eq!(failed["status"], entry(false, "")["status"]);
+
+        // the note stays short however many and however long the reasons
+        let many: Vec<String> = (0..50).map(|i| skip("gpu", &format!("reason {i} {}", "x".repeat(10_000)))).collect();
+        let long = entry(true, &many.join("\n"));
+        let note = long["note"].as_str().unwrap_or_default();
+        assert!(note.contains("50") && note.len() < 1_000, "{note}");
+
+        let elsewhere = hardware_entry("gl", "GPU B", true, &no_device, root, 1.0);
+        let report = json!({"steps": [], "skips": [], "hardware": [covered, elsewhere]});
+        for out in [summary_text(&report), summary_md(&report)] {
+            let line = |backend: &str| out.lines().find(|l| l.contains(&format!("GPU tests on {backend} "))).unwrap_or_default().to_owned();
+            // the summaries say why next to a result that isn't `ok`
+            assert!(line("gl").contains("no GPU adapter") && !line("gl").contains(" ok"), "{out}");
+            assert!(line("vulkan").contains(" ok") && !line("vulkan").contains("skipped"), "{out}");
+        }
+    }
+
     #[test]
     fn no_skips_is_not_claimed_when_the_tests_never_ran() {
         let stopped = json!({"steps": [{"name": "clippy", "status": "fail"}, {"name": "test", "status": "not run"}], "skips": []});
