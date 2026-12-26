# #2866 round 2: local Moiré and Noise keep the colour of noisy shadows

Branch: claude/2866-r2, head 4c640d4f9, base upstream/main 47d9fef1b (one commit).
Starts from claude/2866-local-chroma (ccaf2be0e) and its review (claude/report-2866-review).

## What changed since ccaf2be0e
- Process 37 instead of 32. 32 to 36 are taken by open work and name no process here: a saved 32 to 36 renders as 31 (settings.rs comments, process-versions.md, parity-checklist.md, whats-new heading).
- Finding 1 (memory), fixed as proposed.
  - CPU (crates/pipeline/src/local.rs chroma_plane): the weighted colour (3 channels) and its weight (1 channel) are separate planes. Each is blurred in place with the new lightcraft_raster::blur::gaussian_owned, and the colour is unweighed in place. The luminance blur is dropped before the big blur. gaussian now calls gaussian_owned on a clone, which is the same arithmetic.
  - GPU (crates/gpu/src/render.rs prepare): y is dropped once its blur exists, `around` is dropped after the two weigh kernels, and both planes are blurred in place with the new gaussian_owned. The source buffer is one of the two ping-pong buffers, and the pass list moved to gaussian_steps, shared with gaussian. Two flushes make the dropped buffers reusable before the next allocations.
  - The output is bit-identical to ccaf2be0e's. I compared the full 24 MP CPU plane word for word. Box blurs work per channel, so splitting 4 channels into 3 + 1 changes no arithmetic.
- New CPU test: a fit-size render and the full size of a noisy dark patch get the same mean colour.
- New GPU parity test: an HDR float render at 1800 px with local Noise and Moiré, which reaches the real weighting.

## Measurements (this container, 4 cores, release)
CPU, 24 MP (6000x4000), the plane alone, 3 runs each:
- Time: V31 342-387 ms. ccaf2be0e 704-733 ms. Now 438-463 ms, about 1.2-1.3x V31.
- Peak RSS for the whole process, with a 288 MB source: V31 1101 MB, ccaf2be0e 1467 MB, now 918 MB. The new plane peaks below V31's because V31's path blurs a clone. V31 itself is unchanged.

GPU, software Vulkan (llvmpipe), 6 MP (3000x2000), full render, device buffers from LIGHTCRAFT_PROFILE:
- Peak in the planes stage: V31 366 MB, ccaf2be0e 480 MB, now 366 MB.
- Peak in the whole render: V31 503 MB, ccaf2be0e 595 MB, now 480 MB.
- Planes stage time: V31 about 410-500 ms, V37 about 800-980 ms. This is a software adapter, so the figures only show the direction.
- At 24 MP with a mask, this adapter's storage-buffer limit sends the render to the banded path, which takes the CPU's planes. So the GPU plane was measured at 6 MP. No real GPU was available.

Preview and export at strong edges: I did not measure these again, because the pixels are bit-identical to what the review measured. On noise-free edges at Moiré +100, the darker side's band moved this much from the same render without Moiré, at fit (1100 px) / export (4800 px):
- dark | red: V31 11.6 / 12.1 dE, V37 11.6 / 13.7.
- blue | yellow: V31 17.0 / 18.0, V37 17.0 / 20.5.
So preview and export differ by up to about 2-3.5 dE on the darker side, against about 1 dE on V31. The brighter side improves (dark | red export 32.7 -> 26.6). On noisy flat patches the gap drops about 10x (review: 8.6 -> 0.86 dE, Moiré, blue).

## Tests and which fail without the change
- a_fit_render_and_the_full_size_of_noisy_shadows_get_the_same_colour (pipeline): tint between fit and full size, V37 0.28 vs V31 3.32. It fails with chroma_weighted forced false (3.32 vs 3.32), and so does local_moire_and_noise_keep_the_colour_of_noisy_shadows. The edge test and the identical-render test pass both ways by design.
- local_moire_and_noise_weighting_matches_cpu_in_hdr (gpu it): mean 0.0000, max 0.001 steps on llvmpipe. It asserts that the CPU renders V37 apart from V31 at that size. With the GPU forced to the unweighted path it fails (max 1.682 steps).
- gaussian_matches_cpu (gpu lib) also checks gaussian_owned against gaussian, word for word.

