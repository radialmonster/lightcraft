Reviewed: 9f65cd4d3e187bb544966c183f52ca740f2de500
Verdict: NOT CLEAN

Review of pull request #5558 as a whole at claude/5558-d8 against merge base 2c204b43b. The newest commit (9f65cd4d3: the colour of an older matrix-less ERF/MEF copy is taken as its own) was read most closely and probed. One low finding (a test that proves less than the report says); the code itself behaved correctly in every probe.

Neighbour list (mine, made first)
- Restore of hash-only Copy as DNG records: probe_legacy_dng (input hash check, work gate) -> legacy_dng_matches -> first reference (reference_colour + write_dng) -> second reference: CRW without the estimate, or older_estimate_matches for estimated ERF/MEF.
- same_dng_image / image_tags: samples, black, white, linearised, every RawInfo field except metadata. So the make, model and develop metadata of a copy are never compared (main does the same).
- dng_colour: which fields it computes from the gains (colour/forward matrices, AsShotNeutral, baseline exposure, hue/sat map, tone curve) and which it fixes or passes through (illuminant, analog balance, calibration, white xy, sharpness, kelvin presets, balanced_with, look table, gain table map). The DngWhite::Matrices branch with measured matrices filled in by the fit.
- craft-raw write_dng: AsShotNeutral from wb_multipliers only when no neutral or white xy (the matrix branch of older_estimate_matches, green-normalised 1/m, which gains_of reads back exactly).
- The estimate's gain range (0.1..=10, green 1), gains below 1 (min channel not green), the fit dropping its table at far gains, MEF without a look (not in file_local_look).
- Copy as DNG reuse (find_same_dng) and Redo (check_dng_redo): call same_dng_image directly, unaffected.
- Memory: raw bytes, decoded source, decoded stored DNG, written reference.
- Catalog, caches, smart previews, previews opening scan, CPU/GPU, web worker, CLI/MCP/control channel: not touched by the newest commit; covered by the regression pass below.
Compared with the author's list: same set. The author doesn't mention that the stored DNG is decoded before the first reference is fitted (see nits).

Regression pass (whole diff vs main; inputs whose result differs)
- raw decode: a CRW with no gains, neutral or white xy gets an estimate, also in header mode (a full decode; a damaged sensor stream falls back to the header probe without one). ERF/MEF are estimated only when they record no gains, neutral or white xy (craft-raw supplies none, so real files behave as before). New estimate values, monochrome share in u64. Intended.
- ColorData.wb_estimated: new serde-default field, false for every decoded DNG on both sides of same_dng_image. Intended.
- Smart previews: source version 3 for CRW/ERF/MEF only (source_version_for), others still judged at 2; an unread original leaves the folder without the checked marker and is scanned once per run (smart_unread_scans). Intended.
- RENDER_CACHE_VERSION 105 -> 106: every format re-renders once. Noted by the author.
- Restore (this round): an estimated CRW also matches a reference without gains (exact). An estimated ERF/MEF also matches a reference at the gains read back from the copy: exact with file matrices; without them the six white-balance fields are taken from the copy when well formed and present as this app writes them at those gains. So a matrix-less estimated ERF/MEF copy whose only change is in those six fields now restores where main refused it (decided trade-off). Recorded gains, other formats and ERF/MEF with file matrices: same as main. Every non-colour difference: refused, as main.
- Memory: formats with no second reference drop the raw's bytes before write_dng, as main did.

Probe (test added locally, not pushed; sources from the author's raw_with_camera_jpeg, two coloured scenes)
- Genuine older copies: 48 of 48 restore (ERF and MEF, 12 gains each per scene, including R and B below 1, [7.5, 1, 0.2], [0.35, 1, 0.45], unit gains, near-current gains, and gains with many digits).
- Refused, as they should be: AsShotWhiteXY in place of the neutral, an added second colour matrix, an added AnalogBalance, an added CameraCalibration, an ERF copy with a well-formed neutral at which the fit keeps another table pattern.
- Accepted, as decided: baseline exposure +3 EV, a hue/sat table with every value changed, an MEF copy with a swapped well-formed neutral. Also accepted, as on main: a copy with another make (metadata is not compared).
- No other picture passes: samples, crop, levels, orientation and the non-colour tags are compared exactly.

Findings

1. Low (a test that proves less than the report says). crates/engine/src/camera_preview/tests.rs:5819-5871 (the_white_balance_colour_list_holds_every_field_dng_colour_derives_from_it) and crates/engine/src/import/job/tests.rs:384-469 (the field list is crates/engine/src/camera_preview/colour.rs:466-485).
The report says "Fields not on the list stay ours" is tested; the test checks this only for baseline_sharpness and illuminant. analog_balance, camera_calibration, as_shot_white_xy, look_table, gain_table_map, kelvin_presets, balanced_with and wb_estimated are never given a different value in `theirs`. Scenario: I moved analog_balance to the taken side of with_white_balance_colour_of (a half-right list). Every test of the author still passed (restore legacy dng camera_preview: 180 passed), and my probe then accepted an older ERF/MEF copy carrying an AnalogBalance that this app never writes. The destructuring forces a new field to be placed, but nothing catches one placed on the wrong side, which is the mistake a later edit is most likely to make.
Fix: in that test, set every field that is not on the list to another value in `other` (analog balance, a calibration matrix, a white xy, a look table, a gain table map, kelvin presets, balanced_with, wb_estimated) and assert the result is still `b` with ours kept; or add one refusal per such field to the ERF/MEF restore test.

Nits
- crates/engine/src/import/job.rs:898-900: the stored DNG is decoded before the first reference is fitted and written, so for every format a decoded copy of the DNG is held during the fit and write_dng; main decoded it after the reference. It was like this in earlier rounds too. Decoding it after `written` is made keeps main's peak.
- The presence pattern is taken from a reference fitted at the gains read back from the rounded neutral. A genuine copy whose gains sit exactly at the fit's table/no-table edge could flip; not reached in 48 probes, and too rare to matter.
- Version numbers (source 3, render 106) may clash with main; not findings.

Reply lines
- PRRT_kwDOU1ac_M7JK9GD reply, REVIEW line and PR body sentence: true for the code. The report's sentence on the list test ("Fields not on the list stay ours") overstates it until finding 1 is fixed; the reply line itself doesn't claim it.

Out-of-scope follow-ups
- A change of the colour fit since an older copy was written still breaks exact Restore for raws with recorded gains and no matrices (crates/engine/src/import/job.rs restore_reference/reference_colour on main). Predates this pull request.
- Copies of matrix-less ERFs written before 17e05759b (2026-10-14) carry no colour matrices and are refused, as on main.

Checks run (RUST_TEST_THREADS=2)
- cargo test -p lightcraft-engine --lib -- restore legacy dng camera_preview smart: 446 passed, 1 ignored.
- Probe test above (not committed; the worktree was restored).
- Half-right variant (analog_balance taken from the copy): all author tests pass, the probe accepts an added AnalogBalance.
- cargo fmt --all --check: clean at the head.
- No CRLF in the diff; no other vendors' names in added lines; no scratch files.
- cargo clippy -p lightcraft-engine -p lightcraft-raw --lib --tests -- -D warnings: clean.
- cargo test -p lightcraft-raw -- wb: 8 passed.
- cargo check --target wasm32-unknown-unknown -p lightcraft-engine: builds; one unused-import warning (std::time::Duration), which is not in a file this pull request touches.
Not run: the full engine suite, cargo xtask ci, real ERF/MEF/CRW files (no corpus here), the revert of the newest commit (the author ran it; the d7 review's probe already showed d7 refusing such copies).
