# 5558-d7 (pull request #5558, thread PRRT_kwDOU1ac_M7JK9GD)

Branch claude/5558-d7: head 50192081989c1004dd459d388d41bce2120814d7, base d5acaf2b3 (claude/5558-d6; no merge of main). One commit.

## Root cause (review finding 1)
Real ERFs and MEFs decode with no colour matrices, so restore_reference always fits the colour tags to the gains (ColorMatrix1 from declaring(white, neutral)). The second reference used gains read back from the stored AsShotNeutral, which Copy as DNG wrote rounded to 1e-6 (craft_tiff rational). Those gains are not the ones the copy was written with, so the refitted ColorMatrix1 (and, for some gains, BaselineExposure) differed in its last digit and the exact comparison refused most genuine older copies. Deeper look: the written gains cannot be recovered exactly. Near 1..2.5 a 1e-6 neutral step spans about 8 to 26 f32 gain values per channel, so up to several hundred gain pairs fit one stored neutral and their fits differ in the last digit too. Telling them apart would take hundreds of full colour fits. So I took the bounded comparison.

## What changed (crates/engine/src/import/job.rs)
- older_estimate_matches, for the ERF/MEF second reference only. With the file's colour matrices nothing depends on the read-back gains, and the comparison stays exact. Without them the bound is derived per photo, not guessed. The true neutral lies within half a step (0.5e-6) of the stored one. The f32 gains read back add under 1.2e-7. So, linear at this scale, a fitted value can move at most by the sum, over the rounded channels (all but the one at exactly 1), of what moving that channel by one whole step does to it. The fit is run at the neutral plus one step per rounded channel; the whole step gives about 1.6x margin for curvature. On top comes the rounding of both written values: 1e-6 for two rationals, |v|*2^-23 for two f32 floats, plus 4 f64 epsilons for reading them back. Only colour values whose fit actually moves get the tolerance. A value the fit does not move must be equal. Structure, integers, every other tag, the levels and the samples are compared exactly (same_dng_image after the colour is accepted).
- Nit: restore_reference now borrows the source and the file bytes, and puts the source's colour back. The second reference reuses them, so it no longer clones the raw or its file. When no second reference is possible (every format other than estimated CRW/ERF/MEF), the source and bytes are dropped before the reference is decoded, as before. Cost: for an estimated CRW, ERF or MEF, the source stays alive while the first reference decodes. That is one decoded raw, against two in d6. A matrix-less ERF/MEF whose first reference fails takes up to two extra colour fits. In every path the raw file's bytes now stay in memory while the reference DNG is written; before, they were dropped first. See follow-ups.
- CRW rule checked: it rebuilds a reference without gains and reads nothing back from the copy, so no rounding enters. Exact equality is right there and there is no gap.

## Neighbour list
- probe_legacy_dng -> legacy_dng_matches: changed (only caller).
- restore_reference: changed (borrows now); its other user is the Sony downsized ARW test, adapted, behaviour unchanged.
- The fitted colour path (with_starting_colour / starting_colour_tags / dng_colour): used, not changed. starting_colour may fill measured matrices into raw.color, so each probe fit restores the colour.
- AsShotNeutral writer rounding (craft_tiff rational, 1e-6): used for the bound, not changed.
- ERF/MEF with file colour matrices: covered, still exact.
- CRW without estimate, recorded gains, other formats: not affected (older_estimate is None, as before; tests cover it).
- Copy as DNG reuse (find_same_dng) and Redo (check_dng_redo): not affected, because they call same_dng_image directly, not legacy_dng_matches.
- Caches, CPU/GPU, web worker, MCP/CLI/control channel: not affected. Restore of a record runs only through probe_legacy_dng. The wasm build compiles.
- Failure part way: any failed fit, write or decode returns "no match", as before. Nothing is written.

## Tests
- New: import::job::tests::restore_verifies_older_matrixless_erf_and_mef_copies_over_a_grid_of_estimates. ERF and MEF with no colour matrices, 40 grid gains (R 1.1..2.43, B 0.9..2.06) plus 48 gains whose neutral lies 0.49 step off in both channels, all four sign pairs. Each genuine older copy restores. The test asserts that more than 10 gains don't round-trip and that some give other colour tags. Refused: ColorMatrix1[0][0] off by 1e-5, another illuminant, and BaselineSharpness (a tag the fit doesn't move) off by one written step.
- Fails without the fix: with the comparison made exact again (d6 behaviour) it fails at "Erf [1.1, 1.0, 0.9]: copy written with an older estimate".
- Half-right versions tried: rounding slack only, no derived term: fails (Erf [1.67, 1, 1.19], a diff of 2e-6 against 1e-6). Tolerance also for values the fit doesn't move: fails (baseline sharpness off). Only one channel moved: at first it passed the grid, so I added the half-step-off gains; now it fails (Erf [2.499997, 1, 2.2222197]). No rounding slack: fails (Erf [1.29, 1, 0.9]). Half a step instead of a whole one: still passes. That is expected: for a fit that is linear at this scale, half a step is enough, and the whole step is the curvature and f32 margin. No synthetic case can tell the two apart.
- The d6 ERF/MEF test and the d5 CRW test still pass.

