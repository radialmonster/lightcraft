# Report: pr-6965 (and #6993)

## PR #6965 (issue #2251): branch claude/6965-c1
Head 97aa074dad3497101bb817fbcd7507c70122c7d7, on PR head 429a3bdfe06499919da56e68fc1bea05c6fa0a91 (one commit, not rebased).

No Mac was available. What was proven without one:
- The PR's segment and engine code compiles clippy-clean (-D warnings, all targets) for aarch64-apple-darwin and x86_64-apple-darwin (segment; engine with `sam` on aarch64), so the objc2/Metal calls type-check on macOS.
- Read candle 0.11.1 (Apache/MIT): `Device::new_metal(n)` takes `MTLCopyAllDevices()[n]` (the same first device `metal_usable` asks), and every Metal device set-up calls `MTLResidencySetDescriptor::new()`, a macOS 15 class, so asking before set-up is the right place. Also `Device::all().swap_remove(0)` panics with no GPU; `metal_usable` returns "no Metal GPU" first.
- Linux behaviour is unchanged (`metal_usable` is Err there, giving the same branches as the old `cfg!(target_os = "macos")` checks).

Added (one commit), so the macOS paths are checked on the machine itself wherever the tests run:
- `the_best_device_follows_the_verdict` (segment lib): `best_device()` is Metal exactly when `metal_usable()` is Ok. On a Mac this asks its real OS and GPU.
- `the_worker_says_why_before_it_touches_metal` (segment `it`): runs the real `lightcraft-sam3-worker` with no model; it must exit with code 1 (not a panic). Where `metal_usable` says no, stderr has "can't serve SAM 3 on Metal" and the reason; where yes, it gets past Metal set-up to "SAM model files are missing".
- Without the PR's worker guard the worker test fails (checked on Linux: the worker exits with candle's "not built with metal support" instead). The best-device test cannot fail on Linux; it only bites on a Mac.

Not proven: nothing ran on a Mac. CI tests run on Linux only; the macOS workflow only builds. On an Intel Mac or macOS before 15 the model now goes to the wgpu backbone kernels, which were never run on a Mac's GPU (a failure there falls back to the CPU in the existing code).

Checks run: cargo fmt --check; clippy -D warnings --all-targets for lightcraft-segment (Linux, aarch64-apple-darwin, x86_64-apple-darwin) and lightcraft-engine --features sam (aarch64-apple-darwin); cargo test -p lightcraft-segment (all pass); cargo test -p lightcraft-engine --features sam --lib segment (76 pass). Not run: xtask ci, wasm check (no shared code changed), any macOS execution, the ui-egui suite.

Thread PRRT_kwDOU1ac_M7JDhaY reply:
No Mac was available, so nothing ran on one. I added tests that ask the machine itself: best_device must match metal_usable, and the real worker must exit cleanly with the reason, or reach the model check where Metal is allowed. Both cross-compile clippy-clean for Apple silicon and Intel Macs. A Mac run is still needed.

PR body change: add under testing: "Not run on a Mac. Compiled and linted for aarch64 and x86_64 macOS. New tests check best_device against metal_usable and the worker's exit on the machine they run on; CI runs them on Linux only, so the Intel, pre-15 and Apple silicon paths still need a Mac run."

## PR #6993 (issue #5116): branch claude/6993-c1
Head 492c5c380a5348847f115896aedf778707e1e23f, on PR head f93ca3d0e43c91006c4988ea677d34bc0f0f9f7d (one commit).

Measured. Heap blocks at 20,000 photos, copy / first edit after it: ids in a run 5 / 176; one in ten left 34 / 23; one per 1024 ids (a shard per photo) 3333 / 6; the old flat map filled one insert at a time 3332. Time at a million photos (release): runs 3.6 ms vs 60 ms flat; one in ten 3.5-6.5 ms vs 42-74 ms; one per 1024 ids 42-53 ms vs 40-45 ms. So the worst sparse case gains nothing on the copy and costs the same as before (no regression); the edit after it still gains.

Decision: qualify the claim, not change the design. The test measures all three cases plus the flat baseline and asserts the dense and one-in-ten copies are tiny, every edit is small, and the worst case is no dearer than the flat map (within 16 blocks). Comments in photo_map.rs and ui-egui caches.rs now say when the copy is cheap. Note: a flat map collected at once packs nodes fuller (1819 blocks), so the baseline is filled one insert at a time, as the catalog does.

The new sparse assertion is a bound, not a fix: it was not run against the pre-PR catalog. Checks run: cargo fmt --check, clippy -D warnings --all-targets -p lightcraft-catalog, cargo test -p lightcraft-catalog (all pass). ui-egui changes are comments only: not compiled or tested.

Thread PRRT_kwDOU1ac_M7JDhiA reply:
Measured: with one photo per 1024 ids a copy costs what the flat map did (3333 vs 3332 blocks at 20k; about 45 ms either way at 1M), no gain and no regression; nine-in-ten deleted still copies in 34 blocks. The test now covers both and the comments say the copy is cheap unless deletions left about one photo per thousand ids.

PR body change: qualify the performance claim: "Copies are cheap for ids added in runs, and still for a library with most photos deleted (one in ten left: 34 heap blocks for 20,000 photos). A library left with about one photo per 1,024 ids copies at the old cost; the first edit after a copy is cheap in every case."

## Follow-ups
- crates/engine/src/segment/worker.rs (model()): when the CPU is chosen, Metal is counted as candle's best device from `metal_usable()` alone; if `Device::new_metal(0)` then fails on an eligible Mac, switching back moves to CPU-only `Best` instead of the wgpu backbone. Was there before the PR with `cfg!(macos)`.
