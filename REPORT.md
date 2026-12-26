# PR #6996, round c1

Branch: claude/6996-c1, head db272d4e12ee7aaf512efe1dd30ec657284a4699. Base: the PR head 128815eb1a75f1b1a44db05944b8c45473d3fe05 (as the thread file names), plus one commit. Not rebased, main not merged.

## Thread PRRT_kwDOU1ac_M7JD50m (crates/pipeline/src/local.rs:56): real, fixed
Root cause: below about 1 160 px on the long edge the luminance blur behind V37's weights (sigma = chroma sigma / 8) has all box radii 0, so it returns each pixel as it is. Each pixel's weight Y/Ŷ is then 1, but a black pixel's is 0. V31 counts black as chromaticity 0 at full weight, so grey between black pixels took a different colour (and brightness, since `adjust_scene_pixel` multiplies by the same luminance) from V31. The PR's own docs said these sizes render as V31, which was not true for black.
Fix: `local::chroma_weighted(s, sigma, w, h)` is now true only from V37 and when `radii_for(chroma_luma_sigma(sigma), w, h)` has a nonzero radius, which is the same test that makes the GPU's `gaussian_steps` empty. CPU `prepare` and GPU `prepare` both call it per chroma sigma and image size, and the plane cache key carries the decision, so both take the same path. Larger renders keep the weighting. Doc line in docs/process-versions.md updated.

Reply: Fixed. `chroma_weighted` now also asks whether the luminance blur makes any pass at that sigma and size; where it doesn't, CPU and GPU both build V31's plain chromaticity plane, so renders below about 1 160 px match V31 exactly, black pixels included. New tests check both sides of the boundary size on CPU and GPU.

## Tests
- pipeline `local_moire_renders_as_v31_where_its_luminance_blur_blurs_nothing`: finds the largest unweighted width from `plane_sigmas` + `chroma_weighted`, renders black/grey stripes under Moiré +100: V37 == V31 bit-exact there, differs one pixel wider. With the fix reverted (predicate forced to process only, boundary fixed at 1100 px) it fails on the first assertion.
- gpu equivalence `local_moire_weighting_starts_at_the_same_size_as_on_the_cpu`: same boundary, GPU matches CPU at both widths and GPU V37 == V31 only at the boundary width. Skipped here: no GPU adapter.

## Checks
Ran: cargo fmt; clippy -D warnings --all-targets for lightcraft-pipeline and lightcraft-gpu; lib tests of both (642 and 75 passed, RUST_TEST_THREADS=2); gpu `it` local_moire tests (pass, but skip without an adapter); cargo check of both crates for wasm32-unknown-unknown.
Not run: cargo xtask ci (full), GPU tests on real hardware, ui-egui suite.

## Whole-diff look
The decision was the only place the two paths could split; no other use of `chroma_weighted`. No other change.

## Follow-ups
None found.

## PR title/body
No change needed.
