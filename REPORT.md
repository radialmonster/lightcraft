# 5558-d8 (pull request #5558, thread PRRT_kwDOU1ac_M7JK9GD)

Branch claude/5558-d8: head 9f65cd4d3, base 501920819 (claude/5558-d7; no merge of main; PR merge base 2c204b43b). One commit.

## Root cause
A matrix-less ERF or MEF gets colour tags fitted to its white balance. That white balance is this app's own estimate from the preview, and the raw doesn't record it. An older copy written with an earlier estimate stores the estimate only as a rounded AsShotNeutral. Its fitted tags (matrices, baseline exposure, f32 hue/sat table, tone curve) can't be rebuilt to the last digit from that, and the d7 bound failed on f32 tables and on the fit's non-linearity. Deeper: there is nothing in the raw to check that colour against. So, as decided, it is no longer compared.

## What changed
- crates/engine/src/camera_preview/colour.rs: with_white_balance_colour_of(ours, theirs), beside dng_colour. It names the fields dng_colour computes from the white balance, by provenance: colour and forward matrices, AsShotNeutral, baseline exposure, ProfileHueSatMap, ProfileToneCurve. It destructures every ColorData and ProfileLook field, so a new field fails to compile until someone puts it on one side. It returns ours with those fields taken from theirs. It returns None unless theirs are well formed: present where ours has them (tables and curves of the same size), finite, and a neutral in (0, 1] with one channel at exactly 1.
- crates/engine/src/import/job.rs:
  - older_estimate_matches no longer probes or uses a tolerance. The reference is built at the gains read back from the copy's neutral. With the file's own matrices it must match exactly, as before. Without them the copy's white-balance fields replace the reference's, and same_dng_image then compares everything else exactly: samples, geometry, crop, orientation, levels, CFA, linearisation, illuminant, baseline sharpness and the other tags.
  - The presence pattern comes from the copy this app makes at the copy's own white balance, not from the current copy. At a far-off older estimate the fit keeps no hue/sat table, and comparing with the current copy refused such genuine copies (found in testing).
  - within_rounding and NEUTRAL_STEP are removed.
- CRW keeps its exact rule. Its second reference is fitted again without gains, and nothing is read back from the copy, so it reproduces bit for bit and still verifies the colour. The swap would be simpler but less safe. A matrix-less CRW with a camera JPEG and a look restores this way (tested).
- Memory nit: the raw file's bytes are dropped before the first reference is written unless a second reference needs them. That second reference is only for an estimated CRW, or an estimated ERF/MEF without matrices. The raw is dropped before the first reference is decoded unless a second reference follows. An estimated ERF/MEF with matrices no longer keeps the bytes.
- What the restored record holds: the record is put back on the stored DNG. Its colour is the copy's own (the older estimate's tags), not this build's estimate. Such a photo looks as its DNG says. Nothing is written to the copy.
- MEF note: MEF is not in file_local_look, so an MEF copy never has a hue/sat table or tone curve. A table on an MEF copy is refused.

## Neighbour list
- probe_legacy_dng -> legacy_dng_matches: changed (only caller of the second references).
- restore_reference: split into reference_colour + write, so the bytes can be dropped before writing. Unchanged behaviour. The Sony downsized ARW test still uses it.
- dng_colour / starting_colour_tags / with_starting_colour: used, not changed. Copy as DNG and Export as DNG write the same tags as before.
- with_white_balance_colour_of: new, used only by Restore.
- Copy as DNG reuse (find_same_dng) and Redo (check_dng_redo): not affected, because they call same_dng_image directly.
- ERF/MEF with file matrices: covered, still exact.
- CRW without estimate: covered, still exact. Now also tested with a camera JPEG.
- Recorded gains and all other formats: not affected, because no second reference is built. Tested: recorded gains refuse every older copy and colour off by 1e-4.
- Catalog, caches, smart previews, CPU/GPU, web worker, CLI/MCP/control channel: not affected. Restore of a record runs only through probe_legacy_dng. The wasm build compiles.
- Failure part way: any failed decode, fit or write gives "no match", as before. Nothing is written to the copy or the catalog by the check.
- Undo/redo and switching photos: not affected (a read-only probe during import preparation).

## Tests
- New camera_preview::tests::the_white_balance_colour_list_holds_every_field_dng_colour_derives_from_it. dng_colour at two white balances (other transform, look and declared white) differs in every listed field, and taking the list from the second gives the second exactly, both ways. Fields not on the list stay ours. It also checks refusal of a malformed neutral (none at 1, above 1, 0, NaN, missing), a missing or extra matrix or table, a non-finite value, and a table or curve of another size.
- New import::job::tests::restore_takes_the_colour_of_older_matrixless_erf_and_mef_copies_with_a_camera_jpeg. The source carries a camera JPEG of a coloured patch scene, so an ERF copy has a hue/sat table and a tone curve. The grid is 12 older gains (R 1.45..2.56, B 0.95..1.77) per format. Every genuine copy restores, including the farthest gains, where the fit kept no table. Refused:
  - one changed sample
  - another picture of the same camera
  - another crop
  - another black level
  - another orientation
  - another baseline sharpness
  - another illuminant
  - a neutral with no channel at 1, or above 1
  - a missing table or tone curve (ERF), or a tone curve the app doesn't write (MEF)
  Recorded gains: the current copy matches, and all 12 older copies and colour off by 1e-4 are refused.
