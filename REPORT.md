# 5558-d10 (pull request #5558)

Branch claude/5558-d10: head 8b84fb4dcd7a65ed26f3ba9f1736d5b551fec653. Base claude/5558-d9 (a88a016cf). Two commits:
- 708b7a41e: merge of upstream main 03aa29a7b. Conflicts in raw convert.rs, smart.rs, media/source.rs, cmd/previews.rs and import/job/tests.rs, resolved keeping both sides: main's RX1RM3 balanced_with/finish(bytes, ..), main's measured Ages and smart whites, both sides' tests. RENDER_CACHE_VERSION 107 (main holds 106) with its history line. SOURCE_VERSION 4 (main took 3 for RX1RM3). The branch's sniff tests now stamp proxies at version 3. Engine tests::import ran green on this commit (333 passed).
- 8b84fb4dc: the fix, one commit, 16 files, +456 / -1241.

## Root cause
Symptoms: (a) an offline Canon/Epson/Mamiya original makes every opening scan the whole library (bot 1). (b) Restore refuses an old ERF/MEF copy whose estimate today's estimator declines (maintainer). (c) Per the d9 root-cause review, a CR2 or Kodak DCS with no gains still renders grey-green, and Restore refuses a matrix-less copy made before a look change, or a CRW copy made by this build after a later estimator change.
Chain of whys:
1. (c, first part) A raw with no as-shot white and no colour matrix develops at unit gains, so grey renders green. The branch fixed that only for a hand-kept list (convert.rs needs_estimate: Erf | Mef | Crw). The d9 review's probe showed needs_estimate=false for KodakDcs, Cr2, Raf and Nef with no gains. So the decision keyed on the container, not on the condition.
2. (a) Because the decision keyed on the container, smart-preview staleness had to know the container. The catalog keeps only the extension, so a `.raw` CRW/ERF/MEF had to be found by reading the original (Sniff, its maker list). An original that can't be read leaves its container unknown, so the folder marker was held back (smart_unread_scans) and every run scanned again. Each piece followed from step 1.
3. (b, c second part) Restore identified a copy by rebuilding it and comparing exactly, colour included. Derived colour (an estimate, or a fit without matrices) changes between versions, so each era and container got its own exception (written_without_estimate for CRW, older_estimate for ERF/MEF). Five rounds each added one more. The question Restore asks (probe_legacy_dng: "the DNG still contains the input's sensor samples") is about identity, not colour.
What the rounds had in common: each patched one container or one era of a decision that belongs to a property of the file (records a white? has matrices?). The fix puts each decision on that property, once.
Other symptoms of the same cause, now covered: a CR2 without usable ColorData, a Kodak DCS without its vendor IFD, any matrix-less raw without gains; Restore of any matrix-less raw's copy made before a LOOK_VERSION change; a copy written by this build after a later estimator change.

## What changed
1. crates/raw/src/convert.rs: needs_estimate(&RawImage) is the only rule: no gains, no neutral, no white xy, !has_matrix, a CFA mosaic with one sample per pixel. No format list. Header mode probes first and returns at once when no estimate is needed, so a file that records gains keeps the fast path and the same bytes as on main. The ERF/MEF special case in header mode and decode's format parameter are gone. A damaged sensor stream behind a readable header probes without an estimate, for every container.
   Containers that change against main: any mosaic raw with no recorded white and no matrix, e.g. CRW of the D30/G1/G6 kind, a CR2 without usable ColorData/WB, a Kodak DCS without its vendor IFD or with zero gains, a NEF/RAF/ARW/PEF/SRW whose maker note gives no gains, a DNG with neither matrix nor neutral (out of spec). ERF/MEF are estimated as before, now only when they also record no neutral or white xy (they record neither). The header probe of an ERF/MEF now unpacks the mosaic twice: once in probe_info, which craft-raw does for these, and once for the estimate (follow-up). A damaged ERF/MEF whose header reads now probes, as every other raw does, and the full decode still errors.
   decode_reduced: not changed. craft-raw reduces only DNG LinearRaw (3 samples a pixel), which is never estimated.
