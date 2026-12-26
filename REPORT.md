# 6693: Color Range masks speckled on grainy photos, export selects less than the preview

Branch: claude/6693-color-range, head 54c39f87c9e010e18ad01e2226669beb1ae09174, one commit on storytold/lightcraft main c652b3c1184ce43b6fe732079e085d4a545ceb46.
Recheck: still present on main c652b3c1 (crates/pipeline/src/masks.rs ColorRange arm, crates/gpu/src/wgsl/mask.wgsl kind 3 compare each output pixel alone). No open PR found for #6693.

## Measured first (before the change)

Synthetic photo, 5040 x 3360: flat green patch on grey, a 4 px green line, per-pixel grain (luminance and colour). Sampled the way mask.sampleColor does (384 px render). Refine 50. Mean mask over the patch's middle / 10th percentile of 64-pixel blocks. CPU; GPU (lavapipe) matched the CPU in every case it could run (full size on lavapipe exceeds its 128 MiB storage-buffer limit, so GPU full size was not measured).

Grain x3: fit 384 1.000, fit 1600 1.000, fit 2560 0.988 / 0.975, 1:1 window 0.514 / 0.444, export full 0.514 / 0.445.
Grain x4: fit 384 1.000, fit 1600 0.997 / 0.992, fit 2560 0.941 / 0.910, 1:1 window 0.324 / 0.259, export full 0.325 / 0.259.
Grain x2: 1:1 and export 0.791; previews 1.000. No grain: 1.000 everywhere.

## Root cause

A colour range has no spatial scale of its own. The sample is a mean over a small render (384 px, 3 x 3 or an area grid), where grain has averaged out, but the comparison runs on each output pixel at whatever size is rendered. A preview pixel averages many source pixels; a 1:1 or export pixel averages one, so its grain leaves the tolerance. Looking once more for a deeper cause: the sample scale itself is fine (it is the colour the person means); the missing piece is a comparison defined relative to the photo, which is what the change adds.

Other range masks: Luminance Range also compares per pixel (log_l), but its feathers span a 12 EV scale, so grain rarely crosses them (the reporter measured 0.99 at full size; I did not measure it). Depth Range selects nothing at all today (masks.rs shape_alpha_with: `DepthRange => {}`, no depth data; parity row LR-MASK-DEPTHRANGE is unimplemented), so it has no scale problem.

## What changed

Process V36 (masks::color_range_grain_free, via Frame::color_range_grain_free like the V15/V16 brush flags): a pixel counts as it is or without its grain, whichever is nearer to a sample. The grain-free photo is the selection-space OkLab blurred with sigma 3 px per 2560 px of the photo's long edge (masks::color_range_blur, from frame px_per_long, so it follows the photo, not the output size or crop). The pixel as it is still counts, so nothing is selected less than under V31 and thin lines keep their selection. This is the design proposed in the issue, rebased onto main (which now has area sampling and shape_pressure) and gated by process. GPU: new select_lab entry in mask.wgsl, the shared gaussian(), kind 3 takes a grain-free flag (P[13]) and reads the blurred plane through the log_l binding.

After (same photo): grain x3 and x4, every size from fit 384 to export full: 1.000 inside (1:1 grain x4: 0.999), CPU and GPU. Outside unchanged (x3: 0.0075 at full size, x4: 0.0158, the same as before; 0.0000 at preview sizes). The 4 px line keeps exactly its V31 coverage.

Process version: docs/process-versions.md says a change that alters how existing settings render ships as a new process (bug fixes such as CPU and GPU disagreeing can land in place). This changes how saved Color Ranges render, mostly in exports, so it is a new process. 32 to 35 are claimed by open PRs #6877, #6879, #4103, #6917 / #3664, so it takes 36; 32 to 35 render as V31 in this build. A maintainer could instead treat it as an in-place bug fix (preview and export must agree, like the AI mask edge entry there); then drop the gate.

Docs: process-versions.md (table row, revision), whats-new.md (one entry), parity-checklist.md (LR-MASK-COLORRANGE, LRC-DEV-PROCESS, revision).

Cost (release build, 4-core CPU here, single runs, not a benchmark): a whole render with the mask overlay, 5040 x 3360 export 0.73 to 0.89 s -> 1.11 s; fit 2560 0.24 to 0.28 s -> 0.33 to 0.34 s. Extra memory: two 3-channel float planes at output size per Color Range component while it is evaluated (CPU and GPU).

## Tests

