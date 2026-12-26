# Review of claude/6996-c1 (db272d4e1 on PR #6996 head 128815eb1)

Verdict: approve. One test nit, not blocking.

Checked
- `chroma_weighted(s, sigma, w, h)` uses `radii_for(chroma_luma_sigma(sigma), w, h)` with any nonzero radius, the same test `gaussian_steps` uses to emit no GPU steps and `gaussian_owned` uses to return the copy, so CPU and GPU decide alike. GPU `prepare` passes the same `w, h` it blurs with; CPU passes the image it blurs.
- w and h only enter through the cap (2 × long edge), so a region or band render of a large photo decides by sigma as the full render does; no split between preview and export.
- The cache key carries the decision; `chroma_plane` has no other caller; no other user of `chroma_weighted`.
- V37 above the boundary is unchanged; below it V31's plane is used, which matches the doc change.

Nit (test strength): `widest_unweighted_moire` derives the boundary from the predicate itself, so the test does not pin where the luminance blur really starts. I replaced the predicate with `process >= V37 && w > 1100` (below the true ~1160 px boundary, the original bug at 1101..1160 px) and `local_moire_renders_as_v31_where_its_luminance_blur_blurs_nothing` still passed. A check that at edge+1 the luminance blur actually blurs (e.g. `radii_for(chroma_luma_sigma(sg), ..)` has a nonzero radius computed independently, or V37 at edge+1 is not the black-weighs-0 result) would close that. The fix itself is right.

Checks run: cargo test -p lightcraft-pipeline --lib local_moire (5 passed); the mutation above (test still passed); cargo fmt --check for pipeline and gpu (clean).
Not run: clippy, the gpu equivalence tests (no adapter here), cargo xtask ci.
