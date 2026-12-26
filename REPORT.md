# 6972-r1: corrections to PR #6972 (fix/issue-4451)

Branch claude/6972-r1, head 3577ca71c, one commit on top of the PR head 8299c6e26 (no rebase).

## 1. Child skip marker after libtest's test line (crates/gpu/src/ctx.rs)
Root cause: run_child starts the child with --nocapture --test-threads=1, so libtest writes
"test ctx::tests::<child> ... " and the child's println lands on the same line. strip_prefix("CHILD: skip: ")
never matched; the parent fell through to the "CHILD: survived" assert and failed.
Change: a helper child_skip() finds the marker anywhere in a line (l.find + l.get, no indexing); run_child uses it.
"CHILD: no GPU" already used contains() and was not affected.

Proven for real here, on the software Vulkan adapter (lavapipe), LIGHTCRAFT_GPU_ALLOW_SOFTWARE=1
LIGHTCRAFT_GPU_BACKEND=vulkan, test ctx::tests::a_really_lost_device_is_not_polled_again --nocapture:
- Before (8299c6e26): FAILED. The parent panicked at ctx.rs:1624 (the "CHILD: survived" assert); the child's stdout was
  "running 1 test / test ctx::tests::really_lost_child ... CHILD: skip: not a Metal device / ok".
- After (3577ca71c): ok, printing "skipped (gpu): not a Metal device" (a HARDWARE_SKIPS reason).
- Without the software flag, both print "skipped (gpu): no GPU device" and pass.
New unit test a_child_skip_is_found_after_libtests_test_line: fails with strip_prefix restored (left: None,
right: Some("not a Metal device")), passes with the fix.

