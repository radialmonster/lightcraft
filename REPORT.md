# #2866: local Moiré and Noise tint noisy shadows

Branch: claude/2866-local-chroma, head ccaf2be0e, base upstream/main ed3b2c0ff (one commit).

I could not read the issue or the open PRs: GitHub API access to storytold/lightcraft is refused in this session. I worked from the task's description and checked recent commits on main in the files involved. None of them fixes this.

## Measured on main first (CPU, made-up pictures only)
Setup: flat 1536x1024 patches with signed shot and read noise (variance 2e-4*signal + 4e-6, negatives kept), neutral, warm and blue, at 0.001 to 0.05 linear. Three sources: an RGB file, a raw without colour NR, and a raw with colour NR 25 (signed through the joint filter). A full-frame mask at local Noise +100 and, separately, Moiré +100. I compared the mean output colour with the same render without the slider, in CIELAB.

Main (= V31): Moiré +100 shifts the mean by up to 6.5 dE (raw, blue, 0.0025) and 4.6 dE (raw, neutral, 0.001), always towards purple-blue (+a, -b). Noise +100 shifts it by up to 3.3 dE. At 0.05 and above the shift is under 0.2 dE. In scene-linear, the mean blue channel came out +15% to +147% high at 0.0025 to 0.001. This is a visible shift, so I went ahead with a fix.

## Root cause
crates/pipeline/src/local.rs prepare (and the GPU twin, crates/gpu/src/render.rs prepare with map.wgsl chroma_k) blurs rgb / max(Y, 1e-6) with equal weight per pixel. finish.rs adjust_scene_pixel then multiplies the result back by Y. In noisy shadows, pixels with Y near 0 have huge, noise-dominated chromaticities that count as much as everything else. So the mean of chroma times Y is not the mean of rgb.

On the brief's pointer: global colour NR moved to filtering linear R-Y and B-Y in V6 (#815), which is what keeps its mean. PR #2598 added keeping signed samples through that filter and clamping afterwards (V19). The image local chroma reads is already clamped by then (V19 clamps after NR; older processes clamp at white balance), so local chroma never sees negatives.