- New import::job::tests::restore_verifies_older_matrixless_crw_copies_with_a_camera_jpeg_exactly. A copy written before the estimate restores for 12 current estimates. Colour off, a missing table, the black level and a sample are refused.
- d6 test adapted: its "changed tag" is now the illuminant (the baseline exposure is a white-balance field now). Added: with the file's matrices, a changed colour matrix is refused. The d7 grid test without a camera JPEG is replaced by the ERF/MEF test above.
- Fails without the change: with d7's job.rs the new ERF test fails ("Erf [1.45, 1.0, 0.95]: copy written with an older estimate").
- Half-right versions tried (each fails at least one test):
  - presence taken from the current copy ("Erf [1.82, 1.0, 0.95]")
  - neutral without "one channel at 1"
  - neutral without the bound at 1 ("Mef ... a neutral above 1" and the list test)
  - tone curve not taken
  - baseline exposure not taken
  - copy colour also taken with file matrices ("changed colour matrix")
  - table presence not compared
  - tone-curve presence not compared
  The byte-dropping nit has no test (memory timing), and I checked it by reading.

## Regression pass (whole PR diff vs main, merge base 2c204b43b; inputs whose result differs)
- Unchanged from the d7 report: CRW estimate in header mode; ERF/MEF estimated only without recorded neutral or white; new estimate values; wb_estimated serde default; smart-preview source version 3 for CRW/ERF/MEF; RENDER_CACHE_VERSION 106 (one re-render of every format).
- Restore, this commit:
  - An estimated matrix-less ERF/MEF copy whose non-white-balance content is exact now restores whatever its colour values. That includes a copy whose colour tags another tool changed while leaving the samples and every other tag alone. This is the decided trade-off.
  - Refused as before: a malformed neutral, a table or curve presence other than this app writes at that white balance, or other table and curve sizes. Table size 5x72x5 and 257+1 curve points are unchanged since the camera_preview split (2026-10-26), so older copies of this app have them.
  - ERF/MEF with matrices, CRW, recorded gains and other formats: same results as d7 and main.
- Memory: every format other than estimated CRW and matrix-less estimated ERF/MEF again drops the file bytes before writing the reference, as main does. Those two keep one decoded raw and the bytes until the second reference, as d7 did.

## Checks
Run (RUST_TEST_THREADS=2):
- cargo test -p lightcraft-engine --lib -- restore legacy dng camera_preview: 331 passed, 1 ignored.
- cargo test -p lightcraft-raw -- wb: 8 passed.
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft-engine --lib --tests -- -D warnings: clean.
- cargo check --target wasm32-unknown-unknown -p lightcraft-engine: clean. Its one warning, an unused import, is in face_download.rs, which this PR doesn't touch.
- The variant runs above.

Not run: the full engine suite, cargo xtask ci, the raw crate's full suite, real ERF/MEF/CRW files (no corpus here).

## Follow-ups
- From d7, unchanged: RENDER_CACHE_VERSION bump re-renders every format once. A change of the fit itself since an older copy was written still breaks exact Restore for raws with recorded gains and no matrices (predates this PR).
- crates/engine/src/face_download.rs:16: an unused import warning on wasm32 (not this PR).

## Reply PRRT_kwDOU1ac_M7JK9GD
Fixed. An ERF or MEF whose white balance this app estimates (the raw doesn't record one) is now checked by everything except the colour that estimate produces. The copy is accepted when its samples, geometry, levels, CFA, linearisation and every tag that doesn't come from the white balance match this raw's copy exactly. The tags that do come from it are the colour and forward matrices, AsShotNeutral, baseline exposure, hue/saturation table and tone curve, and they are named in one place beside the code that writes them. Those are taken as the copy has them when well formed and present where this app writes them. Their values can't be checked: the older estimate isn't recorded anywhere, and the copy keeps only a rounded neutral. The restored photo shows the copy's own colour, as its DNG says, and nothing is written to it. With the file's own colour matrices, recorded gains and a CRW copy written without an estimate, the comparison stays exact. Tests use sources with a camera JPEG over a grid of older estimates and refuse a changed sample, another picture, crop, black level, orientation, baseline sharpness, a malformed neutral and a missing table.

## REVIEW line (d6 to d8)
d6 to d8 address the reviews. Older CRW copies are verified exactly against a reference without the estimate. Older ERF/MEF copies are verified exactly when the raw has its own matrices. Without matrices, every non-colour part of the copy is verified exactly and its estimate-derived colour is taken as its own, with a single list of those fields guarded by a test. Tests now use sources with a camera JPEG, and the raw's bytes are dropped early wherever no second reference follows.

## PR body (replace the d6/d7 sentence)
"Restore of an older Copy as DNG record still verifies a raw whose white balance this change estimates differently. A CRW without recorded gains is also compared, exactly, with a reference built without the estimate. For an ERF or MEF the colour of the copy is not compared, because it was fitted to an older estimate that the raw doesn't record and that can't be rebuilt from the copy's rounded neutral. Its samples, geometry, levels and every tag that doesn't come from the white balance must match exactly, and its colour tags must be well formed. The restored photo keeps the copy's own colour."

## PR title
Unchanged.
