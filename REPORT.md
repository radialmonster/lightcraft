# Review of claude/2866-r2 (4c640d4f9) for #2866

Base: upstream/main 47d9fef1b, one commit. Previous review: claude/report-2866-review. PR text: claude/report-2866-r2.

Verdict: CLEAN. The one finding of the previous review (memory) is settled, and nothing new turned up.

## Settled
- Finding 1 (memory), CPU. crates/pipeline/src/local.rs:54-83 (chroma_plane) blurs a 3-channel weighted colour plane and a 1-channel weight plane, each in place with the new raster::blur::gaussian_owned (crates/raster/src/blur.rs:244-262). The luminance blur is dropped before the big blur. Counted from the code, the peak is about 7n floats plus the source (weight n, weighted colour 3n, blur scratch 3n), against 9n for V31's path (map 3n, clone 3n, scratch 3n). That matches the PR's measured 918 vs 1101 MB. gaussian now calls gaussian_owned(img.clone()), which is the same arithmetic as main's body, so V31 and older are unchanged.
- Finding 1, GPU. crates/gpu/src/render.rs:2178-2206 and gaussian_owned at render.rs:484-502.
  - Order of passes and flushes: around is dropped only after both weigh kernels are recorded. A dropped Buf goes to the thread's retired list, which is pooled only at the next submit (ctx.rs:96-123, 401-405). So the first flush makes around reusable for the weight blur's scratch only after every command that reads it is on the queue, and queue order runs those reads first. The same holds for the ping-pong scratch freed by the two blurs before ch is allocated after the second flush. No pooled buffer is reused while it is still read.
  - gaussian_owned: step i writes bufs[i % 2] and reads bufs[(i + 1) % 2], with src as bufs[1]. Every pass reads and writes different buffers, including the transposes (same size). The result is a when the step count is odd and b when it is even, which matches gaussian. With no steps, src comes back unchanged, which matches gaussian's copy.
  - Peak counted from the code: about 8n floats live (wt n, its retired scratch n, q 3n, scratch 3n), then 7n with ch reusing the pooled scratch. Main's 3-channel blur holds 9n. That matches the measured 366 MB stage peak on llvmpipe.
  - The flushes inside plane_at only submit and clear held grain tables after submission, as run() already does at its thresholds.
- Tiles, bands and caches: the plane key is chroma_key(sigma, weighted), used by the CPU (local.rs:425-431) and the GPU (render.rs:2180). The banded GPU path takes the CPU's planes (render.rs:1447). The windowed path is unchanged apart from the plane, and windows_match passes.
- Processes before 37 byte-identical: chroma_weighted is false below V37, both gaussian refactors are pure moves, and finish.rs only adds V37 to the existing arms. a_photo_without_local_moire_or_noise_renders_as_on_v31 passes. ProcessVersion::process() maps a saved 32 to 36 to V31 (settings.rs:63-65).
- The notes are taken care of: process 37 (6852-r2 takes 38 and 6077-r2 takes 39, so there is no clash), the fit vs full-size relation test, a GPU HDR float case above 1160 px, and "long edge" in the PR body.

## Findings
None.

## Nits
- The commit message says the plane "holds no more memory than process 31's". On the GPU this rests on one software-adapter run at 6 MP. The PR body states that correctly, so this is only a wording nit in the commit.
- The GPU test local_moire_and_noise_weighting_matches_cpu_in_hdr returns early without a lightcraft_testkit::skip! when there is no adapter. That matches the file's other tests (if !gpu() { return; }), so it is not a finding.

## Out of scope follow-ups
- Unchanged from the previous review: Auto Mask colour similarity reads the same noisy per-pixel chromaticity. crates/pipeline/src/masks.rs:1201 on main (chromaticity, rgb / max(Y, 1e-6)). Scenario: a brush centred on a dark, noisy area samples a noise colour and selects speckles.

## Checks run
- cargo fmt --check: ok. No CRLF and no scratch files in the commit. No other vendors' names in the new prose.
- cargo clippy -D warnings --all-targets for lightcraft-raster, -develop, -pipeline and -gpu: ok.
- Lib tests at RUST_TEST_THREADS=2: raster 67, develop 103 and pipeline 641 passed (3 ignored). gpu 75 passed (8 ignored) on llvmpipe with LIGHTCRAFT_GPU_ALLOW_SOFTWARE=1, which includes gaussian_matches_cpu and its in-place check. Engine lib filtered to "process": 22 passed.
- gpu it, filtered (local_moire, gpu_matches_cpu, windows_match, hdr_float_render_matches, negative_channels, cached_renders_with_masks): 9 passed on llvmpipe.
- Revert checks:
  - With the GPU forced to the unweighted path, local_moire_and_noise_weighting_matches_cpu_in_hdr fails (max 1.682 steps).
  - With chroma_weighted forced false, local_moire_and_noise_keep_the_colour_of_noisy_shadows and a_fit_render_and_the_full_size_of_noisy_shadows_get_the_same_colour both fail.
- cargo xtask wasm: ok, after installing the wasm32 target in this container.

Not run: the full cargo xtask ci, the rest of the gpu it suite, the full engine and ui-egui suites, real GPU hardware, and the app or screenshots. I did not measure memory or time again. The figures above are counted from the code.
