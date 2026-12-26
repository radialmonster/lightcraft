# 5582-d2 report

Branch: claude/5582-d2
Head: e9bf770b7f91d795ba83fc878d2a74a4c93bc7da (one commit on claude/5582-d1 d720ca2fd; no new merge of main)

## Finding 1 (review of d1): Grain Size / Roughness gate
Root cause: the merge kept main's UI gate in crates/ui-egui/src/panels/edit.rs:571 on `!m.components.is_empty()`, while the render's mask-grain gate (crates/pipeline/src/finish.rs:496, :544) uses Mask::selects. A whole-frame inverted mask with no components (inverted_prefixes [0], as a failed Subject leaves it) renders its grain, but Size and Roughness stayed disabled.
Change: the gate is `m.visible && m.selects() && m.section_enabled("effects") && m.adjust.grain > 0.0`, like the render.
Test: lightcraft-ui-egui headless::tests::grain_size_is_enabled_by_an_inverted_mask_without_shapes (Grain Amount 0, one mask with grain 50 and no components: Size stays off while the mask selects nothing, works while it selects the whole frame). With edit.rs reverted it fails at the whole-frame assert (tests.rs:4963); with the fix it passes.

Other gates on whether a mask applies, searched in every crate and app (components.is_empty, components.first, components.iter().any, selects):
- crates/ui-egui/src/panels/edit.rs:571: fixed (above).
- crates/ui-egui/src/panels/detail/masks.rs:1098 show_outline: draws one outline per component; a mask with none has no shape to outline, and the painted overlay (detail.rs:1873, :1904, masks.rs:1548) already uses selects. Fine.
- crates/engine/src/cmd/masks.rs:1147: deleting a mask's last shape deletes the mask; an edit action, not a render gate, unchanged behaviour. Fine.
- crates/engine/src/segment.rs:887: removes a mask made only for a failed AI request once it is empty; such a mask holds no user boundary (remove_component takes the boundary added for it). Fine.
- crates/pipeline/src/lens_blur.rs:179/185: focus mask uses selects; awaiting_ai is false with no components. Fine.
- crates/pipeline/src/lib.rs:310: asks only whether a mask has Brush strokes. Fine.
- crates/pipeline/src/masks.rs:193, :533, finish.rs:496/:544, haze.rs:325, hs_range.rs:38, bridge.rs:299, visualize.rs:301, gpu render.rs:2482, ui-egui detail.rs:1873/:1904, detail/masks.rs:1548: already selects or the boundary-at-0 case. Fine.
- crates/catalog/src/journal.rs:538 (format predicate), develop/src/presets.rs:618 (equality), ui-egui masking.rs:481 (icon), engine cmd/mask_effects.rs:315-323, develop lib.rs:635, sidecar.rs:2589 (shape kind lookups): not gates on whether a mask applies.
- apps/ and crates/mcp: none.

## Nit: line-coverage memory
- CPU (crates/pipeline/src/masks.rs LineCoverage): the line's first piece is kept as its own small plane; the brush-sized plane is allocated only when a second piece joins (then reused by later lines). A single accumulating stroke is added straight from its own coverage, with the same arithmetic (max with 0, then o + a - o*a).
- GPU Auto Mask path (crates/gpu/src/render.rs): an accumulating piece that no next piece joins is added to the brush directly (combine op 4); a longer line gathers in one buffer allocated once and reused by every line, its first piece overwriting it (combine op 0) instead of a fresh zeroed buffer per line.
- Pixels unchanged: engine a_tapered_soft_erase_counts_once_where_its_pieces_overlap and the pipeline suite pass. The GPU parity fixture tapered_erase gained a second ⇧-click line after the first (to exercise buffer reuse); with render.rs and masks.rs reverted to d1 and with this change, the four accumulate/tapered cases report identical numbers (mean 0.0000, max 1 LSB, software adapter; the max 1 is the same before and after).

## Checks
Run, passing (RUST_TEST_THREADS=2):
- cargo fmt --all -- --check
- cargo clippy -D warnings --lib --tests: lightcraft-pipeline, lightcraft-gpu
- cargo clippy -D warnings --lib: lightcraft-ui-egui. With --tests it fails only on the known drop_non_drop lints and the cognitive_complexity lint in red_eye_controls_flow_tests.rs, files this branch does not touch.
- cargo test -p lightcraft-pipeline --lib (650 passed)
- cargo test -p lightcraft-engine --lib mask (148 passed)
- cargo test -p lightcraft-ui-egui --lib grain_size (2 passed); reverted run above
- LIGHTCRAFT_GPU_ALLOW_SOFTWARE=1 cargo test -p lightcraft-gpu --test it gpu_matches_cpu (3 passed, software adapter), and gpu_matches_cpu with the kernel change reverted (same numbers)
- cargo xtask wasm (passes)
Not run: full engine, gpu and ui-egui suites, catalog tests (catalog unchanged), cargo xtask ci, a native GPU.

## Thread replies
PRRT_kwDOU1ac_M7JDhSb: A saved mask with no components and only invert: true still selects nothing; a whole-frame selection is saved as inverted_prefixes [0] (catalog format 35), and every gate on whether a mask applies, now including the Grain Size and Roughness controls, reads it through Mask::selects.
PRRT_kwDOU1ac_M7JDhSf: The failed-Subject undo case is tracked separately as #6866; nothing changed here.
PRRT_kwDOU1ac_M7JDhSh: Erases are stored as accumulating paint, and the pieces of one tapered ⇧-click erase count once, on the CPU and the GPU; a single accumulating stroke no longer needs a brush-sized plane, and the GPU Auto Mask path reuses one buffer for its lines.
REVIEW: Both findings stay fixed (catalog format 35 with a deferred-upgrade guard; a tapered ⇧-click erase counts once on CPU and GPU). This step also lets Grain Size and Roughness follow the same Mask::selects rule as the render, with a UI test, and stops allocating a full-frame plane for a line of one piece.

## Pull request text
Body sentence: "Libraries this build saves use catalog format 35, which earlier builds refuse to open; edits that carry these masks wait until that upgrade is written. Another open pull request may also use 35; whichever merges later takes the next number."

## Follow-ups
- crates/pipeline/src/masks.rs rasterize_brush erase branch and mask.wgsl `v * (1 - sa)` (on main): a tapered ⇧-click line of real erase strokes (erase: true) still erases more where its pieces overlap. joins_previous is set only on accumulating pieces, so a fix that marks erase pieces will need another format number.
- The merge commit a31c24bb2 alone was never built; bisect may hit a broken state (squash on merge).