2. crates/raw/src/wb_estimate.rs (bot 2): as_shot_rgb falls back to grey world when the preview's size is empty, over the limit, overflows or is longer than its data. It never returns no gains.
3. Smart previews: the container sniff is removed, with Sniff, its maker list, smart_unread_scans, source_version_for and source_stale_below. cmd/previews.rs, media.rs and media/cache.rs are back to main. SOURCE_VERSION 4 rebuilds every raw's proxy once, through main's existing opening scan (on the background worker, never the window's thread). An offline original keeps its proxy (staleKept) and the folder is marked. Neither the catalog nor the proxy records "no recorded white": catalog as_shot_wb is temp/tint with a D65 fallback, the proxy has derived as_shot_temp/tint. So the exact set would need the originals, which is the read that caused (a). Cost: one rebuild of every raw proxy. For users on a release (proxies at 2) it is the same single rebuild main's RX1RM3 bump already causes, if both ship together.
4. Restore (crates/engine/src/import/job.rs legacy_dng_matches), one rule. The stored file's header is probed first and must be a DNG. If the raw records no white (estimated, or none at all, including when today's estimator declines), the reference is built at the copy's AsShotNeutral, or with none if the copy has none. "fitted" = no colour matrix of its own and none measured for its model (spectral::find). camera_preview::with_derived_colour_of then takes from the copy, when well formed: the neutral (if the white is derived) and, if fitted, the colour matrix, forward matrix, baseline exposure, hue/sat table and tone curve. A table or curve may be present or absent, since an older fit may have given one or not. All else is compared exactly: samples, geometry, levels, CFA, linearisation, recorded white, own or measured matrices, illuminant, calibration, analog balance, sharpness. This replaces written_without_estimate, older_estimate, older_estimate_matches, restore_reference and the format lists. One reference is built instead of up to two. The camera JPEG is fitted once, and a non-DNG stored file is refused before any fit (the d9 review's nit). Peak memory: the raw and its bytes are dropped before the reference is decoded.
   Measured-matrix models (e.g. the downsized Sony ARWs) stay exact as on main: their matrices are this app's data, and main's test restore_verifies_both_sony_dng_generations_and_rejects_changed_colour keeps refusing a changed baseline exposure.
5. docs/camera-preview-colour.md: the rule, the one rebuild, and the Restore rule.

## Neighbour list
- RawImage white decision: decode (Full and Header): changed. decode_reduced: not affected (LinearRaw only). probe_info / probe: changed via Header mode. Every container: changed (no list).
- RX1RM3 YCbCr finish (main): not affected (cpp 3, never estimated). finish runs after the estimate as before.
- Catalog as_shot_wb: covered by main's learn_as_shot_wb on the next decode (media/session.rs:1001). Render cache: 107 at the merge.
- Smart previews: one rebuild through refresh_stale (background worker). Build Smart Previews: same Ages as main. Offline original: kept and marked (test). Proxies from a newer build: main's from_newer_build is unchanged.
- CPU/GPU/web worker: the raw crate is shared, with no wasm-specific path (wasm check below).
- Restore callers: probe_legacy_dng only, on the cancellable verification thread. Copy as DNG reuse (find_same_dng) and Redo (check_dng_redo) call same_dng_image directly: not affected.
- Restore failure part way: a non-DNG, a failed write or decode, or a malformed neutral/table gives "no match". Nothing is written.
- Copy as DNG writer, HDR/pano merge (merge/output.rs wb_estimated: false), DCP applied_to: not changed by this commit.
- CLI/MCP/control channel: they decode through the same raw crate.

