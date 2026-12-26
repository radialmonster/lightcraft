# #2251 round 3: claude/2251-r3

Head a4edacb8e85b8cac04a8e7b1a6f1ac014c7b91b3, one commit on upstream/main 31c934523fb49f8e1f504b16dc5c0d17faa36e3d.
It is c68079136 cherry-picked (clean, no conflicts) with the review's list settled. Nothing was run on a Mac.
Recheck: upstream/main has no metal_usable or other change in crates/segment, the engine's segment code or
docs/ai-masks.md since e8d58db2d; no open PR found for #2251.

## What changed against c68079136 (code unchanged in substance apart from the two nits)
Claims corrected (whats-new, ai-masks.md, doc comments, commit message): on current main (candle 0.11)
macOS before 15 fails while setting up candle's Metal (MTLResidencySet), the panic is caught and the job
runs again on the CPU; the 0.9.1 abort came from its older candle; what an Intel Mac on macOS 15 does is
not known (the Apple 7 gate is now described as a precaution, not as a known failure); wgpu on a Mac runs
on Metal, not Vulkan/DX12; the wgpu path on such a Mac is marked untried. What's New says what changes
now, in three lines.
Nits:
- engine segment.rs backend(): fallback before the first load now asks metal_usable().is_ok() (the
  worker's question) instead of cfg!(target_os = "macos"). tests/segment.rs
  status_and_model_commands_without_the_model asks the same (cfg-gated on the sam feature).
- metal_usable() keeps its answer in a OnceLock: Settings ▸ Performance draws backend() every frame.
- Stale "Metal on macOS" texts: segment lib.rs module doc; worker.rs module doc, Placement::Best,
  placement, wanted's neighbours, run, three test comments; engine segment.rs RunOn docs; the
  segment.settings help text in cmd/masks.rs (control/MCP-visible); ai-masks.md table row "outside
  macOS also GPU rendering off" -> "where the image encoder runs on wgpu".
- Error text for a non-Apple-7 GPU no longer claims the kernels need one.

## Tests
- segment lib tests::metal_only_where_candle_can_run_it (from c68079136). Revert check, this time by
  behaviour rather than by deleting the function: metal_verdict changed to "Metal whenever a device
  exists" -> the test FAILS (lib.rs:737); with the change it passes. It covers the decision only, not the
  wiring in best_device, the worker or backend(); those can't be exercised off a Mac.

## Checks run (Linux container, RUST_TEST_THREADS=2)
- cargo fmt --all --check: OK
- cargo clippy -p lightcraft-segment -p lightcraft-engine --features lightcraft-engine/sam --all-targets -D warnings:
  OK on x86_64-unknown-linux-gnu, aarch64-apple-darwin, x86_64-apple-darwin (Apple: check only, nothing linked or run)
- cargo clippy -p lightcraft-engine --all-targets -D warnings (without sam): OK
- cargo test -p lightcraft-segment --lib: 35 passed
- cargo test -p lightcraft-engine --features sam --lib segment: 76 passed
- cargo xtask layers: OK; cargo xtask parity: OK; cargo xtask wasm: OK (exit 0)
Not run: anything on a Mac; cargo xtask ci / ci --quick; ui-egui tests (the Settings page reads
backend() but its code did not change); engine lib tests outside the segment filter.

## Follow-ups
- crates/ui-egui/src/dialogs/settings/performance.rs:136 macOS hint "Automatic runs the model on the
  Mac's graphics card" is still true (wgpu encoder) but says nothing about the processor part; the
  Device row could show why candle's Metal was skipped (today only the log says so).
- Report candle's missing availability checks upstream (residency set, architecture): any candle Metal
  user on macOS 11-14 panics or aborts.

## Draft PR
Title: AI masks: skip candle's Metal backend on Intel Macs and macOS before 15

Body:
AI masks no longer try candle's Metal backend on a Mac that is older than macOS 15 or has a GPU
outside the Apple 7 family (every Intel Mac).

Before macOS 15, setting up that backend fails (it needs a Metal class macOS 15 added). On current
main the failure is caught and the photo is analyzed again on the processor; on 0.9.1, which used an
older candle, it closed the app, which is what #2251 reports. On an Intel Mac with macOS 15, what
the backend does is not known; its kernels use features Apple documents only for Apple 7 GPUs, so it
is not used there.

`metal_usable()` asks the first Metal GPU once, before candle touches it. Where it says no, the model
runs as on Linux and Windows: the image encoder on the graphics card through wgpu, the rest on the
processor. The engine worker, the status shown before the model loads, `Sam3::load` and the remote
worker binary all follow it. Apple silicon Macs on macOS 15 or later are unchanged.

Nothing was run on a Mac. A try on an Intel Mac, or on a Mac with macOS 14 or older, would help:
open a photo, use Describe or Object, and check Settings ▸ Performance ▸ AI masks.

Checks: fmt; clippy -D warnings for Linux and both Apple targets (check only); segment lib tests and
engine lib tests (sam, segment filter); layers, parity, wasm. The new test fails when the decision is
reverted to "Metal whenever a device exists".

Part of #2251

## Exact diff against c68079136 (after the rebase: git diff 576e0b49f a4edacb8e, where 576e0b49f is c68079136 cherry-picked onto 31c934523)
Commit message: rewritten (see the branch head).
```diff
diff --git a/crates/engine/src/cmd/masks.rs b/crates/engine/src/cmd/masks.rs
index 824eeb755..cef4f9a35 100644
--- a/crates/engine/src/cmd/masks.rs
+++ b/crates/engine/src/cmd/masks.rs
@@ -785,7 +785,7 @@ pub fn specs() -> Vec<CommandSpec> {
             "AI Mask Settings",
             [],
             None,
-            "{runOn?: auto | cpu} → {runOn} — where SAM 3 runs (Settings → Performance → AI masks): `auto` (the default) the GPU when there is one (Metal on macOS; elsewhere the parts LightCraft's wgpu kernels run, while GPU rendering is allowed, and the rest on the CPU: `segment.model.status` → `backend` says which), `cpu` all of it on the CPU on every platform (for a GPU that can't run it). Local inference only: a remote worker (`LIGHTCRAFT_SAM3_REMOTE`) runs on its Mac's Metal device either way. Kept with the app's settings; a loaded model moves at its next request",
+            "{runOn?: auto | cpu} → {runOn} — where SAM 3 runs (Settings → Performance → AI masks): `auto` (the default) the GPU when there is one (Metal on an Apple silicon Mac with macOS 15 or later; elsewhere the parts LightCraft's wgpu kernels run, while GPU rendering is allowed, and the rest on the CPU: `segment.model.status` → `backend` says which), `cpu` all of it on the CPU on every platform (for a GPU that can't run it). Local inference only: a remote worker (`LIGHTCRAFT_SAM3_REMOTE`) runs on its Mac's Metal device either way. Kept with the app's settings; a loaded model moves at its next request",
             super::always,
             |s, p| {
                 let c = "segment.settings";
diff --git a/crates/engine/src/segment.rs b/crates/engine/src/segment.rs
index 116149ec2..ed498d497 100644
--- a/crates/engine/src/segment.rs
+++ b/crates/engine/src/segment.rs
@@ -153,11 +153,11 @@ pub struct DownloadStatus {
 /// [`Segmenter::settings_file`]).
 #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
 pub enum RunOn {
-    /// The GPU when there is one: Metal on macOS, elsewhere the image encoder through wgpu unless
-    /// the GPU is switched off ("Use the GPU for rendering", `LIGHTCRAFT_GPU=0`, …).
+    /// The GPU when there is one: Metal on a Mac where candle's Metal backend can run, elsewhere the
+    /// image encoder through wgpu unless the GPU is switched off ("Use the GPU for rendering", `LIGHTCRAFT_GPU=0`, …).
     #[default]
     Auto,
-    /// The CPU for all of it, on every platform (on macOS candle's CPU device instead of Metal).
+    /// The CPU for all of it, on every platform (candle's CPU device instead of Metal too).
     Cpu,
 }
 
@@ -334,8 +334,8 @@ impl Segmenter {
             if b.device.is_none() {
                 b.fallback = match self.run_on {
                     RunOn::Cpu => Some(CPU_CHOSEN.into()),
-                    // macOS: Metal, unless the environment switches the GPU off (the preference is wgpu's)
-                    RunOn::Auto if cfg!(target_os = "macos") => lightcraft_gpu::env_off_reason().map(Into::into),
+                    // candle on Metal, the worker's question: only the environment switches it off (the preference is wgpu's)
+                    RunOn::Auto if lightcraft_segment::metal_usable().is_ok() => lightcraft_gpu::env_off_reason().map(Into::into),
                     RunOn::Auto => lightcraft_gpu::switched_off(),
                 };
             }
diff --git a/crates/engine/src/segment/worker.rs b/crates/engine/src/segment/worker.rs
index 7bd6cffd2..67fa1fcbc 100644
--- a/crates/engine/src/segment/worker.rs
+++ b/crates/engine/src/segment/worker.rs
@@ -8,16 +8,16 @@
 //! counters are decremented by drop guards, so they can't stay stuck. The model is unloaded
 //! after [`IDLE_UNLOAD`] without requests (it holds several GB).
 //!
-//! Where the model runs ([`Placement`]): on macOS candle runs all of it on the GPU through Metal.
-//! Elsewhere candle runs on the CPU, and the backbone (most of the work) on the GPU with
+//! Where the model runs ([`Placement`]): on a Mac where candle's Metal backend can run
+//! (`lightcraft_segment::metal_usable`) candle runs all of it on the GPU through Metal. Elsewhere candle runs on the CPU, and the backbone (most of the work) on the GPU with
 //! `lightcraft-gpu`'s wgpu kernels, unless the GPU is switched off (`LIGHTCRAFT_GPU=0`,
 //! `LIGHTCRAFT_GPU_BACKEND=off`, or Settings ▸ Performance ▸ Use the GPU for rendering, as for AI
 //! Denoise and faces); a GPU that can't be used or fails on a photo leaves the backbone to the CPU.
 //! Settings ▸ Performance ▸ AI masks ▸ CPU ([`Job::cpu`]) puts all of it on the CPU, on every
-//! platform, and so do `LIGHTCRAFT_GPU=0` and `LIGHTCRAFT_GPU_BACKEND=off` (macOS included, as
+//! platform, and so do `LIGHTCRAFT_GPU=0` and `LIGHTCRAFT_GPU_BACKEND=off` (Metal included, as
 //! for AI Denoise and the face models).
 //!
-//! Where candle runs the model on the GPU (Metal on macOS), a job that fails there (a panic or an
+//! Where candle runs the model on the GPU (Metal), a job that fails there (a panic or an
 //! error from candle, e.g. a kernel the GPU's compiler can't build, issue #1974) frees the model
 //! and runs once more on the CPU. When that works, the model stays on the CPU for the rest of the
 //! session and the job's outcome says so; when it fails too, the GPU wasn't the cause and the next
@@ -180,7 +180,7 @@ pub struct Backend {
 /// Where the model runs on this machine.
 #[derive(Clone, Debug, PartialEq)]
 enum Placement {
-    /// All of it in candle on its best device (Metal on macOS).
+    /// All of it in candle on its best device (Metal, where candle's Metal backend can run).
     Best,
     /// The backbone on the GPU (wgpu), the rest in candle on the CPU.
     GpuBackbone,
@@ -190,7 +190,7 @@ enum Placement {
 
 /// Where the model runs, for candle's best device being the CPU (`best_is_cpu`), the GPU switched
 /// off (`switched_off`: why) or not, and the CPU chosen in Settings (`cpu`) or not. The choice wins
-/// on every platform; the GPU switches only govern the wgpu backbone (macOS keeps Metal).
+/// on every platform; the GPU switches only govern the wgpu backbone (Metal stays).
 fn placement(best_is_cpu: bool, switched_off: Option<String>, cpu: bool) -> Placement {
     match (cpu, best_is_cpu, switched_off) {
         (true, _, _) => Placement::Cpu(super::CPU_CHOSEN.into()),
@@ -409,7 +409,7 @@ fn supersedes(later: &Job, job: &Job) -> bool {
     }
 }
 
-/// The worker's loop. `metal`: candle may run the model on a GPU here (macOS), so a job that fails is retried on
+/// The worker's loop. `metal`: candle may run the model on a GPU here (Metal), so a job that fails is retried on
 /// the CPU.
 fn run(rx: &mpsc::Receiver<Job>, shared: &Shared, idle: Duration, metal: bool) {
     let mut state = State::default();
@@ -838,7 +838,7 @@ mod tests {
 
     #[test]
     fn the_backbone_goes_to_the_gpu_only_where_candle_has_none_and_the_gpu_is_on() {
-        // macOS: candle runs everything on Metal, as before (the GPU switches are wgpu's)
+        // candle on Metal runs everything (the GPU switches are wgpu's)
         assert_eq!(placement(false, None, false), Placement::Best);
         assert_eq!(placement(false, Some("disabled by LIGHTCRAFT_GPU=0".into()), false), Placement::Best);
         // elsewhere: the backbone on the GPU unless it is switched off
@@ -850,7 +850,7 @@ mod tests {
     #[test]
     fn the_cpu_chosen_in_settings_wins_on_every_platform() {
         let chosen = Placement::Cpu(super::super::CPU_CHOSEN.into());
-        // macOS (Metal) and elsewhere, the GPU on or off
+        // candle on Metal or not, the GPU on or off
         for best_is_cpu in [false, true] {
             for off in [None, Some("disabled by LIGHTCRAFT_GPU=0".to_string())] {
                 assert_eq!(placement(best_is_cpu, off.clone(), true), chosen, "{best_is_cpu} {off:?}");
@@ -870,7 +870,7 @@ mod tests {
         // without a GPU backbone candle's best device is the CPU: the GPU switch moves nothing
         assert!(!moves(&Placement::Best, &cpu("off"), true));
         assert!(!moves(&cpu("off"), &Placement::Best, true));
-        // the choice: Metal (macOS) or the GPU backbone to the CPU and back
+        // the choice: Metal or the GPU backbone to the CPU and back
         assert!(moves(&Placement::Best, &placement(false, None, true), false));
         assert!(moves(&placement(false, None, true), &placement(false, None, false), false));
         assert!(moves(&Placement::GpuBackbone, &chosen(), true));
diff --git a/crates/engine/src/tests/segment.rs b/crates/engine/src/tests/segment.rs
index 08abdf628..4b0bc72f7 100644
--- a/crates/engine/src/tests/segment.rs
+++ b/crates/engine/src/tests/segment.rs
@@ -169,8 +169,12 @@ fn status_and_model_commands_without_the_model() {
     if Segmenter::AVAILABLE {
         let b = &st["backend"];
         assert!(b["device"].is_null() && b["encodeMs"].is_null() && b["analyzeMs"].is_null(), "{b}");
-        // the GPU switches show before the model loads (macOS: Metal, which only the environment switches govern)
-        let off = if cfg!(target_os = "macos") { lightcraft_gpu::env_off_reason().map(str::to_string) } else { lightcraft_gpu::switched_off() };
+        // the GPU switches show before the model loads (candle on Metal: only the environment switches govern it)
+        #[cfg(feature = "sam")]
+        let metal = lightcraft_segment::metal_usable().is_ok();
+        #[cfg(not(feature = "sam"))]
+        let metal = false;
+        let off = if metal { lightcraft_gpu::env_off_reason().map(str::to_string) } else { lightcraft_gpu::switched_off() };
         assert_eq!(b["fallback"].as_str(), off.as_deref(), "{b}");
     } else {
         assert!(st["backend"].is_null());
diff --git a/crates/segment/src/bin/lightcraft-sam3-worker.rs b/crates/segment/src/bin/lightcraft-sam3-worker.rs
index 02c2d8aa8..c1d987be2 100644
--- a/crates/segment/src/bin/lightcraft-sam3-worker.rs
+++ b/crates/segment/src/bin/lightcraft-sam3-worker.rs
@@ -8,7 +8,7 @@ fn main() -> Result<(), Box<dyn std::error::Error>> {
     let mut args = std::env::args().skip(1);
     let dir = args.next().ok_or("usage: lightcraft-sam3-worker MODEL_DIR [127.0.0.1:8793]")?;
     let address = args.next().unwrap_or_else(|| "127.0.0.1:8793".into()).parse()?;
-    // asked first: on a GPU candle's Metal backend can't run, setting it up panics or aborts (#2251)
+    // asked first: before macOS 15 setting up candle's Metal panics, and an Intel Mac's GPU is untried (#2251)
     lightcraft_segment::metal_usable().map_err(|why| format!("this Mac can't serve SAM 3 on Metal: {why}"))?;
     let device = candle_core::Device::new_metal(0)?;
     lightcraft_segment::remote::serve(address, std::path::Path::new(&dir), device)?;
diff --git a/crates/segment/src/lib.rs b/crates/segment/src/lib.rs
index d44009eda..808157157 100644
--- a/crates/segment/src/lib.rs
+++ b/crates/segment/src/lib.rs
@@ -8,8 +8,8 @@
 //! The expensive part, the 32-layer ViT over the 1008 × 1008 input, runs once per image
 //! ([`Sam3::encode`]); each click or prompt then reuses the [`Encoded`] features.
 //!
-//! On macOS the model runs on the GPU through Metal ([`Sam3::load`]). Elsewhere candle runs on
-//! the CPU, and the backbone, most of the work, can run outside candle on an accelerator, with
+//! On a Mac where candle's Metal backend can run ([`metal_usable`]) the model runs on the GPU through Metal
+//! ([`Sam3::load`]). Elsewhere candle runs on the CPU, and the backbone, most of the work, can run outside candle on an accelerator, with
 //! the two necks after it ([`BackboneAccel`]: `lightcraft-gpu`'s wgpu kernels on Vulkan / DX12, loaded with
 //! [`Sam3::load_accelerated`]); when that can't be built or fails on a photo, the candle backbone
 //! takes over ([`Sam3::backbone_fallback`] says why; not while the app is closing: [`BackboneAccel::closing`]).
@@ -124,17 +124,19 @@ pub fn best_device() -> Device {
 }
 
 #[cfg(not(target_arch = "wasm32"))]
-/// Whether candle's Metal backend can run SAM 3 on this machine's first Metal device (the one
-/// `Device::new_metal(0)` takes), or why not. Ask it before any candle Metal call: where the
-/// backend can't run, those calls panic or raise Objective-C exceptions, and an exception aborts
-/// the app through `catch_unwind` (#2251).
+/// Whether candle's Metal backend may run SAM 3 on this machine's first Metal device (the one
+/// `Device::new_metal(0)` takes), or why not. Ask it before any candle Metal call (#2251). Asked
+/// once per process and kept: the Settings page shows its answer on every frame.
 pub fn metal_usable() -> std::result::Result<(), &'static str> {
     #[cfg(target_os = "macos")]
     {
-        use objc2_metal::MTLDevice as _;
-        let macos_15 = objc2::available!(macos = 15);
-        let first = objc2_metal::MTLCopyAllDevices().to_vec().into_iter().next();
-        metal_verdict(macos_15, first.map(|d| d.supportsFamily(objc2_metal::MTLGPUFamily::Apple7)))
+        static VERDICT: OnceLock<std::result::Result<(), &'static str>> = OnceLock::new();
+        *VERDICT.get_or_init(|| {
+            use objc2_metal::MTLDevice as _;
+            let macos_15 = objc2::available!(macos = 15);
+            let first = objc2_metal::MTLCopyAllDevices().to_vec().into_iter().next();
+            metal_verdict(macos_15, first.map(|d| d.supportsFamily(objc2_metal::MTLGPUFamily::Apple7)))
+        })
     }
     #[cfg(not(target_os = "macos"))]
     {
@@ -147,16 +149,17 @@ pub fn metal_usable() -> std::result::Result<(), &'static str> {
 /// device that is in the Apple 7 GPU family (`Some(true)`), is not (`Some(false)`), or is missing
 /// (`None`):
 /// - macOS 15: candle 0.11 sets up an `MTLResidencySet` for every Metal device, a class macOS 15
-///   brought, and objc2 panics when a class is missing. Its matmul also asks the device for its
-///   `architecture`, which macOS 14 brought; before 14 that raises an Objective-C exception.
+///   brought, and objc2 panics when a class is missing. The worker catches that panic and runs the
+///   job again on the CPU; asking first skips the failed setup. (LightCraft 0.9.1's older candle got
+///   past setup there, and its matmul then raised an Objective-C exception that closed the app.)
 /// - Apple 7: candle's matmul, attention and quantized kernels use the `simdgroup_matrix`
-///   functions, which Apple 7 GPUs and later (every Apple silicon Mac) have and the AMD and Intel
-///   GPUs of Intel Macs (family Mac 2) don't.
+///   functions, which Apple documents for Apple 7 GPUs and later (every Apple silicon Mac). What
+///   the AMD and Intel GPUs of Intel Macs do with them is not known, so they are not asked to.
 fn metal_verdict(macos_15: bool, apple7: Option<bool>) -> std::result::Result<(), &'static str> {
     match (macos_15, apple7) {
         (_, None) => Err("there is no Metal GPU"),
         (false, _) => Err("its Metal backend needs macOS 15 or later"),
-        (true, Some(false)) => Err("its Metal kernels need an Apple silicon GPU (Apple 7 family or later)"),
+        (true, Some(false)) => Err("its Metal kernels are only run on Apple silicon GPUs (Apple 7 family or later)"),
         (true, Some(true)) => Ok(()),
     }
 }
diff --git a/docs/ai-masks.md b/docs/ai-masks.md
index df3c4295a..7024a15ad 100644
--- a/docs/ai-masks.md
+++ b/docs/ai-masks.md
@@ -3,7 +3,7 @@
 LightCraft selects objects with **SAM 3** (Segment Anything with Concepts, Meta 2025), run in
 pure Rust by `crates/segment` on [candle](https://github.com/huggingface/candle): on the GPU
 through Metal on Apple silicon Macs with macOS 15 or later (if the Mac's GPU can't run it, it runs on the CPU, see the worker below); on Linux, Windows and other Macs the image encoder (most of the work) runs on the GPU
-through wgpu (Vulkan / DX12), with the two necks and the text detector's DETR encoder and mask
+through wgpu (Vulkan / DX12, Metal on a Mac), with the two necks and the text detector's DETR encoder and mask
 decoder, and the rest on the CPU, falling back to the CPU when there is no usable GPU
 ([Where it runs](#where-it-runs)).
 
@@ -155,8 +155,8 @@ computation before returning `{changed}`.
 | | Image encoder (once per photo) | Click features, clicks, descriptions |
 |---|---|---|
 | macOS 15 or later on Apple silicon | GPU: Metal (candle) | GPU: Metal (candle) |
-| Linux, Windows, other Macs (Intel, or macOS before 15) | GPU: wgpu compute on Vulkan / DX12 (`lightcraft-gpu`, module `sam3`) | the two necks and the text detector's DETR encoder and mask decoder on the GPU (wgpu); the click decoder, the text encoder and the DETR decoder on the CPU (candle) |
-| no usable GPU, `LIGHTCRAFT_GPU=0` / `LIGHTCRAFT_GPU_BACKEND=off`, or the GPU failed; outside macOS also GPU rendering off | CPU (candle) | CPU (candle) |
+| Linux, Windows, other Macs (Intel, or macOS before 15; not yet tried on such a Mac) | GPU: wgpu compute on Vulkan / DX12, Metal on a Mac (`lightcraft-gpu`, module `sam3`) | the two necks and the text detector's DETR encoder and mask decoder on the GPU (wgpu); the click decoder, the text encoder and the DETR decoder on the CPU (candle) |
+| no usable GPU, `LIGHTCRAFT_GPU=0` / `LIGHTCRAFT_GPU_BACKEND=off`, or the GPU failed; where the image encoder runs on wgpu also GPU rendering off | CPU (candle) | CPU (candle) |
 | **CPU** chosen in Settings (any platform, macOS included) | CPU (candle) | CPU (candle) |
 
 Measured on Linux (AMD Ryzen 9 3900X, 12 cores / 24 threads; NVIDIA RTX 5070), release build,
@@ -431,11 +431,13 @@ wait and return the result (when built with the `sam` feature; the default CLI h
   error is reported and the next job tries the GPU again. Missing or damaged model files and
   remote-worker errors are not retried. `LIGHTCRAFT_GPU=0` or `LIGHTCRAFT_GPU_BACKEND=off` keep
   the model on the CPU from the start.
-- Before candle sets up Metal, `metal_usable` (`crates/segment/src/lib.rs`) asks the Mac: candle's
-  Metal backend needs macOS 15 (it sets up residency sets, and older systems raise an Objective-C
-  exception that aborts the app through `catch_unwind`, issue #2251) and an Apple 7 GPU (its matmul
-  kernels use `simdgroup_matrix`). Elsewhere the model runs as on Linux; the remote worker refuses
-  to start.
+- Before candle sets up Metal, `metal_usable` (`crates/segment/src/lib.rs`) asks the Mac once
+  (issue #2251). candle's Metal backend sets up residency sets, which macOS 15 brought: before 15
+  that setup panics, and the worker caught the panic and ran the job again on the CPU (LightCraft
+  0.9.1's older candle got past setup and then closed the app with an Objective-C exception). Its
+  matmul kernels use `simdgroup_matrix`, which Apple documents for Apple 7 GPUs; what an Intel
+  Mac's GPU does with them on macOS 15 is not known. So only macOS 15 or later with an Apple 7 GPU
+  uses it; other Macs run the model as on Linux, and the remote worker says why and exits.
 - Hostile documents: a selection keeps at most 4 detail patches (when read and when rendered),
   each at most 1024² logits; more than 64 clicks are never sent to the model.
 - Accuracy: `crates/segment/tests/it/reference.rs` compares every stage against the Python
diff --git a/docs/whats-new.md b/docs/whats-new.md
index 6c39fc0a4..750905710 100644
--- a/docs/whats-new.md
+++ b/docs/whats-new.md
@@ -3,9 +3,9 @@
 ## Unreleased
 
 ### AI masks on Intel Macs and older macOS
-- Describe, Object and the other AI masks no longer close the app on an Intel Mac or on macOS before 15 (#2251). There the
-  model runs as on Linux and Windows: the image encoder on the graphics card, the rest on the processor. Settings ▸
-  Performance ▸ AI masks shows where it runs. Apple silicon Macs with macOS 15 or later keep running it all on Metal.
+- On an Intel Mac or a macOS before 15, AI masks now skip the model library's Metal path, which before macOS 15 failed
+  and fell back to the processor. They use the graphics card as on Linux and Windows, or the processor; Settings ▸
+  Performance ▸ AI masks shows which. Apple silicon Macs with macOS 15 or later are unchanged (#2251).
 
 ### Move Files to Trash in the app
 - On macOS and other Unix systems, choose **Photo ▸ Move Files to Trash…** or use a photo's grid menu. The app asks
```
