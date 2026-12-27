# 5558-d11 (pull request #5558)

Branch claude/5558-d11: head 3c7a07be631fd5596ea8af2324e586fe2617d94e. Base claude/5558-d10 8b84fb4dcd7a65ed26f3ba9f1736d5b551fec653 (merge base with upstream main 03aa29a7b). No merge of main.
Commits: 9fb1d198b (the fix) and 3c7a07be6 (the white-aware lookup made the only one reachable outside tests). The section asked for ONE commit; the first was already pushed when the second change came out of the half-right tests, and force-push is not allowed, so there are two. Squash them on merge.
Decode side (needs_estimate's rule, the estimator, Restore, smart previews) is kept as in d10, apart from the three-colour nit.

## Root cause
Finding 1 symptom: a camera profile calibrated on main for a body that records no white (G6/D30 CRW, CR2 without ColorData, ERF/MEF) is applied after this change to input balanced differently, so every photo of the model is corrected twice.
Chain of whys:
1. The look takes the profile's colour as `p.matrix() * transform.matrix^-1` at today's gains (camera_preview/look_fit.rs:39). The matrix maps camera RGB balanced at the gains the calibrating decode gave (proxy.rs:677 calibrates at camera_transform(raw, as_shot_white_xy(raw))).
2. The decode's gains for these bodies change with this PR (convert.rs: estimate instead of unit gains; ERF/MEF: another estimator than main's).
3. Nothing could notice, because the profile is found by model alone (camera_profiles::get(model)) and the file records nothing about its gains. The one decision that makes the fault possible: "a model's decode balances its files in one fixed way", built into the profile's identity (model only) and into its format (no field). Next "why" leaves this code (the format's design), so this is the cause.
Other symptoms of the same cause, reported or not, all removed by the fix:
- A pool mixing files that record a white and files that don't (a model whose CR2s sometimes lack usable ColorData) pooled pairs from two spaces into one matrix (Pool keyed by model).
- A profile calibrated by this build would be applied again after any later change of the estimator.
- Main's ERF/MEF profiles, fitted at main's estimate, applied at this one.
- A file of a model whose profile was fitted on estimated files, but which itself records a white, got that profile.
What the rounds had in common: each round found one more stored or derived thing that silently depended on the decode's white (smart previews, Restore, render cache, now profiles). The common fault is data derived from the decoded white without a record of which white. This round makes it impossible for the long-lived, user-made kind: the profile records its basis, the basis is part of the lookup, and the lookup by model alone is no longer reachable from production code (cfg(test) only; a production call does not compile, tried). The remaining implicit cases are user edits stored as offsets (finding 2), decided as no migration.
Simpler design considered: a yes/no "estimated" field. Old files have no field either way, so for them yes/no is enough (absent means "before the field"); it is not enough for the next estimator change, so the estimate's version is recorded too (WB_ESTIMATE_VERSION). No second mechanism: the lookup only gains a comparison.

