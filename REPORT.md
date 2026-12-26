# Review: claude/2251-r2 (c6807913631463bf5696cd3159de9584e6db8862 on main e8d58db2d), issue #2251

Verdict: CLEAN (no defect in the code). The docs, the commit message and the draft PR text claim more than is known; see "Claims" below.

What the locked source says (candle-core / candle-metal-kernels 0.11.1, objc2 0.6.5, objc2-metal 0.3.2):
- The Metal question is safe. objc2::available! reads the OS version. MTLCopyAllDevices (macOS 10.11) and supportsFamily (10.15) exist on macOS 11 and on Intel/AMD GPUs; asking an Intel GPU for the Apple7 family returns NO and raises no exception. Neither call needs the main thread. The Retained array and devices are released on drop, so nothing leaks. candle's Device::all() is also MTLCopyAllDevices().to_vec(), and new_metal(0) takes index 0, so the GPU asked is the GPU candle uses. That holds with several GPUs (an eGPU or a dual-GPU Intel laptop): every GPU there is non-Apple7, so the order doesn't matter. The guard also keeps candle's Device::all().swap_remove(0) from panicking when there is no GPU.
- macOS 15 gate: MetalDevice::new (candle-core metal_backend/mod.rs:2030) always runs ResidencySet::new. That calls MTLResidencySetDescriptor::new(), and objc2's class lookup panics before macOS 15 ("class ... could not be found", objc2 __macro_helpers/cache.rs:84). On current main an Apple silicon Mac on macOS 14 or older therefore never runs the masks on Metal: setup panics, attempt() catches it, and the job is retried on the CPU. The branch takes no working Metal away. Those Macs gain the wgpu encoder instead of all-CPU.
- Apple7 gate: nothing in candle checks the GPU family. The simdgroup_matrix reasoning is plausible but not shown by the source. If wrong, it only sends an Intel Mac on macOS 15 to the wgpu+CPU path, which is safe.
- The new path on an Intel Mac or older macOS is metal=false (no candle-GPU retry, as on Linux) with Placement::GpuBackbone. lightcraft_gpu::sam3 builds under guarded()/catch_unwind and error scopes; a build error sets the backbone fallback, and the model runs on the CPU (segment lib.rs load_accelerated). The device uses the same wgpu Metal backend that AI Denoise already uses on these Macs, so no new Objective-C API surface was found. This SAM 3 wgpu path has never run on macOS (main always took candle Metal there), and nothing was run on a Mac.
- The CPU choice and the env switches (skip) now compute best_is_cpu from metal_usable, so on an Intel Mac CPU→auto reloads onto wgpu and no longer onto Metal. That is correct.
- Other users of candle's Metal: only crates/segment enables candle's metal feature. Sam3::load (examples/tests) and the lightcraft-sam3-worker binary both go through the gate. remote.rs:223 needs device.is_metal() and so stays consistent.

Findings: none.

Claims (every sentence that says more than is known):
1. docs/whats-new.md "no longer close the app on an Intel Mac or on macOS before 15 (#2251)" and PR body "could close the app ... the Objective-C exception that raises can't be caught": #2251 is on 0.9.1, which locked candle 0.9.2 (metal crate 0.29). Current main locks candle 0.11.1. There, macOS 11–14 fail first with a Rust panic in setup, which attempt() catches and retries on the CPU, so by the source main does not close the app on those systems. The macOS<14 `architecture` exception is never reached on main. No Mac run shows what main does on Intel + macOS 15. Say instead that AI masks no longer try candle's Metal backend on these Macs, and say what they do now.
2. docs/ai-masks.md (new bullet, ~l.434) and the commit message: "older systems raise an Objective-C exception that aborts the app through catch_unwind". For candle 0.11.1 this is wrong: before macOS 15 the failure is a catchable panic, and the architecture exception is unreachable behind it.
3. crates/segment/src/lib.rs metal_verdict doc: "the AMD and Intel GPUs of Intel Macs (family Mac 2) don't [have simdgroup_matrix]". The locked source does not show this; it is unverified.
4. docs/ai-masks.md l.5 and the table row "Linux, Windows, other Macs ... wgpu compute on Vulkan / DX12": on a Mac wgpu runs on Metal, not on Vulkan or DX12.
5. whats-new "There the model runs as on Linux and Windows: the image encoder on the graphics card": never run on a Mac. It also needs GPU rendering on and a usable adapter (else the CPU).
6. PR body "a test that fails without the change": with the fix reverted the test fails to compile (metal_verdict missing). It covers only the pure decision, not the wiring in best_device and the worker.
7. PR body "Checks run: ... wasm and parity": I did not run these, so I cannot confirm them.
8. "Fixes #2251": not right as it stands. The reported abort comes from 0.9.1's older candle, current main behaves differently by the source, and nothing was run on a Mac. Use "Refs #2251" and ask the reporter to confirm on a build, or keep "Fixes" only after a run on macOS 12 Intel.

Nits:
- crates/engine/src/segment.rs:337-338: before the first load, backend().fallback on macOS ignores "Use the GPU for rendering" off (it uses cfg!(target_os="macos")). On an Intel Mac with GPU rendering off, Settings/MCP show no fallback until the model loads on the CPU. It should use metal_usable().is_ok() instead of cfg!.
- Stale "macOS = Metal" text: segment lib.rs:11; worker.rs:11, 183, 193, 412, 841/853/873 (test comments); engine segment.rs:156, 160; cmd/masks.rs:788 help text (control/MCP-visible, "Metal on macOS").
- metal_usable is called on every worker (re)spawn and on every skipped load. It is cheap but creates the Metal device objects; this is not a problem.

Out-of-scope follow-ups:
- "Report candle's missing availability checks upstream": candle-metal-kernels residency_set.rs:18 and device.rs:154 use macOS 15/14 APIs without available! guards. Scenario: any candle Metal user on macOS 11-14 panics or aborts.

Checks run (Linux container, branch head):
- cargo fmt --all --check: OK
- cargo clippy -p lightcraft-segment -p lightcraft-engine --features lightcraft-engine/sam --all-targets -D warnings: OK on x86_64-unknown-linux-gnu, aarch64-apple-darwin and x86_64-apple-darwin (check only)
- cargo test -p lightcraft-segment --lib (RUST_TEST_THREADS=2): 35 passed
- cargo test -p lightcraft-engine --features sam --lib segment (RUST_TEST_THREADS=2): 76 passed
- cargo xtask layers: OK
- Revert check: main's lib.rs with the branch test kept does not compile (metal_verdict missing), so the test cannot pass without the change.
- Hygiene: no CRLF, no whitespace errors, no scratch files, no new vendor product names.
Not run: anything on a Mac (no Apple hardware here), the wasm check, parity, the full cargo xtask ci, ui-egui tests.