- pipeline tests_color_range_grain::grainy_colour_range_selects_the_same_at_every_size: preview, 1:1 window and full-size export select > 0.98 of a grainy patch under V36, the grey stays out; V31 keeps its look (export well below preview). Fails without the change (flag forced off): yes, ran it.
- pipeline tests_color_range_grain::colour_range_keeps_thin_lines: a clean 3 px line is selected at full size; a grainy one no less than under V31. Passes without the change (by design); fails with a blur-only variant (ran it: 0.53 on the clean line).
- gpu it color_range_grain::grainy_colour_range_matches_the_cpu_at_every_size: CPU and GPU both > 0.98 and within 0.5 levels mean at preview, 1:1 and full size. Fails with the GPU flag forced off (ran it: GPU 0.42 at 1:1).

## Checks

Ran: cargo fmt --all --check; clippy -D warnings --all-targets on lightcraft-develop, -pipeline, -gpu (clean); lib tests of develop (103) and pipeline (639, RUST_TEST_THREADS=2); all gpu tests incl. the integration binary on lavapipe with LIGHTCRAFT_GPU_ALLOW_SOFTWARE=1 (62 passed, includes the existing CPU-GPU mask equivalence now at V36); pipeline integration tests. cargo xtask parity (OK) and layers (OK); wasm32 cargo check of develop, pipeline and gpu (OK; the full `cargo xtask wasm` first failed because the wasm32 target was not installed, then I checked only the changed crates).
`cargo xtask ci --quick` ran but measured against the fork's stale origin/main (1898 files), so it ran workspace clippy and stopped there on a pre-existing `clippy::drop_non_drop` error in untouched ui-egui test files (rustc 1.98.1); its test, layers, assets steps did not run.
Not run: engine/ui-egui/mcp test suites, Windows CI, a real (non-software) GPU, the app itself.

## Follow-ups

- crates/pipeline/src/masks.rs (shape_alpha_with, ColorRange arm): in heavy grain, outside pixels and lines a few px wide still flicker at full size from the "pixel as it is" branch (x4: 0.016 of grey selected at full size, 0 at preview; a 4 px line 0.33 at full size). Unchanged by this fix.
- Point Color (global and per mask, crates/pipeline/src/colorops.rs and the PointColorRange overlay) also compares each output pixel to a sampled colour; it likely has the same size dependence on grainy photos. Not measured.
- On lavapipe a 5040 x 3360 GPU render fails with "exceeds the device's 128 MiB storage-buffer limit"; the export path falls back elsewhere, but a software adapter cannot render 17 MP at all.

## Draft PR

Title: Color Range masks select the same areas of a grainy photo at every size (process V36)

Body:
Fixes #6693

On a grainy photo (a film scan, a high-ISO raw) a Color Range mask came out speckled at 1:1, and a full-size export selected as little as half of what the preview showed. A colour sample is the mean of a small render, where the grain has averaged out, but each output pixel was compared with it on its own: the larger the output, the less each pixel is averaged and the more of a grainy area falls outside the tolerance.

From process V36 a pixel counts as it is or without its grain, whichever is nearer to a sample. The grain-free photo is the selection-space OkLab blurred with a sigma of 3 px per 2560 px of the photo's long edge, so it follows the photo and not the output size or the crop. Because the pixel as it is still counts, nothing is selected less than before and thin lines keep their selection. The CPU and the GPU use the same blur. This is the design proposed in the issue, rebased onto the current area sampling and gated by process.

Measured on a synthetic 5040 x 3360 grainy photo (mean mask over a flat patch, CPU; the GPU matched where it ran):
- before: preview 1.00, 1:1 0.51, export 0.51 (stronger grain: 1.00 / 0.32 / 0.33)
- after: 1.00 at every size, the grey around it unchanged

Saved edits: this changes how existing Color Ranges render, mostly in exports, so it is a new process (docs/process-versions.md). Photos keep V1 to V31 until Update to Current Process. 32 to 35 are claimed by open pull requests, so this takes 36.

Cost: about 0.25 s more for a 17 MP CPU render with one Color Range (two extra three-channel planes while the mask is evaluated).

Tests: a pipeline test that preview, 1:1 and export select the same share of a grainy patch (fails without the change), one that thin lines keep their selection (fails with a blur-only version), and a GPU-against-CPU test at the three sizes (fails when the GPU skips the blur).

Checks run: fmt; clippy -D warnings on develop, pipeline and gpu; lib tests of develop and pipeline; gpu tests on a software adapter. Not run: a hardware GPU, the engine and UI suites, Windows.

Limits: in heavy grain, lines a few pixels wide and stray pixels outside the colour still flicker at full size, as before.
