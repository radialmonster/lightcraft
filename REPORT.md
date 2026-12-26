Review: claude/4451-hardware at 9a205595f33732283b540a2f4428073d32adbe3e (one commit on upstream/main c652b3c11), for storytold/lightcraft#4451

Verdict: NOT CLEAN

The code does what the draft says: per hardware backend it runs gpu_probe in pipeline mode with LIGHTCRAFT_GPU_BACKEND=<backend> and turns a passing run into refused/unknown when the renderer did not take the adapter; a failing run stays fail and the step's pass/fail is unchanged. The readers are as the draft says: hardware[].status is read only by summary_text and summary_md (xtask/src/ci_report.rs:470, :525); no workflow runs --hardware (ci-windows.yml only lists ci_report.rs as a path filter); README.md:509-511, README.zh-hant.md:436 and xtask/src/main.rs:58-65 describe --hardware in terms that stay true. Two things are missed.

Findings

1. Medium: the meaning of "ok" changes but SCHEMA stays 1. xtask/src/ci_report.rs:20-21 says "Bumped when a field changes meaning". Before this change hardware[].status "ok" meant "the tests passed"; after it, it means "passed on a device the renderer took". The draft argues SCHEMA can stay because only a value was added. But the old value changed meaning, which is exactly the case the comment names. Scenario: someone compares report.json (or the pasted summary.md, which prints the schema in its header comment, :507) from a pre-#4451 run with one from after. On a machine whose adapter the renderer turns down, the old report says ok and the new one says refused under the same "schema 1". That reads as a regression on that machine, and nothing marks old "ok" entries as unverified coverage. A comparer that checks status != "ok" for failure now also counts a passing step as failed, still under schema 1. Fix: bump SCHEMA to 2 in this change, with a line in docs/architecture.md saying that schema-1 hardware "ok" entries did not check the renderer. Open #3519 adds a "software" key but no SCHEMA bump, so there is no number clash.

2. Medium (plausible, not reproduced: no hardware adapter here): the status is taken from a second process, not from what the tests did. The probe (xtask/src/ci.rs:371) makes its own device in its own process before the run. The run itself already writes its skips to the step's own log (ci.rs:379, SKIP_LOG_ENV, step gpu-<backend>), which the entry ignores. Scenario: the probe gets a device (Uses), then during the run the device is lost or fails (crates/gpu/src/ctx.rs:612-615 mark_broken; out of memory with 4 test threads). Later tests then hit "no GPU device" skips (ctx.rs:1575 and following, 47 skip! sites in the crate) and pass, and the entry still says ok. That is the false coverage #4451 is about, one layer down. The reverse can also happen: a flaky probe says refused for a run that did cover. Root-cause fix: decide from the step's own skip log (renderer-device Gpu skips recorded under gpu-<backend>), as open #3519 does for its software step with an allow-list of expected skips. Keep the probe's reason only as the explanation.

Nits
- docs/architecture.md:93-95 says that for both refused and unknown "only the tests that make their own devices ran there". For unknown that is not known (the renderer may well have run). The same goes for the note text in hardware_entry (ci_report.rs:201-203).
- The refused note says "the renderer can't use this adapter" even when the reason is not the adapter. If the developer has LIGHTCRAFT_GPU=0 exported, the probe prints reason "disabled by LIGHTCRAFT_GPU=0" (crates/gpu/src/lib.rs:296-305; checked: with LIGHTCRAFT_GPU_BACKEND=off it prints "disabled by LIGHTCRAFT_GPU_BACKEND=off"), and every backend is then reported as an adapter the renderer can't use. Neutral wording ("the renderer did not run here: <reason>") would fit both.
- Unknown from a successful probe run without a result line puts the whole libtest stdout, Debug-escaped, into the note (first_json, ci_report.rs:155). With --workspace that is one block for each crate's it binary, so the summary line and the Markdown table cell become very long. Truncating it, as probe_gpu does with its 3-line stderr tail, would fix that.
- Cost: the draft says "one more gpu_probe process per backend". It is a cargo test --workspace run that starts every crate's it binary, and pipeline mode now also creates a device and builds the kernels (0.4-2 s, ctx.rs:577). The previous per-backend probe only enumerated adapters. Fine, but the draft understates it.
- The new test fixture repeats a vendor's GPU product name (ci_report.rs:678, the same string as the existing fixture at :642), and the draft report prose names the software renderers. A neutral name ("GPU B") would do.

Privacy: checked. Refused reasons come from Gpu::new (adapter name, limit numbers, the wgpu device error) and carry no paths. The adapter names are already in the report's gpu section. The probe-failure text is passed through sanitize (ci.rs:371), unlike the existing gpu() probe errors (ci.rs:287, unsanitized). The Ok-path note and the Unknown text are not sanitized, but they hold only libtest stdout and the pipeline JSON. Not covered: a probe-failure stderr tail can name a CARGO_TARGET_DIR outside both the workspace root and HOME (e.g. /mnt/build/target/...), and sanitize leaves that path in. The same holds for every sanitized string on main.

What the probe prints (run here with cargo test -p lightcraft-gpu --test it -- --ignored --exact gpu_probe::gpu_probe --nocapture; Mesa software adapter only):
- LIGHTCRAFT_GPU_BACKEND=vulkan: available false, reason "software adapter (...) skipped: the CPU pipeline is faster", which becomes Refused.
- =off: available false, reason "disabled by LIGHTCRAFT_GPU_BACKEND=off", which becomes Refused.
- =gl, =dx12 or an unknown name, when that backend is not in the build: the pipeline silently falls back to the default backend ("backends":["vulkan"], crates/gpu/src/backend.rs:91-101), so the verdict is about another backend. This can't be reached through hardware_backends, which lists compiled backends only, but renderer() could check pipeline.backends against the backend it was asked about.

Out-of-scope follow-ups
- Entry names an adapter the renderer may not use: xtask/src/ci_report.rs:161-170 on main (hardware_backends takes the first non-Cpu adapter). Scenario: a machine with integrated and discrete GPUs on one backend reports the integrated name while the renderer (high-performance, or LIGHTCRAFT_GPU_ADAPTER) used the discrete one. The draft lists this too.
- gpu() probe errors are not sanitized: xtask/src/ci.rs:287 on main. Scenario: a probe that crashes puts its stderr tail, with the absolute paths it contains, into report.json's gpu.error.

Hygiene: one commit, three files, no CRLF, no scratch files, no unrelated changes. The commit message and the draft PR body match the diff, except for the SCHEMA and cost points above. The draft's overlap note on #3519 is right: #3519 touches the same blocks and will conflict textually.

Checks run
- cargo fmt --all --check: pass.
- cargo clippy -p xtask --all-targets -- -D warnings: pass.
- RUST_TEST_THREADS=2 cargo test -p xtask: 117 + 9 passed, 1 ignored.
- Revert check: with the refused and unknown statuses mapped back to "ok", the_renderer_turning_the_adapter_down_is_no_gpu_coverage fails at ci_report.rs:698. Restored afterwards.
- gpu_probe in pipeline mode run by hand for vulkan, gl, dx12, off and an unknown name, and in adapter mode for vulkan (output above).

Not run
- cargo xtask ci --hardware: no hardware adapter here, so the step has nothing to run.
- The wasm check: only xtask changed.
- lightcraft-gpu clippy and tests: the crate is unchanged.
- The full workspace tests.
