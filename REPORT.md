Review of claude/5582-c2 at ce6c02159 (one commit on claude/5582-r1 c685e6148), PR #5582

Verdict: CLEAN (one low test-coverage finding; the shader code was run on llvmpipe here and matches the CPU)

The commit settles finding (a)1 of claude/report-5582-6117-review at the root, as that review proposed: one
stroke-started Subtract brush, erases stored there as paint flagged `accumulate`, combined o + a - o*a on CPU
(pipeline/src/masks.rs rasterize_brush) and GPU (mask.wgsl shape kernel word 2, combine op 4). Subtracting the
accumulated coverage equals subtracting each erase in turn: s*(1-(o+a-oa)) = s*(1-o)(1-a), which is what thread
PRRT_kwDOU1ac_M7JDhSh asked for ("accumulate multiplicatively"), and the component count no longer grows.

GPU on llvmpipe (LIGHTCRAFT_GPU_ALLOW_SOFTWARE=1, adapter "llvmpipe (LLVM 20.1.2, 256 bits) (Vulkan)")
- cargo test -p lightcraft-gpu --test it -- equivalence: 54 passed. The new case
  "masks (radial, then a Subtract brush of soft erases that add up, one an Auto Mask stroke)" max 1 LSB at
  720x480 and in the negatives pass.
- Mutation, combine op 4 set to max: the new case fails (mean 0.87, max 21 LSB). So op 4 is covered.
- Mutation, shape-kernel accumulate branch (mask.wgsl `v = v + sa - v * sa`) set to max: the test still passes.

Findings
1. Low: the equivalence case does not reach the shape kernel's new branch, though the report says it does.
   crates/gpu/tests/it/equivalence.rs:826-852 with crates/gpu/src/render.rs:1864. One stroke is Auto Mask, and any
   auto stroke sends the whole brush stroke by stroke with brush_aux(&[d], false), whose combine word is always 0;
   word 2 (mask.wgsl:136) is only written on the all-plain path at render.rs:1900. A regression in that branch (the
   common case: no Auto Mask) would pass CI. Probe here (not pushed): the same case with all three strokes plain
   matches the CPU (max 1 LSB) and fails with the branch set to max (mean 1.02, max 22 LSB). So the code is right;
   only the coverage is missing. Fix: add that second case (three plain accumulate strokes) next to the Auto one.

Checked, no finding
- All BrushStroke literals updated (engine cmd/develop.rs lens blur, cmd/masks.rs); the others use ..Default.
  accumulate is set only by mask.brushStroke from what the stroke means, never from request params, and recomputed
  on `continue` and on connected lines.
- No other rasterizer of mask brushes: spots.rs and lens_blur use brush_dabs_within only for their own dabs;
  brush_live.rs and the UI overlay do not combine strokes. Pen-pressure strokes go to the CPU path.
- Serde: absent when false, so saved edits, sidecars (lc:settings JSON), presets, copy/paste and undo are unchanged;
  older builds read a flagged stroke as plain paint (max) - stated in the author's follow-ups and PR text.
- GPU stroke record: erase word 1 and op 1/2/3 keep their meaning; legacy records render as before.

Nits
- PR text: "covers the shape kernel and the combine op 4" should say only op 4 until the case above is added.

Out-of-scope follow-ups (already listed by the author)
- Deleting the first shape can leave a stroke-started Subtract brush as component 0 (pipeline masks.rs first
  component handling, main). Scenario: Radial, erase, delete the radial.

Checks run
- GPU equivalence on llvmpipe as above (with RUST_TEST_THREADS=2), plus two mutations and one probe, reverted.
- cargo fmt --all --check: clean.
- cargo test -p lightcraft-pipeline --lib masks (RUST_TEST_THREADS=2): 49 passed.
- cargo test -p lightcraft-engine --lib mask_geometry (RUST_TEST_THREADS=2): 42 passed.
- cargo clippy -p lightcraft-develop -p lightcraft-pipeline -p lightcraft-gpu -p lightcraft-engine --all-targets
  -D warnings: clean.
Not run: the revert runs of the engine tests (the author reports them), wasm check, ui-egui, other platforms,
real GPUs.