## Every stored thing whose numbers depend on the decode's gains
- User-calibrated camera profiles: marked. Field `white` (recorded / unbalanced / estimated with version). A raw on another basis does not use it, falls back as for a model without a profile (per-file fit, or measured colour), and a warning (once per process, model and white) says to run calibrate again. The app has no surface that shows the pooled profile in use and there is no inspect command for it, so the warning goes to stderr as the existing "ignoring camera profile" warnings do; calibrate prints the basis of each profile it writes.
- Old profile files without the field: assumed "recorded". Right for every body that records a white: it was balanced at that white then as now, same file, same numbers, so the profile works byte for byte (test over all 13 built-in profiles, all such bodies; the D60 CRW records ColorBalance multipliers). For a body that records none: main balanced it at no gains (CRW, CR2, DCS...) or at main's estimate (ERF, MEF); today's decode estimates with this estimator, which differs from both, so "recorded" correctly does not match and the profile is not used. Assuming "unbalanced" instead would wrongly keep main's ERF/MEF profiles and wrongly drop nothing; tested as a half-right variant (fails).
- Built-in profiles (assets/camera-profiles): still right, all recorded bodies.
- Measured camera looks (camera_looks, X-T4 only) and measured spectral/chart matrices: still right, all bodies record a white (measured_colour is also gated on that).
- Imported DCP profiles: still right; their matrices are camera-referenced with their own illuminants, applied at the raw's as-shot white.
- Relative white-balance edits, presets and synced settings with relative Temp/Tint, and stored Auto results on the relative scale: not rebuilt; they shift once (finding 2, no migration). Choosing As Shot or Auto again gives the new value.
- Catalog as_shot_wb: not affected for these photos. Correction of d10's claim: learn_as_shot_wb records only for raws edited in Kelvin (media/session.rs:1001-1017); the affected matrix-less raws without presets are on the relative scale and learn nothing. It is not what "covers" them.
- Measured film negatives (NegativeMeasurement, scan values after the decode's white): not rebuilt; documented, Measure again takes the new white. Raw negative scans from a matrix-less body without a recorded white are rare.
- Smart previews: rebuilt once (SOURCE_VERSION 4, d10). Render cache / thumbnails: rebuilt (107). Fitted looks inside smart previews: rebuilt with them.
- Copy as DNG files and HDR/pano merges written before: the files stay as written. Restore takes the copy's derived colour (d10). By reading, Copy as DNG reuse compares exactly (same_dng_image), so an older copy of an affected raw is not reused and a new copy is written.
- Exported files: stay as written; a new export renders with the new white.

## Finding 2 (decided: no migration)
Stated in docs/camera-preview-colour.md and the PR body. A small, certain way to keep the rendered white, not built: when a decode first marks wb_estimated for a photo whose stored white is relative and not As Shot, rewrite its Temp/Tint offset so that old offset over the old as-shot equals the new offset over the estimate. It is certain only where the old as-shot is known exactly: unit gains, i.e. bodies main did not estimate. For ERF/MEF main's estimate is not stored anywhere, so it would need main's estimator; and the rewrite would have to happen on a background decode as a catalog write that is not an undo step, like learn_as_shot_wb.

## Nits
- needs_estimate now requires a three-colour mosaic: every pattern entry below 3 and each of red, green and blue present (X-Trans still qualifies). Test cases: a four-colour mosaic and one without blue are not estimated, X-Trans is.
- Header probe: settled. New lightcraft_raw::probe_layout reads the headers without the estimate. Callers that need only size or orientation use it: sidecar file_orientation (re-read, Synchronize Folder) and merge plan PhotoSize::from_header (merge.rs:246/311). The import probe (files/probe.rs) keeps probe_info, since it stores the as-shot white; Restore's probe of the DNG copy keeps it too (a DNG copy records a neutral, so it doesn't estimate anyway).

## Neighbour list
- camera_profiles::get (by model): changed, test-only. for_raw: the production lookup. Callers: look_fit::fit_preview (the only production use, by grep): changed. CLI calibrate: prints the basis. Pool: keyed by model and white; fit takes the white with most photos, names the others. Pool::files: the count on that white.
- Profile file format: one new field with a default; VERSION stays 1. CameraProfile does not deny unknown fields, so an older build reading a new file ignores `white` and applies the profile as it always did.
- Render cache: profiles_key hashes the profile files, unchanged; a skipped profile changes renders, covered by RENDER_CACHE_VERSION 107 from d10 (nothing has shipped between).
- Smart previews: rebuilt by d10's bump; a proxy built later follows the same for_raw.
- CPU/GPU/web: the lookup runs where the look is fitted (shared engine code); wasm check below. No profile folder on the web, built-ins only, all recorded.
- probe_layout: sidecar orientation, merge plan sizes: changed. Import probe, Restore: not changed (need colour). decode / decode_reduced: not changed.
- CLI/MCP/control channel: decode and fit through the same engine code.
- Failure part way: a malformed `white` value makes the file fail to parse, as any damaged profile, ignored with a warning (test).

