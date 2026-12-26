# #2251: AI masks abort on Intel Macs / older macOS (Metal)

Branch claude/2251-metal, one commit.
Head 409d5bee4cf93630887de4847d1a8367ea23ff3b, base upstream/main e8d58db2d8aadce7e7279f77c902d11066d689c8.
Nothing was run on a Mac.

## Root cause
best_device() (crates/segment/src/lib.rs) took candle's Metal device whenever Device::new_metal(0) succeeded. It did not check the GPU or the macOS version.

Proven from source:
- 0.9.1 (the reporter's version) locked candle 0.9.2. There new_metal succeeds on macOS 12. Every matmul goes through mlx_gemm, which calls Device::device_type(), and that calls -[MTLDevice architecture] (candle-metal-kernels 0.9.2 metal/device.rs:137, kernels/mlx_gemm.rs).
- objc2 0.6 is built without its "exception" or "catch-all" features (checked with cargo tree for both macOS targets). So an Objective-C exception from msg_send unwinds into Rust as a foreign exception, and catch_unwind in worker.rs attempt() aborts on it. That fits the reported __rust_foreign_exception abort on thread sam3.
- main locks candle 0.11.1. MetalDevice::new now always builds a ResidencySet, which calls MTLResidencySetDescriptor::new() (candle-core metal_backend/mod.rs:2030, candle-metal-kernels metal/residency_set.rs). Without "unstable-static-class", objc2 panics when a class is missing ("class … could not be found", objc2 __macro_helpers/cache.rs:84). On macOS < 15, main therefore most likely panics while setting up the device. That panic is caught and the job is retried on the CPU, so main probably no longer aborts on the reporter's Mac, but only by accident.
- candle's mlx_gemm, sdpa and quantized Metal sources use simdgroup_matrix. Its compile options use available!(macos = 15) only for the math mode, and nothing else checks the GPU family.

From Apple's documentation, not from these sources (guesses here):
- architecture is macOS 14+ and MTLResidencySet is macOS 15+.
- simdgroup_matrix needs an Apple 7 family GPU. Every Apple silicon Mac is Apple 7 or later. Intel Macs' AMD and Intel GPUs are only family Mac 2.
- I don't know what an AMD GPU does with mlx_gemm on macOS 15: a compile error, a wrong result or a hang. Private and shared buffer storage on GPUs with their own memory raise no exception in candle's code, so they aren't part of the check.

## What changed
- New lightcraft_segment::metal_usable(). It asks the first Metal device (MTLCopyAllDevices[0], the same one new_metal(0) takes) whether it supports MTLGPUFamily::Apple7, and checks objc2::available!(macos = 15). The decision is in a pure function, metal_verdict(macos_15, Option<apple7>), that can be tested without a GPU.
- best_device() asks metal_usable() before candle touches Metal. If the Mac fails the check, best_device() logs the reason and returns the CPU.
- Engine worker (crates/engine/src/segment/worker.rs):
  - best_is_cpu is now metal_usable().is_err() rather than "is macOS".
  - The "retry failed GPU jobs on the CPU" flag requires metal_usable() as well.
  - On an Intel Mac or macOS < 15, AI masks now run as on Linux and Windows: the image encoder on wgpu (Metal through wgpu), the rest in candle on the CPU.
- lightcraft-sam3-worker (remote Metal server) exits with the reason instead of setting up Metal.
- Apple silicon on macOS 15+: same path as before. new_metal(0) is still what gets used. The only addition is one device query.
- Apple silicon on macOS 11–14: main panics at device setup and then falls back to the CPU. It now goes to the wgpu encoder plus CPU directly.
- New dependencies, macOS only: objc2, objc2-foundation and objc2-metal 0.3.2, all MIT and already in the lock file through candle. The only lock file change is the three new dependency lines.
- Docs: ai-masks.md (where it runs, the worker's requirement, a design note) and a What's New entry.

## Every user of candle Metal
- Sam3::load (CLI and headless MCP)
- the engine worker (app and MCP)
- the lightcraft-sam3-worker binary, and remote::serve, which requires is_metal

All of these now follow metal_usable. Faces, denoise and inpaint don't use candle; they use wgpu or the CPU, so they need no change.

## Where the user sees it
Settings ▸ Performance ▸ AI masks ▸ Device shows what the image encoder runs on, and segment.model.status → backend reports the same. On an affected Mac that is the GPU name through wgpu, or "CPU" with a reason. The reason Metal was skipped goes only to the log (info: "SAM 3 doesn't use candle's Metal backend: …"). The app does not show that reason today.

## Tests
- segment lib.rs tests::metal_only_where_candle_can_run_it checks that metal_verdict allows Metal only when macOS is 15+ and the GPU is Apple 7, and that every other case returns a non-empty reason.
- Checked by reverting: with the verdict reverted to "Metal whenever a device exists" (the old behaviour), the test fails ("macOS 15: false, Apple 7: Some(false)"). With the fix it passes.

## Checks run
- cargo fmt --all --check: passed.
- clippy -D warnings --all-targets, Linux: lightcraft-segment, and lightcraft-engine with --features sam. Passed.
- Same clippy on x86_64-apple-darwin and aarch64-apple-darwin: passed. This is check only; nothing was linked or run.
- Lib tests at RUST_TEST_THREADS=2: lightcraft-segment 35 passed; lightcraft-engine --features sam 4170 passed, 12 ignored.
- cargo xtask layers: OK. cargo xtask wasm: OK. cargo xtask parity: OK.

## Checks not run
- Nothing on a Mac, so the Metal query, the wgpu path on an Intel Mac and the macOS 12 behaviour are untested.
- cargo xtask ci --quick and the full ci; ui-egui tests.

## Follow-ups
- docs/ai-masks.md about line 198 still says that with "Use the GPU for rendering" off, "on macOS candle keeps Metal". On Macs that fail metal_usable the switch now governs the wgpu encoder, as on Linux. This was missed in the commit and needs a one-line docs fix.
- crates/ui-egui/src/dialogs/settings/performance.rs about line 136: the macOS hint "Automatic runs the model on the Mac's graphics card" is still true for the image encoder only. The Device row could also show why Metal was skipped.
- candle 0.11.1 MetalDevice::new panics on macOS < 15 (objc2 class lookup), so any future direct new_metal caller must call metal_usable first.

## Draft PR
Title: AI masks: use Metal only on Macs whose GPU can run the model

Body:
On an Intel Mac or a macOS older than 15, Describe and the other AI masks could close the app. The model library's Metal backend calls APIs those systems lack, and the Objective-C exception that raises can't be caught.

LightCraft now asks the Mac's first Metal GPU before using that backend. It needs macOS 15 or later and an Apple 7 family GPU, which covers every Apple silicon Mac. Other Macs run AI masks as Linux and Windows do: the image encoder on the graphics card through wgpu, the rest on the processor. The remote Metal worker now says why and exits instead. Apple silicon Macs on macOS 15 or later keep running everything on Metal as before.

The decision is a pure function with a test that fails without the change. Checks run: clippy for both macOS targets (check only) and for Linux, the segment and engine lib tests, layers, wasm and parity. Not run on a Mac.

Fixes #2251
