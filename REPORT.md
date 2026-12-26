Review of claude/4451-r2 (a301454d3, one commit on upstream/main c652b3c11), for #4451

Verdict: NOT CLEAN

The approach is right: the run's own skip log decides the entry, so there is no extra process and no second guess. But the list of expected skips takes in two reasons that also mean "no device", and a log that can't be read counts as an empty one. Both let through the #4451 failure the change exists to catch: GPU tests that never ran, reported "ok".

Findings, most severe first

1. (medium) HARDWARE_SKIPS accepts two reasons that also cover "no device at all".
   Where: xtask/src/ci_report.rs:180-181; crates/gpu/src/ctx.rs:1759, 1821, run_child at 1614.
   Scenario: a_really_lost_device_is_not_polled_again and running_out_of_device_memory_falls_back_without_stopping_the_gpu run their child in a fresh process, which makes its own device. run_child returns None for any stdout containing "CHILD: no GPU". That covers three cases with one skip reason each: no device in the child; on the lost-device test, a backend other than Metal; on the OOM test, "CHILD: no GPU (its memory never ran out)". If the child can't create its device (driver or sentinel refusal, a second device refused, a lost device) while the parent's tests have one, the #1764 OOM regression test never runs, and the backend is still reported "ok". On Metal the lost-device test is the only one of its kind and has the same hole.
   Root-cause fix: in ctx.rs, make the child print a separate line when it has a device but lacks the capability ("not a Metal device", "its memory never ran out"). Skip with "no GPU device" when it has no device, and with a reason of its own for each capability case. HARDWARE_SKIPS then lists only the capability reasons, and none of them begins "no GPU device". The 12 MiB reason (ctx.rs:1526) is sound: it comes only after a device was made.

2. (low-medium) An unreadable skip log is read as "no skips", so the entry is "ok".
   Where: xtask/src/ci.rs:376, read_to_string(..).unwrap_or_default().
   Scenario: the log is cut mid-line, for example on a full disk or by a killed test process. The commit treats a torn line as a GPU skip, but if the cut falls inside a multi-byte character, read_to_string returns InvalidData. One of the expected reasons contains "≤", and reasons that embed driver errors or adapter names can contain any text. The whole log then reads as "", every GPU skip in it is lost, and the entry says "ok". A permission or sharing error (Windows) has the same result.
   Fix: read the bytes and decode with String::from_utf8_lossy, so a torn line stays a non-record line. Treat NotFound as "no skips". Treat any other error as not "ok", with a note that the skip log could not be read.

3. (low) A missing log and a stale log are not handled.
   Where: xtask/src/ci.rs:372-376; xtask/src/ci_report.rs:40.
   Missing: no file is also what a clean run leaves, so a skip that testkit could not append (it only warns, crates/testkit/src/lib.rs:104-108) is invisible and the run reads "ok". The PR leaves this to #3519, which is acceptable, but the PR text should say so rather than only "Fixes #4451".
   Stale: prepare() ignores remove_file errors. A skips-gpu-<backend>.jsonl left from an earlier run (a file locked on Windows, a read-only file) gets appended to, and its old skips decide this run. That case fails safe, as "skipped", but the reasons it gives are wrong.
   Fix, a few lines at the one call site: before each backend's run, create or truncate the log with File::create, and give the entry a note (not "ok") if that fails. Each run then starts from a fresh log at a path known to be writable. That closes the stale case and narrows the missing case to a failed append, which is what #3519 is for.

Nits
- "1 GPU tests skipped": the plural is wrong for one. The count is of skip records, and non-record lines are counted in it too, so "GPU tests" overstates; "GPU skips" would be accurate.
- The text and Markdown summaries print "skipped (N GPU tests skipped: ...)", which says "skipped" twice.
- Nothing ties the strings in HARDWARE_SKIPS to ctx.rs. A reworded reason fails safe (the entry becomes "skipped"), as the report says. A comment at each of the three skip! sites in ctx.rs pointing at HARDWARE_SKIPS would keep the two in step at no cost.
- The gpu-backends step itself stays "ok" when every backend is "skipped". That is consistent with how skips are handled elsewhere, but it is worth one sentence in the docs paragraph.

Text against the diff: the commit message, the docs paragraph, the revision-history row and the PR text match the diff (3 files, +115/-18). They name no other vendors' products, the diff has no CRLF and no scratch files, and the change is limited to the issue. One correction: the PR text calls the torn-line rule a guarantee, which finding 2 does not support. Schema 1 -> 2 is justified. The only consumers of the schema are ci.rs:446 and the summary.md header comment, and no open-PR number clash was checked (see "Not run" below).

Out of scope (already noted in the PR report, unchanged on main): hardware_backends names the first non-CPU adapter on a backend, which may not be the one the tests use (xtask/src/ci_report.rs hardware_backends). Probe errors are not sanitized (xtask/src/ci.rs:287).

Checks run
- cargo fmt --all --check: pass.
- cargo clippy -p xtask --all-targets -- -D warnings: pass.
- RUST_TEST_THREADS=2 cargo test -p xtask: 117 + 9 passed, 1 ignored.
- Revert check: with "skipped" mapped back to "ok", the new test fails at ci_report.rs:694. Restored.
- The three HARDWARE_SKIPS strings each occur once, verbatim, in a skip!(Gpu, ..) in crates/gpu/src/ctx.rs. I grepped every Gpu skip in crates/gpu; none of the others is one that a hardware adapter always causes.
- AGENTS.md numbered rules checked against the diff.
Not run
- cargo xtask ci --hardware: no hardware GPU here.
- lightcraft-gpu tests and the wasm check: only xtask and docs changed.
- The full cargo xtask ci.
- The open PRs' schema numbers.
- A reproduction of the UTF-8 case in finding 2: it relies on read_to_string's documented InvalidData error.