## Tests (fail without the change)
New tests use the new API, so they do not compile without the change. Half-right variants tried (temporary, reverted):
- engine camera_profiles::tests::a_profile_holds_only_for_raws_balanced_at_its_white: profile calibrated at unit gains not used for an estimated raw, with the note; old file without the field: fits a recorded raw, not an estimated or unbalanced one; new file round-trips with the field; bad value refused. Fails with: version ignored (yes/no field); old files assumed unbalanced.
- engine camera_profiles::tests::the_lookup_leaves_out_a_profile_balanced_at_another_white: every built-in profile is "recorded" and identical with the field added; for_raw returns the built-in ILCE-7M4 profile for a recorded raw and none for estimated or unbalanced ones. Fails with old files assumed unbalanced.
- engine camera_profiles::tests::a_pool_fits_one_white_per_model: two pools merged, the majority white fitted, the other named; flipped counts flip the choice. Fails when the first white is taken instead of the majority.
- Variant "look fitted with the model-only lookup": refused at compile time in a production build (cargo check: E0425, get not found).
- engine camera_preview::tests (the synthetic NEF calibrate test): now checks that its no-white NEF is calibrated at the estimate and the profile fits it.
- raw tests::an_estimate_needs_no_recorded_white_no_colour_matrix_and_a_mosaic: fails without the "all three colours" part and without the "below 3" part (each tried alone).
- raw vendor_robust::every_container_without_a_recorded_white_or_a_matrix_gets_an_estimate: the layout probe equals the header probe without the estimate; fails when the layout probe estimates ("Crw: the layout probe").