## Regression pass over the whole PR diff (merge base 2c204b43b), inputs whose result differs from main
- raw decode: a CRW without recorded gains, neutral or white xy now gets an estimate, in header mode too (a full decode; if that fails, the header as before). Asked for.
- ERF/MEF: main estimated whenever wb_multipliers was missing. Now not when the file records AsShotNeutral or AsShotWhiteXY. craft-raw gives ERF/MEF neither, so real files are unchanged. A recorded white wins, which is intended.
- The ERF/MEF estimate values change (wb_estimate rewrite). Asked for.
- ColorData.wb_estimated: a new field, serde default false. Older serialized colour reads as not estimated, so legacy Restore keeps the exact path for them.
- Smart previews: a CRW/ERF/MEF proxy below source version 3 is stale. Proxies for other formats are judged by version 2, as on main. Photos named otherwise but from an Epson/Mamiya/Canon/blank maker are sniffed, and only a CRW/ERF/MEF container makes them stale. An unread original leaves the opening scan unfinished. All intended.
- RENDER_CACHE_VERSION 105 -> 106 invalidates every format's render cache once, not only CRW/ERF/MEF. That is a one-time re-render cost beyond the issue, noted below.
- Restore (this commit): matrix-less estimated ERF/MEF copies within the derived rounding bound now match. Everything else gives the same result as d6.

## Checks
- Run at RUST_TEST_THREADS=2: cargo test -p lightcraft-engine --lib -- restore legacy dng (177 passed); cargo test -p lightcraft-raw -- wb (8 passed); cargo fmt --all --check (clean); cargo clippy -p lightcraft-engine --lib --tests -- -D warnings (clean); cargo check --target wasm32-unknown-unknown -p lightcraft-engine (clean).
- Not run: the full engine suite, cargo xtask ci, the raw crate's full suite, real ERF/MEF files (no corpus here).

## Follow-ups
- crates/engine/src/media/source.rs: RENDER_CACHE_VERSION bump re-renders every photo once, not only CRW/ERF/MEF (scenario: a NEF-only library re-renders after upgrade).
- crates/engine/src/import/job.rs restore_reference: the raw file's bytes now live while the reference DNG is written; before, they were dropped first. Peak memory during Restore of a large raw grows by the file size, within the work_gate weight of 6x input+DNG.
- From the review, unchanged: a change of the fit itself since an older copy was written still breaks exact Restore for every matrix-less raw (predates this PR).

## Replies
PRRT_kwDOU1ac_M7JK9GD: Fixed. When the current reference does not match, a CRW whose gains were estimated is also compared with a reference built without the gains. An ERF or MEF whose gains were estimated is compared with a reference built with the stored copy's own white balance. Real ERF and MEF files have no colour matrices, so their colour tags are fitted to those gains, which are read back rounded. For that reference only, a colour value the fit moves may differ by what one rounding step of the stored neutral can cause. The bound is derived for each photo from fits at the neutral moved by one step. Samples, every other tag, and the values the fit doesn't move must still match exactly. Recorded gains and other formats never take either way. Tests cover a grid of older estimates that don't round-trip, colour off by more than the bound, a changed tag, a changed sample and other formats.
REVIEW: Both findings and the nit of the d6 review are addressed: matrix-less ERF/MEF copies are accepted within a derived bound of one neutral rounding step, tested over a grid and at the worst case, and the second reference is built only after the first fails, without a second copy of the raw.

## PR body
Replace the d6 sentence with:
"Restore of an older Copy as DNG record still verifies a raw whose white balance this change estimates differently. A CRW without recorded gains is also compared with a reference built without the estimate. An ERF or MEF is compared with a reference built with the stored copy's own white balance; there, colour tags fitted to it may differ only by what the rounding of the stored neutral can cause. Samples and all other tags must still match exactly."

## PR title
Unchanged.