## Fix (process V32)
- Weight each pixel's rgb/Y by Y / Yhat, where Yhat is the luminance blurred at 1/8 of the chroma sigma. Blur the weighted chromaticity and the weight, then divide (local::chroma_plane, chroma_weigh, chroma_unweigh).
- In a flat area this is blur(rgb)/blur(Y), so the mean is kept. At an edge both sides weigh about 1, as on main. A weight can't exceed 1 over Yhat's centre tap, and Yhat = 0 means no weight, so nothing divides by a tiny Y.
- Below about 1160 px on the long edge, Yhat is under a pixel and V32 weighs every pixel above black alike, as V31 does.
- Gated on process >= V32 (new latest). The plane's cache key includes the mode.
- GPU: new kernels lum_pos_k, chroma_weigh_k, chroma_weight_k, chroma_unweigh_k. The weight is blurred as its own 1-channel buffer because the GPU box blur takes at most 3 channels.
- Docs: process-versions.md (V32 row and history), parity-checklist.md (LR-MASK-SLIDERS, LRC-DEV-PROCESS and history), whats-new.md.
- No LOOK_VERSION or RENDER_CACHE_VERSION bump: existing photos keep their process and their pixels. Persistent render keys include the resolved process from V3 on, so V32 renders get new keys. V31 (#1371) did not bump either.
- A plain blur(rgb)/blur(Y), as the brief suggested, was rejected. It keeps the mean, but at Moiré +100 it doubled the dark side's fringe at a dark|red edge (8.3 -> 22.6 dE) and took the blue side of a blue|yellow edge from 21.7 to 75.7 dE. A fixed offset c in Y/(Y+c) only halved the shift.

## Numbers, V31 -> V32 (1536x1024, CPU)
Patches, worst over all: Moiré 6.52 -> 1.43 dE, Noise 3.34 -> 0.89 dE.
- Raw blue 0.0025: Moiré 6.52 -> 1.19 dE.
- Raw neutral 0.001: Moiré 4.57 -> 0.29 dE.
- Raw with colour NR 25, blue 0.0025: Moiré 6.18 -> 0.63 dE.

Scene-linear mean error at 0.001 to 0.0025: from +15..147% down to +2..8%. The remaining output dE is mostly the tone curve applied after smoothing.

Edges, noise-free, Moiré +100, worst column dE vs the same render without Moiré, dark/left side then bright/right side:
- dark warm | bright cool: 13.2 / 25.5 -> 14.1 / 22.9
- dark neutral | bright red: 11.7 / 37.3 -> 12.7 / 33.6
- sat red | sat blue: 108.2 / 22.7 -> 105.5 / 24.1
- sat blue | sat yellow: 34.4 / 120.1 -> 37.8 / 120.1
- grey | sat green: 39.7 / 8.4 -> 40.5 / 7.3

At 3072 px the pattern is the same: the darker side's worst column takes +0.7 to +3.4 dE and the brighter side less. Total fringe drops on every edge except red|blue (+1.3 on its blue side).

Edge fringe does not grow without limit, but it is not zero: the darker side of an edge takes up to about a fifth more of the brighter side's colour in r/g terms. Please judge whether that meets "no new fringes".

## Tests (crates/pipeline/src/tests_local.rs)
- local_moire_and_noise_keep_the_colour_of_noisy_shadows: V32's shift is under 0.4x V31's, for Moiré and Noise, neutral and blue. Fails with the fix disabled (checked).
- local_moire_takes_no_more_colour_across_an_edge: the darker side of a dark|red and a blue|yellow edge takes at most 1.3x V31's colour. Passes either way; fails if Yhat is widened to the chroma sigma (checked: 43.3 vs 4.6).
- a_photo_without_local_moire_or_noise_renders_as_on_v31: byte-identical renders.
- crates/gpu/tests/it/equivalence.rs: new case "masks (local noise, moiré, process V31)", so both paths are compared.

## Checks run
- cargo fmt --check: ok.
- clippy -D warnings --all-targets, for pipeline, gpu and develop: ok.
- Lib tests at RUST_TEST_THREADS=2: pipeline 640 ok, develop 103 ok, gpu 75 ok.
- Engine lib tests filtered to mask (125), local (73) and process (22): ok.
- cargo xtask layers, parity and wasm: ok.
- GPU on a software Vulkan adapter (llvmpipe/lavapipe, LIGHTCRAFT_GPU_ALLOW_SOFTWARE=1): equivalence::gpu_matches_cpu, windows_match (3000 px, where Yhat blurs) and negative_channels_match_cpu pass, max 1 LSB on the V32 and V31 Moiré/Noise cases. The first GPU version blurred 4 channels and failed this (mean 20 LSB); it is fixed.

Not run: full cargo xtask ci, the rest of the gpu integration suite, full engine lib tests, ui-egui, a real hardware GPU, and the app or a screenshot.

## Follow-ups
- Process number 32: I could not see open PRs. If another open PR has claimed 32, renumber this one.
- crates/pipeline/src/masks.rs chromaticity (rgb / max(Y, 1e-6)) also drives Auto Mask colour similarity, so a dark noisy pixel under the brush centre picks a noise colour. Not changed here.

## Draft PR
Title: Local Moiré and Noise keep the colour of noisy shadows (process 32)

Body:

Local Moiré and positive local Noise blurred each pixel's rgb / Y with equal weight. In noisy shadows the darkest pixels, whose chromaticity is mostly noise, pulled the mask's average towards purple-blue. On made-up dark patches with shot and read noise, Moiré +100 shifted the mean colour by up to 6.5 dE (Noise +100: 3.3).

From process 32, each pixel's chromaticity is weighted by its luminance over a blur of the luminance at an eighth of the chromaticity blur's radius. A flat area keeps its average colour (worst shift 1.4 dE for Moiré, 0.9 for Noise), and across an edge both sides still weigh about alike. On dark-to-bright and saturated edges, the darker side's worst column changes by up to about 3 dE and the brighter side's by less than before. Renders under about 1160 px wide behave as before.

Photos already edited keep their look until Update to Current Process. Photos without local Moiré or positive local Noise render identically. CPU and GPU share the form; the GPU equivalence tests pass on a software Vulkan adapter.

Tests: noisy dark patches keep their colour (fails without the change), edge fringe bounded against process 31, byte-identical renders without these sliders, and a GPU equivalence case for process 31.

Fixes #2866