## Regression pass (inputs whose result differs from d10)
- A raw that records its white: the same profile, same bytes. A raw at an estimate or no white with a profile from before: no profile, warning (intended). A raw of a model whose profile was fitted on another basis (a CR2 that records white, profile from CR2s that don't): no profile (intended, different space).
- A raw whose estimate failed (unbalanced) with an old profile: no profile. On main such a file used a profile fitted at unit gains; dropping it is the conservative side, and the warning says to calibrate again.
- needs_estimate: a four-colour or colour-missing mosaic with no white and no matrix (out-of-spec DNG only) is no longer estimated.
- probe_layout: orientation and size are the same as probe_info's (test); only the white is left out.
- calibrate: output names the basis; a model's minority-basis photos are named and left out.
Outside reader's pass: commit messages and docs name no other products; the warning text tells the user what to run. The new docs paragraphs say what changes once and how to get the new value.

## Checks
Run (RUST_TEST_THREADS=2):
- cargo test -p lightcraft-raw: lib 140, it 140, dcp_corpus 4, sr2_heap 1: pass (first commit; second commit touched only the engine).
- cargo test -p lightcraft-engine --lib -- camera_profiles camera_preview calibrate wb dng smart import merge::plan orientation sidecar, on the final head: 1250 passed, 2 ignored.
- cargo test -p lightcraft-cli --test it calibrate: 1 passed.
- cargo fmt --all -- --check: clean.
- cargo clippy -p lightcraft-raw -p lightcraft-engine -p lightcraft-cli --all-targets -- -D warnings: clean.
- cargo check --target wasm32-unknown-unknown -p lightcraft-engine -p lightcraft-raw: builds; one warning, an unused import in face_download.rs:16, also on main.
Not run: cargo xtask ci (full), the full engine and ui-egui suites (memory), real CRW/ERF/MEF/CR2/DCS files and real user profiles (no corpus here).

## Follow-ups
- Relative white-balance offsets could be kept for bodies main balanced at unit gains (see finding 2); not built by decision.
- The stale-profile warning goes to stderr only; if the app ever shows which camera profile a photo uses, it should show this too.
- Smart previews record no basis; a future change of only estimated raws could be targeted if proxies stored it (d10 follow-up).
- craft-raw probe_info unpacks an ERF/MEF mosaic and drops it, so probe_info of such a file unpacks twice (d10 follow-up); probe_layout avoids it for size/orientation callers.

## Thread lines
- PRRT_kwDOU1ac_M7JQU0E: Fixed in d10 by removing the container sniff; unchanged here.
- PRRT_kwDOU1ac_M7JQU0G: RENDER_CACHE_VERSION 107 (d10); unchanged.
- PRRT_kwDOU1ac_M7JQU0I: Fixed in d10 (grey world for a preview of no usable size); unchanged.
- PRRT_kwDOU1ac_M7JQU0L: The body says grey world is the fallback for strongly coloured scenes too; unchanged.
- PRRT_kwDOU1ac_M7JQU0M: The helper went with the sniff tests in d10.
- PRRT_kwDOU1ac_M7JQU0N: Moot since d10: no container probe.
- PRRT_kwDOU1ac_M7JQY8S: Fixed in d10 with one rule from the absence of a recorded white; unchanged.
- PRRT_kwDOU1ac_M7JQY8V: 107 at integration; unchanged.
REVIEW: A camera profile made by calibrate now records the white its photos were balanced at, and a raw balanced at another white doesn't use it and is told to calibrate again; older profile files count as calibrated at the recorded white, which keeps every body that records one unchanged. Relative white-balance edits of raws that record no white shift once, by decision, as the docs and body now say. The estimate needs a three-colour mosaic, and size and orientation callers read the headers without it.

## PR title
Estimate the white balance of raws that record none

## PR body (full, final state)
Fixes #1273

A raw that records no as-shot white balance (no gains, neutral or white point) and has no colour matrix developed at unit gains, which renders grey as green. A look fitted to the camera JPEG keeps that cast. This happened for CRWs of several early Canon bodies (D30, G1, G6) and can happen for any container whose maker data gives no white: a CR2 without usable colour data, a Kodak DCS without its vendor directory, and others.

What changes
- The raw crate decides once, from the decoded header, whether a white balance must be estimated: no recorded white and no colour matrix, for a red, green and blue mosaic, whatever the container. A file that records a white keeps the fast header path and decodes exactly as before. Estimates are marked (ColorData::wb_estimated), from the header probe as from the full decode.
- The estimate measures green/red and green/blue in mosaic cells whose preview pixels are all neutral and unclipped, binned on a grid common to the preview and the mosaic, with the active-area black level. A grey, toned, or grey-with-an-accent preview (99 % of pixels share one chroma) gives no references. With fewer than 64 usable cells, or a preview of no usable size, grey world is used, also for strongly coloured scenes. No gains would leave the green cast, which the fitted look does not remove. Grey world is exact when a scene's colours balance out and off when one hue dominates.
- A raw whose header reads but whose samples are damaged still probes, without an estimate; the full decode reports the damage. A new layout probe reads the headers without the estimate, for callers that need only size or orientation (orientation re-read and Synchronize Folder, merge planning).
- Camera profiles made by `lightcraft-cli calibrate` record the white their photos were balanced at (recorded, estimated, or none). A raw balanced at another white does not use the profile: its look is fitted as for a model without one, and a warning says to calibrate the model again. Profile files from before count as calibrated at the recorded white, so every body that records its white (all built-in profiles) is unchanged. A profile calibrated for a body that records none (balanced then at no gains, or for ERF and MEF at an earlier estimate) is no longer used until the model is calibrated again. calibrate fits a model on the white most of its photos have and names the ones it leaves out.
- Smart previews: every raw's proxy is rebuilt once by the opening scan (source version 4), since which raws record no white takes the original to tell. An offline original keeps its proxy and does not hold the scan back. Thumbnails re-render once (render cache 107).
- Restore of an older Copy as DNG record checks that the DNG holds the original's samples and what the original records, exactly. Colour this app derives is taken from the copy: the white of a raw that records none (an older estimate, none, or one today's estimator declines), and for a raw without colour matrices (its own or measured) the matrices, exposure and look fitted to it. Everything else must match exactly, and a copy with other samples or another recorded white is refused.

Known one-time change
- For a raw that records no white, As Shot is now the estimate. A white balance edit saved before as an offset from As Shot (Temp and Tint of a raw without colour matrices or white-balance presets) keeps its offset from the new As Shot, so such a photo's white changes once. Edits are not rewritten. A film negative measured on such a raw keeps its measurement until it is measured again.

Tests
Synthetic fixtures only: vendor raws of every container without a white, the layout probe against the header probe, the estimator on neutral, striped, saturated, grey and odd-origin frames, a preview of no usable size, four-colour and incomplete mosaics, a CRW with a damaged sensor stream, the smart-preview rebuild with an original offline across two openings, Restore of copies at other estimates, with none, with another fit, and with changed samples or tags, and camera profiles calibrated at unit gains, at an estimate and before the field, against raws balanced each way, including pools that mix them.