## 2. A skip log that is gone after the run (xtask/src/ci_report.rs read_skip_log)
read_skip_log has one caller, the --hardware loop in xtask/src/ci.rs, which creates the log just before the run.
NotFound now returns Err("the skip log was gone after the run"), so hardware_entry makes the entry `skipped` with
that note. The other skip-log readers (the report's skip collection) are untouched. docs/architecture.md says so.
The test now asserts a gone log gives a non-ok entry whose note says "gone"; it fails at ci_report.rs:723 with the
old NotFound => Ok("") arm and passes with the change.

## 3. Test reads ctx.rs through the run-time root
The test used env!("CARGO_MANIFEST_DIR") (compile time). It now uses crate::root() (xtask/src/main.rs:165), which
prefers the run-time CARGO_MANIFEST_DIR and falls back to the compile-time one.

## Checks
Ran: cargo fmt --all --check; cargo clippy -p lightcraft-gpu -p xtask --all-targets -D warnings (clean);
cargo test -p lightcraft-gpu --lib at RUST_TEST_THREADS=2 (76 passed, 8 ignored); cargo test -p xtask --bin xtask
(117 passed, 1 ignored); the two revert runs above; the real lavapipe child run.
Not run: cargo xtask ci / ci --quick; cargo xtask ci --hardware end to end; the other child tests on lavapipe
(the out-of-memory child would fill host memory on a software adapter); the wasm check (test-only code and
xtask, no shared product code changed); Windows and Metal.

## Follow-ups
None new.

## PR body sentences that must change
- "A log that can't be created or read makes the entry `skipped` with that as the note; a missing one means nothing
  was skipped." -> "A log that can't be created or read, or is gone after the run, makes the entry `skipped` with
  that as the note."
- If the body says the child's reason is what it printed "after `CHILD: skip: `" at the start of a line, it should say
  the reason is found after that marker anywhere in the child's output, since libtest prints the test name first.
(Quoted from the PR's commit message; the PR body was not readable from here, so check it for the same wording.)

## Exact diff (8299c6e26..3577ca71c)
```diff
diff --git a/crates/gpu/src/ctx.rs b/crates/gpu/src/ctx.rs
index 0fec2688c..f41ab072e 100644
--- a/crates/gpu/src/ctx.rs
+++ b/crates/gpu/src/ctx.rs
@@ -1613,7 +1613,7 @@ mod tests {
         let stdout = std::fs::read_to_string(&out_path).unwrap_or_default();
         let stderr = std::fs::read_to_string(&err_path).unwrap_or_default();
         let _ = (std::fs::remove_file(&out_path), std::fs::remove_file(&err_path));
-        if let Some(why) = stdout.lines().find_map(|l| l.strip_prefix("CHILD: skip: ")) {
+        if let Some(why) = child_skip(&stdout) {
             return Err(why.to_owned());
         }
         if stdout.contains("CHILD: no GPU") {
@@ -1625,6 +1625,23 @@ mod tests {
         Ok(stdout)
     }
 
+    /// What a child printed after `CHILD: skip: `, when it did. The marker may come after other text
+    /// on its line: with `--nocapture` at one test thread, libtest writes `test <name> ... ` first.
+    fn child_skip(stdout: &str) -> Option<&str> {
+        const MARKER: &str = "CHILD: skip: ";
+        stdout.lines().find_map(|l| l.find(MARKER).and_then(|at| l.get(at + MARKER.len()..)))
+    }
+
+    /// A child's skip reason is found after the test name libtest prints on the same line, and a
+    /// child that printed none has none.
+    #[test]
+    fn a_child_skip_is_found_after_libtests_test_line() {
+        let out = "\nrunning 1 test\ntest ctx::tests::really_lost_child ... CHILD: skip: not a Metal device\nok\n";
+        assert_eq!(child_skip(out), Some("not a Metal device"));
+        assert_eq!(child_skip("CHILD: skip: its memory never ran out\n"), Some("its memory never ran out"));
+        assert_eq!(child_skip("test ctx::tests::x ... CHILD: survived\nok\n"), None);
+    }
+
     /// A small copy is one task and a large one a few, never more, and the task count never falls as the size grows.
     #[test]
     fn copies_split_over_few_tasks() {
diff --git a/docs/architecture.md b/docs/architecture.md
index 50f554a9d..3543e300c 100644
--- a/docs/architecture.md
+++ b/docs/architecture.md
@@ -93,7 +93,7 @@ the `lightcraft-gpu` tests once per backend with a hardware adapter (`LIGHTCRAFT
 backend's entry is `ok` only when its run passed and recorded no GPU skip beyond those some adapters
 always cause (`HARDWARE_SKIPS` in `xtask/src/ci_report.rs`); a run that passed with other GPU skips is
 `skipped`, with their count and reasons: tests that skip on the GPU and pass are no GPU coverage. A
-skip log that can't be created or read also makes it `skipped`; a skip the tests couldn't write to the
+skip log that can't be created or read, or is gone after the run, also makes it `skipped`; a skip the tests couldn't write to the
 log is not seen. The `gpu-backends` step itself fails only when a run fails, as skips don't fail other
 steps. This is report schema 2: in schema 1, a hardware `ok` only meant that the tests passed.
 
diff --git a/xtask/src/ci_report.rs b/xtask/src/ci_report.rs
index 1076ae49d..f19fa8018 100644
--- a/xtask/src/ci_report.rs
+++ b/xtask/src/ci_report.rs
@@ -178,12 +178,13 @@ pub fn hardware_backends(gpu: &Value) -> Vec<(String, String)> {
 pub const HARDWARE_SKIPS: &[&str] =
     &["the adapter's buffers are already ≤ 12 MiB", "not a Metal device", "its memory never ran out", "the renders found room anyway"];
 
-/// A skip log's lines: a missing log is an empty one (nothing was skipped), and
-/// a line cut inside a character stays a line that isn't a skip record. `Err` when it can't be read.
+/// The lines of a backend run's skip log, which was created just before the run: a line cut inside
+/// a character stays a line that isn't a skip record. `Err` when it can't be read, a log that is gone
+/// among them: its skips are unknown, not none.
 pub fn read_skip_log(log: &Path) -> Result<String, String> {
     match std::fs::read(log) {
         Ok(bytes) => Ok(String::from_utf8_lossy(&bytes).into_owned()),
-        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
+        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err("the skip log was gone after the run".to_owned()),
         Err(e) => Err(format!("the skip log can't be read: {e}")),
     }
 }
@@ -694,7 +695,7 @@ mod tests {
         let expected = HARDWARE_SKIPS.iter().map(|r| skip("gpu", r)).collect::<Vec<_>>().join("\n");
         let other_need = skip("corpus", "no raw samples");
         // each is a reason the GPU tests give, and none is one for a missing device
-        let ctx = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../crates/gpu/src/ctx.rs")).unwrap();
+        let ctx = std::fs::read_to_string(crate::root().join("crates/gpu/src/ctx.rs")).unwrap();
         assert!(HARDWARE_SKIPS.iter().all(|r| ctx.contains(&format!("{r}\"")) && !r.contains("no GPU")), "{HARDWARE_SKIPS:?}");
         let entry = |passed: bool, log: &str| hardware_entry("vulkan", "GPU A", passed, Ok(log), root, 1.0);
 
@@ -716,7 +717,11 @@ mod tests {
         let log = dir.join("skips.jsonl");
         std::fs::write(&log, [format!("{expected}\n{{\"need\":\"gpu\",\"reason\":\"").as_bytes(), &"≤".as_bytes()[..1]].concat()).unwrap();
         assert_ne!(entry(true, &read_skip_log(&log).unwrap())["status"], covered["status"]);
-        assert_eq!(read_skip_log(&dir.join("none.jsonl")).unwrap(), "");
+        // the run's log was created before it: one that is gone has unknown skips, not none
+        let gone = read_skip_log(&dir.join("none.jsonl"));
+        let gone = hardware_entry("vulkan", "GPU A", true, gone.as_deref().map_err(String::as_str), root, 1.0);
+        assert_ne!(gone["status"], covered["status"], "{gone}");
+        assert!(gone["note"].as_str().is_some_and(|n| n.contains("gone")), "{gone}");
         std::fs::remove_dir_all(&dir).unwrap();
         let unread = hardware_entry("vulkan", "GPU A", true, Err("the skip log can't be read: denied"), root, 1.0);
         assert_ne!(unread["status"], covered["status"]);
```
