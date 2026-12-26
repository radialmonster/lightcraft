# Review of claude/2866-local-chroma (ccaf2be0e) for #2866

Base: upstream/main ed3b2c0ff (one commit). Draft PR text: REPORT.md on claude/report-2866.

Verdict: NOT CLEAN. One medium finding (cost, not correctness), plus notes. The look change itself is sound. Preview, zoomed window and export agree much better than on main for noisy flat areas, and slightly worse at sharp edges.

## The main question: do preview, zoom and export agree better or worse?
I measured with a scratch test that I did not commit. The source was 4800x360, CPU, scene-linear float output. It used flat dark patches with the same shot and read noise as the branch's test (blue at 0.0025, neutral at 0.001), with a full-frame mask at Moire +100 or Noise +100. I compared each render's mean colour with the export (full size) of the same settings, in Lab dE.
- Noisy flat, Moire +100 (blue, 0.0025). Fit render vs export: V31 is 8.6 dE at 800, 1100, 1150, 1200 and 1300 px, and 8.1 at 2400. V32 is 0.86 dE at every size, 0.75 at 3200. A 1:1 window vs the export: 0.06 on V31, 0.01 on V32.
- Noisy flat, Noise +100: V31 4.2 dE, V32 1.2. Neutral 0.001: Moire 5.9 -> 0.45, Noise 2.9 -> 0.47.
- So preview, window and export agree about 10x better. The "small renders keep the old weighting" threshold (about 1160 px) causes no jump here. By then the resampling has averaged the noise, so the V31 weighting does little harm at fit size.
- Noise-free edges, Moire +100, colour dE of the darker side's band (0.1-0.4% of the width from the edge) against the same render without Moire, at 1100 / 1600 / 4800 px:
  - dark | red: V31 11.6 / 12.5 / 12.1, V32 11.6 / 13.2 / 13.7.
  - blue | yellow: V31 17.0 / 18.8 / 18.0, V32 17.0 / 19.6 / 20.5.
  The fit preview (under the threshold) keeps V31's fringe, so preview and export now differ by up to about 2-3 dE on the darker side of strong edges, against about 1 dE on main. The brighter side improves (dark|red 32.7 -> 26.6 at export). This is small and it is documented as the fifth-more effect, but it is a real preview/export gap that main does not have.
- HDR-bright edges (bright side 5.0 or 8.0 linear, dark 0.002-0.005): same pattern, no amplification. The weight is capped by the centre tap, as the PR says: V32 21.5 vs V31 19.0 at the closest band at export, and identical at 1100 px.

## Findings
1. Medium. The cost is larger than main on both paths and the PR does not state it. crates/pipeline/src/local.rs:54-65 (chroma_plane) and crates/gpu/src/render.rs:2152-2174.
   - CPU, 24 MP (6000x4000), 4 cores: the plane takes 615 ms against 355 ms on V31 (1.75x). Peak memory above the source is about 1190 MB against 825 MB (+45%, maxrss 1471 vs 1104 MB). Cause: the 4-channel `weighed` image, its 4-channel blur and the 3-channel output are all alive at the `.map(chroma_unweigh)`, plus the luminance plane and its blur.
   - GPU: inside the closure, y, around, q and wt stay alive until the closure ends. The `let (q, wt) = (gaussian(..), gaussian(..))` shadows them and does not drop them, and dropped buffers are only pooled at the next submit. About 13n floats are live at the end (n = pixels), against about 9n on main: roughly +380 MB on a 24 MP export. The renderer falls back to the CPU when a buffer is over the limit, but the 4 GB cards of #6901 are where this matters.
   - It is paid on every export and 1:1 window that has local Moire or positive local Noise. Slider drags reuse the cached plane, so it is not paid per frame.
   - Fix: on the CPU, blur a 3-channel rgb/Yhat plane and a 1-channel weight plane, then unweigh in place into the 3-channel blur. That keeps the peak near main's plus 2n. On the GPU, scope or drop y once `around` exists and drop the unblurred q/wt before chroma_unweigh_k, or unweigh in place into the blurred q. Then state the remaining time and memory cost in the PR.

## Notes and nits
- Process number: open PR #6877 already claims V32 (and #6879 V33, #4103 V34, #3664 and #6917 V35). This needs the next free number, 36 at the time of writing, with the docs rows and the whats-new heading moved. A clash that only needs a number, so this is a note.
- Everything docs/process-versions.md ("Adding a process") asks for is there. The variant, ALL, LATEST and version() are done (settings.rs:166-229). Every Process match got its arm (finish.rs, tests_grain.rs). The cached plane's key includes the mode (local::chroma_key, used by the CPU at local.rs:408-412 and the GPU at render.rs:2153), so undoing Update to Current Process recomputes the plane. settings_saved_before_process_versions_load_as_v1 passes. parity-checklist and process-versions rows and history are updated, and whats-new has a line. No LOOK_VERSION or cache-version bump is needed: persistent keys carry the resolved process from V3 on.
- Tests: no test pins the change's main user-visible gain, that a fit-size render and the export of a noisy patch get the same mean colour. A cheap relation test would compare 1100 px vs full size, V32 against V31.
- GPU coverage of the weighted path: gpu_matches_cpu renders at 720 px, where the luminance blur is under a pixel and V32 equals V31. Only windows_match (3000 px frame, SDR) exercises the real weighting on the GPU. No HDR float case with local Moire above about 1160 px.
- PR body: "Renders under about 1160 px wide" should say "on the long edge", as the code comment and process-versions.md do.
- The NaN or inf behaviour is the same as main (masks::chromaticity also propagates NaN). Pixels with Y <= 0 now count nothing, where V31 counted their chromaticity, which is black's [0,0,0] after the clamp. This matches the docs' "above black".

## Out of scope follow-ups
- Auto Mask colour similarity reads the same noisy per-pixel chromaticity. upstream/main crates/pipeline/src/masks.rs:1201 (chromaticity, rgb / max(Y, 1e-6)). Scenario: a brush centred on a dark noisy area samples a noise colour and selects speckles. The branch's report says the same.

## Checks run
- cargo fmt --check: ok.
- cargo clippy -D warnings --all-targets for lightcraft-pipeline, lightcraft-gpu and lightcraft-develop: ok.
- Lib tests at RUST_TEST_THREADS=2: pipeline 640 passed (3 ignored), develop 103 passed. Engine lib filtered to "process": 22 passed.
- Revert check: with chroma_weighted forced false, local_moire_and_noise_keep_the_colour_of_noisy_shadows fails and the other two new tests pass. The edge test passes both ways by design.
- GPU, lightcraft-gpu `it` equivalence on a software Vulkan adapter (LIGHTCRAFT_GPU_ALLOW_SOFTWARE=1): 61 passed. That includes gpu_matches_cpu, windows_match, hdr_float_render_matches and negative_channels_match_cpu.
- cargo xtask wasm: ok, after installing the wasm32 target, which was missing in this container.
- Scratch measurements (not committed): agreement across sizes, edges including HDR-bright ones, CPU time and peak RSS.

Not run: the full cargo xtask ci, the full engine and ui-egui suites, real GPU hardware, GPU buffer peaks measured on a device (the GPU figure above is counted from the code), and the app or screenshots.