## Checks run
- cargo fmt --check: ok.
- clippy -D warnings --all-targets for lightcraft-raster, -develop, -pipeline and -gpu: ok. It first failed on one manual is_multiple_of in the new GPU helper, which is fixed.
- Lib tests at RUST_TEST_THREADS=2: raster 67, develop 103, pipeline 641 (3 ignored), and gpu 75 on llvmpipe, all passed. Engine lib filtered to "process": 22 passed.
- gpu `it` on llvmpipe, filtered: gpu_matches_cpu, windows_match, hdr_float_render_matches(+_in_bands), negative_channels_match_cpu, cached_renders_with_masks_match_uncached, the new test and two others matched by the filter: 9 passed. That ran before the clippy-only edit.
- cargo xtask layers, parity and wasm: ok. Wasm needed the wasm32 target installed in this container.
- Not run: the full cargo xtask ci, the rest of the gpu `it` suite, the full engine and ui-egui suites, a real GPU, and the app or screenshots. Edge preview/export numbers are quoted from the review, not measured again.

## Follow-ups
- The Auto Mask colour similarity reads the same noisy per-pixel chromaticity: crates/pipeline/src/masks.rs:1201 chromaticity, rgb / max(Y, 1e-6). Scenario: a brush centred on a dark, noisy area samples a noise colour and selects speckles.
- V31's path (gaussian(&img.map(chromaticity))) could use gaussian_owned to save one plane. I left it out to keep this change to one issue.

## Draft PR
Title: Local Moiré and Noise keep the colour of noisy shadows (process 37)

Body:

Local Moiré and positive local Noise blurred each pixel's rgb / Y with equal weight. In noisy shadows the darkest pixels, whose chromaticity is mostly noise, pulled the mask's average towards purple-blue. On made-up dark patches with shot and read noise, Moiré +100 shifted the mean colour by up to 6.5 dE (Noise +100: 3.3 dE). The full-size export of such a patch came out tinted while the fit-size preview, whose resampling had averaged the noise, did not.

From process 37, each pixel's chromaticity is weighted by its luminance over a blur of the luminance at an eighth of the chromaticity blur's radius. A flat area keeps its average colour, with a worst shift of 1.4 dE for Moiré and 0.9 dE for Noise. The preview and the export of a noisy patch now agree about 10x better (8.6 -> 0.9 dE). Across an edge, both sides still weigh about alike. Renders under about 1160 px on the long edge behave as before.

One difference remains at strong edges. The fit preview keeps the old weighting, so on the darker side of a strong edge, preview and export now differ by up to about 2-3.5 dE, against about 1 dE before. Example: dark | red at Moiré +100 moves the dark band by 11.6 dE in the preview and 13.7 dE in the export, against 11.6 and 12.1 dE on process 31. The brighter side improves.

Cost, measured with 4 cores on a 24 MP image: the colour plane takes 440-460 ms on the CPU, against 340-390 ms on process 31. Peak memory is lower than process 31's: 918 MB against 1101 MB for the whole process, with a 288 MB source. The weighted colour and its weight are blurred as separate 3- and 1-channel planes, in place. On the GPU, measured on a software adapter at 6 MP, the planes stage peaks at the same 366 MB as process 31, and the whole render at 480 MB against 503 MB. The stage takes about twice as long on that adapter. The plane is computed once per export or 1:1 window and cached while sliders move.

Processes 32 to 36 are taken by open pull requests. Until they land, a saved 32 to 36 renders as 31 in this build. Photos already edited keep their look until Update to Current Process. Photos without local Moiré or positive local Noise render identically.

Tests: noisy dark patches keep their colour, and a fit-size render and the full size of a noisy patch get the same colour (both fail without the change). Edge fringe stays bounded against process 31, and renders without these sliders are byte-identical. On the GPU, an HDR float render at 1800 px reaches the weighting and matches the CPU (it fails if the GPU skips the weighting), and the in-place blur matches the ordinary one. GPU tests ran on a software Vulkan adapter.

Fixes #2866