## Tests (fail without the change)
- raw vendor_robust::every_container_without_a_recorded_white_or_a_matrix_gets_an_estimate: fails with the old format list ("only CRWs were estimated: [Crw]").
- raw tests::an_estimate_needs_no_recorded_white_no_colour_matrix_and_a_mosaic: fails with the format list (NEF/CR2/DNG) and without the matrix check.
- raw wb_estimate::tests::a_preview_of_no_usable_size_falls_back_to_grey_world: fails on d9's `return None`, and when only an empty size gets grey world.
- engine tests::import::an_offline_original_does_not_make_every_opening_scan_for_a_raw_decode_change: opens twice (a second Session on the same library). It fails when the marker is held back while an original is offline (d9's behaviour, tried as a variant: "the folder is checked although an original was offline").
- engine import::job::tests::restore_takes_the_white_of_a_copy_of_a_raw_that_records_none: CRW, ERF, MEF, NEF and CR2 with matrices. Accepted: the current copy, an older estimate, a copy written without one, today's estimator declining, unit gains. Refused: recorded gains with another white or none; a changed illuminant, colour matrix, baseline exposure, malformed neutral, or samples.
- engine import::job::tests::restore_takes_the_fitted_colour_of_a_copy_of_a_raw_without_matrices: ERF, MEF and CRW with a camera JPEG. Accepted: 12 older estimates and none, with today's estimator declining, and copies with another exposure or no table/curve. Refused: samples, another picture, crop, black, orientation, sharpness, illuminant, added AnalogBalance/CameraCalibration, malformed neutral. Recorded gains: another white refused, another fit accepted.
- engine camera_preview::tests::the_derived_colour_list_holds_every_field_dng_colour_derives: the field list, both flags, refusals and accepted absences.
Half-right variants tried (temporary, reverted):
- format list kept: 2 raw tests fail.
- matrix check left out: unit test fails.
- grey world only for an empty preview: wb test fails.
- white derived only when estimated (not when absent): both restore tests fail ("today's estimator declines").
- table/curve presence still required: list test and fitted restore test fail.
- neutral taken also for a recorded white: both restore tests fail ("recorded gains, another white").
- marker held back on an offline original: offline test fails.
Not tried: dropping the measured-matrix exception. By reading, it would make main's Sony test accept a changed baseline exposure.

## Diff read as a new change
- Rule added: estimate iff no white and no matrix. Ordinary cases now treated differently: a raw with gains is unchanged. ERF/MEF with a recorded neutral (none exist) are no longer estimated. A damaged ERF/MEF now probes from its header.
- Rule added: derived colour taken from the copy. Inputs whose result differs from main: copies of raws without a recorded white (accepted at the copy's white); copies of matrix-less, unmeasured raws with another fit (accepted). Everything else is as main.
- SOURCE_VERSION 4: every raw proxy rebuilds once (main: once for 3).

## Checks
Run (RUST_TEST_THREADS=2):
- cargo test -p lightcraft-raw (lib 140, it 140, others): all pass.
- cargo test -p lightcraft-engine --lib -- import::job dng smart previews camera_preview white_balance wb restore legacy offline, on the final head: 592 passed, 1 ignored. (An earlier run found 2 mistakes in my own new tests; fixed.)
- On the merge commit: engine tests::import, 333 passed.
- cargo fmt --all: clean.
- cargo clippy -p lightcraft-raw -p lightcraft-engine --all-targets -- -D warnings: clean (after a mem::take fix in my new test).
- cargo xtask layers: OK, 35 crates.
- cargo xtask parity: OK.
- cargo check --target wasm32-unknown-unknown -p lightcraft-engine -p lightcraft-raw: builds. The one warning, an unused import in face_download.rs, is also on main.
Not run: cargo xtask ci (full), the full engine suite (memory), real CRW/ERF/MEF/CR2/DCS files (no corpus).

## Follow-ups
- craft-raw probe_info unpacks an ERF/MEF mosaic and drops it, so a header probe that needs the estimate unpacks twice. Fix: let probe_info hand back what it unpacked (craft-libs).
- Restore of a measured-matrix model (spectral) with a camera JPEG look copied before a LOOK_VERSION change is still refused (as on main). Its look fields could be taken as fitted while the measured matrices stay exact.
- Smart previews record no "recorded white" fact. A future decode change of only such raws could be targeted if proxies stored wb_estimated.

## Thread lines
- PRRT_kwDOU1ac_M7JQU0E: Fixed by removing the cause. The container sniff and the per-run unread list are gone: the decode change now depends on what the file records, not on its container, so staleness no longer needs the original. Every raw proxy is rebuilt once by the existing opening scan, an offline original keeps its proxy, and the folder is marked. A test opens the library twice with an original offline and the second opening does not scan.
- PRRT_kwDOU1ac_M7JQU0G: RENDER_CACHE_VERSION is 107 after merging main (main holds 106), with its history line.
- PRRT_kwDOU1ac_M7JQU0I: Fixed: a preview of no usable size (empty, over the limit, overflowing, shorter than its data) falls back to grey world. Test a_preview_of_no_usable_size_falls_back_to_grey_world.
- PRRT_kwDOU1ac_M7JQU0L: The body now says grey world is the fallback for every scene with too few neutral cells, strongly coloured ones too, and why.
- PRRT_kwDOU1ac_M7JQU0M: The helper and its allow are gone with the sniff tests.
- PRRT_kwDOU1ac_M7JQU0N: Moot: the container probe is removed, so nothing moves to craft-libs.
- PRRT_kwDOU1ac_M7JQY8S: Fixed with one rule, as suggested. Eligibility comes from the absence of a recorded white in the original, not the format or the estimator: the reference is built at the stored DNG's own valid neutral (or none). Without colour matrices the fitted colour is taken from the copy too. Everything else is compared exactly. Tests cover a copy whose estimate today's estimator declines, for ERF, MEF and CRW and for raws with matrices.
- PRRT_kwDOU1ac_M7JQY8V: 107 at integration, as above.

REVIEW line: d10 merges main (render cache 107, smart source version 4) and redesigns the change around two properties of the file instead of containers. A raw that records no white and has no colour matrix is estimated, in any container. Every raw's smart preview is rebuilt once without reading originals to tell containers. Restore takes only derived colour from the copy and compares everything else exactly. It removes three times what it adds.

## PR title
Estimate the white balance of raws that record none

## PR body (full, final state)
Fixes #1273

A raw that records no as-shot white balance (no gains, neutral or white point) and has no colour matrix developed at unit gains, which renders grey as green. A look fitted to the camera JPEG keeps that cast. This happened for CRWs of several early Canon bodies (D30, G1, G6) and can happen for any container whose maker data gives no white: a CR2 without usable colour data, a Kodak DCS without its vendor directory, and others.

What changes
- The raw crate decides once, from the decoded header, whether a white balance must be estimated: no recorded white and no colour matrix, for a colour mosaic, whatever the container. A file that records a white keeps the fast header path and decodes exactly as before. Estimates are marked (ColorData::wb_estimated), from the header probe as from the full decode.
- The estimate measures green/red and green/blue in mosaic cells whose preview pixels are all neutral and unclipped, binned on a grid common to the preview and the mosaic, with the active-area black level. A grey, toned, or grey-with-an-accent preview (99 % of pixels share one chroma) gives no references. With fewer than 64 usable cells, or a preview of no usable size, grey world is used, also for strongly coloured scenes. No gains would leave the green cast, which the fitted look does not remove. Grey world is exact when a scene's colours balance out and off when one hue dominates.
- A raw whose header reads but whose samples are damaged still probes, without an estimate; the full decode reports the damage.
- Smart previews: every raw's proxy is rebuilt once by the opening scan (source version 4), since which raws record no white takes the original to tell. An offline original keeps its proxy and does not hold the scan back. Thumbnails re-render once (render cache 107).
- Restore of an older Copy as DNG record checks that the DNG holds the original's samples and what the original records, exactly. Colour this app derives is taken from the copy: the white of a raw that records none (an older estimate, none, or one today's estimator declines), and for a raw without colour matrices (its own or measured) the matrices, exposure and look fitted to it. Everything else must match exactly, and a copy with other samples or another recorded white is refused.

Tests
Synthetic fixtures only: vendor raws of every container without a white, the estimator on neutral, striped, saturated, grey and odd-origin frames, a preview of no usable size, a CRW with a damaged sensor stream, the smart-preview rebuild with an original offline across two openings, and Restore of copies at other estimates, with none, with another fit, and with changed samples or tags.
